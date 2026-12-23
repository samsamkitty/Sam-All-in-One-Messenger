mod tools;
mod voice;
// One process per account. Only the shell bridge can select an attachment path.
use serde_json::{json, Value};
use std::io::{self, BufRead};
use zalo_app::AppCore;

use crate::sam_chat::emit;

fn file_fields(content: &Value) -> Value {
    let parsed = content
        .as_str()
        .and_then(|s| serde_json::from_str::<Value>(s).ok());
    let obj = parsed.as_ref().unwrap_or(content);
    let params = obj["params"]
        .as_str()
        .and_then(|s| serde_json::from_str::<Value>(s).ok());
    let sources = [
        obj,
        params.as_ref().unwrap_or(&obj["params"]),
        &obj["attaches"][0],
    ];
    let pick = |keys: &[&str]| {
        keys.iter()
            .flat_map(|key| sources.iter().map(move |v| &v[*key]))
            .find_map(|v| {
                v.as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(String::from)
            })
    };
    let href =
        pick(&["fileUrl", "href", "url", "downloadUrl"]).or_else(|| obj.as_str().map(String::from));
    let name = pick(&["fileName", "filename", "title", "name"]);
    let size = sources.iter().find_map(|v| {
        v["size"]
            .as_u64()
            .or_else(|| v["fileSize"].as_u64())
            .or_else(|| v["fileSize"].as_str()?.parse().ok())
    });
    json!({"name":name,"size":size,"url":href})
}

// A shared page's visible text can be just the title. Keep its original target.
fn shared_link(content: &Value) -> Option<String> {
    let parsed = content
        .as_str()
        .and_then(|s| serde_json::from_str::<Value>(s).ok());
    let obj = parsed.as_ref().unwrap_or(content);
    let params = obj["params"]
        .as_str()
        .and_then(|s| serde_json::from_str::<Value>(s).ok());
    for part in [
        obj,
        params.as_ref().unwrap_or(&obj["params"]),
        &obj["attaches"][0],
        &obj["content"],
    ] {
        for value in [
            &part["href"],
            &part["link"],
            &part["url"],
            &part["linkUrl"],
            part,
        ] {
            let Some(raw) = value.as_str().map(str::trim) else {
                continue;
            };
            if raw.chars().any(char::is_whitespace) {
                continue;
            }
            let Ok(url) = url::Url::parse(raw) else {
                continue;
            };
            if matches!(url.scheme(), "http" | "https")
                && url.host_str().is_some()
                && url.username().is_empty()
                && url.password().is_none()
            {
                return Some(url.to_string());
            }
        }
    }
    None
}

fn media_fields(row: &mut Value) {
    let kind = row["msg_type"].as_str().unwrap_or("");
    if matches!(
        kind,
        "chat.link" | "chat.recommended" | "share.link" | "chat.url" | "10" | "40" | "webchat"
    ) {
        if let Some(url) = shared_link(&row["content"]) {
            row["sharedLink"] = json!(url);
        }
        return;
    }
    if matches!(kind, "chat.file" | "share.file") {
        let f = file_fields(&row["content"]);
        row["file"] = json!({"name":f["name"].as_str().or(row["text"].as_str()).unwrap_or("file"),"size":f["size"]});
        return;
    }
    let sticker = kind == "chat.sticker";
    let gif = kind == "chat.gif";
    if !sticker
        && !gif
        && !matches!(
            kind,
            "chat.video.msg" | "chat.video" | "chat.video.live.msg"
        )
    {
        return;
    }
    let content = &row["content"];
    let parsed = content
        .as_str()
        .and_then(|s| serde_json::from_str::<Value>(s).ok());
    let obj = parsed.as_ref().unwrap_or(content);
    // Older history entries can contain only a CDN URL or a [^category,id^] token.
    let legacy = obj.as_str().unwrap_or_default().trim();
    let fallback = json!({"href":legacy});
    let params = obj["params"]
        .as_str()
        .and_then(|s| serde_json::from_str::<Value>(s).ok());
    let extra = params.as_ref().unwrap_or(&obj["params"]);
    let sources = [obj, extra, &obj["attaches"][0], &fallback];
    let pick = |keys: &[&str]| -> Option<String> {
        keys.iter()
            .flat_map(|k| sources.iter().map(move |v| &v[*k]))
            .filter_map(Value::as_str)
            .map(str::trim)
            .find_map(|s| {
                let u = url::Url::parse(s).ok()?;
                (u.scheme() == "https"
                    && zalo_app::media::photo_host_allowed(u.host_str()?)
                    && u.username().is_empty()
                    && u.password().is_none())
                .then(|| u.to_string())
            })
    };
    let thumb = pick(&["thumb", "thumbUrl", "poster"]);
    let src = pick(&[
        "videoUrl", "fileUrl", "gifUrl", "href", "url", "hdUrl", "rawUrl",
    ]);
    let sid = if sticker {
        ["id", "emoId", "stickerId", "eid"]
            .iter()
            .flat_map(|k| sources.iter().map(move |v| &v[*k]))
            .filter_map(|v| v.as_i64().or_else(|| v.as_str()?.parse().ok()))
            .find(|&id| id > 0)
            .or_else(|| {
                let token = legacy.strip_prefix("[^")?.strip_suffix("^]")?;
                token
                    .split(',')
                    .nth(1)?
                    .trim()
                    .parse::<i64>()
                    .ok()
                    .filter(|id| *id > 0)
            })
    } else {
        None
    };
    row["media"] = json!({"kind":if sticker{"sticker"}else if gif{"gif"}else{"video"},"src":src,"thumb":thumb,"sid":sid});
}

async fn sticker(core: &AppCore, sid: i64) -> Result<Value, String> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let (path, w, h) = core.sticker_sprite_raw(sid).await?;
    let bytes = tokio::fs::read(path).await.map_err(|e| e.to_string())?;
    let mime = if bytes.starts_with(b"RIFF") {
        "webp"
    } else {
        "png"
    };
    let frames = if h > 0 && w % h == 0 { w / h } else { 1 };
    Ok(json!({"src":format!("data:image/{mime};base64,{}",STANDARD.encode(bytes)),"frames":frames}))
}

fn visible(rows: Vec<Value>) -> Value {
    Value::Array(
        rows.into_iter()
            .filter(|v| v["hidden"] != true)
            .map(|mut row| {
                media_fields(&mut row);
                row
            })
            .collect(),
    )
}

fn cached(core: &AppCore) -> Value {
    let private: std::collections::HashSet<_> = core.thread_pin_ids().into_iter().collect();
    Value::Array(core.db.conversations().into_iter().filter(|r| !r.hidden && !private.contains(&r.id)).map(|r|
        json!({"id":r.id,"name":r.name,"avatar":r.avatar,"last":r.last_text,"lastTs":r.last_ts,"unread":r.unread,"group":r.conv_type=="group","pinned":r.pinned,"muted":r.muted})
    ).collect())
}

fn photo_urls(content: &str, large: bool) -> Vec<String> {
    let parsed = serde_json::from_str::<Value>(content).unwrap_or(Value::Null);
    let params = parsed["params"]
        .as_str()
        .and_then(|s| serde_json::from_str::<Value>(s).ok());
    let extra = params.as_ref().unwrap_or(&parsed["params"]);
    let keys = if large {
        [
            "hdUrl", "hd", "oriUrl", "rawUrl", "href", "url", "thumb", "thumbUrl",
        ]
    } else {
        [
            "thumb", "thumbUrl", "href", "url", "hdUrl", "hd", "oriUrl", "rawUrl",
        ]
    };
    let mut urls = Vec::new();
    for key in keys {
        for v in [&parsed, extra] {
            if let Some(s) = v[key]
                .as_str()
                .map(str::trim)
                .filter(|s| s.starts_with("https://"))
            {
                if !urls.iter().any(|u| u == s) {
                    urls.push(s.to_owned());
                }
            }
        }
    }
    urls
}

async fn photo(core: &AppCore, id: &str, detail: &Value) -> Result<Value, String> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let mid = detail["msgId"].as_str().unwrap_or_default();
    let cid = detail["cliMsgId"].as_str().unwrap_or_default();
    let ts = detail["ts"].as_i64().unwrap_or_default();
    let large = detail["large"] == true;
    // Resolve media from this account's message, never from an arbitrary frontend URL.
    if core
        .db
        .is_message_trashed_or_hidden(id, Some(mid), Some(cid), ts)
        || core.db.is_message_deleted(id, Some(mid), Some(cid), ts)
    {
        return Err("Ảnh đã bị ẩn hoặc xoá".into());
    }
    let (kind, _, content) = core
        .db
        .find_message_raw_by_id(id, mid, cid)
        .ok_or("Không tìm thấy ảnh")?;
    if !matches!(kind.as_str(), "chat.photo" | "chat.doodle") {
        return Err("Không phải ảnh".into());
    }
    let width = if large { 1800 } else if detail["strip"] == true { 120 } else { 360 };
    for url in photo_urls(&content, large) {
        if let Ok(bytes) = core.photo_thumb(&url, width).await {
            let mut url = String::with_capacity(22 + bytes.len().div_ceil(3) * 4);
            url.push_str("data:image/png;base64,");
            STANDARD.encode_string(bytes, &mut url);
            return Ok(Value::String(url));
        }
    }
    Err("Không tải được ảnh".into())
}

async fn request(core: &AppCore, q: &Value) -> Result<Value, String> {
    let op = q["op"].as_str().unwrap_or_default();
    let id = q["id"].as_str().unwrap_or_default();
    match op {
        "clearHistory" if !id.is_empty() => return core.delete_conversation(id).await,
        "zTools" => return tools::run(core, id, &q["detail"], q).await,
        "signin" => {
            core.qr_start().await?;
            return Ok(Value::Null);
        }
        "logout" => {
            core.logout(false).await?;
            return Ok(Value::Null);
        }
        "list" => {
            return if q["detail"] == true {
                let rows = core.threads().await?;
                let private: std::collections::HashSet<_> = core.thread_pin_ids().into_iter().collect();
                Ok(visible(
                    rows.into_iter()
                        .filter(|r| r["id"].as_str().is_some_and(|id| !private.contains(id)))
                        .collect(),
                ))
            } else {
                Ok(cached(core))
            }
        }
        _ => {}
    }
    if id.is_empty()
        || core.db.is_conversation_hidden(id)?
        || core.db.conversation_pin(id).is_some()
    {
        return Err("Hội thoại không khả dụng".into());
    }
    match op {
        "save" => {
            let d = &q["detail"];
            let mid = d["msgId"].as_str().unwrap_or_default();
            let cid = d["cliMsgId"].as_str().unwrap_or_default();
            let ts = d["ts"].as_i64().ok_or("Thiếu thời gian")?;
            if core
                .db
                .is_message_trashed_or_hidden(id, Some(mid), Some(cid), ts)
                || core.db.is_message_deleted(id, Some(mid), Some(cid), ts)
            {
                return Err("Tin đã bị ẩn hoặc xóa".into());
            }
            let (kind, _, raw) = core
                .db
                .find_message_raw_by_id(id, mid, cid)
                .ok_or("Không tìm thấy tin nhắn")?;
            let urls = match kind.as_str() {
                "chat.file" | "share.file" => file_fields(&Value::String(raw))["url"]
                    .as_str()
                    .map(String::from)
                    .into_iter()
                    .collect(),
                "chat.photo" | "chat.doodle" => photo_urls(&raw, true),
                "chat.video" | "chat.video.msg" | "chat.video.live.msg" | "chat.gif" => {
                    let mut row = json!({"msg_type":kind,"content":raw});
                    media_fields(&mut row);
                    row["media"]["src"]
                        .as_str()
                        .map(String::from)
                        .into_iter()
                        .collect()
                }
                _ => return Err("Không phải tệp".into()),
            };
            let path = std::path::Path::new(q["path"].as_str().ok_or("Thiếu đường dẫn")?);
            let tmp = tempfile::tempdir_in(path.parent().ok_or("Thư mục không hợp lệ")?)
                .map_err(|_| "Không tạo được thư mục tạm")?;
            for url in urls.iter().filter(|u| u.starts_with("https://")) {
                if let Ok(saved) = core
                    .export_media_to_path(id, url, &tmp.path().join("download"))
                    .await
                {
                    std::fs::hard_link(saved, path)
                        .map_err(|_| "Không thể lưu. Hãy chọn tên mới hoặc thư mục khác.")?;
                    return Ok(Value::Null);
                }
            }
            Err("Không tải được tệp Zalo. Liên kết có thể đã hết hạn.".into())
        }
        "zaloSticker" => tokio::time::timeout(
            std::time::Duration::from_secs(10),
            sticker(core, q["detail"]["sid"].as_i64().unwrap_or(0)),
        )
        .await
        .map_err(|_| "Sticker hết thời gian tải".to_string())?,
        "zaloPhoto" => tokio::time::timeout(
            std::time::Duration::from_secs(20),
            photo(core, id, &q["detail"]),
        )
        .await
        .map_err(|_| "Quá thời gian tải ảnh".to_owned())?,
        "open" | "history" => {
            if op == "open" {
                core.mark_thread_read(id);
                let c = core.clone();
                let thread = id.to_owned();
                tokio::spawn(async move {
                    if c.sync_history_remote(&thread, 60).await.unwrap_or(false) {
                        emit("changed", Value::Null)
                    }
                });
            }
            Ok(visible(core.history_local(
                id,
                q["before"].as_i64().or_else(|| q["before"]["ts"].as_i64()),
                None,
                60,
            )?))
        }
        "send" => {
            let text = q["text"].as_str().unwrap_or("").trim();
            if text.is_empty() {
                return Err("Tin nhắn trống".into());
            }
            let d = &q["detail"];
            let mut quote = d["quote"].as_object().map(|o| Value::Object(o.clone()));
            if let Some(ref mut v) = quote {
                if v["mine"] == true {
                    let uid = core.current_uid().ok_or("Thiếu tài khoản")?;
                    v["ownerId"] = json!(uid);
                    v["fromUid"] = json!(uid);
                }
                v.as_object_mut().unwrap().remove("mine");
            }
            let list = |k: &str| {
                d[k].as_array()
                    .filter(|a| !a.is_empty())
                    .map(|a| Value::Array(a.clone()))
            };
            core.send_text_with_styles(id, text, quote, list("mentions"), list("styles"))
                .await?;
            Ok(Value::Null)
        }
        "file" => {
            core.send_file(id, q["path"].as_str().ok_or("Thiếu tệp")?)
                .await?;
            Ok(Value::Null)
        }
        _ => Err("Lệnh không hỗ trợ".into()),
    }
}

async fn worker(_profile: String, base: std::path::PathBuf) -> Result<(), String> {
    use std::io::Read;
    let mut key = [0u8; 32];
    io::stdin()
        .lock()
        .read_exact(&mut key)
        .map_err(|e| e.to_string())?;
    zalo_app::vault::set_master_key(key)?;
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let core = AppCore::new(base.clone(), tx)?;
    tokio::task::spawn_blocking(move || zalo_app::migrate_photo_cache(&base, &key));
    tokio::spawn(async move {
        while let Some((event, v)) = rx.recv().await {
            match event.as_str() {
                "qr-status" => emit("qr", json!({"state":v["state"],"image":v["qr_image"]})),
                "keyring-warning" => emit("memoryOnly", Value::Null),
                "sync-progress" => emit("zSync", v),
                "qr-done" => emit("ready", Value::Null),
                "logged-out" | "session-expired" => emit("signedOut", Value::Null),
                "sync-postprocess-done" | "friends-changed" | "sync-done" => {
                    emit("changed", Value::Null)
                }
                "chat-event" if v["type"] != "typing" => emit("changed", Value::Null),
                _ => {}
            }
        }
    });
    if core.session_status().await["logged_in"] == true {
        emit("ready", Value::Null)
    } else {
        emit("signedOut", Value::Null)
    }
    let downloads = std::sync::Arc::new(tokio::sync::Semaphore::new(3));
    let photos = std::sync::Arc::new(tokio::sync::Semaphore::new(1));
    for line in io::stdin().lock().lines().map_while(Result::ok) {
        let Ok(q) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if (q["op"] == "zTools"
            && !matches!(
                q["detail"]["action"].as_str(),
                Some("hide" | "unhide" | "label")
            ))
            || q["op"] == "save"
            || q["op"] == "zaloPhoto"
            || q["op"] == "zaloSticker"
        {
            let c = core.clone();
            let slots = if q["op"] == "zaloPhoto" { photos.clone() } else { downloads.clone() };
            tokio::spawn(async move {
                let _permit = slots.acquire().await;
                respond(&c, &q).await
            });
        } else if q["op"] == "list" && q["detail"] == true {
            let c = core.clone();
            tokio::spawn(async move { respond(&c, &q).await });
        } else {
            respond(&core, &q).await;
        }
    }
    Ok(())
}

async fn respond(core: &AppCore, q: &Value) {
    let reply = match request(core, q).await {
        Ok(data) => {
            let mut reply = json!({"seq":q["seq"]});
            reply["data"] = data;
            reply
        }
        Err(e) => json!({"seq":q["seq"],"error":e}),
    };
    emit("reply", reply);
}

pub fn run() {
    let mut args = std::env::args_os().skip(2);
    let Some(profile) = args.next().and_then(|s| s.into_string().ok()) else {
        return;
    };
    let Some(base) = args.next() else { return };
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(3)
        .enable_all()
        .build()
        .unwrap();
    if let Err(e) = rt.block_on(worker(profile, base.into())) {
        emit("failed", json!(e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hides_private_threads_and_messages() {
        let entry = json!({"id":"a"});
        assert_eq!(
            visible(vec![entry.clone(), json!({"hidden":true})]),
            json!([entry])
        );
    }
    #[test]
    fn selects_photo_and_fallbacks() {
        let content=json!({"href":"https://a.zdn.vn/main","thumb":"https://a.zdn.vn/thumb","params":json!({"hd":"https://a.zdn.vn/hd","href":"https://a.zdn.vn/main"}).to_string()}).to_string();
        assert_eq!(
            photo_urls(&content, false),
            vec![
                "https://a.zdn.vn/thumb",
                "https://a.zdn.vn/main",
                "https://a.zdn.vn/hd"
            ]
        );
        assert_eq!(photo_urls(&content, true)[0], "https://a.zdn.vn/hd");
        assert!(photo_urls(r#"{"href":"file:///etc/passwd"}"#, false).is_empty());
    }
}

#[cfg(test)]
mod media_tests {
    use super::*;
    #[test]
    fn title_only_link() {
        let url = "https://github.com/example/project?x=1&y=2";
        let content = json!({"title":"Tên dự án","href":url});
        let rows = visible(vec![
            json!({"msg_type":"chat.link","content":content.to_string(),"text":"Tên dự án"}),
        ]);
        assert_eq!(rows[0]["sharedLink"], url);
        assert_eq!(
            shared_link(&json!({"params":json!({"link":url}).to_string()})).as_deref(),
            Some(url)
        );
        assert!(shared_link(&json!({"url":"javascript:alert(1)"})).is_none());
    }
    #[test]
    fn file_history() {
        let file = json!({"title":"Lịch.pdf","href":"https://file.zdn.vn/a","params":json!({"fileSize":"12345"}).to_string()});
        let rows = visible(vec![
            json!({"msg_type":"share.file","content":file.to_string()}),
            json!({"msg_type":"chat.file","content":file}),
        ]);
        assert_eq!(rows[0]["file"]["name"], "Lịch.pdf");
        assert_eq!(rows[1]["file"]["size"], 12345);
        assert_eq!(file_fields(&file)["url"], "https://file.zdn.vn/a");
    }
    #[test]
    fn history_media() {
        let rows = visible(vec![
            json!({"msg_type":"chat.sticker","content":"{\"id\":\"123\"}"}),
            json!({"msg_type":"chat.video.live.msg","content":{"params":"{\"fileUrl\":\"https://cdn.zalo.me/v.mp4\",\"thumb\":\"https://cdn.zalo.me/t.jpg\"}"}}),
            json!({"msg_type":"chat.video.msg","content":{"params":{"videoUrl":"https://video.zdn.vn/clip"}}}),
            json!({"msg_type":"chat.video","content":{"href":"https://zdn.vn.invalid/a.mp4"}}),
            json!({"msg_type":"chat.sticker","hidden":true}),
        ]);
        assert_eq!(rows.as_array().unwrap().len(), 4);
        assert_eq!(rows[0]["media"]["sid"], 123);
        assert_eq!(rows[1]["media"]["src"], "https://cdn.zalo.me/v.mp4");
        assert_eq!(rows[1]["media"]["thumb"], "https://cdn.zalo.me/t.jpg");
        assert_eq!(rows[2]["media"]["src"], "https://video.zdn.vn/clip");
        assert!(rows[3]["media"]["src"].is_null());
    }
}

#[test]
fn legacy_media_content() {
    let rows = visible(vec![
        json!({"msg_type":"chat.video","content":"https://video.zdn.vn/movie.mp4"}),
        json!({"msg_type":"chat.sticker","content":"[^23,456^]"}),
    ]);
    assert_eq!(rows[0]["media"]["src"], "https://video.zdn.vn/movie.mp4");
    assert_eq!(rows[1]["media"]["sid"], 456);
}
