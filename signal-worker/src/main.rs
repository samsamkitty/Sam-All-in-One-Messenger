mod group_ai;
mod samunc;
mod samunc_switch;
mod banter;
mod vietnamese;
mod groups;
mod media;
mod transfer;
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use futures::{StreamExt, channel::oneshot, stream};
use presage::proto::{
    BodyRange, EditMessage, TypingMessage, body_range,
    data_message::{
        Delete, PinMessage, PollCreate, PollTerminate, PollVote, Quote, Reaction, Sticker,
        UnpinMessage, pin_message,
    },
    receipt_message, typing_message,
};
use presage::{
    Manager,
    libsignal_service::{
        configuration::SignalServers,
        content::{Content, ContentBody, DataMessage, GroupContextV2, Metadata},
        protocol::ServiceId,
        sender::{AttachmentSpec, MessageSenderError},
    },
    manager::Registered,
    model::{identity::OnNewIdentity, messages::Received},
    proto::sync_message::Content as SyncContent,
    store::{ContentExt, ContentsStore, MessagesQueryParams, StateStore, Thread},
};

const MAX_UPLOAD: u64 = 100 * 1024 * 1024;
const MAX_FILES: usize = 10;
const UPLOAD_CONCURRENCY: usize = 2;
/// Shown when a send may or may not have reached Signal. The UI keeps the
/// bubble and retries with the same timestamp, which recipients deduplicate.
const UNCONFIRMED: &str = "Chưa xác nhận đã gửi";
/// Commands that touch the network. They run one at a time on the outbound
/// queue so the receive loop never waits on a slow socket and sessions are
/// never ratcheted by two senders at once.
const QUEUED: &[&str] = &[
    "send",
    "file",
    "receipt",
    "typing",
    "react",
    "delete",
    "forward",
    "pin",
    "unpin",
    "edit",
    "signalPollCreate",
    "signalPollVote",
    "signalPollEnd",
    "signalSendSticker",
];

/// Client-chosen timestamp so every retry of one message carries the same id.
fn send_ts(detail: &Value, now: u64) -> u64 {
    detail["ts"]
        .as_u64()
        .filter(|&t| t <= now + 60_000 && now.saturating_sub(t) <= 86_400_000)
        .unwrap_or(now)
}
/// The UI sends `input: bool`; older builds put the flag in `detail`.
fn typing_started(q: &Value) -> bool {
    q["input"]
        .as_bool()
        .or_else(|| q["detail"].as_bool())
        .unwrap_or(true)
}
/// macOS stops the monotonic clock during sleep, the wall clock keeps going.
fn slept(wall: Duration, mono: Duration) -> bool {
    wall > mono + Duration::from_secs(10)
}
fn op_limit(op: &str) -> Duration {
    Duration::from_secs(match op {
        "file" => 180, // idle watchdog, reset by each upload event
        "signalSendSticker" => 90,
        "send" => 60,
        "typing" | "receipt" => 8,
        _ => 30,
    })
}
/// Diagnostics on stderr, which the app appends to the profile's `worker.log`.
/// Never log message text, keys or provisioning links.
macro_rules! diag {
    // Unlike eprintln!, a full disk must not panic the worker.
    ($($arg:tt)*) => {{
        use std::io::Write as _;
        let _ = writeln!(std::io::stderr(), "[{}] {}", now() / 1000, format_args!($($arg)*));
    }};
}
mod upload;
const FAILED: &str = "Không kết nối được Signal. Kiểm tra mạng và trạng thái thiết bị liên kết.";
const DB_FAILED: &str = "Không mở được dữ liệu Signal trên máy. Bấm Kết nối lại để thử lại.";
const SESSION_FAILED: &str =
    "Không đọc được phiên Signal đã lưu trên máy. Bấm Kết nối lại để thử lại.";
/// Signal returns HTTP 401/403 on the WebSocket handshake or API when this
/// linked device was removed on the primary phone.
fn is_unlinked_error(debug: &str) -> bool {
    debug.contains("Unauthorized")
        || debug.contains("UnexpectedStatusCode(401)")
        || debug.contains("UnexpectedStatusCode(403)")
}
const UNLINKED_WARN: &str = "Thiết bị Signal này đã bị ngắt liên kết trên điện thoại. Bấm Đăng xuất ở góc trên để quét mã QR liên kết lại.";
const UNLINKED_BAR: &str = "Signal đã bị ngắt liên kết — bấm Đăng xuất để quét QR lại";

/// Error text that is safe to show in the chat UI as-is.
#[derive(Debug)]
struct UserMsg(String);
impl std::fmt::Display for UserMsg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for UserMsg {}
fn user(msg: impl Into<String>) -> anyhow::Error {
    anyhow::Error::new(UserMsg(msg.into()))
}
fn user_text(e: &anyhow::Error, fallback: &str) -> String {
    e.chain()
        .find_map(|c| c.downcast_ref::<UserMsg>())
        .map(|m| m.0.clone())
        .unwrap_or_else(|| fallback.to_owned())
}

async fn upload_one(
    client: Client,
    seq: Value,
    i: usize,
    total: usize,
    path: PathBuf,
    voice_note: bool,
    activity: std::sync::Arc<tokio::sync::Notify>,
) -> Result<(usize, presage::proto::AttachmentPointer)> {
    use presage::libsignal_service::push_service::{UploadEvent, with_upload_progress};
    let start = std::time::Instant::now();
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "tệp".into());
    emit(
        "signalUpload",
        json!({"seq":seq,"index":i+1,"total":total,"name":name}),
    );
    let unreadable = || user(format!("Không đọc được {name}"));
    let len = tokio::fs::metadata(&path)
        .await
        .map_err(|_| unreadable())?
        .len();
    if len == 0 || len > MAX_UPLOAD {
        return Err(user(format!(
            "{name}: Signal chỉ gửi tệp từ 1 byte đến 100 MiB"
        )));
    }
    let mut bytes = Vec::with_capacity((len + len / 20 + 640) as usize);
    tokio::fs::File::open(&path)
        .await
        .map_err(|_| unreadable())?
        .take(len + 1)
        .read_to_end(&mut bytes)
        .await
        .map_err(|_| unreadable())?;
    ensure!(bytes.len() as u64 == len, "Tệp đã thay đổi trong lúc đọc");
    let read = std::time::Instant::now();
    diag!(
        "upload seq={seq} index={} stage=read bytes={len} ms={}",
        i + 1,
        start.elapsed().as_millis()
    );
    let mime = mime_guess::from_path(&path)
        .first_or_octet_stream()
        .to_string();
    let voice = voice_note && mime.starts_with("audio/");
    let file = if voice {
        media::Prepared {
            bytes,
            mime,
            name: name.clone(),
            size: None,
        }
    } else {
        let original = name.clone();
        tokio::task::spawn_blocking(move || media::prepare(bytes, mime, original)).await?
    };
    let index = i + 1;
    diag!(
        "upload seq={seq} index={index} stage=prepare ms={}",
        read.elapsed().as_millis()
    );
    let spec = AttachmentSpec {
        content_type: file.mime,
        length: file.bytes.len(),
        file_name: Some(file.name),
        voice_note: voice.then_some(true),
        width: file.size.map(|s| s.0),
        height: file.size.map(|s| s.1),
        ..Default::default()
    };
    let report_seq = seq.clone();
    let meter = std::sync::Mutex::new(upload::Meter::default());
    let report = move |event| {
        activity.notify_one();
        let seq = &report_seq;
        let mut meter = meter.lock().unwrap();
        match event {
            UploadEvent::Stage(stage, duration) => {
                diag!(
                    "upload seq={seq} index={index} stage={stage} ms={}",
                    duration.as_millis()
                );
            }
            UploadEvent::Attempt(n) => {
                meter.attempt = n;
                emit(
                    "signalUpload",
                    json!({"seq":seq,"index":index,"attempt":n,"connecting":true}),
                );
            }
            UploadEvent::Retry(n, cause, status, wait) => {
                emit(
                    "signalUpload",
                    json!({"seq":seq,"index":index,"waiting":wait}),
                );
                diag!(
                    "upload seq={seq} index={index} attempt={n} cause={cause} status={status:?} retry_after_s={wait}"
                );
            }
            UploadEvent::Offset(bytes, size) => {
                diag!(
                    "upload seq={seq} index={index} attempt={} offset={bytes} size={size}",
                    meter.attempt
                );
                meter.reset(bytes);
                emit(
                    "signalUpload",
                    json!({"seq":seq,"index":index,"attempt":meter.attempt,"bytes":bytes,"size":size}),
                );
            }
            UploadEvent::Progress(bytes, size) => {
                let rate = meter.sample(bytes);
                emit(
                    "signalUpload",
                    json!({"seq":seq,"index":index,"attempt":meter.attempt,"bytes":bytes,"size":size,"bps":rate}),
                );
            }
        }
    };
    let result: Result<_> = with_upload_progress(report, async move {
        Ok(client.upload_attachment(spec, file.bytes).await??)
    })
    .await;
    let pointer = result.map_err(|e| upload::failure(&e, index))?;
    diag!(
        "upload seq={seq} index={index} stage=uploaded ms={}",
        start.elapsed().as_millis()
    );
    emit(
        "signalUpload",
        json!({"seq":seq,"index":index,"uploaded":true}),
    );
    Ok((i, pointer))
}

/// Text and attachment sends. Runs on the outbound queue so uploads never
/// stall message reception or other commands.
async fn outbound(
    m: &mut Client,
    t: &Thread,
    q: &Value,
    activity: std::sync::Arc<tokio::sync::Notify>,
) -> Result<()> {
    let detail = &q["detail"];
    let ts = send_ts(detail, now());
    let mut d = DataMessage {
        timestamp: Some(ts),
        ..Default::default()
    };
    apply_options(&mut d, detail);
    d.quote = quote(m, t, detail).await;
    if q["groupRevision"].is_number() {
        let quote = d.quote.as_ref().context("Thiếu tin gốc")?;
        ensure!(quote.author_aci.as_deref() == detail["replyAuthor"].as_str()
            && quote.id == detail["replyTs"].as_u64() && quote.text.is_some(), "Tin gốc đã thay đổi");
    }
    let caption = q["text"].as_str().filter(|s| !s.trim().is_empty());
    if let Some(body) = caption {
        d.body_ranges = mention_ranges(body, &detail["mentions"]);
        if let Some(tags) = detail["mentions"].as_array() {
            ensure!(tags.len() == d.body_ranges.len(), "Tag Signal không hợp lệ.");
        }
        d.body = Some(body.into());
    }
    if q["op"] == "send" {
        caption.ok_or_else(|| user("Tin nhắn trống"))?;
        return deliver_with_retry(m, t, d, ts).await;
    }
    let paths: Vec<PathBuf> = match q["paths"].as_array() {
        Some(arr) => arr
            .iter()
            .filter_map(Value::as_str)
            .map(PathBuf::from)
            .collect(),
        None => q["path"].as_str().map(PathBuf::from).into_iter().collect(),
    };
    if paths.is_empty() || paths.len() > MAX_FILES {
        return Err(user(format!("Chọn từ 1 đến {MAX_FILES} tệp")));
    }
    let total = paths.len();
    let batch = std::time::Instant::now();
    let mut uploaded = stream::iter(paths.into_iter().enumerate().map(|(i, path)| {
        upload_one(
            m.clone(),
            q["seq"].clone(),
            i,
            total,
            path,
            detail["voice"] == true,
            activity.clone(),
        )
    }))
    .buffer_unordered(UPLOAD_CONCURRENCY)
    .collect::<Vec<_>>()
    .await
    .into_iter()
    .collect::<Result<Vec<_>>>()?;
    uploaded.sort_by_key(|(index, _)| *index);
    d.attachments
        .extend(uploaded.into_iter().map(|(_, pointer)| pointer));
    let ack = std::time::Instant::now();
    let result = deliver_with_retry(m, t, d, ts).await;
    diag!(
        "upload seq={} stage=deliver ms={} batch_ms={} ok={}",
        q["seq"],
        ack.elapsed().as_millis(),
        batch.elapsed().as_millis(),
        result.is_ok()
    );
    result
}

/// Two bounded attempts with the same timestamp. Anything still unknown is
/// reported as unconfirmed, never as failed, so the UI does not resend a copy.
async fn deliver_with_retry(m: &mut Client, t: &Thread, d: DataMessage, ts: u64) -> Result<()> {
    let attempt = Duration::from_secs(25);
    match tokio::time::timeout(attempt, deliver(m, t, d.clone(), ts)).await {
        Ok(Ok(())) => return Ok(()),
        Ok(Err(e)) => {
            diag!("deliver attempt 1 failed: {}", upload::diagnostic(&e));
            // Never hammer Signal's 429 rate limit again 500ms later.
            if format!("{e:?}").contains("RateLimitExceeded") {
                return Err(user(
                    "Signal đang giới hạn tốc độ gửi. Chờ vài phút rồi thử lại.",
                ));
            }
        }
        Err(_) => diag!("deliver attempt 1 timed out"),
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    match tokio::time::timeout(attempt, deliver(m, t, d, ts)).await {
        Ok(Ok(())) => Ok(()),
        Ok(Err(e)) => {
            diag!("deliver attempt 2 failed: {}", upload::diagnostic(&e));
            Err(user(UNCONFIRMED))
        }
        Err(_) => {
            diag!("deliver attempt 2 timed out");
            Err(user(UNCONFIRMED))
        }
    }
}

/// Errors scoped to a single group member after presage already fanned out to
/// reachable members and sent the SyncMessage to the primary phone.
fn is_partial_group_member_error(err: &MessageSenderError) -> bool {
    matches!(
        err,
        MessageSenderError::UntrustedIdentity { .. }
            | MessageSenderError::NotFound { .. }
            | MessageSenderError::NoMessagesToSend
            | MessageSenderError::MaximumRetriesLimitExceeded
            | MessageSenderError::ProtocolError(_)
            | MessageSenderError::InvalidPrivateKey(_)
            | MessageSenderError::InvalidDeviceId(_)
    )
}

/// Network-only commands (receipts, typing, reactions, edits, polls, stickers).
async fn control(m: &mut Client, me: ServiceId, t: &Thread, q: &Value) -> Result<()> {
    let op = q["op"].as_str().unwrap_or("");
    let detail = &q["detail"];
    let d_ts = detail["ts"].as_u64();
    let d_author = detail["author"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| me.service_id_string());
    let ts = now();
    match op {
        "receipt" => {
            if let (Thread::Contact(s), Some(target)) = (t, d_ts) {
                let receipt = ContentBody::ReceiptMessage(presage::proto::ReceiptMessage {
                    r#type: Some(receipt_message::Type::Read as i32),
                    timestamp: vec![target],
                });
                m.send_message(*s, receipt, ts).await?;
            }
        }
        "typing" => {
            if let Thread::Contact(s) = t {
                let action = if typing_started(q) {
                    typing_message::Action::Started
                } else {
                    typing_message::Action::Stopped
                };
                let tm = TypingMessage {
                    timestamp: Some(ts),
                    action: Some(action as i32),
                    group_id: None,
                };
                m.send_message(*s, ContentBody::TypingMessage(tm), ts)
                    .await?;
            }
        }
        "react" => {
            let emoji = detail["emoji"]
                .as_str()
                .filter(|s| !s.is_empty())
                .context("Thiếu emoji")?;
            let d = DataMessage {
                timestamp: Some(ts),
                reaction: Some(Reaction {
                    emoji: Some(emoji.to_owned()),
                    remove: Some(detail["remove"].as_bool().unwrap_or(false)),
                    target_author_aci: Some(d_author),
                    target_sent_timestamp: Some(d_ts.context("Thiếu tin đích")?),
                    ..Default::default()
                }),
                ..Default::default()
            };
            deliver(m, t, d, ts).await?;
        }
        "delete" => {
            let d = DataMessage {
                timestamp: Some(ts),
                delete: Some(Delete {
                    target_sent_timestamp: Some(d_ts.context("Thiếu tin đích")?),
                }),
                ..Default::default()
            };
            deliver(m, t, d, ts).await?;
        }
        "forward" => {
            let body = q["text"].as_str().unwrap_or("");
            ensure!(!body.trim().is_empty(), "Tin chuyển tiếp trống");
            let d = DataMessage {
                timestamp: Some(ts),
                body: Some(body.into()),
                flags: Some(8),
                ..Default::default()
            };
            deliver(m, t, d, ts).await?;
        }
        "pin" | "unpin" => {
            let target = d_ts.context("Thiếu tin đích")?;
            let mut d = DataMessage {
                timestamp: Some(ts),
                ..Default::default()
            };
            if op == "pin" {
                d.pin_message = Some(PinMessage {
                    target_sent_timestamp: Some(target),
                    pin_duration: Some(pin_message::PinDuration::PinDurationForever(true)),
                    ..Default::default()
                });
            } else {
                d.unpin_message = Some(UnpinMessage {
                    target_sent_timestamp: Some(target),
                    ..Default::default()
                });
            }
            deliver(m, t, d, ts).await?;
        }
        "edit" => {
            let target = d_ts.context("Thiếu tin đích")?;
            let ts = ts.max(target.saturating_add(1));
            let body = q["text"].as_str().unwrap_or("");
            ensure!(!body.trim().is_empty(), "Nội dung trống");
            let original = m
                .store()
                .message(t, target)
                .await?
                .context("Thiếu tin gốc")?;
            ensure!(original.metadata.sender == me, "Không phải tin của bạn");
            let source = data(&original).context("Tin không thể sửa")?;
            ensure!(
                source.body.is_some() && !source.is_view_once() && text(&original).is_some(),
                "Tin không thể sửa"
            );
            let mut inner = DataMessage {
                timestamp: Some(ts),
                quote: source.quote.clone(),
                expire_timer: source.expire_timer,
                expire_timer_version: source.expire_timer_version,
                body: Some(body.into()),
                ..Default::default()
            };
            if let Thread::Group(g) = t {
                let group = m.store().group(*g).await?.context("Thiếu thông tin nhóm")?;
                inner.group_v2 = Some(GroupContextV2 {
                    master_key: Some(g.to_vec()),
                    revision: Some(group.revision),
                    ..Default::default()
                });
            }
            let edit = ContentBody::EditMessage(EditMessage {
                target_sent_timestamp: Some(target),
                data_message: Some(inner),
            });
            match t {
                Thread::Contact(s) => {
                    m.send_message(*s, edit, ts).await?;
                }
                Thread::Group(g) => send_group_body(m, g, edit, ts).await?,
            }
        }
        "signalPollCreate" => {
            let question = detail["question"].as_str().unwrap_or("").trim();
            let options: Vec<String> = detail["options"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(|s| s.trim().to_string()))
                        .filter(|s| !s.is_empty())
                        .take(10)
                        .collect()
                })
                .unwrap_or_default();
            ensure!(
                !question.is_empty() && options.len() >= 2,
                "Cần câu hỏi và ít nhất 2 lựa chọn"
            );
            let mut d = DataMessage {
                timestamp: Some(ts),
                poll_create: Some(PollCreate {
                    question: Some(question.to_owned()),
                    allow_multiple: Some(detail["allowMultiple"].as_bool().unwrap_or(false)),
                    options,
                }),
                ..Default::default()
            };
            apply_options(&mut d, detail);
            deliver_with_retry(m, t, d, ts).await?;
        }
        "signalPollVote" => {
            let author = ServiceId::parse_from_service_id_string(&d_author).unwrap_or(me);
            let d = DataMessage {
                timestamp: Some(ts),
                poll_vote: Some(PollVote {
                    target_author_aci_binary: Some(author.service_id_binary()),
                    target_sent_timestamp: Some(d_ts.context("Thiếu bình chọn")?),
                    option_indexes: detail["indexes"]
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(|v| v.as_u64().map(|n| n as u32))
                                .collect()
                        })
                        .unwrap_or_default(),
                    vote_count: Some((ts / 1000) as u32),
                }),
                ..Default::default()
            };
            deliver_with_retry(m, t, d, ts).await?;
        }
        "signalPollEnd" => {
            let d = DataMessage {
                timestamp: Some(ts),
                poll_terminate: Some(PollTerminate {
                    target_sent_timestamp: Some(d_ts.context("Thiếu bình chọn")?),
                }),
                ..Default::default()
            };
            deliver_with_retry(m, t, d, ts).await?;
        }
        "signalSendSticker" => {
            let pack_id = hex::decode(detail["packId"].as_str().unwrap_or(""))
                .context("packId không hợp lệ")?;
            let pack_key = hex::decode(detail["packKey"].as_str().unwrap_or(""))
                .context("packKey không hợp lệ")?;
            let sticker_id = detail["stickerId"].as_u64().context("Thiếu stickerId")? as u32;
            let bytes = m.download_sticker(&pack_id, &pack_key, sticker_id).await?;
            let spec = AttachmentSpec {
                content_type: "image/webp".into(),
                length: bytes.len(),
                file_name: None,
                preview: None,
                voice_note: None,
                borderless: Some(true),
                width: Some(512),
                height: Some(512),
                caption: None,
                blur_hash: None,
            };
            let pointer = m.upload_attachment(spec, bytes).await??;
            let ts = send_ts(detail, ts);
            let mut d = DataMessage {
                timestamp: Some(ts),
                sticker: Some(Sticker {
                    pack_id: Some(pack_id),
                    pack_key: Some(pack_key),
                    sticker_id: Some(sticker_id),
                    data: Some(pointer),
                    emoji: detail["emoji"].as_str().map(str::to_string),
                }),
                ..Default::default()
            };
            apply_options(&mut d, detail);
            d.quote = quote(m,t,detail).await;
            // A newer message can arrive while the sticker is downloading/uploading.
            if q["samunc"].is_number() && let Some(target) = q["scanTs"].as_u64() {
                ensure!(samunc::still_current(m.store(), t, target, (q["priority"]==true).then_some(me)).await?,
                    "SamUNC: tin mới đến trong lúc tải sticker, bỏ lượt cũ");
            }
            deliver_with_retry(m, t, d, ts).await?;
        }
        _ => bail!("Lệnh Signal không hợp lệ"),
    }
    Ok(())
}

/// Build a reply quote from the stored original. Signal drops quotes whose
/// author is missing or not an ACI, which made replies arrive as plain text.
async fn quote(m: &Client, t: &Thread, detail: &Value) -> Option<Quote> {
    use presage::proto::data_message::quote::{QuotedAttachment, Type};
    let id = detail["replyTs"].as_u64()?;
    let target = m.store().message(t, id).await.ok().flatten();
    let me: ServiceId = m.registration_data().service_ids.aci().into();
    let author = match &target {
        Some(c) if matches!(c.body, ContentBody::SynchronizeMessage(_)) => me,
        Some(c) => c.metadata.sender,
        None => detail["replyAuthor"]
            .as_str()
            .and_then(ServiceId::parse_from_service_id_string)
            .unwrap_or(me),
    };
    if !matches!(author, ServiceId::Aci(_)) {
        return None;
    }
    let original = target.as_ref().and_then(data);
    let attachments = original
        .map(|d| {
            d.attachments
                .iter()
                .take(1)
                .map(|a| QuotedAttachment {
                    content_type: a.content_type.clone(),
                    file_name: a.file_name.clone(),
                    thumbnail: None,
                })
                .collect()
        })
        .unwrap_or_default();
    Some(Quote {
        id: Some(id),
        author_aci: Some(author.service_id_string()),
        author_aci_binary: Some(author.service_id_binary()),
        text: original
            .and_then(|d| d.body.clone())
            .or_else(|| detail["replyText"].as_str().map(str::to_string)),
        attachments,
        r#type: Some(Type::Normal as i32),
        ..Default::default()
    })
}

fn apply_options(d: &mut DataMessage, detail: &Value) {
    if let Some(exp) = detail["expire"].as_u64() {
        d.expire_timer = Some(exp as u32);
    }
    if detail["viewOnce"].as_bool().unwrap_or(false) {
        d.is_view_once = Some(true);
    }
}

async fn send_group_body(
    m: &mut Client,
    g: &[u8; 32],
    body: impl Into<ContentBody>,
    ts: u64,
) -> Result<()> {
    let body = body.into();
    match m.send_message_to_group(g, body.clone(), ts).await {
        Ok(_) => Ok(()),
        Err(presage::Error::MessageSenderError(err)) if is_partial_group_member_error(&err) => {
            diag!("group partial send failure (saved locally)");
            if let MessageSenderError::UntrustedIdentity { address } = &*err {
                let _ = m.clear_sessions(address).await;
            }
            // ponytail: presage aborts before save_message() if 1 member fails after fan-out+sync; drop if upstream stops aborting
            let me: ServiceId = m.registration_data().service_ids.aci().into();
            let time = (UNIX_EPOCH + Duration::from_millis(ts)).into();
            let sender_device = m
                .registration_data()
                .device_id
                .and_then(|id| u8::try_from(id).ok())
                .and_then(|id| id.try_into().ok())
                .unwrap_or_else(|| 1u8.try_into().unwrap());
            let content = Content::from_body(
                body,
                Metadata {
                    sender: me,
                    destination: me,
                    sender_device,
                    pni_verified: None,
                    client_timestamp: time,
                    server_timestamp: time,
                    needs_receipt: false,
                    unidentified_sender: false,
                    was_plaintext: false,
                    server_guid: None,
                },
            );
            m.store().save_message(&Thread::Group(*g), content).await?;
            Ok(())
        }
        Err(e) => Err(e.into()),
    }
}

async fn deliver(m: &mut Client, t: &Thread, mut d: DataMessage, ts: u64) -> Result<()> {
    match t {
        Thread::Contact(s) => {
            m.send_message(*s, d, ts).await?;
        }
        Thread::Group(g) => {
            let group = m.store().group(*g).await?.context("Thiếu thông tin nhóm")?;
            d.group_v2 = Some(GroupContextV2 {
                master_key: Some(g.to_vec()),
                revision: Some(group.revision),
                ..Default::default()
            });
            send_group_body(m, g, d, ts).await?;
        }
    }
    Ok(())
}
use presage_store_sqlite::SqliteStore;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
type Client = Manager<SqliteStore, Registered>;

fn emit(event: &str, data: Value) {
    use std::io::Write;
    // ponytail: exit cleanly on EPIPE when parent drops stdout instead of println! panic
    if writeln!(
        std::io::stdout().lock(),
        "SAM8:{}",
        json!({"event":event,"data":data})
    )
    .is_err()
    {
        std::process::exit(0);
    }
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
fn key(t: &Thread) -> String {
    match t {
        Thread::Contact(s) => s.service_id_string(),
        Thread::Group(g) => format!("group-{}", hex::encode(Sha256::digest(g))),
    }
}
fn data(c: &Content) -> Option<&DataMessage> {
    let d = match &c.body {
        ContentBody::DataMessage(d) => d,
        ContentBody::SynchronizeMessage(s) => match s.content.as_ref()? {
            SyncContent::Sent(sent) => sent.message.as_ref()?,
            _ => return None,
        },
        _ => return None,
    };
    Some(d)
}
/// `@` mentions from the UI: one U+FFFC per mention at a UTF-16 offset.
fn mention_ranges(body: &str, list: &Value) -> Vec<BodyRange> {
    let units: Vec<u16> = body.encode_utf16().collect();
    list.as_array()
        .into_iter()
        .flatten()
        .take(50)
        .filter_map(|m| {
            let start = m["start"].as_u64()? as usize;
            let aci = m["aci"].as_str()?;
            let ServiceId::Aci(_) = ServiceId::parse_from_service_id_string(aci)? else {
                return None;
            };
            (units.get(start) == Some(&0xFFFC)).then(|| BodyRange {
                start: Some(start as u32),
                length: Some(1),
                associated_value: Some(body_range::AssociatedValue::MentionAci(aci.to_owned())),
            })
        })
        .collect()
}

fn mention_aci(r: &BodyRange) -> Option<String> {
    match r.associated_value.as_ref()? {
        body_range::AssociatedValue::MentionAci(a) => Some(a.to_lowercase()),
        body_range::AssociatedValue::MentionAciBinary(b) => {
            uuid::Uuid::from_slice(b).ok().map(|u| u.to_string())
        }
        _ => None,
    }
}

/// Signal and the webview both index strings in UTF-16 code units.
fn display_mentions(
    body: &str,
    ranges: &[BodyRange],
    names: &HashMap<String, String>,
    me: &str,
) -> (String, Vec<Value>) {
    let mut spans: Vec<_> = ranges.iter()
        .filter_map(|r| Some((r.start? as usize, r.length?, mention_aci(r)?)))
        .collect();
    if spans.is_empty() { return (body.to_owned(), vec![]); }
    spans.sort_by_key(|span| span.0);
    let units: Vec<u16> = body.encode_utf16().collect();
    let mut output = Vec::with_capacity(units.len());
    let mut tags = Vec::new();
    let mut cursor = 0;
    for (start, len, aci) in spans {
        if len != 1 || start < cursor || units.get(start) != Some(&0xFFFC)
            || !matches!(ServiceId::parse_from_service_id_string(&aci), Some(ServiceId::Aci(_))) {
            continue;
        }
        output.extend_from_slice(&units[cursor..start]);
        let name = if aci == me { "Bạn".to_owned() } else {
            names.get(&aci).filter(|n| !n.is_empty() && *n != &aci).cloned()
                .unwrap_or_else(|| aci.chars().take(8).collect())
        };
        let offset = output.len();
        output.push(b'@' as u16);
        output.extend(name.encode_utf16());
        tags.push(json!({"start":offset,"length":output.len()-offset,"id":aci,"name":name,"isMe":aci==me}));
        cursor = start + 1;
    }
    output.extend_from_slice(&units[cursor..]);
    (String::from_utf16_lossy(&output), tags)
}

fn named_text(c: &Content, names: &HashMap<String, String>, me: &ServiceId) -> Option<String> {
    let body = text(c)?;
    Some(match data(c) {
        Some(d) => display_mentions(&body, &d.body_ranges, names, &me.service_id_string()).0,
        None => body,
    })
}

fn mentions_me(c: &Content, me: &ServiceId) -> bool {
    let me = me.service_id_string();
    data(c).is_some_and(|d| {
        d.body_ranges
            .iter()
            .any(|r| mention_aci(r).as_deref() == Some(me.as_str()))
    })
}

fn text(c: &Content) -> Option<String> {
    let d = data(c)?;
    if d.is_view_once.unwrap_or(false) {
        return Some("[Xem một lần trên điện thoại]".into());
    }
    if d.expire_timer.unwrap_or(0) > 0
        && c.timestamp()
            .saturating_add(u64::from(d.expire_timer()) * 1000)
            <= now()
    {
        return None;
    }
    let mut body = d.body.clone().unwrap_or_default();
    if let Some(p) = &d.poll_create
        && body.is_empty()
    {
        body = format!("[Bình chọn] {}", p.question());
    }
    if d.sticker.is_some() {
        body.push_str("[Sticker]")
    }
    if body.is_empty() {
        body = d
            .preview
            .first()
            .and_then(|p| p.url.clone())
            .unwrap_or_default();
    }
    for a in &d.attachments {
        if !body.is_empty() {
            body.push('\n')
        }
        body.push_str(&format!(
            "[{}]",
            a.file_name.as_deref().unwrap_or("Tệp đính kèm")
        ));
    }
    (!body.is_empty()).then_some(body)
}

fn edit_of(c: &Content) -> Option<&EditMessage> {
    match &c.body {
        ContentBody::EditMessage(edit) => Some(edit),
        ContentBody::SynchronizeMessage(sync) => match sync.content.as_ref()? {
            SyncContent::Sent(sent) => sent.edit_message.as_ref(),
            _ => None,
        },
        _ => None,
    }
}

// Presage's timestamp() returns the target for edits, not the indexed SQLite row.
fn row_time(c: &Content) -> u64 {
    c.metadata.client_timestamp.timestamp_millis() as u64
}

struct Inbox {
    db: SqlitePool,
    peers: HashMap<String, Thread>,
    names: HashMap<String, String>,
    /// Per-thread summary cache: thread key -> (max_row_ts, last_preview, last_msg_ts).
    summaries: HashMap<String, (i64, String, u64)>,
    /// Last time contacts & groups were synced from SQLite into `peers`/`names`.
    last_directory_sync: Option<tokio::time::Instant>,
    me: ServiceId,
}
impl Inbox {
    // Read only revisions for this page. Keep the original sender, quote, media and expiry.
    async fn page(
        &self,
        store: &SqliteStore,
        t: &Thread,
        end: u64,
        limit: u64,
    ) -> Result<Vec<(Content, bool)>> {
        let page = store
            .messages(t, MessagesQueryParams::from(..end).limit(limit))
            .await?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let Some(last) = page.last() else {
            return Ok(vec![]);
        };
        let (peer, group) = match t {
            Thread::Contact(s) => (Some(s.raw_uuid()), None),
            Thread::Group(g) => (None, Some(g.as_slice())),
        };
        let revisions: Vec<(i64, i64)> = sqlx::query_as(
            "SELECT e.target,MAX(e.ts) FROM sam_edits e JOIN threads t ON t.id=e.thread_id
             JOIN thread_messages orig ON orig.thread_id=e.thread_id AND orig.ts=e.target
             JOIN thread_messages rev ON rev.thread_id=e.thread_id AND rev.ts=e.ts
             WHERE (t.recipient_id=? OR t.group_master_key=?) AND e.target BETWEEN ? AND ?
             AND rev.sender_service_id=orig.sender_service_id GROUP BY e.target",
        )
        .bind(peer)
        .bind(group)
        .bind(row_time(last) as i64)
        .bind(row_time(&page[0]) as i64)
        .fetch_all(&self.db)
        .await?;
        let revisions: HashMap<_, _> = revisions.into_iter().collect();
        let mut rows = Vec::with_capacity(page.len());
        for mut c in page {
            let mut edited = false;
            if let Some(&revision) = revisions.get(&(row_time(&c) as i64))
                && let Some(update) = store.message(t, revision as u64).await?
                && update.metadata.sender == c.metadata.sender
                && let Some(edit) = edit_of(&update).and_then(|e| e.data_message.as_ref())
                && let Some(body) = edit.body.as_ref()
                    .filter(|s| !s.trim().is_empty())
            {
                let original = match &mut c.body {
                    ContentBody::DataMessage(d) => Some(d),
                    ContentBody::SynchronizeMessage(sync) => match sync.content.as_mut() {
                        Some(SyncContent::Sent(sent)) => sent.message.as_mut(),
                        _ => None,
                    },
                    _ => None,
                };
                if let Some(d) = original.filter(|d| d.body.is_some() && !d.is_view_once()) {
                    d.body = Some(body.clone());
                    d.body_ranges.clone_from(&edit.body_ranges);
                    edited = true;
                }
            }
            rows.push((c, edited));
        }
        Ok(rows)
    }

    async fn list(&mut self, store: &SqliteStore) -> Result<Value> {
        let refresh_directory = self
            .last_directory_sync
            .is_none_or(|t| t.elapsed() >= Duration::from_secs(30));
        let mut peers = if refresh_directory {
            HashMap::new()
        } else {
            self.peers.clone()
        };
        let mut names = if refresh_directory {
            sqlx::query_as::<_, (String, String)>("SELECT id,name FROM sam_names")
                .fetch_all(&self.db)
                .await?
                .into_iter()
                .collect()
        } else {
            self.names.clone()
        };
        if refresh_directory {
            for (id, name) in
                sqlx::query_as::<_, (String, String)>("SELECT id,name FROM sam_contacts")
                    .fetch_all(&self.db)
                    .await?
            {
                if let Some(service) = ServiceId::parse_from_service_id_string(&id) {
                    names.insert(id.clone(), name);
                    peers.insert(id, Thread::Contact(service));
                }
            }
            for contact in store.contacts().await? {
                let c = contact?;
                let t = Thread::Contact(ServiceId::Aci(c.uuid.into()));
                let id = key(&t);
                let name = if c.name.is_empty() {
                    c.phone_number
                        .map(|n| n.to_string())
                        .unwrap_or_else(|| id.clone())
                } else {
                    c.name
                };
                if name != id || !names.contains_key(&id) {
                    names.insert(id.clone(), name);
                }
                peers.insert(id, t);
            }
            for group in store.groups().await? {
                let (g, data) = group?;
                let t = Thread::Group(g);
                let id = key(&t);
                names.insert(id.clone(), data.title);
                peers.insert(id, t);
            }
            self.last_directory_sync = Some(tokio::time::Instant::now());
        }
        let mut unread = HashMap::new();
        let mut latest_ts: HashMap<String, i64> = HashMap::new();
        // Include conversations from senders outside the phone's address book.
        type ThreadSummary = (Option<uuid::Uuid>, Option<Vec<u8>>, i64, i64);
        let rows: Vec<ThreadSummary> = sqlx::query_as(
            "SELECT t.recipient_id,t.group_master_key,
             (SELECT count(*) FROM thread_messages m WHERE m.thread_id=t.id AND m.ts>coalesce(r.ts,0) AND m.sender_service_id<>? AND NOT EXISTS (SELECT 1 FROM sam_edits e WHERE e.thread_id=m.thread_id AND e.ts=m.ts)),
             coalesce((SELECT max(m.ts) FROM thread_messages m WHERE m.thread_id=t.id), 0)
             FROM threads t LEFT JOIN sam_read r ON t.id=r.thread_id",
        )
        .bind(self.me.service_id_string())
        .fetch_all(&self.db)
        .await?;
        for (contact, group, n, max_ts) in rows {
            let t = match (contact, group) {
                (Some(id), _) => Thread::Contact(ServiceId::Aci(id.into())),
                (_, Some(g)) => {
                    Thread::Group(g.try_into().map_err(|_| anyhow::anyhow!("Invalid group"))?)
                }
                _ => continue,
            };
            let k = key(&t);
            unread.insert(k.clone(), n);
            if max_ts > 0 {
                latest_ts.insert(k.clone(), max_ts);
            }
            peers.insert(k, t);
        }
        self.names = names;
        self.peers = peers;
        let mut state: HashMap<String, (bool, bool, bool, i64)> = HashMap::new();
        let state_rows: Vec<(String, i64, i64, i64, i64)> =
            sqlx::query_as("SELECT id,pinned,archived,muted,unread_override FROM sam_thread_state")
                .fetch_all(&self.db)
                .await
                .unwrap_or_default();
        for (id, p, a, mu, o) in state_rows {
            state.insert(id, (p != 0, a != 0, mu != 0, o));
        }
        let mut list = vec![];
        for (id, t) in &self.peers {
            let group = matches!(t, Thread::Group(_));
            let max_ts = latest_ts.get(id).copied().unwrap_or(0);
            let (last, ts) = if max_ts == 0 {
                self.summaries.remove(id);
                (String::new(), 0)
            } else if let Some((cached_max, cached_last, cached_ts)) = self.summaries.get(id)
                && *cached_max == max_ts
            {
                (cached_last.clone(), *cached_ts)
            } else {
                let mut last = String::new();
                let mut ts = 0;
                for (c, _) in self.page(store, t, i64::MAX as u64, 10).await? {
                    if let Some(s) = named_text(&c, &self.names, &self.me) {
                        last = s.chars().take(140).collect();
                        ts = c.timestamp();
                        break;
                    }
                }
                self.summaries
                    .insert(id.clone(), (max_ts, last.clone(), ts));
                (last, ts)
            };
            let (pinned, archived, muted, over) =
                state.get(id).copied().unwrap_or((false, false, false, 0));
            let count = unread.get(id).copied().unwrap_or(0).max(over);
            list.push(json!({"id":id,"name":self.names.get(id).map(String::as_str).unwrap_or(if group{"Nhóm Signal"}else{id}),"group":group,"last":last,"lastTs":ts,"unread":count,"pinned":pinned,"archived":archived,"muted":muted}));
        }
        Ok(Value::Array(list))
    }
    async fn history(&self, store: &SqliteStore, t: &Thread, before: u64) -> Result<Value> {
        let mut rows = vec![];
        let mut deletes: HashSet<u64> = HashSet::new();
        let mut pins: HashSet<u64> = HashSet::new();
        let mut unpins: HashSet<u64> = HashSet::new();
        let mut reactions: HashMap<u64, Vec<(String, String, bool)>> = HashMap::new();
        let mut poll_votes: HashMap<u64, HashMap<String, (u32, Vec<u32>)>> = HashMap::new();
        let mut poll_closed: HashSet<u64> = HashSet::new();
        let mut poll_meta: HashMap<u64, (String, bool, Vec<String>)> = HashMap::new();
        let receipts: HashMap<u64, i32> =
            sqlx::query_as::<_, (i64, i32)>("SELECT ts,status FROM sam_receipts WHERE thread_id=?")
                .bind(key(t))
                .fetch_all(&self.db)
                .await
                .unwrap_or_default()
                .into_iter()
                .map(|(ts, st)| (ts as u64, st))
                .collect();
        let mut cursor = before;
        while rows.len() < 60 {
            let mut scanned = 0;
            let previous = cursor;
            for (c, edited) in self.page(store, t, cursor, 60).await? {
                scanned += 1;
                cursor = cursor.min(row_time(&c));
                if let Some(d) = data(&c) {
                    if let Some(ts) = d.delete.and_then(|x| x.target_sent_timestamp) {
                        deletes.insert(ts);
                    }
                    if let Some(ts) = d.pin_message.as_ref().and_then(|x| x.target_sent_timestamp) {
                        pins.insert(ts);
                    }
                    if let Some(ts) = d
                        .unpin_message
                        .as_ref()
                        .and_then(|x| x.target_sent_timestamp)
                    {
                        unpins.insert(ts);
                    }
                    if let Some(r) = d.reaction.as_ref()
                        && let (Some(ts), Some(emoji)) = (r.target_sent_timestamp, &r.emoji)
                    {
                        reactions.entry(ts).or_default().push((
                            emoji.clone(),
                            c.metadata.sender.service_id_string(),
                            r.remove.unwrap_or(false),
                        ));
                    }
                    if let Some(v) = d.poll_vote.as_ref()
                        && let Some(target) = v.target_sent_timestamp
                    {
                        let voter = if matches!(c.body, ContentBody::SynchronizeMessage(_)) {
                            self.me.service_id_string()
                        } else {
                            c.metadata.sender.service_id_string()
                        };
                        let count = v.vote_count.unwrap_or(0);
                        let entry = poll_votes.entry(target).or_default();
                        let replace = entry.get(&voter).is_none_or(|(prev, _)| count >= *prev);
                        if replace {
                            entry.insert(voter, (count, v.option_indexes.clone()));
                        }
                    }
                    if let Some(term) = d.poll_terminate.as_ref()
                        && let Some(target) = term.target_sent_timestamp
                    {
                        poll_closed.insert(target);
                    }
                    if let Some(pc) = d.poll_create.as_ref() {
                        poll_meta.insert(
                            c.timestamp(),
                            (
                                pc.question().to_owned(),
                                pc.allow_multiple.unwrap_or(false),
                                pc.options.clone(),
                            ),
                        );
                    }
                }
                let Some(body) = text(&c) else {
                    continue;
                };
                let id = c.metadata.sender.service_id_string();
                let mine = c.metadata.sender == self.me
                    || matches!(c.body, ContentBody::SynchronizeMessage(_));
                let signal = media::fields(&c);
                let reply = data(&c)
                    .and_then(|d| d.quote.clone())
                    .map(|qq| json!({"text":qq.text,"author":qq.author_aci,"ts":qq.id}));
                let body = if !data(&c).is_some_and(|d| d.is_view_once()) && signal["items"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|v| v["preview"].is_null()))
                {
                    data(&c).and_then(|d| d.body.clone()).unwrap_or_default()
                } else {
                    body
                };
                let (body, tags) = match data(&c) {
                    Some(d) if !d.is_view_once() => display_mentions(
                        &body, &d.body_ranges, &self.names, &self.me.service_id_string(),
                    ),
                    _ => (body, vec![]),
                };
                let editable = mine
                    && data(&c).is_some_and(|d| {
                        d.body.is_some()
                            && !d.is_view_once()
                            && d.sticker.is_none()
                            && d.poll_create.is_none()
                    });
                let st = if mine {
                    receipts.get(&c.timestamp()).copied().unwrap_or(0)
                } else {
                    0
                };
                rows.push(json!({"signalTags":tags,"editable":editable,"edited":edited,"signal":signal,"reply":reply,"pinned":false,"reactions":Value::Null,"from":if mine{"me"}else{&id},"sender":self.names.get(&id).unwrap_or(&id),"ts":c.timestamp(),"text":body,"mentionsMe":mentions_me(&c,&self.me),"msg_type":"text","delivered":st>=1,"seen":st>=2}));
                if rows.len() == 60 {
                    break;
                }
            }
            if scanned < 60 || cursor >= previous {
                break;
            }
        }
        rows.retain(|r| !deletes.contains(&r["ts"].as_u64().unwrap_or(0)));
        let my_id = self.me.service_id_string();
        for r in rows.iter_mut() {
            let ts = r["ts"].as_u64().unwrap_or(0);
            if let Some((question, allow_multiple, opts)) = poll_meta.get(&ts) {
                let votes_map = poll_votes.get(&ts);
                let my_sel = votes_map
                    .and_then(|m| m.get(&my_id))
                    .map(|(_, idx)| idx.as_slice())
                    .unwrap_or(&[]);
                let mut total_voters = 0usize;
                let mut counts = vec![0usize; opts.len()];
                if let Some(m) = votes_map {
                    for (_, idxs) in m.values() {
                        if !idxs.is_empty() {
                            total_voters += 1;
                        }
                        for &ix in idxs {
                            if let Some(slot) = counts.get_mut(ix as usize) {
                                *slot += 1;
                            }
                        }
                    }
                }
                let options: Vec<Value> = opts
                    .iter()
                    .enumerate()
                    .map(|(i, label)| {
                        json!({
                            "index": i,
                            "text": label,
                            "votes": counts[i],
                            "mine": my_sel.contains(&(i as u32)),
                        })
                    })
                    .collect();
                r["poll"] = json!({
                    "question": question,
                    "allowMultiple": allow_multiple,
                    "closed": poll_closed.contains(&ts),
                    "totalVotes": total_voters,
                    "options": options,
                });
            }
            if pins.contains(&ts) && !unpins.contains(&ts) {
                r["pinned"] = json!(true);
            }
            if let Some(events) = reactions.get(&ts) {
                let mut per: HashMap<String, (String, bool)> = HashMap::new();
                for (emoji, from, remove) in events {
                    per.insert(from.clone(), (emoji.clone(), *remove));
                }
                let mut list: Vec<String> = Vec::new();
                let mut seen: HashSet<String> = HashSet::new();
                for (emoji, remove) in per.values() {
                    if !*remove && seen.insert(emoji.clone()) {
                        list.push(emoji.clone());
                    }
                }
                if !list.is_empty() {
                    r["reactions"] = json!(list);
                }
            }
        }
        rows.sort_by_key(|v| v["ts"].as_u64());
        Ok(Value::Array(rows))
    }
    async fn read(&self, t: &Thread) -> Result<()> {
        let (uuid, g) = match t {
            Thread::Contact(s) => (Some(s.raw_uuid()), None),
            Thread::Group(g) => (None, Some(g.as_slice())),
        };
        sqlx::query("INSERT OR REPLACE INTO sam_read(thread_id,ts) SELECT t.id,MAX(m.ts) FROM threads t JOIN thread_messages m ON m.thread_id=t.id WHERE t.recipient_id=? OR t.group_master_key=? GROUP BY t.id").bind(uuid).bind(g).execute(&self.db).await?;
        let _ = sqlx::query("UPDATE sam_thread_state SET unread_override=0 WHERE id=?")
            .bind(key(t))
            .execute(&self.db)
            .await;
        Ok(())
    }
    async fn search(&self, store: &SqliteStore, t: &Thread, query: &str) -> Result<Value> {
        let needle = query.to_lowercase();
        let mut out = vec![];
        let mut cursor = i64::MAX as u64;
        let mut scanned = 0;
        while out.len() < 100 && scanned < 3000 {
            let mut progress = false;
            for (c, _) in self.page(store, t, cursor, 120).await? {
                scanned += 1;
                progress = true;
                cursor = cursor.min(row_time(&c));
                if let Some(body) = named_text(&c, &self.names, &self.me)
                    && body.to_lowercase().contains(&needle)
                {
                    out.push(json!({"ts": c.timestamp(), "text": body}));
                    if out.len() >= 100 {
                        break;
                    }
                }
            }
            if !progress {
                break;
            }
        }
        out.sort_by_key(|v| v["ts"].as_u64());
        Ok(Value::Array(out))
    }
    async fn request(&mut self, m: &mut Client, q: &Value) -> Result<Value> {
        let op = q["op"].as_str().unwrap_or("");
        if op == "list" {
            return self.list(m.store()).await;
        }
        if op == "signalStickerPacks" {
            let mut packs = Vec::new();
            for pack in m.store().sticker_packs().await? {
                let Ok(p) = pack else { continue };
                let stickers: Vec<Value> = p
                    .manifest
                    .stickers
                    .iter()
                    .take(60)
                    .map(|s| json!({"id": s.id, "emoji": s.emoji}))
                    .collect();
                packs.push(json!({
                    "id": hex::encode(&p.id),
                    "key": hex::encode(&p.key),
                    "title": p.manifest.title,
                    "author": p.manifest.author,
                    "cover": p.manifest.cover.as_ref().map(|c| c.id),
                    "stickers": stickers,
                }));
            }
            return Ok(Value::Array(packs));
        }
        if op == "signalStories" {
            let list = m.stories().await?;
            let mut out = Vec::new();
            for st in list {
                let sender = ServiceId::Aci(st.sender).service_id_string();
                let name = self
                    .names
                    .get(&sender)
                    .cloned()
                    .unwrap_or_else(|| sender.clone());
                let (kind, text_body, bg) = match &st.message.attachment {
                    Some(presage::proto::story_message::Attachment::TextAttachment(ta)) => {
                        let color = ta.background.as_ref().and_then(|b| match b {
                            presage::proto::text_attachment::Background::Color(c) => {
                                Some(format!("#{:06x}", c & 0xffffff))
                            }
                            presage::proto::text_attachment::Background::Gradient(g) => {
                                g.colors.first().map(|c| format!("#{:06x}", c & 0xffffff))
                            }
                        });
                        ("text", ta.text.clone().unwrap_or_default(), color)
                    }
                    Some(presage::proto::story_message::Attachment::FileAttachment(fa)) => (
                        "media",
                        fa.caption
                            .clone()
                            .unwrap_or_else(|| "[Ảnh/Video Story]".into()),
                        None,
                    ),
                    None => ("empty", String::new(), None),
                };
                out.push(json!({
                    "sender": sender,
                    "name": name,
                    "ts": st.timestamp,
                    "viewed": st.viewed,
                    "kind": kind,
                    "text": text_body,
                    "bg": bg,
                }));
            }
            return Ok(Value::Array(out));
        }
        if op == "signalStoryView" {
            let sender_str = q["detail"]["sender"].as_str().unwrap_or("");
            let ts = q["detail"]["ts"].as_u64().context("Thiếu timestamp")?;
            if let Some(ServiceId::Aci(aci)) = ServiceId::parse_from_service_id_string(sender_str) {
                let _ = m.mark_story_viewed(aci, ts).await;
            }
            return Ok(json!(true));
        }
        if op == "signalGroupCreate" {
            let title = q["detail"]["title"]
                .as_str()
                .or_else(|| q["text"].as_str())
                .unwrap_or("");
            let member_ids: Vec<String> = q["detail"]["members"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            let (mk, name) = groups::create(m, title, &member_ids).await?;
            let t = Thread::Group(mk);
            let gid = key(&t);
            self.peers.insert(gid.clone(), t);
            self.names.insert(gid.clone(), name.clone());
            self.last_directory_sync = None;
            return Ok(json!({"id": gid, "name": name}));
        }
        if op == "signalGroupJoin" {
            let url = q["text"]
                .as_str()
                .or_else(|| q["detail"]["url"].as_str())
                .unwrap_or("");
            let (mk, name) = groups::join_link(m, url).await?;
            let t = Thread::Group(mk);
            let gid = key(&t);
            self.peers.insert(gid.clone(), t);
            self.names.insert(gid.clone(), name.clone());
            self.last_directory_sync = None;
            return Ok(json!({"id": gid, "name": name}));
        }
        if op == "newPeer" {
            let input = q["text"]
                .as_str()
                .unwrap_or("")
                .trim()
                .trim_start_matches('@');
            ensure!(!input.is_empty() && input.len() <= 80);
            let who = if input.starts_with('+') {
                m.discover_contacts_by_phone_number([input])
                    .await?
                    .into_iter()
                    .find_map(|(_, id)| id)
            } else {
                m.lookup_username(input).await?.map(ServiceId::Aci)
            };
            let Some(who) = who else {
                return Ok(Value::Null);
            };
            let id = who.service_id_string();
            sqlx::query("INSERT OR REPLACE INTO sam_contacts(id,name) VALUES(?,?)")
                .bind(&id)
                .bind(input)
                .execute(&self.db)
                .await?;
            self.peers.insert(id.clone(), Thread::Contact(who));
            self.names
                .entry(id.clone())
                .or_insert_with(|| input.to_owned());
            return Ok(json!({"id":id,"name":self.names.get(&id)}));
        }
        let id = q["id"].as_str().unwrap_or("");
        let t = self.peers.get(id).context("Hội thoại không khả dụng")?;
        let detail = &q["detail"];
        match op {
            "open" | "history" => {
                if op == "open" {
                    self.read(t).await?
                }
                return self
                    .history(
                        m.store(),
                        t,
                        q["before"].as_u64().unwrap_or(i64::MAX as u64),
                    )
                    .await;
            }
            "search" => {
                let query = q["text"].as_str().unwrap_or("").trim().to_string();
                ensure!(!query.is_empty(), "Thiếu từ khoá");
                return self.search(m.store(), t, &query).await;
            }
            "signalInviteLink" => {
                use presage::libsignal_service::groups_v2::{AccessRequired, GroupInviteLink};
                let Thread::Group(master_key) = t else {
                    return Ok(Value::Null);
                };
                let Some(group) = m.store().group(*master_key).await? else {
                    return Ok(Value::Null);
                };
                let ServiceId::Aci(me) = self.me else {
                    return Ok(Value::Null);
                };
                if !group.is_member(&me)
                    || m.store().is_group_left(*master_key).await?
                    || group.invite_link_password.is_empty()
                    || !matches!(
                        group.access_control.map(|a| a.add_from_invite_link),
                        Some(AccessRequired::Any | AccessRequired::Administrator)
                    )
                {
                    return Ok(Value::Null);
                }
                let link = GroupInviteLink {
                    master_key: *master_key,
                    password: group.invite_link_password,
                };
                return Ok(json!(link.to_url()));
            }
            "clearHistory" => {
                let mut store = m.store().clone();
                store.clear_thread(t).await?;
                sqlx::query("UPDATE sam_thread_state SET unread_override=0 WHERE id=?")
                    .bind(id)
                    .execute(&self.db)
                    .await?;
                self.summaries.remove(id);
                return Ok(json!(true));
            }
            "threadPin" | "threadArchive" | "threadMute" => {
                let col = match op {
                    "threadPin" => "pinned",
                    "threadArchive" => "archived",
                    _ => "muted",
                };
                let val = detail.as_bool().unwrap_or(true) as i32;
                let sql = match col {
                    "pinned" => {
                        "INSERT INTO sam_thread_state(id,pinned) VALUES(?,?) ON CONFLICT(id) DO UPDATE SET pinned=excluded.pinned"
                    }
                    "archived" => {
                        "INSERT INTO sam_thread_state(id,archived) VALUES(?,?) ON CONFLICT(id) DO UPDATE SET archived=excluded.archived"
                    }
                    _ => {
                        "INSERT INTO sam_thread_state(id,muted) VALUES(?,?) ON CONFLICT(id) DO UPDATE SET muted=excluded.muted"
                    }
                };
                sqlx::query(sql)
                    .bind(id)
                    .bind(val)
                    .execute(&self.db)
                    .await?;
            }
            "unread" => {
                sqlx::query(
                    "INSERT INTO sam_thread_state(id,unread_override) VALUES(?,1) ON CONFLICT(id) DO UPDATE SET unread_override=1",
                )
                .bind(id)
                .execute(&self.db)
                .await?;
            }
            "signalGroupMembers" => {
                let Thread::Group(mk) = t else {
                    return Ok(Value::Null);
                };
                let info = groups::members(m, &self.names, self.me, *mk).await?;
                for member in info["members"].as_array().into_iter().flatten() {
                    if let (Some(id), Some(name)) = (member["id"].as_str(), member["name"].as_str()) {
                        self.names.insert(id.to_owned(), name.to_owned());
                    }
                }
                return Ok(info);
            }
            "signalGroupRename" => {
                let Thread::Group(mk) = t else {
                    bail!("Chỉ áp dụng cho nhóm");
                };
                let title = detail["title"]
                    .as_str()
                    .or_else(|| q["text"].as_str())
                    .unwrap_or("");
                let new_title = groups::rename(m, *mk, title).await?;
                self.names.insert(id.to_owned(), new_title.clone());
                self.last_directory_sync = None;
                return Ok(json!(new_title));
            }
            "signalGroupAdd" => {
                let Thread::Group(mk) = t else {
                    bail!("Chỉ áp dụng cho nhóm");
                };
                let member_ids: Vec<String> = detail["members"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|v| v.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default();
                let count = groups::add_members(m, *mk, &member_ids).await?;
                self.last_directory_sync = None;
                return Ok(json!(count));
            }
            "signalGroupRemove" => {
                let Thread::Group(mk) = t else {
                    bail!("Chỉ áp dụng cho nhóm");
                };
                let target = detail["member"].as_str().unwrap_or("");
                groups::remove_member(m, *mk, target).await?;
                self.last_directory_sync = None;
                return Ok(json!(true));
            }
            "signalGroupLeave" => {
                let Thread::Group(mk) = t else {
                    bail!("Chỉ áp dụng cho nhóm");
                };
                groups::leave(m, *mk).await?;
                self.last_directory_sync = None;
                return Ok(json!(true));
            }
            _ => bail!("Lệnh Signal không hợp lệ"),
        }
        Ok(Value::Null)
    }
}

async fn avatar(mut m: Client, t: Thread) -> Result<Value> {
    let bytes = match t {
        Thread::Group(g) => {
            m.retrieve_group_avatar(GroupContextV2 {
                master_key: Some(g.to_vec()),
                ..Default::default()
            })
            .await?
        }
        Thread::Contact(s) => {
            let Some(k) = m.store().profile_key(&s).await? else {
                return Ok(Value::Null);
            };
            m.retrieve_profile_avatar_by_uuid(s.raw_uuid(), k).await?
        }
    };
    let Some(b) = bytes else {
        return Ok(Value::Null);
    };
    ensure!(b.len() <= 2 * 1024 * 1024);
    let mime = if b.starts_with(b"\x89PNG") {
        "png"
    } else if b.starts_with(b"RIFF") {
        "webp"
    } else {
        "jpeg"
    };
    Ok(json!(format!(
        "data:image/{mime};base64,{}",
        STANDARD.encode(b)
    )))
}
async fn link(store: SqliteStore) -> Result<Client> {
    let (tx, rx) = oneshot::channel();
    let provision =
        Manager::link_secondary_device(store, SignalServers::Production, "Sam-AIO".into(), tx);
    let (result, _) = tokio::join!(provision, async {
        if let Ok(mut url) = rx.await {
            url.query_pairs_mut().append_pair("capabilities", "backup5");
            emit("qr", json!({"state":"waiting","uri":url.as_str()}));
        }
    });
    Ok(result?)
}
fn reply(q: &Value, data: Value) {
    if !q["seq"].is_null() {
        emit("reply", json!({"seq":q["seq"],"data":data}));
    }
}
fn fail(q: &Value, error: &str) {
    if !q["seq"].is_null() {
        emit("reply", json!({"seq":q["seq"],"error":error}));
    }
}
fn receive_events(
    mut stream: futures::stream::LocalBoxStream<'static, Received>,
) -> tokio::sync::mpsc::Receiver<Received> {
    let (tx, rx) = tokio::sync::mpsc::channel(1);
    // Presage can hold a SQLite write transaction between stream polls.
    // Keep polling it while the command loop waits for that write lock.
    tokio::task::spawn_local(async move {
        loop {
            tokio::select! {
                biased;
                _ = tx.closed() => break,
                item = stream.next() => {
                    let Some(item) = item else { break };
                    if tx.send(item).await.is_err() {
                        break;
                    }
                }
            }
        }
    });
    rx
}

/// Next event from the live socket; waits forever while reconnecting.
async fn next_item(s: &mut Option<tokio::sync::mpsc::Receiver<Received>>) -> Option<Received> {
    match s {
        Some(s) => s.recv().await,
        None => std::future::pending().await,
    }
}
async fn database(path: &Path, password: &str) -> Result<(SqliteStore, SqlitePool)> {
    use sqlx::sqlite::{SqliteJournalMode, SqliteSynchronous};
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .busy_timeout(Duration::from_secs(30))
        .pragma("key", format!("'{password}'"));
    // Match Signal Desktop: trust identity changes instead of silently failing sends/receives.
    let store = SqliteStore::open_with_options(options.clone(), OnNewIdentity::Trust).await?;
    let db = SqlitePoolOptions::new()
        .max_connections(2)
        .connect_with(options)
        .await?;
    let cipher: String = sqlx::query_scalar("PRAGMA cipher_version")
        .fetch_one(&db)
        .await?;
    ensure!(!cipher.is_empty());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS sam_read(thread_id INTEGER PRIMARY KEY, ts INTEGER NOT NULL)",
    )
    .execute(&db)
    .await?;
    // Presage saves incoming and sent messages before returning them. Index both
    // atomically so a restart cannot lose pending expiration work.
    sqlx::raw_sql(
        "
        CREATE TABLE IF NOT EXISTS sam_contacts(id TEXT PRIMARY KEY,name TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS sam_names(id TEXT PRIMARY KEY,name TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS sam_thread_state(id TEXT PRIMARY KEY,pinned INTEGER NOT NULL DEFAULT 0,archived INTEGER NOT NULL DEFAULT 0,muted INTEGER NOT NULL DEFAULT 0,unread_override INTEGER NOT NULL DEFAULT 0);
        CREATE TABLE IF NOT EXISTS sam_receipts(thread_id TEXT NOT NULL,ts INTEGER NOT NULL,status INTEGER NOT NULL,PRIMARY KEY(thread_id,ts));
        CREATE TABLE IF NOT EXISTS sam_transfer_hash(
            id BLOB, hash BLOB NOT NULL, thread_id INTEGER, ts INTEGER,
            PRIMARY KEY(id,thread_id,ts),
            FOREIGN KEY(thread_id,ts) REFERENCES thread_messages(thread_id,ts) ON DELETE CASCADE
        );
        CREATE TABLE IF NOT EXISTS sam_expiry(
            thread_id INTEGER, ts INTEGER, deadline INTEGER,
            PRIMARY KEY(thread_id, ts),
            FOREIGN KEY(thread_id, ts) REFERENCES thread_messages(thread_id, ts) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS sam_deadline ON sam_expiry(deadline);
        CREATE TRIGGER IF NOT EXISTS sam_schedule AFTER INSERT ON thread_messages
        BEGIN INSERT OR REPLACE INTO sam_expiry VALUES(NEW.thread_id,NEW.ts,NULL); END;
    ",
    )
    .execute(&db)
    .await?;
    // Backfill only protobuf SyncMessage (field 2) and EditMessage (field 11)
    // candidates once. Use the same bounded work queue as future inserts.
    if sqlx::query_scalar::<_, i64>(
        "SELECT count(*) FROM sqlite_master WHERE type='table' AND name='sam_edits'",
    )
    .fetch_one(&db)
    .await?
        == 0
    {
        let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
        sqlx::raw_sql("
            CREATE TABLE sam_edits(thread_id INTEGER,ts INTEGER,target INTEGER NOT NULL,
              PRIMARY KEY(thread_id,ts),
              FOREIGN KEY(thread_id,ts) REFERENCES thread_messages(thread_id,ts) ON DELETE CASCADE);
            CREATE INDEX sam_edit_target ON sam_edits(thread_id,target,ts);
            INSERT OR IGNORE INTO sam_expiry(thread_id,ts)
              SELECT thread_id,ts FROM thread_messages WHERE substr(content_body,1,1) IN (x'12',x'5A');
        ").execute(&mut *tx).await?;
        tx.commit().await?;
    }
    purge(&db).await?;
    Ok((store, db))
}

async fn index_pending(db: &SqlitePool) -> Result<()> {
    loop {
        use presage::proto::{Content, content::Content as Body};
        use prost::Message;
        let pending: Vec<(i64, i64, Vec<u8>)> = sqlx::query_as(
            "SELECT thread_id,ts,content_body FROM sam_expiry
             JOIN thread_messages USING(thread_id,ts) WHERE deadline IS NULL LIMIT 64",
        )
        .fetch_all(db)
        .await?;
        if pending.is_empty() {
            return Ok(());
        }
        let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
        for (thread, ts, bytes) in pending {
            let (data, edit) = match Content::decode(bytes.as_slice())?.content {
                Some(Body::DataMessage(d)) => (Some(d), None),
                Some(Body::EditMessage(e)) => (None, Some(e)),
                Some(Body::SyncMessage(s)) => match s.content {
                    Some(SyncContent::Sent(sent)) => (sent.message, sent.edit_message),
                    _ => (None, None),
                },
                _ => (None, None),
            };
            let mut start = ts;
            let mut timer = data.and_then(|d| d.expire_timer).unwrap_or_default();
            if let Some(EditMessage {
                target_sent_timestamp: Some(target),
                data_message: Some(d),
            }) = edit
                && target < ts as u64
                && d.body.as_ref().is_some_and(|s| !s.trim().is_empty())
            {
                start = target as i64;
                timer = d.expire_timer.unwrap_or_default();
                sqlx::query("INSERT OR REPLACE INTO sam_edits(thread_id,ts,target) VALUES(?,?,?)")
                    .bind(thread)
                    .bind(ts)
                    .bind(start)
                    .execute(&mut *tx)
                    .await?;
            }
            if timer > 0 {
                let deadline = start.saturating_add(i64::from(timer) * 1000);
                sqlx::query(
                    "UPDATE sam_expiry SET deadline=? WHERE thread_id=? AND ts=? AND deadline IS NULL",
                )
                .bind(deadline)
                .bind(thread)
                .bind(ts)
                .execute(&mut *tx)
                .await?;
            } else {
                sqlx::query(
                    "DELETE FROM sam_expiry WHERE thread_id=? AND ts=? AND deadline IS NULL",
                )
                .bind(thread)
                .bind(ts)
                .execute(&mut *tx)
                .await?;
            }
        }
        tx.commit().await?;
    }
}

async fn purge(db: &SqlitePool) -> Result<bool> {
    index_pending(db).await?;
    // A linked device may omit the timer on the revision. Expire it with its original.
    Ok(sqlx::query(
        "WITH expired AS (SELECT thread_id,ts FROM sam_expiry WHERE deadline<=?)
         DELETE FROM thread_messages WHERE (thread_id,ts) IN (
            SELECT thread_id,ts FROM expired
            UNION ALL SELECT e.thread_id,e.ts FROM sam_edits e JOIN expired x
              ON e.thread_id=x.thread_id AND e.target=x.ts
         )",
    )
    .bind(now() as i64)
    .execute(db)
    .await?
    .rows_affected()
        > 0)
}

async fn run() -> Result<()> {
    let dir = PathBuf::from(std::env::args_os().nth(1).context("Missing profile")?);
    std::fs::create_dir_all(&dir)?;
    let path = dir.join("signal.db");
    let mut stdin = BufReader::new(tokio::io::stdin());
    let mut secret = [0; 32];
    stdin.read_exact(&mut secret).await?;
    let password = std::str::from_utf8(&secret)?;
    ensure!(
        password
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/'))
    );
    let mut lines = stdin.lines();
    let (store, db) = database(&path, password)
        .await
        .context(UserMsg(DB_FAILED.into()))?;
    let mut client = if store.is_registered().await {
        Manager::load_registered(store.clone())
            .await
            .context(UserMsg(SESSION_FAILED.into()))?
    } else {
        emit("signedOut", Value::Null);
        loop {
            let Some(line) = lines.next_line().await? else {
                return Ok(());
            };
            let Ok(q) = serde_json::from_str::<Value>(&line) else {
                diag!("ignored malformed command");
                continue;
            };
            if q["op"] != "signin" {
                emit(
                    "reply",
                    json!({"seq":q["seq"],"error":"Cần liên kết Signal"}),
                );
                continue;
            }
            reply(&q, Value::Null);
            match tokio::time::timeout(Duration::from_secs(180), link(store.clone())).await {
                Ok(Ok(c)) => break c,
                _ if store.is_registered().await => {
                    break Manager::load_registered(store.clone())
                        .await
                        .context(UserMsg(SESSION_FAILED.into()))?;
                }
                Ok(Err(e)) => {
                    diag!("link failed: {}", upload::diagnostic(&e));
                    emit("qr", json!({"state":"error"}))
                }
                Err(_) => emit("qr", json!({"state":"expired"})),
            }
        }
    };
    let mut status = None;
    if let Some(key) = client.registration_data().ephemeral_backup_key() {
        emit("qr", json!({"state":"transferring"}));
        status = Some(
            match tokio::time::timeout(
                Duration::from_secs(600),
                transfer::receive(&client, &db, key),
            )
            .await
            {
                Ok(Ok(n)) => format!("Đã nhập {n} tin nhắn Signal."),
                r => {
                    match r {
                        Ok(Err(e)) => diag!("history transfer failed: {}", upload::diagnostic(&e)),
                        _ => diag!("history transfer timed out"),
                    }
                    "Không nhận được lịch sử Signal. Hãy giữ điện thoại kết nối và chọn chuyển lịch sử khi liên kết profile mới.".into()
                }
            },
        );
    }
    let me = client.registration_data().service_ids.aci().into();
    let mut inbox = Inbox {
        db,
        peers: HashMap::new(),
        names: HashMap::new(),
        summaries: HashMap::new(),
        last_directory_sync: None,
        me,
    };
    // Preview downloads share a small pool; explicit saves bypass it.
    let slots = std::sync::Arc::new(tokio::sync::Semaphore::new(3));
    // Network commands run one at a time, in order, beside the receive loop.
    let (out_tx, mut out_rx) =
        tokio::sync::mpsc::unbounded_channel::<(Thread, Value, tokio::time::Instant)>();
    let (local_call_tx,mut local_call_rx)=tokio::sync::mpsc::unbounded_channel();
    let group_ai = group_ai::Shared::default();
    group_ai.borrow_mut().pause(true);
    vietnamese::init(&dir);
    let auto_marker = dir.join("samunc-last-auto");
    if let Some(ts) = std::fs::read_to_string(&auto_marker).ok().and_then(|v|v.trim().parse().ok()) {
        samunc::mark_auto(ts);
    }
    let bot = samunc::Shared::default();
    let control_switch=samunc_switch::Control::open(&dir);
    {
        let control_switch=control_switch.clone();
        let group_ai = group_ai.clone();
        let bot = bot.clone();
        let mut m = client.clone();
        tokio::task::spawn_local(async move {
            while let Some((t, mut q, queued)) = out_rx.recv().await {
                if q["samunc"].is_number() || q["groupRevision"].is_number() {
                    samunc::prepare_sticker(&m,&t,&mut q).await;
                }
                if let (Some(ts),Some(rev))=(q["scanTs"].as_u64(),q["samunc"].as_u64())
                    && !samunc::still_current(m.store(),&t,ts,(q["priority"]==true).then_some(me)).await.unwrap_or(false) {
                    if let Some(dm)=bot.borrow_mut().get(&t) {dm.skip(rev,"Hội thoại đã thay đổi · dừng lượt cũ");}
                    continue;
                }
                if q["groupRevision"].is_number() {
                    if !group_ai.borrow_mut().take(&t, &q, queued.elapsed()) { continue; }
                    let ts=now();
                    q["detail"]["ts"]=json!(ts);
                    group_ai.borrow_mut().mark_generated(&t,me,ts);
                }
                if q["priority"]==true && q["samunc"].is_number() { q["detail"]["ts"]=json!(now()); }
                let manual = q["op"]=="send" && q["samunc"].is_null() && q["groupRevision"].is_null();
                let op = q["op"].as_str().unwrap_or("");
                if let Some(rev) = q["samunc"].as_u64() {
                    let mut chats = bot.borrow_mut();
                    let Some(dm) = chats.get(&t) else { continue };
                    if q["text"].is_null() {
                        dm.skip(rev, q["status"].as_str().unwrap_or_default());
                        continue;
                    }
                    if !dm.take_send(&t, rev, queued.elapsed()) { continue; }
                    if q["priority"]==true && let Some(ts)=q["detail"]["ts"].as_u64() {
                        samunc::mark_auto(ts);
                        if std::fs::write(&auto_marker,ts.to_string()).is_err() {
                            diag!("samunc priority: cannot persist send timestamp");
                        }
                    }
                }
                // A typing hint stuck behind an upload is stale; drop it.
                if op == "typing" && queued.elapsed() > Duration::from_secs(4) {
                    continue;
                }
                let sending = matches!(op, "send" | "file");
                let activity = std::sync::Arc::new(tokio::sync::Notify::new());
                let job = async {
                    if sending {
                        outbound(&mut m, &t, &q, activity.clone()).await
                    } else {
                        control(&mut m, me, &t, &q).await
                    }
                };
                let res = upload::while_active(op_limit(op), &activity, job).await;
                if q["groupRevision"].is_number() {
                    group_ai.borrow().result(&t, matches!(&res, Ok(Ok(()))));
                }
                if q["samunc"].is_number() && let Some(dm) = bot.borrow_mut().get(&t) {
                    dm.status(if matches!(&res, Ok(Ok(()))) && op=="signalSendSticker" { "Đã gửi sticker" } else if matches!(&res, Ok(Ok(()))) { "Đã trả lời" } else { "Chưa xác nhận gửi" });
                }
                if !matches!(op, "typing" | "receipt") {
                    match &res {
                        Ok(Err(e)) => diag!("{op} failed: {}", upload::diagnostic(e)),
                        Err(_) => diag!("{op} timed out"),
                        Ok(Ok(())) => {}
                    }
                }
                match res {
                    Ok(Ok(())) => {
                        if manual && let Some(ts)=q["detail"]["ts"].as_u64() {
                            vietnamese::manual(ts);
                        }
                        if let Some(cmd)=control_switch.local(&t,&q){
                            control_switch.apply(cmd,&bot,&group_ai);
                        } else if let Some(ts) = group_ai.borrow().local_call(&t,&q) {
                            let _ = local_call_tx.send((t.clone(),ts));
                        }
                        reply(&q, Value::Null);
                        if !matches!(op, "typing" | "receipt") {
                            emit("changed", Value::Null);
                        }
                    }
                    Ok(Err(e)) if !sending || user_text(&e, "") != UNCONFIRMED => {
                        let fallback = match op {
                            "edit" => {
                                "Signal chưa lưu được bản sửa. Kiểm tra kết nối và xem tin gốc còn có thể sửa không."
                            }
                            "send" | "file" => {
                                "Không gửi được Signal. Kiểm tra kết nối rồi thử lại."
                            }
                            _ => {
                                "Không thực hiện được thao tác Signal. Kiểm tra kết nối và thử lại."
                            }
                        };
                        fail(&q, &user_text(&e, fallback));
                    }
                    _ if sending => emit(
                        "reply",
                        json!({"seq":q["seq"],"error":UNCONFIRMED,"unconfirmed":true}),
                    ),
                    _ => fail(&q, "Signal phản hồi chậm. Kiểm tra mạng rồi thử lại."),
                }
            }
        });
    }
    // Reconnects and keep-alive pings run in the background and report back.
    let (stream_tx, mut stream_rx) = tokio::sync::mpsc::unbounded_channel::<
        Option<futures::stream::LocalBoxStream<'static, Received>>,
    >();
    let (ping_tx, mut ping_rx) = tokio::sync::mpsc::unbounded_channel::<bool>();
    let mut unlinked = false;
    let mut reconnect_now = false;
    let mut stream =
        match tokio::time::timeout(Duration::from_secs(20), client.receive_messages()).await {
            Ok(Ok(s)) => Some(receive_events(s.boxed_local())),
            Ok(Err(e)) if is_unlinked_error(&format!("{e:?}")) => {
                diag!("connect rejected: checking device link");
                if matches!(
                    tokio::time::timeout(Duration::from_secs(8), client.whoami()).await,
                    Ok(Err(w)) if is_unlinked_error(&format!("{w:?}"))
                ) {
                    diag!("device is unlinked");
                    unlinked = true;
                } else {
                    reconnect_now = true;
                }
                None
            }
            res => {
                match res {
                    Ok(Err(e)) => diag!("connect failed: {}", upload::diagnostic(&e.into())),
                    _ => diag!("connect timed out"),
                }
                reconnect_now = true;
                None
            }
        };
    // SQLite can wait for a writer for up to busy_timeout. Keep that wait
    // outside the receive loop and coalesce pending cache invalidations.
    let (expired_tx, mut expired_rx) = tokio::sync::mpsc::channel(1);
    let expiry_db = inbox.db.clone();
    tokio::task::spawn_local(async move {
        let mut expiry = tokio::time::interval(Duration::from_secs(5));
        expiry.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            expiry.tick().await;
            match purge(&expiry_db).await {
                Ok(true) => {
                    let _ = expired_tx.try_send(());
                }
                Ok(false) => {}
                Err(e) => diag!("purge failed: {}", upload::diagnostic(&e)),
            }
        }
    });
    // Coalesce bursts during initial backlog sync (75ms, matching Signal Desktop's MessageReceiver batcher).
    let mut flush = tokio::time::interval(Duration::from_millis(75));
    flush.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut priority_tick = tokio::time::interval(Duration::from_secs(2));
    priority_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut watched = None;
    let mut health = tokio::time::interval(Duration::from_secs(15));
    health.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut last_wall = SystemTime::now();
    let mut last_mono = tokio::time::Instant::now();
    let mut last_activity = tokio::time::Instant::now();
    let mut missed_pings = 0u8;
    let mut pinging = false;
    let mut reconnecting = false;
    let mut reset_cooldown: HashMap<ServiceId, tokio::time::Instant> = HashMap::new();
    let mut dirty = false;
    let mut synced = false;
    emit("ready", Value::Null);
    let priority_file = dir.join("samunc-priority");
    let saved_priority = std::fs::read_to_string(&priority_file).ok()
        .filter(|id| id.strip_prefix("group-").is_some_and(|h| h.len()==64 && h.bytes().all(|v| v.is_ascii_hexdigit())));
    bot.borrow_mut().select_priority(saved_priority);
    // Consume a profile-scoped, one-launch request. Never resume automatically after exit.
    let once = dir.join("samunc-all.once");
    if let Ok(request) = std::fs::read_to_string(&once)
        && std::fs::remove_file(&once).is_ok()
        && !unlinked && request.trim().parse::<u64>().is_ok_and(|ts| now().abs_diff(ts) < 60_000)
    {
        control_switch.ui(true, &bot, &group_ai);
    }
    if unlinked {
        emit("warning", json!(UNLINKED_WARN));
        emit("signalHistory", json!(UNLINKED_BAR));
    } else if let Some(message) = status {
        emit("signalHistory", json!(message));
    }
    loop {
        if std::mem::take(&mut reconnect_now) && !reconnecting && !unlinked {
            bot.borrow_mut().cancel();
            group_ai.borrow_mut().cancel_all();
            // Drop the dead socket, open a fresh one off the loop so commands keep flowing.
            stream = None;
            reconnecting = true;
            missed_pings = 0;
            emit("signalHistory", json!("Đang kết nối lại Signal…"));
            let mut c = client.clone();
            let tx = stream_tx.clone();
            tokio::task::spawn_local(async move {
                let mut wait = 1u64;
                loop {
                    match tokio::time::timeout(Duration::from_secs(20), c.receive_messages()).await
                    {
                        Ok(Ok(s)) => {
                            let _ = tx.send(Some(s.boxed_local()));
                            return;
                        }
                        Ok(Err(e)) if is_unlinked_error(&format!("{e:?}")) => {
                            diag!("reconnect rejected: checking device link");
                            if matches!(
                                tokio::time::timeout(Duration::from_secs(8), c.whoami()).await,
                                Ok(Err(w)) if is_unlinked_error(&format!("{w:?}"))
                            ) {
                                diag!("device is unlinked");
                                let _ = tx.send(None);
                                return;
                            }
                        }
                        Ok(Err(e)) => diag!("reconnect failed: {}", upload::diagnostic(&e.into())),
                        Err(_) => diag!("reconnect timed out"),
                    }
                    tokio::time::sleep(Duration::from_secs(wait)).await;
                    wait = (wait * 2).min(15);
                }
            });
        }
        if synced && !unlinked && !reconnecting && bot.borrow_mut().scan_due() {
            let priority = bot.borrow().priority().map(str::to_owned);
            let scan = if let Some(id) = priority {
                diag!("samunc priority: scan");
                async {
                    inbox.list(client.store()).await?;
                    let t = inbox.peers.get(&id).context("Missing priority group")?.clone();
                    samunc::history_for(&inbox,client.store(),t,true).await
                }.await
            } else {samunc::first_chat(&mut inbox,client.store()).await};
            match scan {
                Ok(Some(scan)) => {
                    let t = scan.thread.clone();
                    let ts = scan.ts;
                    if bot.borrow_mut().resume(scan,out_tx.clone()) {
                        diag!("samunc dm: first chat queued");
                        if inbox.read(&t).await.is_ok() {
                            dirty = true;
                            let _ = out_tx.send((t,json!({"op":"receipt","detail":{"ts":ts}}),tokio::time::Instant::now()));
                        }
                    }
                }
                Ok(None) => diag!("samunc dm: no pending first chat"),
                Err(_) => samunc::scan_status("Không đọc được lịch sử chat"),
            }
        }
        tokio::select! {
        Some((t,ts))=local_call_rx.recv()=>{
            match client.store().message(&t,ts).await {
                Ok(Some(c)) if c.metadata.sender==me || matches!(c.body,ContentBody::SynchronizeMessage(_))=>{
                    group_ai.borrow_mut().incoming(&c,&inbox);
                }
                _=>diag!("SamUNC: local message not found after send"),
            }
        },
        Some(res)=stream_rx.recv()=>{
            reconnecting = false;
            match res {
                Some(s) => {
                    stream = Some(receive_events(s));
                    synced = false;
                    dirty = true;
                    last_activity = tokio::time::Instant::now();
                    emit("signalHistory", json!(""));
                }
                None => {
                    stream = None;
                    unlinked = true;
                    emit("warning", json!(UNLINKED_WARN));
                    emit("signalHistory", json!(UNLINKED_BAR));
                }
            }
        },
        Some(ok)=ping_rx.recv()=>{
            pinging = false;
            if ok {
                missed_pings = 0;
                last_activity = tokio::time::Instant::now();
            } else {
                missed_pings += 1;
                reconnect_now = missed_pings >= 2;
                if reconnect_now {
                    diag!("keep-alive failed twice, reconnecting");
                }
            }
        },
        Some(())=expired_rx.recv()=>{
            inbox.summaries.clear();
            emit("expiredMessages",Value::Null);
        },
        _=flush.tick()=>{
            if std::mem::take(&mut dirty) {emit("changed",Value::Null);}
            group_ai.borrow_mut().tick(&inbox,client.store(),&out_tx);
        },
        _=priority_tick.tick(), if synced && !unlinked && !reconnecting=>{
            let id=bot.borrow().priority().map(str::to_owned);
            if let Some(Thread::Group(g))=id.as_ref().and_then(|k|inbox.peers.get(k)).cloned() {
                if let Ok(ts)=samunc::latest_incoming(&inbox,&g).await
                    && watched.is_none_or(|(old,last)|old!=g || ts>last) {
                    let t=Thread::Group(g);
                    if let Ok(scan)=samunc::history_for(&inbox,client.store(),t.clone(),true).await {
                        watched=Some((g,ts));
                        if let Some(scan)=scan && bot.borrow_mut().resume(scan,out_tx.clone()) {
                            diag!("samunc priority: recovered pending message");
                            if inbox.read(&t).await.is_ok(){dirty=true;}
                        }
                    }
                }
            } else {watched=None;}
        },
        _=health.tick()=>{
            let wall = SystemTime::now();
            let woke = slept(wall.duration_since(last_wall).unwrap_or_default(), last_mono.elapsed());
            last_wall = wall;
            last_mono = tokio::time::Instant::now();
            if unlinked {
                // Keep local history readable without hammering Signal with dead credentials.
            } else if woke {
                diag!("woke from sleep, reconnecting");
                reconnect_now = true;
            } else if !pinging && !reconnecting && last_activity.elapsed() >= Duration::from_secs(30) {
                pinging = true;
                let c = client.clone();
                let tx = ping_tx.clone();
                tokio::task::spawn_local(async move {
                    let ok = tokio::time::timeout(Duration::from_secs(8), c.whoami()).await.is_ok_and(|r| r.is_ok());
                    let _ = tx.send(ok);
                });
            }
        },
        item=next_item(&mut stream)=>match item{
        Some(Received::Content(c))=>{
            last_activity = tokio::time::Instant::now();
            if let Some(cmd)=control_switch.linked(&c,me) {
                control_switch.apply(cmd,&bot,&group_ai);
                if synced {emit("changed",Value::Null);} else {dirty=true;}
                continue;
            }
            if synced {
                group_ai.borrow_mut().incoming(&c, &inbox);
            }
            let priority = bot.borrow().priority_event(&c,me).filter(|_|synced);
            let reply = if let Some(t) = priority {
                match samunc::history_for(&inbox,client.store(),t.clone(),true).await {
                    Ok(Some(scan)) if scan.ts == row_time(&c) => {
                        if bot.borrow_mut().resume(scan,out_tx.clone()) {
                            diag!("samunc priority: new message queued");
                            if inbox.read(&t).await.is_ok() {dirty=true;}
                        }
                    }
                    Err(_) => samunc::scan_status("Không đọc được lịch sử nhóm ưu tiên"),
                    _ => ()
                }
                false
            } else if synced && bot.borrow().live_dm(&c,me) {
                match samunc::chat_history(&inbox,client.store(),Thread::Contact(c.metadata.sender)).await {
                    Ok(Some(scan)) if scan.ts == row_time(&c) => bot.borrow_mut().resume(scan,out_tx.clone()),
                    Err(_) => bot.borrow_mut().incoming(&c,me,out_tx.clone()),
                    _ => false,
                }
            } else if synced && bot.borrow().standalone_sticker(&c,me) {
                match samunc::chat_history(&inbox,client.store(),Thread::Contact(c.metadata.sender)).await {
                    Ok(Some(scan)) if scan.ts == row_time(&c) => bot.borrow_mut().resume(scan,out_tx.clone()),
                    Err(_) => {samunc::scan_status("Không đọc được lịch sử chat");false}
                    _ => false,
                }
            } else {
                synced && bot.borrow_mut().incoming(&c, me, out_tx.clone())
            };
            if reply {
                let t = Thread::Contact(c.metadata.sender);
                if inbox.read(&t).await.is_ok() {
                    let _ = out_tx.send((t,json!({"op":"receipt","detail":{"ts":row_time(&c)}}),tokio::time::Instant::now()));
                }
            }
            match &c.body {
                // Typing and delivery receipts change nothing in the list or history.
                ContentBody::TypingMessage(tm)=>if tm.group_id.is_none() {
                    let active=tm.action==Some(typing_message::Action::Started as i32);
                    emit("typing",json!({"id":c.metadata.sender.service_id_string(),"active":active}));
                },
                ContentBody::ReceiptMessage(rm)=>{
                    let status = match rm.r#type() {
                        receipt_message::Type::Delivery => 1,
                        receipt_message::Type::Read | receipt_message::Type::Viewed => 2,
                    };
                    let tid = c.metadata.sender.service_id_string();
                    let mut updated = false;
                    for &ts in &rm.timestamp {
                        if sqlx::query(
                            "INSERT INTO sam_receipts(thread_id,ts,status) VALUES(?,?,?) ON CONFLICT(thread_id,ts) DO UPDATE SET status=MAX(status,excluded.status)",
                        )
                        .bind(&tid)
                        .bind(ts as i64)
                        .bind(status)
                        .execute(&inbox.db)
                        .await
                        .is_ok()
                        {
                            updated = true;
                        }
                    }
                    if updated {
                        if synced { emit("changed", Value::Null); } else { dirty = true; }
                    }
                },
                _=>if synced { emit("changed", Value::Null); } else { dirty = true; },
            }
        },
        Some(Received::QueueEmpty)=>{
            last_activity = tokio::time::Instant::now();
            synced = true;
            bot.borrow_mut().synced();
            dirty = false;
            emit("changed", Value::Null);
        },
        Some(Received::DecryptionError(sender))=>{
            // Match Signal Desktop: quietly archive the stale session and send a NullMessage
            // reset (rate-limited per ACI) instead of flashing a global error banner.
            if matches!(sender, ServiceId::Aci(_))
                && reset_cooldown
                    .get(&sender)
                    .is_none_or(|t| t.elapsed() >= Duration::from_secs(300))
            {
                reset_cooldown.insert(sender, tokio::time::Instant::now());
                let mut m = client.clone();
                tokio::task::spawn_local(async move {
                    let _ = tokio::time::timeout(
                        Duration::from_secs(15),
                        m.send_session_reset(&sender, now()),
                    )
                    .await;
                });
            }
        },
        None=>{
            diag!("message stream closed, reconnecting");
            stream = None;
            reconnect_now = true;
        }
        },
        line=lines.next_line()=>{
        let Some(line)=line? else{return Ok(())};
        let Ok(q)=serde_json::from_str::<Value>(&line) else{
            diag!("ignored malformed command");
            continue;
        };
        let thread=inbox.peers.get(q["id"].as_str().unwrap_or("")).cloned();
        let op=q["op"].as_str().unwrap_or("");
        if op=="samuncSet" && q["input"].is_object() {
            let Some(Thread::Group(g))=thread else { fail(&q,"Không tìm thấy nhóm Signal."); continue; };
            if unlinked && q["input"]["mode"]!="off" { fail(&q,"Signal chưa liên kết."); continue; }
            let id=key(&Thread::Group(g));
            if q["input"]["mode"]=="priority" {
                if std::fs::write(&priority_file,&id).is_err(){fail(&q,"Không lưu được nhóm ưu tiên.");continue;}
                let _=group_ai.borrow_mut().set(g,&json!({"mode":"off"}));
                bot.borrow_mut().select_priority(Some(id));
                reply(&q,Value::Null);
                continue;
            }
            if std::fs::read_to_string(&priority_file).ok().as_deref()==Some(&id) {
                if std::fs::remove_file(&priority_file).is_err(){fail(&q,"Không bỏ được ưu tiên.");continue;}
                bot.borrow_mut().select_priority(None);
            }
            match group_ai.borrow_mut().set(g,&q["input"]) {
                Ok(())=>reply(&q,Value::Null),
                Err(e)=>fail(&q,&e.to_string()),
            }
            continue;
        }
        if let Some(Thread::Group(g))=&thread {
            if op=="signalGroupLeave" {
                if std::fs::read_to_string(&priority_file).ok().as_deref()==Some(&key(&Thread::Group(*g))) {
                    let _=std::fs::remove_file(&priority_file);
                    bot.borrow_mut().select_priority(None);
                }
                let _=group_ai.borrow_mut().set(*g,&json!({"mode":"off"}));
            } else if op=="send" || (op=="typing" && typing_started(&q)) {
                group_ai.borrow_mut().manual(g,me);
            } else if matches!(op,"file"|"signalSendSticker"|"signalVoice"|"signalPollCreate") {
                group_ai.borrow_mut().cancel(g);
            }
        }
        if op=="samuncSet" {
            let on = q["input"] == "all";
            if !on && q["input"] != false { fail(&q,"Chọn chế độ tất cả chat riêng."); continue; }
            if on && unlinked { fail(&q,"Signal chưa liên kết."); continue; }
            control_switch.ui(on,&bot,&group_ai);
            reply(&q,Value::Null);
            continue;
        }
        if (matches!(op,"send"|"file"|"signalSendSticker"|"signalVoice") || (op=="typing" && typing_started(&q)))
            && let Some(t) = &thread && let Some(dm) = bot.borrow_mut().get(t) {
            dm.cancel();
            dm.status("Anh đang trả lời");
        }
        if op=="read" {
            // Mark read locally now; the receipt goes out on the queue.
            match thread {
                Some(t) if inbox.read(&t).await.is_ok() => {
                    reply(&q, Value::Null);
                    let _ = out_tx.send((t, json!({"op":"receipt","detail":q["detail"]}), tokio::time::Instant::now()));
                }
                _ => fail(&q, "Không thực hiện được thao tác Signal. Kiểm tra kết nối và thử lại."),
            }
            continue;
        }
        if QUEUED.contains(&op) {
            match thread {
                Some(t) => {
                    let mut q = q;
                    control_switch.before_queue(&t, &mut q, &bot, &group_ai);
                    let _ = out_tx.send((t, q, tokio::time::Instant::now()));
                }
                None => fail(&q, "Hội thoại chưa sẵn sàng. Mở lại hội thoại rồi thử lại."),
            }
            continue;
        }
        if q["op"]=="signalMedia" || q["op"]=="save" {
            let m=client.clone();
            let db=inbox.db.clone();
            let slots=slots.clone();
            let save=q["op"]=="save";
            tokio::task::spawn_local(async move{
                let _permit=if save {None} else {slots.acquire_owned().await.ok()};
                let limit=Duration::from_secs(if save {900} else {120});
                let result=match thread {
                    Some(t)=>tokio::time::timeout(limit,media::download(m,&db,t,&q)).await.ok(),
                    None=>None,
                };
                match result {
                    Some(Ok(meta))=>reply(&q,meta),
                    _=>emit("reply",json!({"seq":q["seq"],"error":"Không tải được tệp Signal. Kiểm tra mạng rồi thử lại."})),
                }
            });
            continue;
        }
        if q["op"]=="signalStickerImg" {
            let m=client.clone();
            tokio::task::spawn_local(async move{
                let res = async {
                    let pack_id = hex::decode(q["detail"]["packId"].as_str().unwrap_or(""))?;
                    let pack_key = hex::decode(q["detail"]["packKey"].as_str().unwrap_or(""))?;
                    let sid = q["detail"]["stickerId"].as_u64().context("stickerId")? as u32;
                    let bytes = tokio::time::timeout(Duration::from_secs(15), m.download_sticker(&pack_id, &pack_key, sid)).await??;
                    let mime = if bytes.starts_with(b"\x89PNG") { "png" } else { "webp" };
                    Ok::<_, anyhow::Error>(json!(format!("data:image/{mime};base64,{}", STANDARD.encode(bytes))))
                }.await;
                match res {
                    Ok(v) => reply(&q, v),
                    Err(_) => reply(&q, Value::Null),
                }
            });
            continue;
        }
        if q["op"]=="avatar"{
        let m=client.clone();
        let Some(t)=inbox.peers.get(q["id"].as_str().unwrap_or("")).cloned() else{reply(&q,Value::Null);continue};
        tokio::task::spawn_local(async move{
        let data=tokio::time::timeout(Duration::from_secs(10),avatar(m,t)).await.ok().and_then(Result::ok).unwrap_or(Value::Null);
        reply(&q,data)
        });
        continue;
        }
        if q["op"]=="logout"{
        use presage::store::Store;
        drop(stream);
        let remote=tokio::time::timeout(Duration::from_secs(12),client.unlink_self()).await;
        inbox.db.close().await;
        store.close().await?;
        for suffix in ["","-wal","-shm"]{
        let f=dir.join(format!("signal.db{suffix}"));
        if f.exists(){std::fs::remove_file(f)?;}
        }
        reply(&q,Value::Null);
        emit("relink",if matches!(remote,Ok(Ok(()))){json!("Liên kết lại Signal bằng mã QR")}else{json!("Đã đăng xuất cục bộ. Hãy gỡ Sam-AIO trong Thiết bị đã liên kết trên điện thoại.")});
        return Ok(())
        }
        let res=tokio::time::timeout(Duration::from_secs(30), inbox.request(&mut client,&q)).await;
        match &res{
        Ok(Err(e))=>diag!("{} failed: {}",q["op"], upload::diagnostic(e)),
        Err(_)=>diag!("{} timed out",q["op"]),
        Ok(Ok(_))=>{}
        }
        match res{
        Ok(Ok(data))=>reply(&q,data),
        Ok(Err(_)) if q["op"]=="newPeer"=>fail(&q,"Không tra được Signal. Kiểm tra tên đầy đủ có đuôi số hoặc số điện thoại quốc tế."),
        _=>fail(&q,"Không thực hiện được thao tác Signal. Kiểm tra kết nối và thử lại."),
        }
        }
        }
    }
}
/// Startup stages tag their errors with a [`UserMsg`]; anything else gets the generic text.
fn failure_text(e: &anyhow::Error) -> String {
    e.downcast_ref::<UserMsg>()
        .map(|m| m.0.clone())
        .unwrap_or_else(|| user_text(e, FAILED))
}
#[tokio::main(flavor = "current_thread")]
async fn main() {
    diag!("sam-signal {} starting", env!("CARGO_PKG_VERSION"));
    // If Sam-AIO dies without killing us, an orphan would keep signal.db locked
    // and the next worker fails with "database is locked". Exit once reparented.
    let parent = std::os::unix::process::parent_id();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(2));
            if std::os::unix::process::parent_id() != parent {
                std::process::exit(0);
            }
        }
    });
    if let Err(e) = tokio::task::LocalSet::new().run_until(run()).await {
        diag!("fatal: {}", upload::diagnostic(&e));
        emit("failed", json!(failure_text(&e)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_partial_group_member_errors() {
        use presage::libsignal_service::push_service::ServiceError;
        assert!(is_partial_group_member_error(
            &MessageSenderError::NoMessagesToSend
        ));
        assert!(is_partial_group_member_error(
            &MessageSenderError::MaximumRetriesLimitExceeded
        ));
        assert!(is_partial_group_member_error(
            &MessageSenderError::UntrustedIdentity {
                address: contact(1),
            }
        ));
        // The vendored sender only surfaces 429 when no member got the message.
        assert!(!is_partial_group_member_error(
            &MessageSenderError::ServiceError(ServiceError::RateLimitExceeded {
                retry_after: None
            },)
        ));
        assert!(!is_partial_group_member_error(
            &MessageSenderError::ServiceError(ServiceError::Unauthorized,)
        ));
        assert!(!is_partial_group_member_error(
            &MessageSenderError::ProofRequired {
                token: "t".into(),
                options: vec![],
            }
        ));
    }

    #[test]
    fn startup_failures_name_the_stage() {
        let db = Err::<(), _>(anyhow::anyhow!("file is not a database"))
            .context(UserMsg(DB_FAILED.into()))
            .unwrap_err();
        assert_eq!(failure_text(&db), DB_FAILED);
        assert_eq!(failure_text(&anyhow::anyhow!("socket closed")), FAILED);
    }

    #[test]
    fn detects_unlinked_auth_errors() {
        assert!(is_unlinked_error(
            "ServiceError(WsError(Handshake(UnexpectedStatusCode(403))))"
        ));
        assert!(is_unlinked_error(
            "ServiceError(WsError(Handshake(UnexpectedStatusCode(401))))"
        ));
        assert!(is_unlinked_error("ServiceError(Unauthorized)"));
        assert!(!is_unlinked_error(
            "ServiceError(WsError(Handshake(UnexpectedStatusCode(503))))"
        ));
        assert!(!is_unlinked_error("timed out"));
    }

    #[test]
    fn mentions_keep_distinct_ids_and_utf16_positions() {
        let a = "11111111-2222-4333-8444-555555555555";
        let b = "99999999-2222-4333-8444-555555555555";
        let body = "🙂 \u{fffc} + \u{fffc}";
        let ranges = mention_ranges(body, &json!([{"start":3,"aci":a},{"start":7,"aci":b}]));
        let names = HashMap::from([(a.to_owned(), "Đức".to_owned()),(b.to_owned(), "Đức".to_owned())]);
        let (text,tags) = display_mentions(body, &ranges, &names, "");
        assert_eq!(text, "🙂 @Đức + @Đức");
        assert_eq!(tags[0]["start"], 3);
        assert_eq!(tags[1]["start"], 10);
        assert_eq!(tags[1]["id"], b);
        assert_eq!(tags[0]["id"], a);
        assert!(display_mentions("ordinary text", &ranges, &names, "").1.is_empty());
    }

    #[test]
    fn mentions_round_trip_with_names() {
        let aci = "11111111-2222-4333-8444-555555555555";
        let me = "99999999-2222-4333-8444-555555555555";
        let body = "Chào \u{FFFC} và \u{FFFC} 👋";
        let list = json!([{"start":5,"aci":aci},{"start":10,"aci":me},{"start":0,"aci":aci},{"start":5,"aci":"not-an-aci"}]);
        let ranges = mention_ranges(body, &list);
        // Only offsets that hold a placeholder and carry a valid ACI are kept.
        assert_eq!(ranges.len(), 2);
        let names = HashMap::from([(aci.to_owned(), "Minh Khôi".to_owned())]);
        assert_eq!(
            display_mentions(body, &ranges, &names, me).0,
            "Chào @Minh Khôi và @Bạn 👋"
        );
        assert_eq!(display_mentions("không tag", &[], &names, me).0, "không tag");
    }

    #[test]
    fn retries_reuse_client_timestamp_within_window() {
        let now = 1_700_000_000_000;
        assert_eq!(send_ts(&json!({"ts": now - 5_000}), now), now - 5_000);
        assert_eq!(send_ts(&json!({}), now), now);
        // Far future or older than a day falls back to the worker clock.
        assert_eq!(send_ts(&json!({"ts": now + 120_000}), now), now);
        assert_eq!(send_ts(&json!({"ts": now - 90_000_000}), now), now);
    }

    #[test]
    fn typing_flag_reads_input_field() {
        assert!(!typing_started(&json!({"op":"typing","input":false})));
        assert!(typing_started(&json!({"op":"typing","input":true})));
        assert!(!typing_started(&json!({"op":"typing","detail":false})));
        assert!(typing_started(&json!({"op":"typing"})));
    }

    #[test]
    fn only_clock_divergence_counts_as_sleep() {
        let s = Duration::from_secs;
        // A busy loop delays the tick on both clocks equally: not a wake-up.
        assert!(!slept(s(40), s(40)));
        assert!(!slept(s(16), s(15)));
        // Lid closed for minutes: wall clock ran, monotonic clock paused.
        assert!(slept(s(300), s(15)));
    }

    #[test]
    fn network_commands_are_queued_and_bounded() {
        for op in [
            "send",
            "typing",
            "receipt",
            "react",
            "edit",
            "signalSendSticker",
        ] {
            assert!(QUEUED.contains(&op));
        }
        assert!(!QUEUED.contains(&"list"));
        assert!(op_limit("typing") < op_limit("send"));
        assert!(op_limit("send") < op_limit("file"));
    }
    use presage::{libsignal_service::content::Metadata, store::Store};

    fn contact(n: u128) -> ServiceId {
        ServiceId::Aci(uuid::Uuid::from_u128(n).into())
    }
    pub(super) fn sample(ts: u64) -> Content {
        let time = (UNIX_EPOCH + Duration::from_millis(ts)).into();
        Content::from_body(
            DataMessage {
                timestamp: Some(ts),
                body: Some(format!("message {ts}")),
                ..Default::default()
            },
            Metadata {
                sender: contact(1),
                destination: contact(2),
                sender_device: 1u8.try_into().unwrap(),
                pni_verified: None,
                client_timestamp: time,
                server_timestamp: time,
                needs_receipt: false,
                unidentified_sender: false,
                was_plaintext: false,
                server_guid: None,
            },
        )
    }
    #[tokio::test]
    async fn samunc_routing_and_cancel() {
        tokio::task::LocalSet::new().run_until(async {
            let mut bot = samunc::Bot::default();
            let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
            let msg = |ts| {
                let mut c = sample(ts);
                let ContentBody::DataMessage(d) = &mut c.body else { unreachable!() };
                d.body = Some("Chào bạn".into());
                c
            };
            assert!(!bot.incoming(&msg(now()),tx.clone()));
            bot.set(Some(contact(2)));
            assert!(!bot.incoming(&msg(now()),tx.clone()));
            bot.set(Some(contact(1)));
            assert!(!bot.incoming(&msg(now()-120_000),tx.clone()));
            let mut group = msg(now());
            if let ContentBody::DataMessage(d) = &mut group.body {
                d.group_v2 = Some(Default::default());
            }
            assert!(!bot.incoming(&group,tx.clone()));
            let c = msg(now());
            assert!(bot.incoming(&c,tx.clone()));
            assert!(!bot.incoming(&c,tx.clone()));
            bot.set(None);
            tokio::task::yield_now().await;
            assert!(rx.try_recv().is_err());
        }).await;
    }

    #[tokio::test]
    #[ignore = "uses local SamUNC with a simulated queue only"]
    async fn samunc_receive_to_queue() {
        tokio::task::LocalSet::new().run_until(async {
            let mut bot = samunc::Bot::default();
            bot.set(Some(contact(1)));
            let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
            let mut c = sample(now());
            if let ContentBody::DataMessage(d) = &mut c.body {
                d.body = Some("Chào bạn, đang online không?".into());
            }
            assert!(bot.incoming(&c,tx));
            let (peer,q,_) = tokio::time::timeout(Duration::from_secs(42),rx.recv()).await.unwrap().unwrap();
            assert_eq!(peer,Thread::Contact(contact(1)));
            assert!(q["text"].is_string(),"{q}");
            println!("SamUNC simulated queue: {}",q["text"]);
            let revision = q["samunc"].as_u64().unwrap();
            assert!(bot.take_send(&peer,revision,Duration::ZERO));
            assert!(!bot.take_send(&peer,revision,Duration::ZERO));
        }).await;
    }

    fn revision(ts: u64, target: u64, body: &str) -> Content {
        let mut event = sample(ts);
        event.body = ContentBody::EditMessage(EditMessage {
            target_sent_timestamp: Some(target),
            data_message: Some(DataMessage {
                body: Some(body.into()),
                timestamp: Some(ts),
                ..Default::default()
            }),
        });
        event
    }

    #[tokio::test]
    async fn receive_commits_while_inbox_waits_for_sqlite() -> Result<()> {
        tokio::task::LocalSet::new()
            .run_until(async {
                let dir = tempfile::tempdir()?;
                let (_store, db) = database(&dir.path().join("signal.db"), "test").await?;
                let receive_db = db.clone();
                let (locked_tx, locked_rx) = oneshot::channel();
                let (commit_tx, commit_rx) = oneshot::channel();
                let stream = futures::stream::once(async move {
                    let tx = receive_db.begin_with("BEGIN IMMEDIATE").await.unwrap();
                    locked_tx.send(()).unwrap();
                    commit_rx.await.unwrap();
                    tx.commit().await.unwrap();
                    Received::QueueEmpty
                });
                let mut events = receive_events(stream.boxed_local());

                tokio::time::timeout(Duration::from_secs(5), async {
                    locked_rx.await?;
                    let mut cleanup = std::pin::pin!(purge(&db));
                    assert!(futures::poll!(&mut cleanup).is_pending());
                    commit_tx.send(()).unwrap();
                    assert!(!cleanup.await?);
                    assert!(matches!(events.recv().await, Some(Received::QueueEmpty)));
                    Ok::<_, anyhow::Error>(())
                })
                .await??;
                Ok(())
            })
            .await
    }

    #[tokio::test]
    async fn group_edit_keeps_quote_and_expires_with_original() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (store, db) = database(&dir.path().join("group.db"), "test").await?;
        let inbox = Inbox {
            db,
            peers: HashMap::new(),
            names: HashMap::new(),
            summaries: HashMap::new(),
            last_directory_sync: None,
            me: contact(1),
        };
        let group = Thread::Group([7; 32]);
        let mut original = sample(100);
        if let ContentBody::DataMessage(d) = &mut original.body {
            d.quote = Some(Quote {
                id: Some(99),
                text: Some("quoted".into()),
                ..Default::default()
            });
        }
        store.save_message(&group, original).await?;
        store
            .save_message(&group, revision(200, 100, "updated"))
            .await?;
        let mut expiring = sample(300);
        if let ContentBody::DataMessage(d) = &mut expiring.body {
            d.expire_timer = Some(1);
        }
        store.save_message(&group, expiring).await?;
        store
            .save_message(&group, revision(400, 300, "expired"))
            .await?;
        assert!(purge(&inbox.db).await?);
        assert!(store.message(&group, 400).await?.is_none());
        let rows = inbox.history(&store, &group, 1000).await?;
        assert_eq!(rows.as_array().unwrap().len(), 1);
        assert_eq!(rows[0]["text"], "updated");
        assert_eq!(rows[0]["from"], "me");
        assert_eq!(rows[0]["editable"], true);
        assert_eq!(rows[0]["reply"]["text"], "quoted");
        inbox.db.close().await;
        store.close().await?;
        Ok(())
    }

    #[tokio::test]
    async fn edit_projection_survives_paging_and_restart() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("edits.db");
        let t = Thread::Contact(contact(1));
        for first in [true, false] {
            let (store, db) = database(&path, "test").await?;
            let mut inbox = Inbox {
                db,
                peers: HashMap::new(),
                names: HashMap::new(),
                summaries: HashMap::new(),
                last_directory_sync: None,
                me: contact(2),
            };
            if first {
                store.save_message(&t, sample(10)).await?;
                store.save_message(&t, sample(20)).await?;
                store.save_message(&t, revision(30, 10, "first")).await?;
                store.save_message(&t, revision(40, 10, "second")).await?;
                let mut forged = revision(50, 10, "wrong sender");
                forged.metadata.sender = contact(3);
                store.save_message(&t, forged).await?;
                let mut sync = revision(60, 20, "from phone");
                let ContentBody::EditMessage(edit) = sync.body else {
                    unreachable!()
                };
                sync.body = ContentBody::SynchronizeMessage(presage::proto::SyncMessage {
                    content: Some(SyncContent::Sent(presage::proto::sync_message::Sent {
                        timestamp: Some(60),
                        edit_message: Some(edit),
                        ..Default::default()
                    })),
                    ..Default::default()
                });
                store.save_message(&t, sync).await?;
                index_pending(&inbox.db).await?;
            }
            let history = inbox.history(&store, &t, 100).await?;
            assert_eq!(history.as_array().unwrap().len(), 2);
            assert_eq!(history[0]["text"], "second");
            assert_eq!(history[0]["ts"], 10);
            assert_eq!(history[0]["edited"], true);
            assert_eq!(history[1]["text"], "from phone");
            assert_eq!(inbox.history(&store, &t, 20).await?[0]["text"], "second");
            assert_eq!(inbox.search(&store, &t, "second").await?[0]["ts"], 10);
            assert_eq!(inbox.search(&store, &t, "message 10").await?, json!([]));
            let list = inbox.list(&store).await?;
            assert_eq!(list[0]["last"], "from phone");
            assert_eq!(list[0]["unread"], 2);
            if first {
                // Simulate an archive created before the revision index existed.
                sqlx::query("DROP TABLE sam_edits")
                    .execute(&inbox.db)
                    .await?;
            }
            inbox.db.close().await;
            store.close().await?;
        }
        Ok(())
    }

    #[test]
    fn media_and_preview_respect_view_once() {
        use presage::proto::{AttachmentPointer, Preview, data_message::Sticker};
        let mut c = sample(100);
        let ContentBody::DataMessage(d) = &mut c.body else {
            panic!()
        };
        d.body = None;
        let img = AttachmentPointer {
            content_type: Some("image/jpeg".into()),
            ..Default::default()
        };
        d.sticker = Some(Sticker {
            data: Some(img.clone()),
            ..Default::default()
        });
        assert_eq!(text(&c).as_deref(), Some("[Sticker]"));
        let ContentBody::DataMessage(d) = &mut c.body else {
            panic!()
        };
        d.attachments.push(img.clone());
        d.attachments.push(AttachmentPointer {
            content_type: Some("video/mp4".into()),
            ..Default::default()
        });
        d.preview.push(Preview {
            url: Some("https://example.org".into()),
            image: Some(img),
            ..Default::default()
        });
        let fields = media::fields(&c);
        assert_eq!(fields["items"][0]["kind"], "photo");
        assert_eq!(fields["items"][1]["kind"], "video");
        assert_eq!(fields["items"][2]["kind"], "sticker");
        assert_eq!(fields["items"][3]["preview"], 0);
        let ContentBody::DataMessage(d) = &mut c.body else {
            panic!()
        };
        d.is_view_once = Some(true);
        assert!(media::fields(&c).is_null());
    }
    #[tokio::test]
    async fn skipped_events_do_not_hide_old_messages() -> Result<()> {
        let path = std::env::temp_dir().join(format!(
            "sam-signal-pages-{}-{}.db",
            std::process::id(),
            now()
        ));
        let (store, db) = database(&path, "sample").await?;
        let inbox = Inbox {
            db,
            peers: HashMap::new(),
            names: HashMap::new(),
            summaries: HashMap::new(),
            last_directory_sync: None,
            me: contact(2),
        };
        let thread = Thread::Contact(contact(1));
        store.save_message(&thread, sample(10)).await?;
        for ts in 11..75 {
            let mut empty = sample(ts);
            if let ContentBody::DataMessage(d) = &mut empty.body {
                d.body = None
            }
            store.save_message(&thread, empty).await?;
        }
        store.save_message(&thread, sample(80)).await?;
        let rows = inbox.history(&store, &thread, 90).await?;
        assert_eq!(rows.as_array().unwrap().len(), 2);
        assert_eq!(rows[0]["text"], "message 10");
        inbox.db.close().await;
        store.close().await?;
        std::fs::remove_file(path)?;
        Ok(())
    }
    #[tokio::test]
    async fn encrypted_history_and_read_state_survive_restart() -> Result<()> {
        let dir =
            std::env::temp_dir().join(format!("signal-test-{}-{}", std::process::id(), now()));
        std::fs::create_dir(&dir)?;
        let path = dir.join("test.db");
        let peer = Thread::Contact(contact(1));
        let group = Thread::Group([7; 32]);
        for first in [true, false] {
            let (store, db) = database(&path, "testkey").await?;
            let mut inbox = Inbox {
                db,
                peers: HashMap::new(),
                names: HashMap::new(),
                summaries: HashMap::new(),
                last_directory_sync: None,
                me: contact(2),
            };
            if first {
                let mut expired = sample(999);
                if let ContentBody::DataMessage(d) = &mut expired.body {
                    d.expire_timer = Some(10);
                }
                store.save_message(&peer, expired).await?;
                assert!(purge(&inbox.db).await?);
                assert!(store.message(&peer, 999).await?.is_none());
                store.save_message(&peer, sample(1000)).await?;
                store.save_message(&peer, sample(2000)).await?;
                store.save_message(&group, sample(3000)).await?;
            }
            let list = inbox.list(&store).await?;
            let rows = list.as_array().unwrap();
            assert_eq!(rows.len(), 2);
            let dm = rows.iter().find(|r| r["id"] == key(&peer)).unwrap();
            assert_eq!(dm["last"], "message 2000");
            assert_eq!(dm["unread"], if first { 2 } else { 0 });
            assert_eq!(
                inbox.history(&store, &peer, 2000).await?[0]["text"],
                "message 1000"
            );
            assert_eq!(
                inbox.history(&store, &group, i64::MAX as u64).await?[0]["text"],
                "message 3000"
            );
            assert!(!list.to_string().contains(&hex::encode([7; 32])));
            inbox.read(&peer).await?;
            inbox.db.close().await;
            store.close().await?;
        }
        assert!(!std::fs::read(&path)?.starts_with(b"SQLite format 3"));
        std::fs::remove_dir_all(dir)?;
        Ok(())
    }
}
