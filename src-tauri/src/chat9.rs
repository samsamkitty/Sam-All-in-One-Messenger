use crate::{sam_signal::shell, AppState, DbState};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Write},
    os::unix::fs::PermissionsExt,
    process::{Child, Command, Stdio},
    sync::{
        mpsc::{sync_channel, Receiver},
        Arc, Mutex,
    },
};
use tauri::{Emitter, Manager, Webview};
struct Worker {
    child: Child,
    rx: Receiver<Value>,
    playback: Option<(tempfile::TempDir,[u8;32])>,
}
impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
/// The Signal worker's diagnostics (`worker.log` in its profile, owner-only via the app umask).
/// Rotated at 1 MB so it never grows unbounded.
fn worker_log(dir: &std::path::Path) -> Stdio {
    let path = dir.join("worker.log");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 1 << 20) {
        let _ = std::fs::rename(&path, dir.join("worker.log.1"));
    }
    let _ = std::fs::create_dir_all(dir);
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_or_else(|_| Stdio::null(), Stdio::from)
}
#[derive(Default)]
pub struct Chats(Mutex<HashMap<String, Worker>>);
impl Chats {
    pub fn remove(&self, profile: &str) {
        if let Ok(mut workers) = self.0.lock() { workers.remove(profile); }
    }
    pub fn clear(&self) {
        if let Ok(mut workers) = self.0.lock() { workers.clear(); }
    }
}
pub(crate) fn valid_profile(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 120
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}
pub(crate) fn emit(event: &str, data: Value) {
    // ponytail: exit cleanly on EPIPE when parent drops stdout instead of println! panic
    if writeln!(std::io::stdout().lock(), "SAM8:{}", json!({"event":event,"data":data})).is_err() {
        std::process::exit(0);
    }
}
// The worker reads asynchronously after IPC returns. Keep the private file
// until the next age-based cleanup, but never copy audio into the JSON pipe.
fn prepare_voice(detail: &mut Value, dir: &std::path::Path) -> Result<std::path::PathBuf, String> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    const LIMIT: usize = 16 * 1024 * 1024;
    const TOO_LARGE: &str = "Ghi âm vượt 16 MiB";
    let Some(Value::String(encoded)) = detail.as_object_mut().and_then(|d| d.remove("base64")) else {
        return Err("Thiếu dữ liệu ghi âm".into());
    };
    if encoded.len() > LIMIT.div_ceil(3) * 4 {
        return Err(TOO_LARGE.into());
    }
    let bytes = STANDARD.decode(encoded).map_err(|_| "Dữ liệu ghi âm không hợp lệ")?;
    if bytes.is_empty() {
        return Err("Ghi âm trống".into());
    }
    if bytes.len() > LIMIT {
        return Err(TOO_LARGE.into());
    }
    let mime = detail["mime"].as_str().unwrap_or_default();
    let suffix = if mime.contains("mp4") || mime.contains("m4a") {
        ".m4a"
    } else if mime.contains("ogg") {
        ".ogg"
    } else {
        ".webm"
    };
    let err = |e: std::io::Error| e.to_string();
    std::fs::create_dir_all(dir).map_err(err)?;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)).map_err(err)?;
    if let Ok(entries) = std::fs::read_dir(dir) {
        let cutoff = std::time::SystemTime::now() - std::time::Duration::from_secs(7200);
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().starts_with("voice-")
                && entry.metadata().and_then(|m| m.modified()).is_ok_and(|t| t < cutoff)
            {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    let mut file = tempfile::Builder::new().prefix("voice-").suffix(suffix).tempfile_in(dir).map_err(err)?;
    file.write_all(&bytes).map_err(err)?;
    let (_, path) = file.keep().map_err(|e| err(e.error))?;
    detail["voice"] = json!(true);
    Ok(path)
}

#[test]
fn voice_is_private_unique_and_sent_by_path_only() {
    let dir = tempfile::tempdir().unwrap();
    let prepare = |data: &mut Value| prepare_voice(data, dir.path());
    let mut detail = json!({"base64":"YWJj", "mime":"audio/mp4", "replyTs":42});
    let mut other = detail.clone();
    let path = prepare(&mut detail).unwrap();
    assert_ne!(path, prepare(&mut other).unwrap());
    assert_eq!(path.extension().unwrap(), "m4a");
    assert_eq!(std::fs::read(&path).unwrap(), b"abc");
    assert_eq!(std::fs::metadata(path).unwrap().permissions().mode() & 0o077, 0);
    assert_eq!(detail, json!({"voice":true, "mime":"audio/mp4", "replyTs":42}));
    for mut bad in [json!({}), json!({"base64":""}), json!({"base64":"!"})] {
        assert!(prepare(&mut bad).is_err());
    }
}

#[tauri::command]
pub async fn sam_chat(
    webview: Webview,
    profile: String,
    op: String,
    data: Value,
) -> Result<Value, String> {
    shell(&webview)?;
    if !valid_profile(&profile) {
        return Err("Hồ sơ không hợp lệ".into());
    }
    let state = webview.state::<Arc<Chats>>().inner().clone();
    let base = webview
        .state::<AppState>()
        .data_dir
        .join("sam-chat")
        .join(&profile);
    if op == "clipboardFiles" {
        let (tx, rx) = std::sync::mpsc::channel();
        webview
            .run_on_main_thread(move || { let _ = tx.send(crate::clip::clipboard_files()); })
            .map_err(|e| e.to_string())?;
        let paths = tauri::async_runtime::spawn_blocking(move || rx.recv().unwrap_or_default())
            .await
            .map_err(|e| e.to_string())?;
        let paths: Vec<String> = paths.iter().map(|p| p.to_string_lossy().into_owned()).collect();
        crate::clip::grant(&paths);
        return Ok(json!(paths));
    }
    tauri::async_runtime::spawn_blocking(move||->Result<Value,String>{
 let err=|e:std::io::Error|e.to_string();
 let mut data = data;
 let voice_path = if matches!(op.as_str(), "signalVoice" | "waVoice") {
     let detail = data.get_mut("detail").ok_or("Thiếu dữ liệu ghi âm")?;
     Some(prepare_voice(detail, &std::env::temp_dir().join("sam-aio-voice"))?)
 } else {
     None
 };
 let mut request=json!({"op":op,"seq":data["seq"],"id":data["id"],"text":data["text"],"before":data["before"],"detail":data["detail"],"input":data["input"]});
 if let Some(path) = voice_path {
     request["op"] = json!("file");
     if op == "waVoice" {
         request["path"] = json!(path);
     } else {
         request["paths"] = json!([path]);
     }
 }
 if op=="tgInlineFile" {
    let encoded=data["detail"]["base64"].as_str().ok_or("Thiếu dữ liệu media")?;
    if encoded.len() > (2_usize * 1024 * 1024).div_ceil(3) * 4 { return Err("Media dán vượt 2 MiB".into()); }
 }
 if op=="waImport"{
 let out=Command::new("/usr/bin/osascript").args(["-e",r#"POSIX path of (choose file with prompt "Chọn bản xuất WhatsApp (.txt hoặc .zip)")"#]).output().map_err(err)?;
 if !out.status.success(){return Ok(json!(false))}
 let path=String::from_utf8(out.stdout).map_err(|_|"Tên tệp không hợp lệ")?;
 let path=std::path::Path::new(path.trim_end_matches('\n'));
 let ext=path.extension().and_then(|v|v.to_str()).unwrap_or("").to_lowercase();
 if !path.is_file()||!matches!(ext.as_str(),"txt"|"zip"){return Err("Hãy chọn tệp .txt hoặc .zip".into())}
 request["path"]=json!(path);
 }
 if op=="tgNotify" {
    let title: String = data["text"].as_str().unwrap_or_default().chars().filter(|c| !c.is_control()).take(100).collect();
    if title.is_empty() { return Ok(Value::Null); }
    Command::new("/usr/bin/osascript").args(["-e",r#"on run argv
display notification (item 1 of argv) with title "Telegram · Sam Messenger"
end run"#,&title]).output().map_err(err)?;
    return Ok(Value::Null);
 }
 if op=="openLink"{
 let url=url::Url::parse(data["text"].as_str().ok_or("Thiếu liên kết")?).map_err(|_|"Liên kết không hợp lệ")?;
 if !matches!(url.scheme(),"http"|"https")||url.host_str().is_none()||!url.username().is_empty()||url.password().is_some(){return Err("Liên kết không hợp lệ".into())}
 if !Command::new("/usr/bin/open").arg(url.as_str()).status().map_err(err)?.success(){return Err("Không mở được liên kết".into())}
 return Ok(json!(true))
 }
 if op=="save"{
 let Some(name)=save_path(data["detail"]["name"].as_str().unwrap_or("file"))? else{return Ok(json!(false))};
 request["path"]=json!(name);
 }
 let platform = if op=="file" || (op=="zTools" && data["detail"]["action"]=="files") {
    webview.state::<DbState>().0.lock().map_err(|_|"DB")?
        .query_row("SELECT platform FROM accounts WHERE id=?1",[&profile],|r|r.get::<_,String>(0)).map_err(|_|"Thiếu tài khoản")?
 } else { String::new() };
 let telegram_file = op=="file" && platform=="telegram";
 let signal_file = op=="file" && platform=="signal";
 let zalo_files = op=="zTools" && data["detail"]["action"]=="files";
 let dropped_paths: Option<Vec<String>> = data["detail"]["paths"].as_array().map(|arr| {
    arr.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()
 });
 if dropped_paths.as_ref().is_some_and(|p| !p.iter().all(|p| crate::clip::granted(p))) {
    return Err("Chỉ gửi được tệp bạn vừa kéo thả hoặc dán.".into());
 }
 if telegram_file || signal_file || zalo_files {
 let files: Vec<String> = if let Some(paths) = dropped_paths.as_ref() {
    paths.clone()
 } else {
    let prompt = if signal_file {
        r#"set chosen to choose file with prompt "Chọn tối đa 10 tệp Signal (≤ 100 MiB/tệp)" with multiple selections allowed"#
    } else {
        r#"set chosen to choose file with prompt "Chọn tệp để gửi" with multiple selections allowed"#
    };
    let script = format!(r#"{prompt}
set paths to ""
repeat with f in chosen
set p to POSIX path of f
if p contains linefeed or p contains return then error "Tên tệp không hợp lệ"
set paths to paths & p & linefeed
end repeat
return paths"#);
    let out=Command::new("/usr/bin/osascript").args(["-e",&script]).output().map_err(err)?;
    if !out.status.success(){return Ok(json!(false))}
    let paths=String::from_utf8(out.stdout).map_err(|_|"Tên tệp không hợp lệ")?;
    paths.lines().filter(|p|!p.is_empty()).map(str::to_string).collect()
 };
 let max_files = if signal_file { 10 } else { 30 };
 if files.is_empty()||files.len()>max_files{return Err(format!("Chọn từ 1 đến {max_files} tệp"))}
 if telegram_file {
    for p in &files {
        let meta = std::fs::metadata(p).map_err(err)?;
        if !meta.is_file() || !(1..=2_000_000_000).contains(&meta.len()) {
            return Err("Telegram hỗ trợ tệp từ 1 byte đến 2 GB".into());
        }
    }
 } else if signal_file {
    for p in &files {
        let meta = std::fs::metadata(p).map_err(err)?;
        if !meta.is_file() || !(1..=100 * 1024 * 1024).contains(&meta.len()) {
            return Err("Signal hỗ trợ tệp từ 1 byte đến 100 MiB".into());
        }
    }
 } else {
    for p in &files { zalo_app::media::validate_upload(std::path::Path::new(p))?; }
 }
 request["paths"]=json!(files);
 }
 if op=="file" && !telegram_file && !signal_file {
 let zalo = platform=="zalo";
 let name = if let Some(mut paths) = dropped_paths {
    if paths.len() != 1 { return Err("Chọn 1 tệp mỗi lần".into()); }
    paths.remove(0)
 } else {
    let prompt=if zalo {r#"POSIX path of (choose file with prompt "Chọn ảnh (10 MiB) hoặc tệp, video (1 GiB)")"#}
    else {r#"POSIX path of (choose file with prompt "Chọn tệp gửi qua Sam Messenger (tối đa 25 MB)")"#};
    let result=Command::new("/usr/bin/osascript").args(["-e",prompt]).output().map_err(err)?;
    if !result.status.success(){return Ok(json!(false))}
    let path=String::from_utf8(result.stdout).map_err(|_|"Tên tệp không hợp lệ")?;
    path.trim_end_matches('\n').to_string()
 };
 if zalo {zalo_app::media::validate_upload(std::path::Path::new(&name))?;} else {
 let meta=std::fs::metadata(&name).map_err(err)?;
 if !meta.is_file()||meta.len()>25*1024*1024{return Err("Tệp phải nhỏ hơn hoặc bằng 25 MB".into())}
 }
 request["path"]=json!(name);
 }
 let mut workers=state.0.lock().map_err(|_|"Chat bận")?;
 if op=="stop"{workers.remove(&profile);return Ok(Value::Null)}
 if op=="start"||op=="restart"{
 if op=="restart"{workers.remove(&profile);}
 if workers.contains_key(&profile){return Ok(json!(true))}
 let platform:String=webview.state::<DbState>().0.lock().map_err(|_|"DB")?.query_row("SELECT platform FROM accounts WHERE id=?1",[&profile],|r|r.get(0)).map_err(|_|"Thiếu tài khoản")?;
 let name=match platform.as_str(){"signal"=>"sam-signal","telegram"|"zalo"|"whatsapp"=>"localchat",_=>return Err("Không hỗ trợ".into())};
 std::fs::create_dir_all(&base).map_err(err)?;
 std::fs::set_permissions(&base,std::fs::Permissions::from_mode(0o700)).map_err(err)?;
 let base=base.join("local-v2").join(&platform);
 let key=crate::local_key::load(&base)?;
 let stderr=if name=="sam-signal"{worker_log(&base)}else{Stdio::null()};
 let mut cmd=if name=="localchat" {
    let mut c=Command::new(std::env::current_exe().map_err(err)?);
    c.arg(format!("--{platform}-worker")).arg(&profile);
    c
 }else{Command::new(std::env::current_exe().map_err(err)?.with_file_name("sam-signal"))};
 let playback = if platform == "telegram" {
    let dir = tempfile::Builder::new().prefix("telegram-play-").tempdir().map_err(err)?;
    cmd.arg(base);
    cmd.arg(dir.path());
    Some((dir,crate::telegram_cache::key()))
 } else {
    cmd.arg(base);
    None
 };
 let mut child=cmd.env_remove("SAM_TG_HASH").env_remove("SAM_TG_ID").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(stderr).spawn().map_err(err)?;
 child.stdin.as_mut().ok_or("stdin")?.write_all(key.as_bytes()).map_err(err)?;
 if let Some((_,media_key))=&playback {child.stdin.as_mut().ok_or("stdin")?.write_all(media_key).map_err(err)?; }
 let out=child.stdout.take().ok_or("stdout")?;
 let(tx,rx)=sync_channel(64);
 let wake_wv=webview.clone();
 let wake_profile=profile.clone();
 std::thread::spawn(move||for line in BufReader::new(out).lines().map_while(Result::ok){
 if let Some(raw)=line.strip_prefix("SAM8:"){if let Ok(v)=serde_json::from_str::<Value>(raw){if tx.send(v).is_err(){break} let _=wake_wv.emit("sam-chat-wake",&wake_profile);}}
 });
 workers.insert(profile,Worker{child,rx,playback});return Ok(json!(false))
 }
 let w=workers.get_mut(&profile).ok_or("Đã dừng")?;
 if op=="poll"{
 let mut batch=Vec::new();
 for packet in w.rx.try_iter().take(16){
    batch.push(packet);
 }
 if batch.is_empty()&&w.child.try_wait().map_err(err)?.is_some(){workers.remove(&profile);return Err("Tiến trình đã đóng. Bấm Kết nối lại.".into())}
 return Ok(json!(batch))
 }
 if !matches!(op.as_str(),"clearHistory"|"people"|"newPeer"|"tgIntro"|"tgAddContact"|"signalInviteLink"|"signalPollCreate"|"signalPollVote"|"signalPollEnd"|"signalStickerPacks"|"signalStickerImg"|"signalSendSticker"|"signalStories"|"signalStoryView"|"signalVoice"|"signalGroupMembers"|"signalGroupCreate"|"signalGroupRename"|"signalGroupAdd"|"signalGroupRemove"|"signalGroupLeave"|"signalGroupJoin"|"tgPollCreate"|"tgPollVote"|"tgTranslate"|"tgSearchGlobal"|"tgSaved"|"tgScheduled"|"tgScheduledSendNow"|"tgScheduledDelete"|"tgDraft"|"tgTtl"|"tgSessions"|"tgSessionKill"|"tgStories"|"tgSavedGifs"|"tgSendGif"|"tgPeerMeta"|"waCreate"|"waJoin"|"waInvite"|"waEdit"|"waDelete"|"waArchive"|"waUnread"|"waPollCreate"|"waGroupInfo"|"waGroupRename"|"waGroupRemove"|"waGroupPromote"|"waGroupDemote"|"waGroupLeave"|"waGroupInviteLink"|"waEphemeral"|"waBlock"|"waVoice"|"zTools"|"waImport"|"waGroups"|"waMedia"|"waRecover"|"waHistory"|"zaloSticker"|"zaloPhoto"|"signalMedia"|"tgMedia"|"tgMiniApp"|"tgInlineFile"|"tgCancel"|"tgEdit"|"tgDelete"|"tgPinMessage"|"tgJump"|"tgForward"|"tgUnread"|"tgArchive"|"tgInfo"|"tgJoin"|"tgResolveLink"|"tgLeave"|"tgStickers"|"tgStickerPacks"|"tgCreateChat"|"tgTopics"|"tgThread"|"tgThreadSend"|"tgFolders"|"tgInvite"|"tgKick"|"tgInlineQuery"|"tgInlineSend"|"tgSendSticker"|"botMenu"|"botCallback"|"botLink"|"password"|"list"|"avatar"|"open"|"history"|"file"|"send"|"logout"|"signin"|"typing"|"read"|"pin"|"unpin"|"edit"|"delete"|"signalDeleteLocal"|"threadPin"|"threadArchive"|"threadMute"|"unread"|"mute"|"star"|"react"|"recall"|"forward"|"alias"|"remind"|"pollCreate"|"groupCreate"|"invite"|"search"|"stickers"|"sticker"|"thumb"|"preview"|"save"){return Err("Lệnh không hợp lệ".into())}
 let sent = w
     .child
     .stdin
     .as_mut()
     .ok_or_else(|| std::io::Error::other("stdin"))
     .and_then(|stdin| writeln!(stdin, "{request}"));
 if let Err(e) = sent {
     workers.remove(&profile);
     return Err(err(e));
 }
 Ok(json!(true))
 }).await.map_err(|e|e.to_string())?
}

pub(crate) fn save_path(suggestion:&str)->Result<Option<String>,String>{
 let filename:String=suggestion.chars()
    .filter(|c| !c.is_control() && !matches!(c,'/'|':'|'\\')).take(180).collect();
 let filename=filename.trim_start_matches(['.',' ','-']);
 let out=Command::new("/usr/bin/osascript").args(["-e",r#"on run argv
 return POSIX path of (choose file name with prompt "Lưu tệp" default name (item 1 of argv))
end run"#,if filename.is_empty(){"file"}else{filename}]).output().map_err(|e|e.to_string())?;
 if !out.status.success(){return Ok(None)}
 let path=String::from_utf8(out.stdout).map_err(|_|"Tên tệp không hợp lệ")?;
 let name=path.trim_end_matches('\n');
 if std::path::Path::new(name).exists(){return Err("Chọn tên tệp mới".into())}
 Ok(Some(name.to_string()))
}

pub(crate) fn telegram_playback(
    context: tauri::UriSchemeContext<'_, tauri::Wry>,
    request: tauri::http::Request<Vec<u8>>,
    responder: tauri::UriSchemeResponder,
) {
    use tauri::http::{header, Response, StatusCode};
    let path = (|| {
        let webview = context.app_handle().get_webview(context.webview_label())?;
        shell(&webview).ok()?;
        let (profile, name) = request.uri().path().strip_prefix('/')?.split_once('/')?;
        if !name.starts_with("media-") || !name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-')) {
            return None;
        }
        let state = webview.state::<Arc<Chats>>();
        let workers = state.0.lock().ok()?;
        let (dir,key)=workers.get(profile)?.playback.as_ref()?;
        Some((dir.path().join(name),*key,name.to_owned()))
    })();
    static READ_SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);
    tauri::async_runtime::spawn(async move {
        use crate::telegram_cache;
        let permit = READ_SLOTS.acquire().await;
        if permit.is_err() {
            responder.respond(Response::builder().status(StatusCode::SERVICE_UNAVAILABLE).body(Vec::new()).unwrap());
            return;
        }
        let response = async {
            let (path,key,name) = path?;
            let mut file = tokio::fs::File::open(&path).await.ok()?;
            let size = telegram_cache::plain_size(file.metadata().await.ok()?.len())?;
            if size == 0 { return None; }
            let mut response = Response::builder()
                .header(header::CONTENT_TYPE, mime_guess::from_path(path).first_or_octet_stream().as_ref())
                .header(header::ACCEPT_RANGES, "bytes")
                .header(header::CACHE_CONTROL, "no-store");
            if request.method() == tauri::http::Method::HEAD {
                return response.header(header::CONTENT_LENGTH, size).body(Vec::new()).ok();
            }
            if request.method() != tauri::http::Method::GET { return None; }
            let range = request.headers().get(header::RANGE);
            let Some((start, length)) = telegram_media_range(range.and_then(|header| header.to_str().ok()), size) else {
                return response.status(StatusCode::RANGE_NOT_SATISFIABLE)
                    .header(header::CONTENT_RANGE, format!("bytes */{size}")).body(Vec::new()).ok();
            };
            let bytes = telegram_cache::read_range(&mut file,&key,&name,size,start,length).await.ok()?;
            if range.is_some() || length < size {
                response = response.status(StatusCode::PARTIAL_CONTENT)
                    .header(header::CONTENT_RANGE, format!("bytes {start}-{}/{size}", start + length - 1));
            }
            response.header(header::CONTENT_LENGTH, length).body(bytes).ok()
        }.await;
        responder.respond(response.unwrap_or_else(|| Response::builder()
            .status(StatusCode::NOT_FOUND).body(Vec::new()).unwrap()));
    });
}

fn telegram_media_range(range: Option<&str>, size: u64) -> Option<(u64, u64)> {
    const MAX_RESPONSE: u64 = 1024 * 1024;
    let last = size.checked_sub(1)?;
    let (start, end) = match range {
        None => (0, last),
        Some(range) => {
            let (start, end) = range.strip_prefix("bytes=")?.split_once('-')?;
            if start.is_empty() {
                let tail = end.parse::<u64>().ok()?.min(size);
                if tail == 0 { return None; }
                (size - tail, last)
            } else {
                let start = start.parse::<u64>().ok()?;
                let end = if end.is_empty() { last } else { end.parse::<u64>().ok()?.min(last) };
                (start, end)
            }
        }
    };
    if start > end { return None; }
    Some((start, (end - start + 1).min(MAX_RESPONSE)))
}

#[cfg(test)]
mod telegram_playback_tests {
    use super::telegram_media_range;

    #[test]
    fn caps_reads_for_large_media_even_without_range_header() {
        let size = 4_000_000_000;
        assert_eq!(telegram_media_range(None, size), Some((0, 1_048_576)));
        assert_eq!(telegram_media_range(Some("bytes=500000000-"), size), Some((500_000_000, 1_048_576)));
        assert_eq!(telegram_media_range(Some("bytes=0-3999999999"), size), Some((0, 1_048_576)));
    }

    #[test]
    fn handles_webview_probes_and_rejects_invalid_ranges() {
        assert_eq!(telegram_media_range(Some("bytes=0-1"), 100), Some((0, 2)));
        assert_eq!(telegram_media_range(Some("bytes=-10"), 100), Some((90, 10)));
        assert_eq!(telegram_media_range(Some("bytes=99-1000"), 100), Some((99, 1)));
        for range in ["bytes=100-", "bytes=80-20", "bytes=-0", "bytes=0-1,5-6"] {
            assert_eq!(telegram_media_range(Some(range), 100), None);
        }
        assert_eq!(telegram_media_range(None, 0), None);
    }

    #[test]
    fn validates_profile_ids_and_clears_workers_with_tempdirs() {
        use super::{valid_profile, Chats, Worker};
        use std::process::{Command, Stdio};
        use std::sync::mpsc::sync_channel;

        assert!(valid_profile("signal_1797400736724"));
        assert!(valid_profile("tg-1"));
        for bad in ["", "../sam-chat", "a/b", "a b", &"x".repeat(121)] {
            assert!(!valid_profile(bad), "accepted {bad}");
        }

        let dir = tempfile::Builder::new().prefix("telegram-play-").tempdir().unwrap();
        let dir_path = dir.path().to_path_buf();
        let child = Command::new("/bin/sleep")
            .arg("30")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let pid = child.id();
        let (_tx, rx) = sync_channel(1);
        let chats = Chats::default();
        chats.0.lock().unwrap().insert(
            "tg_1".into(),
            Worker { child, rx, playback: Some((dir, [0u8; 32])) },
        );
        assert!(dir_path.exists());
        chats.clear();
        assert!(!dir_path.exists());
        assert!(!Command::new("/bin/kill")
            .args(["-0", &pid.to_string()])
            .stderr(Stdio::null())
            .status()
            .unwrap()
            .success());
    }
}
