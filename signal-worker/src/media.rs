use super::*;
use presage::libsignal_service::{attachment_cipher::decrypt_in_place, push_service::PushService};
use presage::proto::AttachmentPointer;
use prost::Message;

pub fn pointer_id(a: &AttachmentPointer) -> Vec<u8> {
    Sha256::digest(a.encode_to_vec()).to_vec()
}
fn mime(a: &AttachmentPointer) -> String {
    let mime = a
        .content_type()
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    if mime.is_empty() || mime == "application/octet-stream" {
        return mime_guess::from_path(a.file_name())
            .first_raw()
            .unwrap_or_default()
            .to_owned();
    }
    mime
}
fn pointers(
    d: &DataMessage,
) -> impl Iterator<Item = (Option<&AttachmentPointer>, &'static str, Option<usize>)> {
    let files = d.attachments.iter().filter_map(|a| {
        let kind = match mime(a).as_str() {
            "image/jpeg" | "image/jpg" | "image/png" | "image/webp" | "image/gif"
            | "image/avif" | "image/heic" | "image/heif" | "image/apng" => "photo",
            "video/mp4" | "video/webm" | "video/quicktime" | "video/x-m4v" | "video/3gpp" => {
                "video"
            }
            _ => "file",
        };
        Some((Some(a), kind, None))
    });
    let sticker = d.sticker.iter().map(|s| (s.data.as_ref(), "sticker", None));
    let previews = d
        .preview
        .iter()
        .enumerate()
        .filter_map(|(i, p)| p.image.as_ref().map(|a| (Some(a), "photo", Some(i))));
    files.chain(sticker).chain(previews)
}

fn verify(
    mut data: Vec<u8>,
    key: [u8; 64],
    size: Option<u32>,
    digest: Option<Vec<u8>>,
    hash: Option<Vec<u8>>,
) -> Result<Vec<u8>> {
    if let Some(expected) = &digest {
        ensure!(Sha256::digest(&data)[..] == expected[..]);
    } else {
        ensure!(hash.is_some());
    }
    decrypt_in_place(key, &mut data)?;
    if let Some(n) = size {
        ensure!(data.len() >= n as usize);
        data.truncate(n as usize);
    }
    if let Some(expected) = hash {
        ensure!(Sha256::digest(&data)[..] == expected[..]);
    }
    Ok(data)
}

async fn attachment(
    client: &Client,
    db: &SqlitePool,
    a: &AttachmentPointer,
    limit: u32,
    progress: Option<&Value>,
) -> Result<Vec<u8>> {
    use futures::io::AsyncReadExt;
    ensure!(a.size.is_none_or(|n| n <= limit));
    let hash: Option<Vec<u8>> = if a.digest.is_none() {
        Some(
            sqlx::query_scalar("SELECT hash FROM sam_transfer_hash WHERE id=? LIMIT 1")
                .bind(pointer_id(a))
                .fetch_one(db)
                .await?,
        )
    } else {
        None
    };
    let key = a.key().try_into()?;
    let size = a.size;
    let digest = a.digest.clone();
    let mut service = PushService::new(client.registration_data().signal_servers, None, "Sam-AIO");
    let download = service.get_attachment(a).await?;
    // Signal pads attachment sizes before encryption.
    let bound = u64::from(limit) * 11 / 10 + 4096;
    let total = a.size.map(u64::from).unwrap_or(0);
    let mut encrypted = Vec::with_capacity(total.min(bound) as usize);
    let mut reader = download.stream.take(bound + 1);
    let mut buf = vec![0u8; 64 * 1024];
    let mut reported = 0;
    loop {
        let n = reader.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        encrypted.extend_from_slice(&buf[..n]);
        if let Some(seq) =
            progress.filter(|_| total > 0 && encrypted.len() - reported >= 256 * 1024)
        {
            reported = encrypted.len();
            let bytes = (reported as u64).min(total);
            emit("tgDownload", json!({"seq":seq,"bytes":bytes,"size":total}));
        }
    }
    ensure!(encrypted.len() as u64 <= bound);
    tokio::task::spawn_blocking(move || verify(encrypted, key, size, digest, hash)).await?
}
pub fn fields(c: &Content) -> Value {
    let Some(d) = data(c).filter(|d| !d.is_view_once()) else {
        return Value::Null;
    };
    let items=pointers(d).enumerate().map(|(index,(a,kind,preview))|json!({"index":index,"kind":kind,"name":a.and_then(|p|p.file_name.as_deref()).map(String::from).unwrap_or_else(||{
    let ext=a.and_then(|p|mime_guess::get_mime_extensions_str(&mime(p))).and_then(|s|s.first()).copied().unwrap_or(if kind=="sticker"{"webp"}else{"bin"});
    format!("Signal.{ext}")
}),"size":a.and_then(|p|p.size),"preview":preview})).collect::<Vec<_>>();
    let links = d
        .preview
        .iter()
        .map(|p| json!({"url":p.url,"title":p.title,"description":p.description}))
        .collect::<Vec<_>>();
    json!({"items":items,"links":links})
}

pub async fn download(client: Client, db: &SqlitePool, t: Thread, q: &Value) -> Result<Value> {
    let detail = &q["detail"];
    let ts = detail["ts"].as_u64().context("timestamp")?;
    let index = detail["index"].as_u64().context("index")? as usize;
    let c = client.store().message(&t, ts).await?.context("message")?;
    let d = data(&c).context("content")?;
    ensure!(!d.is_view_once() && text(&c).is_some());
    let (a, kind, _) = pointers(d).nth(index).context("attachment")?;
    let save = q["op"] == "save";
    ensure!(save || kind != "file");
    let limit = if save {
        128
    } else {
        match kind {
            "video" => 128,
            "sticker" => 2,
            _ => 20,
        }
    } * 1024
        * 1024;
    let result = match a {
        Some(ptr) => attachment(&client, db, ptr, limit, save.then_some(&q["seq"])).await,
        None => Err(anyhow::anyhow!("missing attachment")),
    };
    let bytes = match result {
        Ok(bytes) => bytes,
        Err(_) if kind == "sticker" => {
            let sticker = d.sticker.as_ref().context("sticker")?;
            ensure!(sticker.pack_id().len() == 16 && sticker.pack_key().len() == 32);
            client
                .download_sticker(sticker.pack_id(), sticker.pack_key(), sticker.sticker_id())
                .await?
        }
        Err(e) => return Err(e),
    };
    let declared = a.map(mime).unwrap_or_default();
    ensure!(!bytes.is_empty() && bytes.len() <= limit as usize && text(&c).is_some());
    if save {
        let path = PathBuf::from(q["path"].as_str().context("path")?);
        tokio::task::spawn_blocking(move || -> Result<()> {
            use std::io::Write;
            let mut tmp = tempfile::NamedTempFile::new_in(path.parent().context("folder")?)?;
            tmp.write_all(&bytes)?;
            tmp.persist_noclobber(&path)?;
            Ok(())
        })
        .await??;
        return Ok(Value::Null);
    }
    let mime = if bytes.starts_with(b"RIFF") {
        "image/webp"
    } else if bytes.starts_with(b"\x89PNG") {
        "image/png"
    } else if bytes.starts_with(b"\xff\xd8") {
        "image/jpeg"
    } else if bytes.starts_with(b"GIF8") {
        "image/gif"
    } else {
        match declared.as_str() {
            "video/x-m4v" => "video/mp4",
            m @ ("video/mp4" | "video/webm" | "video/quicktime" | "image/avif" | "image/heic"
            | "image/heif" | "video/3gpp") => m,
            _ => bail!("unsupported media"),
        }
    };
    for chunk in bytes.chunks(256 * 1024) {
        emit(
            "signalPart",
            json!({"seq":q["seq"],"data":STANDARD.encode(chunk)}),
        );
    }
    Ok(json!({"mime":mime}))
}

pub struct Prepared {
    pub bytes: Vec<u8>,
    pub mime: String,
    pub name: String,
    pub size: Option<(u32, u32)>,
}

/// Downscale large photos like Signal Desktop's standard quality so screenshots
/// upload in a fraction of the time. Small or undecodable files go out unchanged.
pub fn prepare(bytes: Vec<u8>, mime: String, name: String) -> Prepared {
    const EDGE: u32 = 2048;
    const KEEP_UNDER: usize = 1024 * 1024;
    let keep = |bytes, size| Prepared {
        bytes,
        mime: mime.clone(),
        name: name.clone(),
        size,
    };
    if !matches!(mime.as_str(), "image/png" | "image/jpeg") {
        return keep(bytes, None);
    }
    let Ok(img) = image::load_from_memory(&bytes) else {
        return keep(bytes, None);
    };
    let (w, h) = (img.width(), img.height());
    if bytes.len() <= KEEP_UNDER && w.max(h) <= EDGE {
        return keep(bytes, Some((w, h)));
    }
    let img = if w.max(h) > EDGE {
        img.resize(EDGE, EDGE, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let transparent = img.color().has_alpha() && img.to_rgba8().pixels().any(|p| p.0[3] < 250);
    let mut out = std::io::Cursor::new(Vec::new());
    let (format, mime_out, ext) = if transparent {
        (image::ImageFormat::Png, "image/png", "png")
    } else {
        (image::ImageFormat::Jpeg, "image/jpeg", "jpg")
    };
    let encoded = if transparent {
        img.write_to(&mut out, format)
    } else {
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85)
            .encode_image(&img.to_rgb8())
    };
    let out = out.into_inner();
    if encoded.is_err() || out.len() >= bytes.len() {
        return keep(bytes, Some((w, h)));
    }
    let stem = Path::new(&name)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or(name.clone());
    Prepared {
        size: Some((img.width(), img.height())),
        bytes: out,
        mime: mime_out.into(),
        name: format!("{stem}.{ext}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shrinks_large_screenshots_and_keeps_small_images() {
        // Noise-like content, as in photos and busy screenshots, so PNG stays large.
        let big = image::RgbImage::from_fn(3000, 1800, |x, y| {
            let n = (x.wrapping_mul(2654435761) ^ y.wrapping_mul(40503)).wrapping_mul(2246822519);
            image::Rgb([(n >> 24) as u8, (n >> 16) as u8, (x / 12) as u8])
        });
        let mut png = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgb8(big)
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let png = png.into_inner();
        let p = prepare(png.clone(), "image/png".into(), "Ảnh 1.png".into());
        assert_eq!(p.mime, "image/jpeg");
        assert_eq!(p.name, "Ảnh 1.jpg");
        assert_eq!(p.size, Some((2048, 1229)));
        assert!(p.bytes.len() < png.len());

        let mut small = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgb8(image::RgbImage::new(40, 30))
            .write_to(&mut small, image::ImageFormat::Png)
            .unwrap();
        let small = small.into_inner();
        let p = prepare(small.clone(), "image/png".into(), "a.png".into());
        assert_eq!(
            (p.bytes, p.mime, p.size),
            (small, "image/png".to_string(), Some((40, 30)))
        );
    }
    #[test]
    fn both_integrity_formats() {
        let key = [17; 64];
        let mut encrypted = b"image-padded".to_vec();
        presage::libsignal_service::attachment_cipher::encrypt_in_place(
            [23; 16],
            key,
            &mut encrypted,
        );
        let hash = Sha256::digest(b"image").to_vec();
        let digest = Sha256::digest(&encrypted).to_vec();
        assert_eq!(
            verify(encrypted.clone(), key, Some(5), None, Some(hash)).unwrap(),
            b"image"
        );
        assert_eq!(
            verify(encrypted.clone(), key, Some(5), Some(digest), None).unwrap(),
            b"image"
        );
        assert!(verify(encrypted.clone(), key, Some(5), None, Some(vec![0; 32])).is_err());
        assert!(verify(encrypted, key, None, None, None).is_err());
    }
}
