use super::*;
use grammers_client::media::Media;

pub(super) type Stickers = Arc<std::sync::RwLock<HashMap<String, Media>>>;

pub(super) fn file(media: &Media) -> Option<Value> {
    let Media::Document(d) = media else {
        return None;
    };
    if d.raw.ttl_seconds.is_some()
        || !matches!(&d.raw.document, Some(tl::enums::Document::Document(_)))
    {
        return None;
    }
    let mime = d.mime_type().unwrap_or("application/octet-stream");
    let ext = mime_guess::get_mime_extensions_str(mime)
        .and_then(|v| v.first())
        .copied()
        .unwrap_or("bin");
    let name = d
        .name()
        .filter(|s| !s.trim().is_empty())
        .map(String::from)
        .unwrap_or_else(|| format!("Telegram.{ext}"));
    Some(json!({"name":name,"size":d.size()}))
}

pub(super) fn describe(media: &Media) -> Option<Value> {
    let (kind, mime, spoiler) = match media {
        Media::Photo(p) if p.ttl_seconds().is_none() => ("photo", "image/jpeg", p.raw.spoiler),
        Media::Document(d) if d.raw.ttl_seconds.is_none() => {
            let mime = d.mime_type()?;
            let kind = match mime {
                "image/png" | "image/webp" | "image/jpeg" | "image/gif" | "image/heic"
                | "image/avif" => "photo",
                "video/mp4" | "video/webm" | "video/quicktime" => "video",
                "audio/ogg" | "audio/opus" | "audio/mpeg" | "audio/mp4" | "audio/wav" => "audio",
                _ => return None,
            };
            (kind, mime, d.raw.spoiler)
        }
        Media::Sticker(s) if s.document.raw.ttl_seconds.is_none() => {
            let mime = s.document.mime_type()?;
            if !matches!(
                mime,
                "image/webp" | "video/webm" | "application/x-tgsticker"
            ) {
                return None;
            }
            ("sticker", mime, s.document.raw.spoiler)
        }
        _ => return None,
    };
    Some(json!({"kind":kind,"mime":mime,"size":media.size(),"spoiler":spoiler}))
}

const MAX_UPLOAD: u64 = 2_000_000_000;
const PART_SIZE: usize = 512 * 1024;

pub(super) async fn upload(c: &Client, d: &Dialog, q: &Value) -> Result<()> {
    use tokio::io::AsyncReadExt;
    let paths = q["paths"].as_array().context("Thiếu tệp Telegram.")?;
    ensure!((1..=30).contains(&paths.len()), "Chọn từ 1 đến 30 tệp.");
    let album = q["detail"]["album"] == true;
    if album {
        ensure!(
            (2..=10).contains(&paths.len()),
            "Album cần từ 2 đến 10 ảnh."
        );
        ensure!(
            paths.iter().all(|p| p.as_str().is_some_and(|path| {
                matches!(
                    mime_guess::from_path(path).first_raw(),
                    Some("image/jpeg" | "image/png" | "image/webp")
                )
            })),
            "Album hỗ trợ ảnh JPEG, PNG và WebP."
        );
    }
    let mut photos = Vec::new();
    for (index, path) in paths.iter().enumerate() {
        let path = std::path::Path::new(path.as_str().context("Đường dẫn tệp không hợp lệ.")?);
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .context("Tên tệp không hợp lệ.")?;
        let mut file = tokio::fs::File::open(path).await?;
        let meta = file.metadata().await?;
        ensure!(
            meta.is_file() && (1..=MAX_UPLOAD).contains(&meta.len()),
            "Tệp vượt giới hạn 2 GB hoặc trống."
        );
        let size = meta.len() as usize;
        if album {
            ensure!(size <= 10 * 1024 * 1024, "Ảnh album tối đa 10 MiB.");
        }
        let uploaded = if size <= 10 * 1024 * 1024 {
            c.upload_stream(&mut file.take(meta.len()), size, name.to_owned())
                .await?
        } else {
            let mut random = [0; 8];
            fs::File::open("/dev/urandom")?.read_exact(&mut random)?;
            let file_id = i64::from_ne_bytes(random);
            let parts = size.div_ceil(PART_SIZE);
            let mut sent = 0;
            for part in 0..parts {
                let mut bytes = vec![0; PART_SIZE.min(size - sent)];
                file.read_exact(&mut bytes).await?;
                sent += bytes.len();
                ensure!(
                    c.invoke(&tl::functions::upload::SaveBigFilePart {
                        file_id,
                        file_part: part as i32,
                        file_total_parts: parts as i32,
                        bytes,
                    })
                    .await?,
                    "Máy chủ Telegram từ chối một phần tệp."
                );
                if part % 16 == 0 || sent == size {
                    emit(
                        "tgTransfer",
                        json!({"seq":q["seq"],"index":index+1,"total":paths.len(),"bytes":sent,"size":size}),
                    );
                }
            }
            grammers_client::media::Uploaded::from_raw(
                tl::types::InputFileBig {
                    id: file_id,
                    parts: parts as i32,
                    name: name.to_owned(),
                }
                .into(),
            )
        };
        if album {
            photos.push(grammers_client::media::InputMedia::new().photo(uploaded));
        } else {
            c.send_message(d.peer_ref(), InputMessage::new().file(uploaded))
                .await?;
        }
        emit(
            "tgTransfer",
            json!({"seq":q["seq"],"index":index+1,"total":paths.len(),"bytes":size,"size":size}),
        );
    }
    if album {
        let sent = c.send_album(d.peer_ref(), photos).await?;
        ensure!(
            sent.len() == paths.len() && sent.iter().all(Option::is_some),
            "Telegram không gửi được đủ ảnh."
        );
    }
    Ok(())
}

pub(super) async fn upload_inline(c: &Client, d: &Dialog, q: &Value) -> Result<()> {
    use grammers_client::media::Attribute;
    let detail = &q["detail"];
    let encoded = detail["base64"].as_str().context("Thiếu dữ liệu media.")?;
    ensure!(
        encoded.len() <= (2_usize * 1024 * 1024).div_ceil(3) * 4,
        "Media vượt 2 MiB."
    );
    let bytes = STANDARD.decode(encoded)?;
    ensure!(
        (1..=2 * 1024 * 1024).contains(&bytes.len()),
        "Media vượt 2 MiB hoặc trống."
    );
    let mime = detail["mime"].as_str().context("Thiếu MIME.")?;
    let (filename, is_photo) = match mime {
        "image/png" => ("Ảnh.png", true),
        "image/jpeg" => ("Ảnh.jpg", true),
        "image/webp" => ("Ảnh.webp", true),
        "audio/ogg" => ("Tin-thoai.ogg", false),
        "audio/mp4" => ("Tin-thoai.m4a", false),
        "video/mp4" => ("Video.mp4", false),
        _ => bail!("Định dạng media không hỗ trợ."),
    };
    let duration = Duration::from_secs(detail["duration"].as_u64().unwrap_or(1).clamp(1, 60));
    let file = c
        .upload_stream(&mut bytes.as_slice(), bytes.len(), filename.to_owned())
        .await?;
    let mut message = InputMessage::new()
        .mime_type(mime)
        .reply_to(message_id(q).ok());
    if is_photo {
        message = message.photo(file);
    } else {
        message = message.document(file).attribute(if mime == "video/mp4" {
            let dimension = detail["dimension"].as_i64().unwrap_or(0).clamp(0, 1080) as i32;
            ensure!(dimension > 0);
            Attribute::Video {
                round_message: true,
                supports_streaming: true,
                duration,
                w: dimension,
                h: dimension,
            }
        } else if mime == "audio/ogg" {
            Attribute::Voice {
                duration,
                waveform: None,
            }
        } else {
            Attribute::Audio {
                duration,
                title: None,
                performer: None,
            }
        });
    }
    c.send_message(d.peer_ref(), message).await?;
    Ok(())
}

pub(super) struct Playback {
    key: [u8; 32],
    dir: PathBuf,
    current: std::sync::Mutex<Option<tempfile::NamedTempFile>>,
}

impl Playback {
    pub(super) fn new(key: [u8; 32]) -> Result<Self> {
        Ok(Self {
            key,
            dir: std::env::args_os()
                .nth(4)
                .context("Thư mục phát Telegram")?
                .into(),
            current: std::sync::Mutex::new(None),
        })
    }

    async fn download(&self, c: &Client, media: &Media, meta: &Value, q: &Value) -> Result<Value> {
        use tokio::io::AsyncWriteExt;
        const MAX: usize = 4_000_000_000;
        let size = media.size().context("Thiếu kích thước media")?;
        ensure!((1..=MAX).contains(&size));
        let suffix = match meta["mime"].as_str() {
            Some("video/mp4") => ".mp4",
            Some("video/webm") => ".webm",
            Some("video/quicktime") => ".mov",
            Some("audio/ogg" | "audio/opus") => ".ogg",
            Some("audio/mpeg") => ".mp3",
            Some("audio/mp4") => ".m4a",
            Some("audio/wav") => ".wav",
            _ => bail!("Định dạng media Telegram không hỗ trợ"),
        };
        let temp = tempfile::Builder::new()
            .prefix("media-")
            .suffix(suffix)
            .tempfile_in(&self.dir)?;
        let mut out = tokio::fs::File::from_std(temp.reopen()?);
        use crate::telegram_cache::{write_block, BLOCK};
        let name = temp.path().file_name().context("media")?.to_string_lossy();
        let mut block = Vec::with_capacity(BLOCK + 16);
        let mut index = 0;
        let mut dl = c.iter_download(media);
        let mut bytes = 0;
        let mut reported = 0;
        while let Some(chunk) = dl.next().await? {
            bytes += chunk.len();
            ensure!(bytes <= size);
            let mut remaining = chunk.as_slice();
            while !remaining.is_empty() {
                let n = remaining.len().min(BLOCK - block.len());
                block.extend_from_slice(&remaining[..n]);
                remaining = &remaining[n..];
                if block.len() == BLOCK {
                    write_block(&mut out, &self.key, &name, size as u64, index, &mut block).await?;
                    index += 1;
                }
            }
            if bytes - reported >= 4 * 1024 * 1024 || bytes == size {
                reported = bytes;
                emit(
                    "tgDownload",
                    json!({"seq":q["seq"],"bytes":bytes,"size":size}),
                );
            }
        }
        ensure!(bytes == size);
        if !block.is_empty() {
            write_block(&mut out, &self.key, &name, size as u64, index, &mut block).await?;
        }
        out.flush().await?;
        drop(out);

        let id = std::env::args().nth(2).context("profile")?;
        let result = json!({"url":format!("tgplay://localhost/{id}/{name}"),"mime":meta["mime"]});
        *self.current.lock().unwrap() = Some(temp);
        Ok(result)
    }
}

pub(super) async fn handle(
    c: &Client,
    d: &Dialog,
    q: &Value,
    stickers: Stickers,
    playback: &Playback,
) -> Result<Value> {
    if q["op"] == "tgStickerPacks" {
        let response = c
            .invoke(&tl::functions::messages::GetAllStickers { hash: 0 })
            .await?;
        let packs = match response {
            tl::enums::messages::AllStickers::Stickers(response) => response
                .sets
                .into_iter()
                .take(100)
                .map(|set| {
                    let tl::enums::StickerSet::Set(set) = set;
                    json!({"name":set.title,"shortName":set.short_name})
                })
                .collect::<Vec<_>>(),
            _ => Vec::new(),
        };
        return Ok(json!(packs));
    }
    if q["op"] == "tgStickers" {
        let kind = q["detail"]["kind"].as_str().unwrap_or_default();
        let docs = if kind == "gifs" {
            match c
                .invoke(&tl::functions::messages::GetSavedGifs { hash: 0 })
                .await?
            {
                tl::enums::messages::SavedGifs::Gifs(response) => response.gifs,
                _ => Vec::new(),
            }
        } else if let Some(pack) = q["detail"]["pack"].as_str() {
            ensure!(
                !pack.is_empty()
                    && pack.len() <= 64
                    && pack.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            );
            match c
                .invoke(&tl::functions::messages::GetStickerSet {
                    stickerset: tl::types::InputStickerSetShortName {
                        short_name: pack.into(),
                    }
                    .into(),
                    hash: 0,
                })
                .await?
            {
                tl::enums::messages::StickerSet::Set(response) => response.documents,
                _ => Vec::new(),
            }
        } else {
            let recent = c
                .invoke(&tl::functions::messages::GetRecentStickers {
                    attached: false,
                    hash: 0,
                })
                .await?;
            let mut docs = match recent {
                tl::enums::messages::RecentStickers::Stickers(response) => response.stickers,
                _ => Vec::new(),
            };
            if let Ok(tl::enums::messages::FavedStickers::Stickers(response)) = c
                .invoke(&tl::functions::messages::GetFavedStickers { hash: 0 })
                .await
            {
                docs.extend(response.stickers);
            }
            docs
        };
        let mut result = vec![];
        let mut library = HashMap::new();
        for doc in docs {
            let tl::enums::Document::Document(ref raw) = doc else {
                continue;
            };
            let key = raw.id.to_string();
            if library.contains_key(&key) {
                continue;
            }
            let raw = tl::types::MessageMediaDocument {
                document: Some(doc),
                nopremium: false,
                spoiler: false,
                video: false,
                round: false,
                voice: false,
                alt_documents: None,
                video_cover: None,
                video_timestamp: None,
                ttl_seconds: None,
            };
            let Some(media) = Media::from_raw(tl::enums::MessageMedia::Document(raw)) else {
                continue;
            };
            if let Some(mut item) = describe(&media) {
                if kind == "gifs" {
                    if !matches!(media, Media::Document(_)) {
                        continue;
                    }
                    item["kind"] = json!("gif");
                } else if !matches!(media, Media::Sticker(_)) {
                    continue;
                }
                item["key"] = json!(key);
                result.push(item);
                library.insert(key, media);
            }
            if result.len() == 24 {
                break;
            }
        }
        *stickers.write().unwrap() = library;
        return Ok(Value::Array(result));
    }
    let detail = &q["detail"];
    let media = if let Some(key) = detail["key"].as_str() {
        stickers
            .read()
            .unwrap()
            .get(key)
            .cloned()
            .context("sticker")?
    } else {
        let id = detail["mid"].as_str().context("mid")?.parse::<i32>()?;
        ensure!(id > 0);
        let m = c
            .get_messages_by_id(d.peer_ref(), &[id])
            .await?
            .pop()
            .flatten()
            .context("message")?;
        ensure!(m.peer_id() == d.peer_id());
        m.media().context("media")?
    };
    if q["op"] == "save" {
        use tokio::io::AsyncWriteExt;
        ensure!(file(&media).is_some() || describe(&media).is_some());
        let path = std::path::Path::new(q["path"].as_str().context("path")?);
        let temp = tempfile::NamedTempFile::new_in(path.parent().context("parent")?)?;
        let mut out = tokio::fs::File::from_std(temp.reopen()?);
        let mut download = c.iter_download(&media);
        let mut count = 0;
        let mut reported = 0;
        while let Some(chunk) = download.next().await? {
            out.write_all(&chunk).await?;
            count += chunk.len();
            if let Some(size) = media.size() {
                ensure!(count <= size);
                if count - reported >= 4 * 1024 * 1024 || count == size {
                    reported = count;
                    emit(
                        "tgDownload",
                        json!({"seq":q["seq"],"bytes":count,"size":size}),
                    );
                }
            }
        }
        ensure!(media.size().is_none_or(|n| n == count));
        out.flush().await?;
        drop(out);
        temp.persist_noclobber(path)?;
        return Ok(Value::Null);
    }
    let meta = describe(&media).context("format")?;
    if q["op"] == "tgSendSticker" {
        ensure!(
            detail["key"].is_string() && matches!(&media, Media::Sticker(_) | Media::Document(_))
        );
        c.send_message(d.peer_ref(), InputMessage::new().copy_media(&media))
            .await?;
        return Ok(Value::Null);
    }
    if q["detail"]["thumbnail"] != true && matches!(meta["kind"].as_str(), Some("video" | "audio"))
    {
        return playback.download(c, &media, &meta, q).await;
    }
    if q["detail"]["thumbnail"] == true && matches!(meta["kind"].as_str(), Some("photo" | "video"))
    {
        let thumbs = match &media {
            Media::Photo(photo) => photo.thumbs(),
            Media::Document(doc) => doc.thumbs(),
            _ => Vec::new(),
        };
        if let Some(thumb) = thumbs
            .iter()
            .filter(|thumb| {
                (1..=256 * 1024).contains(&thumb.size())
                    && matches!(
                        thumb.photo_type().as_str(),
                        "s" | "m" | "x" | "a" | "b" | "c"
                    )
            })
            .min_by_key(|thumb| thumb.size().abs_diff(48 * 1024))
        {
            let mut dl = c.iter_download(thumb);
            let mut bytes = 0;
            while let Some(chunk) = dl.next().await? {
                bytes += chunk.len();
                ensure!(bytes <= 256 * 1024);
                emit(
                    "tgPart",
                    json!({"seq":q["seq"],"data":STANDARD.encode(chunk)}),
                );
            }
            ensure!(bytes > 0);
            return Ok(json!({"kind":"photo","mime":"image/jpeg"}));
        }
    }
    ensure!(meta["kind"] != "video", "GIF chưa có ảnh thu nhỏ.");
    let cap = match meta["kind"].as_str() {
        Some("photo") if q["detail"]["thumbnail"] == true => 2,
        Some("photo") => 20,
        _ => 2,
    } * 1024
        * 1024;
    ensure!(media.size().unwrap_or_default() <= cap);
    let mut dl = c.iter_download(&media);
    let mut bytes = 0;
    while let Some(chunk) = dl.next().await? {
        bytes += chunk.len();
        ensure!(bytes <= cap);
        emit(
            "tgPart",
            json!({"seq":q["seq"],"data":STANDARD.encode(chunk)}),
        );
    }
    ensure!(bytes > 0);
    Ok(meta)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn document_name_and_ttl() {
        let mut raw = tl::types::MessageMediaDocument {
            document: Some(tl::enums::Document::Document(tl::types::Document {
                id: 1,
                access_hash: 0,
                file_reference: vec![],
                date: 0,
                mime_type: "application/pdf".into(),
                size: 341,
                thumbs: None,
                video_thumbs: None,
                dc_id: 1,
                attributes: vec![],
            })),
            nopremium: false,
            spoiler: false,
            video: false,
            round: false,
            voice: false,
            alt_documents: None,
            video_cover: None,
            video_timestamp: None,
            ttl_seconds: None,
        };
        let info = |r: &tl::types::MessageMediaDocument| {
            file(&Media::from_raw(tl::enums::MessageMedia::Document(r.clone())).unwrap())
        };
        assert_eq!(info(&raw).unwrap()["name"], "Telegram.pdf");
        if let Some(tl::enums::Document::Document(doc)) = &mut raw.document {
            doc.attributes.push(tl::enums::DocumentAttribute::Filename(
                tl::types::DocumentAttributeFilename {
                    file_name: "báo cáo.pdf".into(),
                },
            ));
        }
        assert_eq!(
            info(&raw).unwrap(),
            json!({"name":"báo cáo.pdf","size":341})
        );
        raw.ttl_seconds = Some(1);
        assert!(info(&raw).is_none());
    }
}
