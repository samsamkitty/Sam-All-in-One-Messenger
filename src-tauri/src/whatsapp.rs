use anyhow::{anyhow, ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use diesel::connection::SimpleConnection;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::{
    io::{self, BufRead, Read},
    path::Path,
    sync::{Arc, Mutex},
};
use whatsapp_rust::{
    media,
    prelude::*,
    upload::UploadOptions,
    wacore::{download::MediaType, types::presence::ReceiptType},
};
use whatsapp_rust_sqlite_storage::{SqliteDatabase, SqliteDatabaseConfig};

#[path = "wa_media.rs"]
mod attachments;
#[path = "whatsapp_ext.rs"]
mod ext;
#[path = "wa_sync.rs"]
mod recovery;
use recovery::log as sync_log;
use crate::sam_chat::emit;
fn archive(path: &Path, key: &str) -> Result<Connection> {
    let db = Connection::open(path)?;
    db.pragma_update(None, "key", key)?;
    let _: String = db.query_row("pragma cipher_version", [], |r| r.get(0))?;
    db.execute_batch("PRAGMA journal_mode=WAL;
 CREATE TABLE IF NOT EXISTS contacts(chat TEXT PRIMARY KEY,name TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS anchors(chat TEXT PRIMARY KEY,mid TEXT NOT NULL,mine INTEGER NOT NULL,ts INTEGER NOT NULL);
 CREATE TABLE IF NOT EXISTS aliases(lid TEXT PRIMARY KEY,phone TEXT);
 CREATE TABLE IF NOT EXISTS threads(chat TEXT PRIMARY KEY,name TEXT DEFAULT '',unread INTEGER DEFAULT 0,pinned INTEGER DEFAULT 0);
 CREATE TABLE IF NOT EXISTS messages(chat TEXT,mid TEXT,ts INTEGER,mine INTEGER,sender TEXT,author TEXT,body TEXT,seen INTEGER DEFAULT 0,PRIMARY KEY(chat,mid));
 CREATE TABLE IF NOT EXISTS media(chat TEXT,mid TEXT,info TEXT NOT NULL,raw BLOB NOT NULL,PRIMARY KEY(chat,mid));
 CREATE TABLE IF NOT EXISTS muted_chats(chat TEXT PRIMARY KEY,until_ms INTEGER NOT NULL);
 CREATE TABLE IF NOT EXISTS message_quotes(chat TEXT,mid TEXT,original TEXT NOT NULL,PRIMARY KEY(chat,mid));
 CREATE INDEX IF NOT EXISTS timeline ON messages(chat,ts,mid);")?;
    ext::init_tables(&db)?;
    Ok(db)
}
const PHONE_ONLY: &str = "[WhatsApp chỉ hiển thị tin này trên điện thoại]";

fn business_body(msg: &wa::Message) -> Option<&str> {
    use wa::message::template_message::Format;
    if msg.placeholder_message.is_set() {
        return Some(PHONE_ONLY);
    }
    let template = msg.template_message.as_option();
    let format = template.and_then(|t| t.format.as_ref());
    let hydrated = template.and_then(|t| t.hydrated_template.as_option());
    let alternate = match format {
        Some(Format::HydratedFourRowTemplate(t)) => Some(t.as_ref()),
        _ => None,
    };
    let variants = [hydrated, alternate];
    if variants.iter().flatten().any(|t| t.mask_linked_devices == Some(true)) {
        return Some(PHONE_ONLY);
    }
    let interactive = msg.interactive_message.as_option().or_else(|| match format {
        Some(Format::InteractiveMessageTemplate(m)) => Some(m.as_ref()),
        _ => None,
    });
    let buttons = msg.buttons_message.as_option();
    let list = msg.list_message.as_option();
    let text = variants.into_iter().flatten()
        .filter_map(|t| t.hydrated_content_text.as_deref())
        .chain([
            interactive.and_then(|m| m.body.as_option()?.text.as_deref()),
            buttons.and_then(|m| m.content_text.as_deref()),
            list.and_then(|m| m.description.as_deref()),
            list.and_then(|m| m.title.as_deref()),
        ].into_iter().flatten())
        .find(|text| !text.trim().is_empty());
    text.or_else(|| {
        (template.is_some() || interactive.is_some() || buttons.is_some() || list.is_some()
            || msg.highly_structured_message.is_set())
            .then_some("[Tin doanh nghiệp · Mở WhatsApp trên điện thoại để xem]")
    })
}

fn phone_only(msg: &wa::Message) -> bool {
    business_body(msg.get_base_message()) == Some(PHONE_ONLY)
}

fn body(msg: &wa::Message) -> Option<String> {
    if msg.is_view_once() {
        return Some("[Xem một lần trên điện thoại]".into());
    }
    let msg = msg.get_base_message();
    if let Some(text) = business_body(msg) {
        return Some(text.to_owned());
    }
    if let Some(s) = msg.text_content().filter(|s| !s.is_empty()) {
        return Some(s.to_string());
    }
    if let Some(d) = msg.document_message.as_option() {
        return Some(format!("📎 {}", d.file_name.as_deref().unwrap_or("Tệp")));
    }
    if let Some(poll) = msg.poll_creation_message.as_option()
        .or_else(|| msg.poll_creation_message_v2.as_option())
        .or_else(|| msg.poll_creation_message_v3.as_option())
    {
        let q = poll.name.as_deref().unwrap_or("Bình chọn");
        let opts: Vec<&str> = poll.options.iter().filter_map(|o| o.option_name.as_deref()).collect();
        return Some(format!("📊 {q}{}", if opts.is_empty() { String::new() } else { format!(" ({})", opts.join(" · ")) }));
    }
    let label = if msg.image_message.is_set() {
        "Ảnh"
    } else if msg.video_message.is_set() {
        "Video"
    } else if msg.audio_message.is_set() {
        "Âm thanh"
    } else if msg.sticker_message.is_set() {
        "Nhãn dán"
    } else {
        return None;
    };
    Some(format!("[{label}] {}", msg.get_caption().unwrap_or("")))
}
struct Entry<'a> {
    chat: &'a str,
    mid: &'a str,
    ts: i64,
    mine: bool,
    sender: &'a str,
    author: &'a str,
    body: &'a str,
}
fn insert(db: &Connection, m: Entry, live: bool) -> Result<bool> {
    if m.mid.is_empty() {
        return Ok(false);
    }
    let added = db.execute(
        "INSERT OR IGNORE INTO messages(chat,mid,ts,mine,sender,author,body) VALUES(?,?,?,?,?,?,?)",
        params![m.chat, m.mid, m.ts, m.mine, m.sender, m.author, m.body],
    )?;
    if added > 0 {
        let name = if !m.mine && !m.chat.ends_with("@g.us") {
            m.sender
        } else {
            ""
        };
        db.execute("INSERT INTO threads(chat,name,unread) VALUES(?,?,?) ON CONFLICT(chat) DO UPDATE SET unread=unread+excluded.unread,name=CASE WHEN name='' THEN excluded.name ELSE name END",params![m.chat,name,live&&!m.mine])?;
    }
    Ok(added > 0)
}
fn save_mute(db: &Connection, chat: &str, muted: bool, until_ms: i64) -> Result<()> {
    if muted {
        db.execute("INSERT OR REPLACE INTO muted_chats(chat,until_ms) VALUES(?,?)",
            params![chat,until_ms])?;
    } else {
        db.execute("DELETE FROM muted_chats WHERE chat=?", [chat])?;
    }
    Ok(())
}

fn save_quote(db: &Connection, chat: &str, mid: &str, msg: &wa::Message) -> Result<()> {
    if let Some(original) = msg.get_base_message().context_info()
        .and_then(|ctx| ctx.stanza_id.as_deref()).filter(|id| !id.is_empty()) {
        db.execute("INSERT OR REPLACE INTO message_quotes VALUES(?,?,?)", params![chat, mid, original])?;
    }
    Ok(())
}

fn with_mentions(message: wa::Message, text: &str, tags: &Value) -> Result<wa::Message> {
    let Some(tags) = tags.as_array().filter(|a| !a.is_empty()) else { return Ok(message) };
    let mut context = message.context_info().cloned().unwrap_or_default();
    for tag in tags {
        let jid = wa_person(tag.as_str().context("Thiếu ID WhatsApp")?)?.to_non_ad_string();
        if !context.mentioned_jid.contains(&jid) {
            context.mentioned_jid.push(jid);
        }
    }
    Ok(wa::Message::text_with_context(text, context))
}

fn quoted_text(db: &Connection, chat: &Jid, mid: &str, own: Option<Jid>, text: &str) -> Result<wa::Message> {
    let (mine, author, body): (bool,String,String) = db.query_row(
        "SELECT mine,author,body FROM messages WHERE chat=? AND mid=?",
        params![chat.to_string(),mid], |row| Ok((row.get(0)?,row.get(1)?,row.get(2)?))
    ).optional()?.ok_or_else(|| anyhow!("Không tìm thấy tin gốc trong hội thoại"))?;
    let sender = if mine {
        own.ok_or_else(|| anyhow!("Chưa có thông tin tài khoản WhatsApp"))?.with_device(0)
    } else {
        ensure!(!author.ends_with("@g.us"), "Thiếu người gửi tin gốc");
        author.parse::<Jid>()?
    };
    let context = whatsapp_rust::wacore::proto_helpers::build_quote_context_with_info(
        mid, &sender, chat, chat, &wa::Message::text(body));
    Ok(wa::Message::text_with_context(text, context))
}

fn list(db: &Connection) -> Result<Value> {
    let archived = ext::archived_chats(db);
    let mut q=db.prepare("SELECT t.chat,coalesce(nullif(nullif(t.name,t.chat),''),c.name,''),t.unread,t.pinned,m.body,m.ts, EXISTS(SELECT 1 FROM anchors a WHERE a.chat=t.chat), EXISTS(SELECT 1 FROM muted_chats u WHERE u.chat=t.chat AND (u.until_ms<0 OR u.until_ms>unixepoch()*1000))
        FROM threads t LEFT JOIN contacts c ON c.chat=t.chat
        LEFT JOIN messages m ON m.rowid=(SELECT rowid FROM messages WHERE chat=t.chat ORDER BY ts DESC,mid DESC LIMIT 1)
        WHERE t.chat NOT IN ('0@s.whatsapp.net','0@lid') ORDER BY m.ts DESC")?;
    let rows=q.query_map([],|r|{
 let id:String=r.get(0)?;
 let mut name:String=r.get(1)?;
 if name.is_empty() || supported(&name) {
    name=if let Some(phone)=id.strip_suffix("@s.whatsapp.net"){format!("+{phone}")}else if id.ends_with("@g.us"){"Nhóm WhatsApp".into()}else{"Liên hệ WhatsApp".into()};
 }
 Ok(json!({"id":id,"archived":archived.contains(&id),"muted":r.get::<_,bool>(7)?,"canFetch":r.get::<_,bool>(6)?||r.get::<_,Option<i64>>(5)?.is_some(),"group":id.ends_with("@g.us"),"name":name,"unread":r.get::<_,i64>(2)?,"pinned":r.get::<_,bool>(3)?,"last":r.get::<_,Option<String>>(4)?,"lastTs":r.get::<_,Option<i64>>(5)?.unwrap_or(0)}))
 })?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(Value::Array(rows))
}
fn history(db: &Connection, id: &str, before: &Value) -> Result<Value> {
    let reactions = ext::reactions_for_chat(db, id);
    let edited = ext::edited_for_chat(db, id);
    let mut q=db.prepare("SELECT mid,ts,mine,sender,body,seen,author,info,original FROM messages LEFT JOIN media USING(chat,mid) LEFT JOIN message_quotes USING(chat,mid) WHERE chat=? AND (ts,mid)<(?,?) ORDER BY ts DESC,mid DESC LIMIT 60")?;
    let mut rows=q.query_map(params![id,before["ts"].as_i64().or(before.as_i64()).unwrap_or(i64::MAX),before["mid"].as_str().unwrap_or("")],|r|{
 let mine:bool=r.get(2)?;
 let mid:String=r.get(0)?;
 let wa=r.get::<_,Option<String>>(7)?.and_then(|s|serde_json::from_str::<Value>(&s).ok());
 let rx = reactions.get(&mid).cloned();
 let is_edited = edited.contains(&mid);
 Ok(json!({"wa":wa,"edited":is_edited,"editable":mine && wa.is_none(),"reactions":rx,"replyMid":r.get::<_,Option<String>>(8)?,"mid":mid,"ts":r.get::<_,i64>(1)?,"from":if mine{"me"}else{"peer"},"sender":r.get::<_,String>(3)?,"text":r.get::<_,String>(4)?,"seen":r.get::<_,bool>(5)?,"author":r.get::<_,String>(6)?}))
 })?.collect::<rusqlite::Result<Vec<_>>>()?;
    rows.reverse();
    Ok(Value::Array(rows))
}
fn supported(id: &str) -> bool {
    !matches!(id, "0@s.whatsapp.net" | "0@lid")
        && ["@s.whatsapp.net", "@lid", "@g.us"]
            .iter()
            .any(|s| id.ends_with(s))
}
fn bare(id: &str) -> String {
    let Some((user, domain)) = id.split_once('@') else {
        return id.to_owned();
    };
    let user = user.split(':').next().unwrap_or_default();
    format!(
        "{}@{}",
        user,
        if domain == "c.us" {
            "s.whatsapp.net"
        } else {
            domain
        }
    )
}
fn merge_alias(db: &Connection, lid: &str, phone: &str) -> Result<()> {
    let (lid, phone) = (bare(lid), bare(phone));
    let (lid, phone) = (lid.as_str(), phone.as_str());
    if !lid.ends_with("@lid")
        || !phone.ends_with("@s.whatsapp.net")
        || !supported(phone)
        || !supported(lid)
    {
        return Ok(());
    }
    db.execute(
        "INSERT OR REPLACE INTO aliases VALUES(?,?)",
        params![lid, phone],
    )?;
    db.execute(
        "INSERT OR IGNORE INTO contacts SELECT ?, name FROM contacts WHERE chat=?",
        params![phone, lid],
    )?;
    db.execute("DELETE FROM contacts WHERE chat=?", [lid])?;
    db.execute("INSERT INTO anchors SELECT ?,mid,mine,ts FROM anchors WHERE chat=? ON CONFLICT(chat) DO UPDATE SET mid=excluded.mid,mine=excluded.mine,ts=excluded.ts WHERE excluded.ts<anchors.ts",params![phone,lid])?;
    db.execute("DELETE FROM anchors WHERE chat=?", [lid])?;
    db.execute("INSERT INTO threads SELECT ?,name,unread,pinned FROM threads WHERE chat=? ON CONFLICT(chat) DO UPDATE SET unread=max(unread,excluded.unread),pinned=max(pinned,excluded.pinned),name=CASE WHEN name='' THEN excluded.name ELSE name END",params![phone,lid])?;
    db.execute(
        "UPDATE OR IGNORE messages SET chat=? WHERE chat=?",
        params![phone, lid],
    )?;
    db.execute(
        "UPDATE OR IGNORE media SET chat=? WHERE chat=?",
        params![phone, lid],
    )?;
    db.execute("UPDATE OR REPLACE muted_chats SET chat=? WHERE chat=?", params![phone,lid])?;
    db.execute("UPDATE OR REPLACE message_quotes SET chat=? WHERE chat=?", params![phone,lid])?;
    db.execute("DELETE FROM media WHERE chat=?", [lid])?;
    db.execute("DELETE FROM messages WHERE chat=?", [lid])?;
    db.execute("DELETE FROM threads WHERE chat=?", [lid])?;
    Ok(())
}
fn resolve(db: &Connection, id: &str) -> Result<String> {
    if !id.ends_with("@lid") {
        return Ok(id.to_owned());
    }
    Ok(db.query_row(
        "SELECT coalesce((SELECT phone FROM aliases WHERE lid=?1),?1)",
        [id],
        |r| r.get(0),
    )?)
}
fn sync(db: &mut Connection, h: &wa::HistorySync) -> Result<usize> {
    let mut added = 0;
    let tx = db.transaction()?;
    for mapping in &h.phone_number_to_lid_mappings {
        if let (Some(lid), Some(phone)) = (mapping.lid_jid.as_deref(), mapping.pn_jid.as_deref()) {
            merge_alias(&tx, lid, phone)?;
        }
    }
    for contact in &h.pushnames {
        if let (Some(raw), Some(name)) = (contact.id.as_deref(), contact.pushname.as_deref()) {
            let id = resolve(&tx, &bare(raw))?;
            if supported(&id) && !name.trim().is_empty() {
                tx.prepare_cached("INSERT OR REPLACE INTO contacts VALUES(?,?)")?
                    .execute(params![id, name])?;
            }
        }
    }
    for c in &h.conversations {
        if let Some(phone) = c.pn_jid.as_deref() {
            merge_alias(&tx, c.lid_jid.as_deref().unwrap_or(&c.id), phone)?;
        } else if let Some(lid) = c.lid_jid.as_deref() {
            merge_alias(&tx, lid, &c.id)?;
        }
        let resolved = resolve(&tx, &bare(&c.id))?;
        let id = resolved.as_str();
        if !supported(id) {
            continue;
        }
        let name = c
            .display_name
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .or(c.name.as_deref().filter(|s| !s.trim().is_empty()))
            .or_else(|| {
                c.messages.iter().find_map(|item| {
                    let msg = item.message.as_option()?;
                    if id.ends_with("@g.us") || msg.key.as_option()?.from_me.unwrap_or(false) {
                        return None;
                    }
                    msg.push_name.as_deref().filter(|name| !name.is_empty())
                })
            })
            .unwrap_or("");
        tx.execute("INSERT INTO threads(chat,name,unread,pinned) VALUES(?,?,?,?) ON CONFLICT(chat) DO UPDATE SET name=CASE WHEN excluded.name<>'' THEN excluded.name ELSE name END",params![id,name,c.unread_count.unwrap_or(0),c.pinned.unwrap_or(0)])?;
        for item in &c.messages {
            let Some(m) = item.message.as_option() else {
                continue;
            };
            let Some(k) = m.key.as_option() else { continue };
            let Some(mid) = k.id.as_deref().filter(|s| !s.is_empty()) else {
                continue;
            };
            let ts = (m.message_timestamp.unwrap_or(0) as i64).saturating_mul(1000);
            let mine = k.from_me.unwrap_or(false);
            if ts > 0 {
                tx.prepare_cached("INSERT INTO anchors VALUES(?,?,?,?) ON CONFLICT(chat) DO UPDATE SET mid=excluded.mid,mine=excluded.mine,ts=excluded.ts WHERE excluded.ts<anchors.ts")?.execute(params![id,mid,mine,ts])?;
            }
            let Some(msg) = m.message.as_option() else {
                continue;
            };
            let Some(text) = body(msg) else { continue };
            let author = k
                .participant
                .as_deref()
                .or(m.participant.as_deref())
                .unwrap_or(id);
            added += insert(
                &tx,
                Entry {
                    chat: id,
                    mid,
                    ts,
                    mine,
                    sender: m.push_name.as_deref().unwrap_or(author),
                    author,
                    body: &text,
                },
                false,
            )? as usize;
            save_quote(&tx, id, mid, msg)?;
            attachments::store(&tx, id, mid, msg)?;
        }
    }
    tx.commit()?;
    Ok(added)
}

type Archive = Arc<Mutex<Option<Connection>>>;
fn with_db<T>(db: &Archive, f: impl FnOnce(&mut Connection) -> Result<T>) -> Result<T> {
    let mut guard = db.lock().map_err(|_| anyhow!("Lỗi lưu trữ WhatsApp"))?;
    f(guard
        .as_mut()
        .ok_or_else(|| anyhow!("Chưa kết nối WhatsApp"))?)
}
fn qr(code: &str) -> Result<String> {
    let img = qrcode::QrCode::new(code)?
        .render::<image::Luma<u8>>()
        .min_dimensions(480, 480)
        .build();
    let mut out = io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png)?;
    Ok(STANDARD.encode(out.into_inner()))
}
async fn canonical(db: &Archive, client: &Client, jid: &Jid) -> Result<String> {
    if jid.is_lid() {
        if let Ok(Some(entry)) = client.get_lid_pn_entry(jid).await {
            let phone = format!("{}@s.whatsapp.net", entry.phone_number);
            with_db(db, |db| {
                let tx = db.transaction()?;
                merge_alias(&tx, &jid.to_non_ad_string(), &phone)?;
                tx.commit()?;
                Ok(())
            })?;
            return Ok(phone);
        }
    }
    with_db(db, |db| resolve(db, &jid.to_non_ad_string()))
}
fn ensure_archive(db: &Archive, client: &Client, base: &Path, key: &str) -> Result<()> {
    let mut guard = db
        .lock()
        .map_err(|_| anyhow!("Không mở được kho tin WhatsApp"))?;
    if guard.is_none() {
        let pn = client
            .pn()
            .ok_or_else(|| anyhow!("Thiếu tài khoản WhatsApp"))?;
        let user = pn.user.to_string();
        ensure!(
            !user.is_empty() && user.bytes().all(|b| b.is_ascii_digit()),
            "ID không hợp lệ"
        );
        let conn = archive(&base.join(format!("messages-{user}.db")), key)?;
        *guard = Some(conn);
    }
    Ok(())
}
// App-state updates can arrive before the first history chunk. The newest
// real message key is sufficient to request earlier messages from the phone.
fn remember_range(
    db: &mut Connection,
    chat: &str,
    range: &wa::sync_action_value::SyncActionMessageRange,
) -> Result<bool> {
    let tx = db.transaction()?;
    let id = resolve(&tx, &bare(chat))?;
    if !supported(&id) {
        return Ok(false);
    }
    let mut best = None;
    for item in &range.messages {
        let Some(k) = item.key.as_option() else {
            continue;
        };
        let Some(mid) = k.id.as_deref().filter(|id| !id.is_empty()) else {
            continue;
        };
        if let Some(raw) = k.remote_jid.as_deref().filter(|s| !s.is_empty()) {
            if resolve(&tx, &bare(raw))? != id {
                continue;
            }
        }
        let Some(raw) = item.timestamp.filter(|t| *t > 0) else {
            continue;
        };
        let ts = if raw < 10_000_000_000 {
            raw * 1000
        } else {
            raw
        };
        if best.is_none_or(|(prev, _, _)| prev < ts) {
            best = Some((ts, mid, k.from_me.unwrap_or(false)))
        }
    }
    let Some((ts, mid, mine)) = best else {
        return Ok(false);
    };
    tx.execute("INSERT OR IGNORE INTO threads(chat) VALUES(?)", [&id])?;
    let added = tx.execute(
        "INSERT OR IGNORE INTO anchors(chat,mid,mine,ts) VALUES(?,?,?,?)",
        params![id, mid, mine, ts],
    )?;
    tx.commit()?;
    Ok(added > 0)
}
fn sqlite_code(err: &anyhow::Error) -> Option<i32> {
    match err.downcast_ref::<rusqlite::Error>()? {
        rusqlite::Error::SqliteFailure(code, _) => Some(code.extended_code),
        _ => None,
    }
}

fn store_live(db: &mut Connection, entry: Entry, msg: &wa::Message) -> Result<Option<bool>> {
    let tx = db.transaction()?;
    let sender = if entry.mine { "me" } else { entry.author };
    if ext::ingest_special(&tx, entry.chat, msg, sender)? {
        tx.commit()?;
        return Ok(None);
    }
    let Some(text) = body(msg) else { return Ok(None) };
    let (chat, mid) = (entry.chat, entry.mid);
    let added = insert(&tx, Entry { body: &text, ..entry }, true)?;
    save_quote(&tx, chat, mid, msg)?;
    attachments::store(&tx, chat, mid, msg)?;
    tx.commit()?;
    Ok(Some(added))
}

async fn event(db: &Archive, client: &Arc<Client>, e: &Event, base: &Path, key: &str) -> Result<()> {
    if matches!(e, Event::Connected(_) | Event::Disconnected(_) | Event::LoggedOut(_) |
        Event::StreamReplaced(_) | Event::TemporaryBan(_) | Event::ConnectFailure(_)) {
        sync_log(base, format!("event={:?} auto_reconnect={}", e.kind(), client.auto_reconnect_enabled()));
    }
    if let Event::ConnectFailure(failure) = e {
        sync_log(base, format!("connect_failure reason={:?}", failure.reason));
    }
    // Ordered delivery can contain a history chunk before the ready notification.
    if matches!(
        e,
        Event::Connected(_)
            | Event::HistorySync(_)
            | Event::Messages(_)
            | Event::MarkChatAsReadUpdate(_)
            | Event::ArchiveUpdate(_)
            | Event::MuteUpdate(_)
            | Event::ContactUpdate(_)
    ) {
        ensure_archive(db, client, base, key)?;
    }
    match e {
        Event::PairingQrCode(v) => emit("qr", json!({"state":"waiting","image":qr(&v.code)?})),
        Event::PairSuccess(_) => emit("qr", json!({"state":"confirmed"})),
        Event::PairingQrCodesExhausted(_) | Event::PairError(_) => {
            emit("failed", json!("Mã QR đã hết hạn hoặc không thể liên kết."))
        }
        Event::LoggedOut(_) => {
            *db.lock().unwrap() = None;
            emit("relink", Value::Null)
        }
        Event::Connected(_) => {
            emit("ready", Value::Null);
            let (client, base) = (client.clone(), base.to_owned());
            tokio::spawn(async move {
                let _ = recovery::recover(&client, &base, false).await;
            });
        }
        Event::Disconnected(v) => {
            use whatsapp_rust::wacore::net::DisconnectReason;
            let reason = match &v.reason {
                DisconnectReason::ServerClose { code, .. } => format!("server_close code={code:?}"),
                DisconnectReason::ReadError(_) => "read_error".into(),
                DisconnectReason::StreamEnded => "eof".into(),
                DisconnectReason::PrimaryAppStateInitializationFailed => "state_init_failed".into(),
                _ => "unknown".into(),
            };
            sync_log(base, format!("disconnect reason={reason}"));
            if client.auto_reconnect_enabled() {
                emit("waConnecting", json!("WhatsApp mất kết nối. Đang thử lại…"));
            }
        }
        Event::StreamReplaced(_) => emit("failed", json!("Phiên WhatsApp đã được mở ở nơi khác.")),
        Event::OfflineSyncPreview(v) => sync_log(base, format!("offline_expected messages={}",v.messages)),
        Event::OfflineSyncInterrupted(v) => sync_log(base, format!("offline_interrupted delivered={} total={}",v.delivered,v.total)),
        Event::UndecryptableMessage(v) => {
            sync_log(base, format!("undecryptable unavailable={} mode={:?}",v.is_unavailable,v.decrypt_fail_mode));
            // wa-rs owns per-message retry and placeholder resend.
        }
        Event::FullHistorySyncOnDemandResponse(v) => {
            let code = v.response_code.map(|c| c as i32);
            sync_log(base, format!("history_response code={code:?}"));
            if code != Some(0) {
                emit("waSyncStatus", json!("Điện thoại không chấp nhận đồng bộ lịch sử. WhatsApp vẫn nhận tin trực tiếp."));
            }
        }
        Event::ConnectFailure(failure) if !failure.reason.should_reconnect() => {
            emit("failed", json!(format!("WhatsApp từ chối kết nối ({:?}).", failure.reason)));
        }
        Event::ConnectFailure(_) => {
            emit("waConnecting", json!("Máy chủ WhatsApp đang bận. Đang thử lại…"));
        }
        Event::TemporaryBan(_) => {
            emit("failed", json!("WhatsApp đang tạm giới hạn kết nối."));
        }
        Event::MarkChatAsReadUpdate(_) | Event::ArchiveUpdate(_) => {
            let (chat, range) = match e {
                Event::MarkChatAsReadUpdate(update) => {
                    (&update.jid, update.action.message_range.as_option())
                }
                Event::ArchiveUpdate(update) => {
                    (&update.jid, update.action.message_range.as_option())
                }
                _ => unreachable!(),
            };
            if let Some(range) = range {
                if with_db(db, |db| remember_range(db, &chat.to_non_ad_string(), range))? {
                    emit("changed", Value::Null);
                }
            }
        }
        Event::MuteUpdate(update) => {
            let chat = update.jid.to_non_ad_string();
            with_db(db, |db| {
                let chat = resolve(db, &chat)?;
                save_mute(db, &chat, update.action.muted.unwrap_or(false),
                    update.action.mute_end_timestamp.unwrap_or(-1))
            })?;
            if !update.from_full_sync {
                emit("changed", Value::Null);
            }
        }
        Event::ContactUpdate(update) => {
            let raw = update.jid.to_non_ad_string();
            let contact = &update.action;
            with_db(db, |db| {
                let tx = db.transaction()?;
                merge_alias(
                    &tx,
                    contact.lid_jid.as_deref().unwrap_or(&raw),
                    contact.pn_jid.as_deref().unwrap_or(&raw),
                )?;
                let id = resolve(&tx, &raw)?;
                let name = [contact.full_name.as_deref(), contact.first_name.as_deref()]
                    .into_iter()
                    .flatten()
                    .find(|name| !name.trim().is_empty())
                    .unwrap_or_default();
                tx.execute(
                    "INSERT INTO contacts(chat,name) VALUES(?,?)
                     ON CONFLICT(chat) DO UPDATE SET name=excluded.name WHERE excluded.name<>''",
                    params![id, name],
                )?;
                tx.commit()?;
                Ok(())
            })?;
            if !update.from_full_sync {
                emit("changed", Value::Null)
            }
        }
        Event::OfflineSyncCompleted(v) => {
            sync_log(base, format!("offline_complete count={}",v.count));
            emit("changed", Value::Null)
        }
        Event::HistorySync(data) => {
            let h = data
                .get()
                .ok_or_else(|| anyhow!("Không đọc được lịch sử"))?;
            let added = with_db(db, |db| sync(db, h))?;
            let total: usize = h.conversations.iter().map(|c|c.messages.len()).sum();
            let masked = h.conversations.iter().flat_map(|c| &c.messages)
                .filter_map(|item| item.message.as_option()?.message.as_option())
                .filter(|msg| phone_only(msg)).count();
            sync_log(base, format!("history received={total} inserted={added} phone_only={masked}"));
            if !h.conversations.is_empty() || matches!(data.sync_type(), 2 | 3 | 9) {
                emit(
                    "waProgress",
                    json!({"progress":data.progress(),"chats":h.conversations.len(),"inserted":added,"kind":data.sync_type()}),
                );
            }
            if let Some(token) = data.peer_data_request_session_id() {
                emit(
                    "waHistoryResult",
                    json!({"token":token,"empty":h.conversations.iter().all(|c|c.messages.is_empty())}),
                );
            }
            emit("changed", Value::Null)
        }
        Event::Messages(batch) => {
            let mut inserted = 0;
            let mut failed = 0;
            let mut skipped = 0;
            let mut duplicates = 0;
            let mut masked = 0;
            for x in batch.messages.iter() {
                let i = &x.info;
                let source = &i.source;
                if i.is_status_stanza {
                    skipped += 1;
                    continue;
                }
                masked += usize::from(phone_only(&x.message));
                let result = async {
                    let chat = canonical(db, client, &source.chat).await?;
                    if !supported(&chat) || i.id.as_str().is_empty() {
                        return Ok(None);
                    }
                    let author = source.sender.to_non_ad_string();
                    let name = if i.push_name.is_empty() { author.as_str() } else { i.push_name.as_str() };
                    with_db(db, |db| store_live(db, Entry {
                        chat: &chat, mid: i.id.as_str(), ts: i.timestamp.as_millis(),
                        mine: source.is_from_me, sender: name, author: &author, body: "",
                    }, &x.message))
                }.await;
                match result {
                    Ok(Some(true)) => inserted += 1,
                    Ok(Some(false)) => duplicates += 1,
                    Ok(None) => skipped += 1,
                    Err(err) => {
                        failed += 1;
                        sync_log(base, format!("live_error sqlite={:?}", sqlite_code(&err)));
                    }
                }
            }
            sync_log(base, format!("live origin={:?} received={} inserted={inserted} duplicates={duplicates} phone_only={masked} skipped={skipped} failed={failed}",batch.origin,batch.messages.len()));
            if failed > 0 {
                emit("warning", json!(format!("Không lưu được {failed} tin WhatsApp. Bấm Đồng bộ chat để thử lại.")));
            }
            emit("changed", Value::Null)
        }
        Event::Receipt(r)
            if matches!(
                r.r#type,
                ReceiptType::Read | ReceiptType::Played | ReceiptType::ReadSelf
            ) =>
        {
            let chat = canonical(db, client, &r.source.chat).await?;
            with_db(db, |db| {
                if r.r#type == ReceiptType::ReadSelf {
                    db.execute("UPDATE threads SET unread=0 WHERE chat=?", [chat])?;
                } else {
                    for id in &r.message_ids {
                        db.execute(
                            "UPDATE messages SET seen=1 WHERE chat=? AND mine=1 AND mid=?",
                            params![chat, id.as_str()],
                        )?;
                    }
                }
                Ok(())
            })?;
            emit("changed", Value::Null)
        }
        Event::ChatPresence(p) => emit(
            "typing",
            json!({"id":canonical(db,client,&p.source.chat).await?,"active":matches!(p.state,whatsapp_rust::wacore::types::presence::ChatActivity::Typing)}),
        ),
        _ => {}
    }
    Ok(())
}
async fn attachment(client: &Client, path: &Path, voice: bool) -> Result<wa::Message> {
    let mut data = Vec::new();
    std::fs::File::open(path)?
        .take(25 * 1024 * 1024 + 1)
        .read_to_end(&mut data)?;
    ensure!(
        !data.is_empty() && data.len() <= 25 * 1024 * 1024,
        "Tệp rỗng hoặc vượt quá 25 MB"
    );
    let mime = mime_guess::from_path(path)
        .first_or_octet_stream()
        .to_string();
    if voice {
        let upload = client
            .upload(data, MediaType::Audio, UploadOptions::default())
            .await?;
        let mut o = media::AudioOptions::default();
        o.mimetype = Some(if mime.starts_with("audio/") { mime } else { "audio/ogg; codecs=opus".into() });
        o.ptt = Some(true);
        return Ok(media::audio_message(upload, o));
    }
    let img = matches!(mime.as_str(), "image/png" | "image/jpeg");
    let video = mime == "video/mp4";
    let upload = client
        .upload(
            data,
            if img {
                MediaType::Image
            } else if video {
                MediaType::Video
            } else {
                MediaType::Document
            },
            UploadOptions::default(),
        )
        .await?;
    Ok(if img {
        let mut o = media::ImageOptions::default();
        o.mimetype = Some(mime);
        media::image_message(upload, o)
    } else if video {
        let mut o = media::VideoOptions::default();
        o.mimetype = Some(mime);
        media::video_message(upload, o)
    } else {
        let mut o = media::DocumentOptions::default();
        o.mimetype = Some(mime);
        o.file_name = path.file_name().map(|s| s.to_string_lossy().into_owned());
        media::document_message(upload, o)
    })
}
fn latest(db: &Connection, id: &str) -> Result<Option<(String, bool, i64)>> {
    Ok(db.query_row(
        "SELECT mid,mine,ts FROM messages WHERE chat=? AND ts>0 ORDER BY ts DESC,mid DESC LIMIT 1",
        [id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    ).optional()?)
}
fn oldest(db: &Connection, id: &str) -> Result<Option<(String, bool, i64)>> {
    Ok(db.query_row("SELECT mid,mine,ts FROM anchors WHERE chat=?1 UNION ALL SELECT mid,mine,ts FROM messages WHERE chat=?1 AND ts>0 ORDER BY ts,mid LIMIT 1",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional()?)
}
fn wa_person(input: &str) -> Result<Jid> {
    let input = input.trim();
    let (digits,domain) = input.split_once('@').unwrap_or((input.trim_start_matches('+'),"s.whatsapp.net"));
    ensure!(matches!(domain,"s.whatsapp.net"|"lid") && (5..=20).contains(&digits.len())
        && digits.bytes().all(|b| b.is_ascii_digit()) && !digits.starts_with('0'), "Nhập số quốc tế kèm mã nước");
    Ok(format!("{digits}@{domain}").parse()?)
}

fn save_chat(db: &Connection, id: &str, name: &str) -> Result<Value> {
    let id = resolve(db,id)?;
    db.execute("INSERT INTO threads(chat,name) VALUES(?,?) ON CONFLICT(chat) DO UPDATE SET name=CASE WHEN name='' THEN excluded.name ELSE name END",params![id,name])?;
    Ok(json!({"id":id,"name":name}))
}

async fn request(db: &Archive, client: &Arc<Client>, q: &Value) -> Result<Value> {
    let op = q["op"].as_str().unwrap_or("");
    if op == "list" {
        return with_db(db, |db| list(db));
    }
    if op == "clearHistory" {
        let id = q["id"].as_str().context("Thiếu hội thoại")?;
        ensure!(supported(id));
        return with_db(db, |db| {
            let tx = db.transaction()?;
            let chat = resolve(&tx, id)?;
            for table in ["media", "message_quotes", "messages", "anchors"] {
                tx.execute(&format!("DELETE FROM {table} WHERE chat=?"), [&chat])?;
            }
            tx.execute("UPDATE threads SET unread=0 WHERE chat=?", [&chat])?;
            tx.commit()?;
            Ok(json!(true))
        });
    }
    if op == "people" {
        return with_db(db, |db| {
            let mut stmt=db.prepare("SELECT chat,name FROM contacts ORDER BY name COLLATE NOCASE")?;
            let rows=stmt.query_map([],|r| Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?)))?;
            let mut out=Vec::new();
            for row in rows {
                let (id,name)=row?;
                if wa_person(&id).is_err() { continue; }
                let phone = id.strip_suffix("@s.whatsapp.net").map(|number| format!("+{number}"));
                let name = if name.trim().is_empty() {
                    phone.as_deref().unwrap_or(&id)
                } else {
                    &name
                };
                out.push(json!({"id":id,"name":name,"phone":phone}));
            }
            Ok(Value::Array(out))
        });
    }
    if op == "newPeer" {
        let person=wa_person(q["text"].as_str().unwrap_or_default())?.to_non_ad_string();
        return with_db(db, |db| {
            let name: String = db.query_row("SELECT name FROM contacts WHERE chat=?", [&person],|r|r.get(0))
                .optional()?.filter(|name: &String| !name.trim().is_empty())
                .unwrap_or_else(|| person.strip_suffix("@s.whatsapp.net")
                    .map(|number| format!("+{number}")).unwrap_or_else(|| person.clone()));
            save_chat(db,&person,&name)
        });
    }
    if op == "waJoin" {
        use whatsapp_rust::features::JoinGroupResult;
        let link=q["text"].as_str().unwrap_or_default().trim();
        let code=link.strip_prefix("https://chat.whatsapp.com/").context("Liên kết nhóm WhatsApp không hợp lệ")?
            .split(['?','#']).next().unwrap_or_default();
        ensure!(!code.is_empty() && code.bytes().all(|b|b.is_ascii_alphanumeric() || b"-_".contains(&b)), "Mã mời không hợp lệ");
        return match client.groups().join_with_invite_code(code).await? {
            JoinGroupResult::PendingApproval(_) => Ok(json!({"pending":true})),
            JoinGroupResult::Joined(jid) => with_db(db, |db|save_chat(db,&jid.to_non_ad_string(),"")),
        };
    }
    if matches!(op,"waCreate"|"waInvite") {
        use whatsapp_rust::features::{GroupCreateOptions,GroupParticipantOptions};
        let items=q["detail"]["items"].as_array().context("Thiếu thành viên")?;
        ensure!(!items.is_empty(),"Chọn thành viên");
        let members=items.iter().map(|v|wa_person(v.as_str().unwrap_or_default())).collect::<Result<Vec<_>>>()?;
        if op=="waInvite" {
            let id=q["id"].as_str().unwrap_or_default();
            ensure!(id.ends_with("@g.us"),"Chọn nhóm WhatsApp");
            let result=client.groups().add_participants(id.parse::<Jid>()?, &members).await?;
            return Ok(json!({"added":result.iter().filter(|p|p.error.is_none() && p.add_request.is_none()).count()}));
        }
        let title=q["text"].as_str().unwrap_or_default().trim();
        ensure!(!title.is_empty(),"Nhập tên nhóm");
        let mut options=GroupCreateOptions::new(title);
        options.participants=members.into_iter().map(GroupParticipantOptions::new).collect();
        let group=client.groups().create_group(options).await?;
        return with_db(db, |db|save_chat(db,&group.metadata.id.to_non_ad_string(),title));
    }
    if op == "waGroups" {
        let groups = tokio::time::timeout(
            std::time::Duration::from_secs(20),
            client.groups().list_participating(),
        )
        .await??;
        with_db(db, |db| {
            let tx = db.transaction()?;
            for group in &groups {
                let id = group.id.to_non_ad_string();
                if !id.ends_with("@g.us") {
                    continue;
                }
                tx.prepare_cached("INSERT INTO threads(chat,name) VALUES(?,?) ON CONFLICT(chat) DO UPDATE SET name=CASE WHEN excluded.name<>'' THEN excluded.name ELSE name END")?.execute(params![id,group.subject.as_deref().unwrap_or_default()])?;
            }
            tx.commit()?;
            Ok(())
        })?;
        return Ok(json!(groups.len()));
    }
    if op == "waImport" {
        let path = Path::new(q["path"].as_str().ok_or_else(|| anyhow!("Thiếu tệp"))?);
        return with_db(db, |db| Ok(json!(crate::wa_export::load(db, path)?)));
    }
    let id = q["id"].as_str().unwrap_or("");
    if id.starts_with("export:") {
        ensure!(matches!(op, "history" | "open"), "Bản nhập chỉ đọc");
        return with_db(db, |db| history(db, id, &q["before"]));
    }
    ensure!(supported(id), "Hội thoại không hợp lệ");
    let resolved = with_db(db, |db| resolve(db, id))?;
    let id = resolved.as_str();
    let jid: Jid = id.parse()?;
    match op {
        "mute" => {
            let enabled = q["detail"]["enabled"].as_bool().ok_or_else(|| anyhow!("Thiếu trạng thái thông báo"))?;
            if enabled {
                client.chat_actions().mute_chat(&jid).await?;
            } else {
                client.chat_actions().unmute_chat(&jid).await?;
            }
            with_db(db, |db| {
                save_mute(db, id, enabled, -1)?;
                Ok(Value::Null)
            })
        }
        "waHistory" => {
            let recent = q["detail"]["recent"] == true;
            let anchor = with_db(db, |db| if recent { latest(db, id) } else { oldest(db, id) })?;
            let Some((mid, mine, ts)) = anchor else {
                return Err(anyhow!("Chưa có mốc tin nhắn. Mở WhatsApp trên điện thoại và chờ đồng bộ. Nếu vẫn trống, hãy liên kết lại bằng mã QR."));
            };
            let token = tokio::time::timeout(
                std::time::Duration::from_secs(20),
                client.fetch_message_history(&jid, &mid, mine, ts, 60),
            )
            .await
            .map_err(|_| anyhow!("Điện thoại chưa phản hồi. Hãy kiểm tra kết nối WhatsApp."))??;
            Ok(json!(token))
        }
        "avatar" => {
            use whatsapp_rust::{ProfilePictureRequest, ProfilePictureTarget, ProfilePictureType};
            let target = if id.ends_with("@g.us") {
                ProfilePictureTarget::Group(&jid)
            } else {
                ProfilePictureTarget::Contact(&jid)
            };
            let query = ProfilePictureRequest::new(target, ProfilePictureType::Preview)
                .timeout(Some(std::time::Duration::from_secs(8)));
            let picture = client.pictures().lookup(query).await?.into_found();
            Ok(json!(picture.map(|p| p.url)))
        }
        "typing" => {
            let client = client.clone();
            let active = q["input"] == true;
            tokio::spawn(async move {
                if active {
                    let _ = client.chatstate().send_composing(&jid).await;
                } else {
                    let _ = client.chatstate().send_paused(&jid).await;
                }
            });
            Ok(Value::Null)
        }
        "open" | "history" | "read" => {
            let rows = with_db(db, |db| {
                let rows = history(db, id, &q["before"])?;
                if op != "history" {
                    db.execute("UPDATE threads SET unread=0 WHERE chat=?", [id])?;
                }
                Ok(rows)
            })?;
            if op != "history" {
                let client = client.clone();
                let recent = rows.clone();
                tokio::spawn(async move {
                    let mut ids = std::collections::HashMap::<String, Vec<&str>>::new();
                    for row in recent
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter(|r| r["from"] == "peer")
                    {
                        if let Some(mid) = row["mid"].as_str() {
                            ids.entry(row["author"].as_str().unwrap_or("").into())
                                .or_default()
                                .push(mid);
                        }
                    }
                    for (author, mids) in ids {
                        let sender = if jid.to_string().ends_with("@g.us") {
                            author.parse::<Jid>().ok()
                        } else {
                            None
                        };
                        let _ = client.mark_as_read(&jid, sender.as_ref(), &mids).await;
                    }
                });
            }
            Ok(rows)
        }
        "send" | "file" => {
            ensure!(client.is_logged_in(), "WhatsApp đang kết nối lại");
            let msg = if op == "file" {
                attachment(
                    client,
                    Path::new(q["path"].as_str().ok_or_else(|| anyhow!("Thiếu tệp"))?),
                    q["detail"]["voice"] == true,
                )
                .await?
            } else {
                let text = q["text"].as_str().unwrap_or("");
                ensure!(!text.trim().is_empty(), "Tin nhắn trống");
                let base = if let Some(mid) = q["detail"]["mid"].as_str() {
                    with_db(db, |db| quoted_text(db, &jid, mid, client.pn(), text))?
                } else {
                    wa::Message::text(text)
                };
                with_mentions(base, text, &q["detail"]["mentions"])?
            };
            let text = body(&msg).unwrap_or_else(|| "Tệp".into());
            let sent = client.send_message(jid, msg.clone()).await?;
            with_db(db, |db| {
                insert(
                    db,
                    Entry {
                        chat: id,
                        mid: sent.message_id.as_str(),
                        ts: chrono::Utc::now().timestamp_millis(),
                        mine: true,
                        sender: "",
                        author: "",
                        body: &text,
                    },
                    false,
                )?;
                save_quote(db, id, sent.message_id.as_str(), &msg)?;
                attachments::store(db, id, sent.message_id.as_str(), &msg)
            })?;
            Ok(json!(true))
        }
        _ => {
            if let Some(v) = ext::handle_op(db, client, id, &jid, q).await? {
                return Ok(v);
            }
            Err(anyhow!("Lệnh WhatsApp không hợp lệ"))
        }
    }
}
async fn worker(base: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(base)?;
    std::fs::set_permissions(base, std::fs::Permissions::from_mode(0o700))?;
    let mut key = [0u8; 32];
    io::stdin().read_exact(&mut key)?;
    let key = String::from_utf8(key.to_vec())?;
    ensure!(
        key.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/')),
        "Lỗi khóa"
    );
    let pragma = format!("PRAGMA key='{key}'; SELECT count(*) FROM sqlite_master;");
    let cfg = SqliteDatabaseConfig::default().with_connection_init(move |c| {
        c.batch_execute(&pragma)?;
        Ok(())
    });
    let session_path = base.join("session.db");
    let storage = SqliteDatabase::open(
        session_path.to_str().context("Đường dẫn WhatsApp không hợp lệ")?,
        cfg,
    )
    .await?;
    let db: Archive = Arc::new(Mutex::new(None));
    let shared = db.clone();
    let base = base.to_owned();
    let log_dir = base.clone();
    sync_log(&base, "worker_start");
    let mut history_config = whatsapp_rust::wacore::store::device::default_history_sync_config();
    history_config.full_sync_days_limit = Some(365);
    history_config.on_demand_ready = Some(true);
    history_config.complete_on_demand_ready = Some(true);
    let bot = Bot::builder()
        .with_device_props(
            whatsapp_rust::wacore::store::DevicePropsOverride::new()
                .with_os("Sam-AIO".to_owned())
                .with_platform_type(wa::device_props::PlatformType::DESKTOP)
                .with_require_full_sync(true)
                .with_history_sync_config(history_config),
        )
        .with_backend(storage.store(1))
        .with_event_delivery(EventDelivery::Ordered { capacity: 1024 })
        .on_event(move |e, c| {
            let (db, base, key) = (shared.clone(), base.clone(), key.clone());
            async move {
                if let Err(err) = event(&db, &c, &e, &base, &key).await {
                    sync_log(&base, format!("event_error kind={:?} sqlite={:?}",e.kind(),sqlite_code(&err)));
                    emit(
                        if matches!(&*e, Event::Connected(_) | Event::PairingQrCode(_)) {
                            "failed"
                        } else {
                            "warning"
                        },
                        json!(err.to_string()),
                    )
                }
            }
        })
        .build()
        .await?;
    let client = bot.client();
    client.set_auto_reconnect(true);
    tokio::spawn(recovery::monitor(client.clone(), log_dir.clone()));
    let mut pending = Some(bot);
    let mut running = None;
    if client.pn().is_some() {
        emit("waConnecting", json!("Đang kết nối lại WhatsApp…"));
        running = Some(pending.take().unwrap().spawn())
    } else {
        emit("signedOut", Value::Null)
    }
    let slots = Arc::new(tokio::sync::Semaphore::new(3));
    for line in io::stdin().lock().lines().map_while(Result::ok) {
        let Ok(q) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let result = match q["op"].as_str() {
            Some("waMedia" | "save") => {
                let (client, db, slots) = (client.clone(), db.clone(), slots.clone());
                tokio::spawn(async move {
                    let _permit = slots.acquire().await;
                    let result = tokio::time::timeout(
                        std::time::Duration::from_secs(180),
                        attachments::download(&db, &client, &q),
                    )
                    .await;
                    match result {
                        Ok(Ok(v)) => emit("reply", json!({"seq":q["seq"],"data":v})),
                        Ok(Err(error)) => emit("reply", json!({"seq":q["seq"],"error":error.to_string()})),
                        Err(_) => emit("reply", json!({"seq":q["seq"],"error":"Hết thời gian tải tệp WhatsApp."})),
                    }
                });
                continue;
            }
            Some("waRecover") => {
                let (client, base) = (client.clone(), log_dir.clone());
                tokio::spawn(async move {
                    match recovery::recover(&client, &base, true).await {
                        Ok(wait) => emit("reply", json!({"seq":q["seq"],"data":{"retryMs":wait.as_nanos().div_ceil(1_000_000) as u64}})),
                        Err(e) => emit("reply", json!({"seq":q["seq"],"error":e.to_string()})),
                    }
                });
                continue;
            }
            Some("waHistory" | "waGroups") => {
                let client = client.clone();
                let db = db.clone();
                tokio::spawn(async move {
                    match request(&db, &client, &q).await {
                        Ok(v) => emit("reply", json!({"seq":q["seq"],"data":v})),
                        Err(e) => emit("reply", json!({"seq":q["seq"],"error":e.to_string()})),
                    }
                });
                continue;
            }
            Some("avatar") => {
                // Picture lookups must not hold up message sends or history.
                let client = client.clone();
                let db = db.clone();
                tokio::spawn(async move {
                    let data = request(&db, &client, &q).await.unwrap_or(Value::Null);
                    emit("reply", json!({"seq":q["seq"],"data":data}));
                });
                continue;
            }
            Some("signin") => {
                if let Some(bot) = pending.take() {
                    running = Some(bot.spawn());
                    Ok(json!(true))
                } else {
                    Err(anyhow!("Cần kết nối lại"))
                }
            }
            Some("logout") => {
                let report = client.logout().await;
                storage.remove_device(1).await?;
                *db.lock().unwrap() = None;
                emit("reply", json!({"seq":q["seq"],"data":true}));
                let message = if matches!(report.deregistration, DeregistrationOutcome::Confirmed) {
                    Value::Null
                } else {
                    json!("Hãy kiểm tra và gỡ thiết bị trong WhatsApp trên điện thoại.")
                };
                emit("relink", message);
                continue;
            }
            _ => request(&db, &client, &q).await,
        };
        emit(
            "reply",
            match result {
                Ok(v) => json!({"seq":q["seq"],"data":v}),
                Err(e) => json!({"seq":q["seq"],"error":e.to_string()}),
            },
        );
    }
    if let Some(handle) = running {
        let _ = handle.shutdown().await;
    }
    Ok(())
}
pub fn run() {
    let Some(base) = std::env::args_os().nth(3) else {
        return;
    };
    // ureq also builds TLS agents through Rustls process defaults.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(3)
        .enable_all()
        .build()
        .unwrap();
    if let Err(e) = rt.block_on(worker(Path::new(&base))) {
        emit("failed", json!(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample<'a>(id: &'a str) -> Entry<'a> {
        Entry {
            chat: "1@g.us",
            mid: id,
            ts: 123000,
            mine: false,
            sender: "Sam",
            author: "2@s.whatsapp.net",
            body: "Xin chào",
        }
    }
    #[test]
    fn new_chat_uses_individual_jids_and_preserves_names() -> Result<()> {
        let db = archive(Path::new(":memory:"), "test")?;
        let jid = wa_person("+84912345678")?.to_non_ad_string();
        assert_eq!(jid,"84912345678@s.whatsapp.net");
        assert!(wa_person("123456@g.us").is_err());
        assert!(wa_person("0900000000").is_err());
        assert!(wa_person("123abc").is_err());
        save_chat(&db,&jid,"An")?;
        save_chat(&db,&jid,"+84912345678")?;
        let rows = list(&db)?;
        assert_eq!(rows.as_array().unwrap().len(),1);
        assert_eq!(rows[0]["name"],"An");
        Ok(())
    }
    #[test]
    fn quoted_reply_and_mute_are_scoped_to_chat() -> Result<()> {
        let db = archive(Path::new(":memory:"), "test")?;
        insert(&db, sample("orig"), true)?;
        let chat: Jid = "1@g.us".parse()?;
        let reply = quoted_text(&db, &chat, "orig", None, "OK")?;
        assert_eq!(reply.context_info().unwrap().participant.as_deref(), Some("2@s.whatsapp.net"));
        assert!(quoted_text(&db, &"3@g.us".parse()?, "orig", None, "OK").is_err());
        insert(&db, sample("sent"), false)?;
        save_quote(&db, "1@g.us", "sent", &reply)?;
        assert_eq!(history(&db,"1@g.us",&Value::Null)?[1]["replyMid"], "orig");
        save_mute(&db, "1@g.us", true, 1000)?;
        assert_eq!(list(&db)?[0]["muted"], false);
        save_mute(&db, "1@g.us", true, -1)?;
        assert_eq!(list(&db)?[0]["muted"], true);
        assert_eq!(list(&db)?[0]["unread"], 1);
        save_mute(&db, "1@g.us", false, 0)?;
        assert_eq!(list(&db)?[0]["muted"], false);
        Ok(())
    }
    #[test]
    fn media_is_private_and_view_once_is_skipped() -> Result<()> {
        let db = archive(Path::new(":memory:"), "test")?;
        let mut msg = wa::Message::default();
        let mut img = wa::message::ImageMessage::default();
        img.caption = Some("thử ảnh".into());
        img.media_key = Some(vec![1; 32].into());
        msg.image_message = Some(img.clone()).into();
        insert(&db, sample("a"), true)?;
        attachments::store(&db, "1@g.us", "a", &msg)?;
        let rows = history(&db, "1@g.us", &Value::Null)?;
        assert_eq!(rows[0]["wa"]["kind"], "photo");
        assert_eq!(rows[0]["wa"]["caption"], "thử ảnh");
        assert!(!rows.to_string().contains("media_key"));
        img.view_once = Some(true);
        msg.image_message = Some(img).into();
        attachments::store(&db, "1@g.us", "b", &msg)?;
        assert_eq!(
            db.query_row("SELECT count(*) FROM media", [], |r| r.get::<_, i64>(0))?,
            1
        );
        Ok(())
    }
    #[test]
    fn documents_survive_archive_history() -> Result<()> {
        let db = archive(Path::new(":memory:"), "test")?;
        let mut msg = wa::Message::default();
        let mut doc = wa::message::DocumentMessage::default();
        doc.file_name = Some("demo.pdf".into());
        doc.mimetype = Some("application/pdf".into());
        doc.file_length = Some(123);
        msg.document_message = Some(doc).into();
        insert(&db, sample("file"), true)?;
        attachments::store(&db, "1@g.us", "file", &msg)?;
        let page = history(&db, "1@g.us", &Value::Null)?;
        assert_eq!(page[0]["wa"]["name"], "demo.pdf");
        assert_eq!(page[0]["wa"]["kind"], "file");
        assert_eq!(page[0]["wa"]["size"], 123);
        Ok(())
    }
    #[test]
    fn duplicate_live_and_history_messages_count_once() -> Result<()> {
        let db = archive(Path::new(":memory:"), "test")?;
        insert(&db, sample("a"), true)?;
        insert(&db, sample("a"), true)?;
        insert(&db, sample("a"), false)?;
        insert(&db, sample("b"), false)?;
        let threads = list(&db)?;
        assert_eq!(threads[0]["unread"], 1);
        assert_eq!(threads[0]["group"], true);
        assert_eq!(
            history(&db, "1@g.us", &Value::Null)?
                .as_array()
                .unwrap()
                .len(),
            2
        );
        Ok(())
    }
    #[test]
    fn pagination_preserves_equal_timestamps() -> Result<()> {
        let db = archive(Path::new(":memory:"), "test")?;
        for n in 0..67 {
            insert(&db, sample(&format!("{n:02}")), false)?;
        }
        assert_eq!(latest(&db, "1@g.us")?.unwrap().0, "66");
        assert_eq!(oldest(&db, "1@g.us")?.unwrap().0, "00");
        assert!(latest(&db, "2@g.us")?.is_none());
        let page = history(&db, "1@g.us", &Value::Null)?;
        assert_eq!(page[0]["mid"], "07");
        let older = history(&db, "1@g.us", &page[0])?;
        assert_eq!(older.as_array().unwrap().len(), 7);
        assert_eq!(older[6]["mid"], "06");
        Ok(())
    }
    #[test]
    fn encrypted_archive_reopens_only_with_its_key() -> Result<()> {
        let path = std::env::temp_dir().join(format!("sam-wa-test-{}.db", std::process::id()));
        let db = archive(&path, "test-key")?;
        insert(&db, sample("a"), true)?;
        drop(db);
        assert!(archive(&path, "wrong-key").is_err());
        let db = archive(&path, "test-key")?;
        assert_eq!(list(&db)?[0]["last"], "Xin chào");
        drop(db);
        std::fs::remove_file(path)?;
        Ok(())
    }
    #[test]
    fn aliases_merge_duplicate_threads() -> Result<()> {
        let db = archive(Path::new(":memory:"), "test")?;
        for chat in ["3@lid", "1@s.whatsapp.net"] {
            insert(
                &db,
                Entry {
                    chat,
                    ..sample("a")
                },
                true,
            )?;
        }
        insert(
            &db,
            Entry {
                chat: "3@lid",
                ..sample("b")
            },
            true,
        )?;
        merge_alias(&db, "3@lid", "1@s.whatsapp.net")?;
        assert_eq!(list(&db)?.as_array().unwrap().len(), 1);
        assert_eq!(resolve(&db, "3@lid")?, "1@s.whatsapp.net");
        assert_eq!(
            history(&db, "1@s.whatsapp.net", &Value::Null)?
                .as_array()
                .unwrap()
                .len(),
            2
        );
        Ok(())
    }
    #[test]
    fn live_failure_isolated_then_missing_message_recovered_once() -> Result<()> {
        let mut db = archive(Path::new(":memory:"), "test")?;
        db.execute_batch("CREATE TEMP TRIGGER fail_one BEFORE INSERT ON messages
            WHEN NEW.mid='b' BEGIN SELECT RAISE(ABORT,'simulated write failure'); END;")?;
        let msg = wa::Message::text("sample");
        let ids = ["a", "b", "c"];
        for mid in ids {
            let result = store_live(&mut db, sample(mid), &msg);
            if mid == "b" {
                assert!(sqlite_code(&result.unwrap_err()).is_some());
            } else {
                assert_eq!(result?, Some(true));
            }
        }
        assert_eq!(list(&db)?[0]["unread"], 2);
        assert_eq!(history(&db, "1@g.us", &Value::Null)?[1]["mid"], "c");
        db.execute_batch("DROP TRIGGER fail_one")?;
        let mut thread = wa::Conversation::default();
        thread.id = "1@g.us".into();
        for mid in ids {
            let mut key = wa::MessageKey::default();
            key.id = Some(mid.into());
            let mut info = wa::WebMessageInfo::default();
            info.key = Some(key).into();
            info.message = Some(msg.clone()).into();
            info.message_timestamp = Some(123);
            let mut item = wa::HistorySyncMsg::default();
            item.message = Some(info).into();
            thread.messages.push(item);
        }
        let mut batch = wa::HistorySync::default();
        batch.conversations.push(thread);
        assert_eq!(sync(&mut db, &batch)?, 1);
        assert_eq!(sync(&mut db, &batch)?, 0);
        assert_eq!(store_live(&mut db, sample("b"), &msg)?, Some(false));
        let rows = history(&db, "1@g.us", &Value::Null)?;
        assert_eq!(rows.as_array().unwrap().len(), 3);
        assert_eq!(rows[1]["mid"], "b");
        assert_eq!(list(&db)?[0]["unread"], 2);
        Ok(())
    }

    #[test]
    fn replaying_history_preserves_read_state() -> Result<()> {
        let mut db = archive(Path::new(":memory:"), "test")?;
        let mut key = wa::MessageKey::default();
        key.id = Some("abc".into());
        key.from_me = Some(false);
        let mut msg = wa::WebMessageInfo::default();
        msg.key = Some(key).into();
        msg.message = Some(wa::Message::text("Tin mẫu")).into();
        msg.message_timestamp = Some(123);
        let mut item = wa::HistorySyncMsg::default();
        item.message = Some(msg).into();
        let mut thread = wa::Conversation::default();
        thread.id = "123@lid".into();
        thread.pn_jid = Some("45@s.whatsapp.net".into());
        thread.messages.push(item);
        thread.unread_count = Some(1);
        let mut batch = wa::HistorySync::default();
        batch.conversations.push(thread);
        sync(&mut db, &batch)?;
        assert_eq!(list(&db)?[0]["unread"], 1);
        db.execute("UPDATE threads SET unread=0", [])?;
        sync(&mut db, &batch)?;
        assert_eq!(list(&db)?[0]["unread"], 0);
        let rows = history(&db, "45@s.whatsapp.net", &Value::Null)?;
        assert_eq!(rows.as_array().unwrap().len(), 1);
        assert_eq!(rows[0]["text"], "Tin mẫu");
        assert_eq!(rows[0]["ts"], 123000);
        Ok(())
    }
    #[test]
    fn business_messages_and_phone_only_placeholders() -> Result<()> {
        use wa::message::template_message::{Format, HydratedFourRowTemplate};
        let mut db = archive(Path::new(":memory:"), "test")?;
        let mut msg = wa::Message::default();
        let mut template = wa::message::TemplateMessage::default();
        let mut content = HydratedFourRowTemplate::default();
        content.hydrated_content_text = Some("Thông báo thử".into());
        template.hydrated_template = Some(content.clone()).into();
        msg.template_message = Some(template.clone()).into();
        assert_eq!(store_live(&mut db, sample("business"), &msg)?, Some(true));
        assert_eq!(list(&db)?[0]["last"], "Thông báo thử");
        content.mask_linked_devices = Some(true);
        template.format = Some(Format::HydratedFourRowTemplate(Box::new(content)));
        msg.template_message = Some(template).into();
        assert_eq!(body(&msg).as_deref(), Some(PHONE_ONLY));
        let mut notice = wa::Message::default();
        notice.placeholder_message = Some(wa::message::PlaceholderMessage::default()).into();
        assert_eq!(store_live(&mut db, sample("masked"), &notice)?, Some(true));
        assert_eq!(history(&db, "1@g.us", &Value::Null)?[1]["text"], PHONE_ONLY);
        let mut interactive = wa::message::InteractiveMessage::default();
        let mut inner = wa::message::interactive_message::Body::default();
        inner.text = Some("Chọn mục".into());
        interactive.body = Some(inner).into();
        let mut prompt = wa::Message::default();
        prompt.interactive_message = Some(interactive).into();
        assert_eq!(body(&prompt).as_deref(), Some("Chọn mục"));
        assert!(!phone_only(&prompt));
        assert!(phone_only(&notice));
        let mut key = wa::MessageKey::default();
        key.id = Some("replayed".into());
        let mut web = wa::WebMessageInfo::default();
        web.key = Some(key).into();
        web.message = Some(prompt).into();
        web.message_timestamp = Some(124);
        let mut item = wa::HistorySyncMsg::default();
        item.message = Some(web).into();
        let mut thread = wa::Conversation::default();
        thread.id = "1@g.us".into();
        thread.messages.push(item);
        let mut batch = wa::HistorySync::default();
        batch.conversations.push(thread);
        assert_eq!(sync(&mut db, &batch)?, 1);
        assert_eq!(list(&db)?[0]["last"], "Chọn mục");
        Ok(())
    }

    #[test]
    fn extracts_text_and_document_name() {
        assert_eq!(body(&wa::Message::text("Xin chào")).unwrap(), "Xin chào");
        let mut msg = wa::Message::default();
        let mut doc = wa::message::DocumentMessage::default();
        doc.file_name = Some("file.pdf".into());
        msg.document_message = Some(doc).into();
        assert!(body(&msg).unwrap().contains("file.pdf"));
    }
}

#[cfg(test)]
mod history_tests {
    use super::*;
    #[test]
    fn delayed_mapping_preserves_history_and_name() -> Result<()> {
        let mut conn = archive(Path::new(":memory:"), "test")?;
        conn.execute("INSERT INTO threads(chat) VALUES('0@s.whatsapp.net')", [])?;
        let mut chunk = wa::HistorySync::default();
        let mut chat = wa::Conversation::default();
        chat.id = "12@lid".into();
        let mut key = wa::MessageKey::default();
        key.id = Some("anchor".into());
        key.from_me = Some(true);
        let mut msg = wa::WebMessageInfo::default();
        msg.key = Some(key).into();
        msg.message_timestamp = Some(120);
        let mut entry = wa::HistorySyncMsg::default();
        entry.message = Some(msg.clone()).into();
        chat.messages.push(entry);
        msg.message = Some(wa::Message::text("Xin chào")).into();
        msg.message_timestamp = Some(122);
        let mut next_key = msg.key.as_option().unwrap().clone();
        next_key.id = Some("latest".into());
        msg.key = Some(next_key).into();
        let mut entry = wa::HistorySyncMsg::default();
        entry.message = Some(msg).into();
        chat.messages.push(entry);
        chunk.conversations.push(chat);
        sync(&mut conn, &chunk)?;
        let mut names = wa::HistorySync::default();
        let mut name = wa::Pushname::default();
        name.id = Some("12@lid".into());
        name.pushname = Some("An".into());
        names.pushnames.push(name);
        sync(&mut conn, &names)?;
        let mut mapping = wa::HistorySync::default();
        let mut pair = wa::PhoneNumberToLIDMapping::default();
        pair.lid_jid = Some("12@lid".into());
        pair.pn_jid = Some("84:3@c.us".into());
        mapping.phone_number_to_lid_mappings.push(pair);
        sync(&mut conn, &mapping)?;
        sync(&mut conn, &chunk)?;
        let rows = list(&conn)?;
        assert_eq!(rows.as_array().unwrap().len(), 1);
        assert_eq!(rows[0]["id"], "84@s.whatsapp.net");
        assert_eq!(rows[0]["last"], "Xin chào");
        assert_eq!(rows[0]["name"], "An");
        assert_eq!(
            oldest(&conn, "84@s.whatsapp.net")?,
            Some(("anchor".into(), true, 120000))
        );
        assert_eq!(oldest(&conn, "12@lid")?, None);
        Ok(())
    }
}

#[test]
fn app_state_recovers_only_matching_chat() -> Result<()> {
    let mut db = archive(Path::new(":memory:"), "test")?;
    let mut range = wa::sync_action_value::SyncActionMessageRange::default();
    for (chat, seconds) in [("32@lid", 100), ("32@lid", 120), ("35@lid", 150)] {
        let mut key = wa::MessageKey::default();
        key.id = Some(format!("m{seconds}"));
        key.remote_jid = Some(chat.into());
        let mut entry = wa::sync_action_value::SyncActionMessage::default();
        entry.key = Some(key).into();
        entry.timestamp = Some(seconds);
        range.messages.push(entry);
    }
    assert!(remember_range(&mut db, "32@lid", &range)?);
    assert!(!remember_range(&mut db, "32@lid", &range)?);
    assert_eq!(oldest(&db, "32@lid")?, Some(("m120".into(), false, 120000)));
    assert_eq!(list(&db)?[0]["canFetch"], true);
    assert_eq!(oldest(&db, "35@lid")?, None);
    Ok(())
}


#[test]
fn whatsapp_mention_keeps_quote() -> Result<()> {
    let mut ctx = wa::ContextInfo::default();
    ctx.stanza_id = Some("reply".into());
    let base = wa::Message::text_with_context("@123456",ctx);
    let msg = with_mentions(base,"@123456",&json!(["123456@lid","123456@lid"]))?;
    let ctx = msg.context_info().unwrap();
    assert_eq!(ctx.stanza_id.as_deref(),Some("reply"));
    assert_eq!(ctx.mentioned_jid, ["123456@lid"]);
    Ok(())
}
