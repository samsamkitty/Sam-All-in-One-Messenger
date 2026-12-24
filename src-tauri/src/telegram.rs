use aes_gcm::{aead::Aead, Aes256Gcm, KeyInit, Nonce};
use anyhow::{bail, ensure, Context, Result};
use base64::{
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
    Engine,
};
use grammers_client::{
    client::PasswordToken,
    message::{InputMessage, Message},
    peer::{Dialog, Peer},
    sender::{ConnectionParams, UpdatesConfiguration},
    tl, Client, InvocationError, SenderPool,
};
use grammers_session::{
    storages::MemorySession,
    types::{DcOption, PeerInfo, PeerRef},
    updates::UpdatesLike,
    Session,
};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    fs,
    io::{self, BufRead, Read},
    path::PathBuf,
    sync::Arc,
    time::Duration,
};
use tokio::sync::mpsc::Receiver;

use crate::sam_chat::emit;
fn reply(q: &Value, data: Value) {
    emit("reply", json!({"seq":q["seq"],"data":data}));
}
fn error(q: &Value, msg: &str) {
    emit("reply", json!({"seq":q["seq"],"error":msg}));
}

struct Vault {
    file: PathBuf,
    cipher: Aes256Gcm,
}
impl Vault {
    fn restore(&self) -> Result<Option<DcOption>> {
        if !self.file.try_exists()? {
            return Ok(None);
        }
        let bytes = fs::read(&self.file)?;
        ensure!(bytes.len() > 12);
        let plain = self
            .cipher
            .decrypt(Nonce::from_slice(&bytes[..12]), &bytes[12..])
            .map_err(|_| anyhow::anyhow!("Không giải mã được phiên Telegram"))?;
        Ok(Some(serde_json::from_slice(&plain)?))
    }
    fn save(&self, dc: &DcOption) -> Result<()> {
        ensure!(dc.auth_key.is_some());
        let mut nonce = [0; 12];
        fs::File::open("/dev/urandom")?.read_exact(&mut nonce)?;
        let data = self
            .cipher
            .encrypt(
                Nonce::from_slice(&nonce),
                serde_json::to_vec(dc)?.as_slice(),
            )
            .map_err(|_| anyhow::anyhow!("Lỗi lưu phiên"))?;
        let tmp = self.file.with_extension("tmp");
        fs::write(&tmp, [nonce.as_slice(), &data].concat())?;
        fs::rename(tmp, &self.file)?;
        Ok(())
    }
}
fn parse_api_pair(id: &str, hash: &str) -> Result<(i32, String)> {
    let id = id.trim().parse::<i32>()?;
    let hash = hash.trim();
    ensure!(id > 0 && hash.len() == 32 && hash.bytes().all(|b| b.is_ascii_hexdigit()));
    Ok((id, hash.to_owned()))
}
fn config() -> Result<(i32, String)> {
    if let Some(home) = std::env::var_os("HOME") {
        let file = PathBuf::from(home)
            .join("Library/Application Support/Sam-AIO-Developer/api.conf");
        if let Ok(s) = fs::read_to_string(file) {
            let mut lines = s.lines();
            if let (Some(id), Some(hash)) = (lines.next(), lines.next()) {
                return parse_api_pair(id, hash);
            }
        }
    }
    if let (Some(id), Some(hash)) = (option_env!("SAM_TG_API_ID"), option_env!("SAM_TG_API_HASH")) {
        return parse_api_pair(id, hash);
    }
    anyhow::bail!("Thiếu cấu hình Telegram API")
}
fn login_update(u: UpdatesLike) -> bool {
    use tl::enums::{Update, Updates as U};
    let login = |u: &Update| matches!(u, Update::LoginToken);
    match u {
        UpdatesLike::Updates(U::UpdateShort(s)) => login(&s.update),
        UpdatesLike::Updates(U::Updates(s)) => s.updates.iter().any(login),
        UpdatesLike::Updates(U::Combined(s)) => s.updates.iter().any(login),
        _ => false,
    }
}
async fn login(
    c: &Client,
    session: &MemorySession,
    updates: &mut Receiver<UpdatesLike>,
    rx: &mut Receiver<Value>,
    id: i32,
    hash: String,
) -> Result<()> {
    use tl::{
        enums::auth::LoginToken as Token,
        functions::auth::{ExportLoginToken, ImportLoginToken},
    };
    emit("signedOut", Value::Null);
    loop {
        let q = rx.recv().await.context("Closed")?;
        if q["op"] == "signin" {
            reply(&q, Value::Null);
            break;
        }
        error(&q, "Chưa đăng nhập Telegram");
    }
    let export = ExportLoginToken {
        api_id: id,
        api_hash: hash,
        except_ids: vec![],
    };
    loop {
        let mut token = c.invoke(&export).await;
        if let Ok(Token::MigrateTo(m)) = token {
            session.set_home_dc_id(m.dc_id).await?;
            token = c.invoke(&ImportLoginToken { token: m.token }).await;
        }
        match token {
            Ok(Token::Success(_)) => return Ok(()),
            Ok(Token::Token(t)) => {
                emit(
                    "qr",
                    json!({"state":"waiting","uri":format!("tg://login?token={}",URL_SAFE_NO_PAD.encode(t.token))}),
                );
                let delay = (i64::from(t.expires) - chrono::Utc::now().timestamp()).clamp(2, 60);
                let until = tokio::time::sleep(Duration::from_secs(delay as u64));
                tokio::pin!(until);
                loop {
                    tokio::select! {
                    _=&mut until=>break,
                    update=updates.recv()=>if login_update(update.context("Closed")?){break},
                    }
                }
            }
            Err(InvocationError::Rpc(e)) if e.name == "SESSION_PASSWORD_NEEDED" => {
                emit("password", Value::Null);
                loop {
                    let q = rx.recv().await.context("Closed")?;
                    if q["op"] != "password" {
                        error(&q, "Cần mật khẩu hai bước");
                        continue;
                    }
                    let info = c.invoke(&tl::functions::account::GetPassword {}).await?;
                    match c
                        .check_password(
                            PasswordToken::new(info.into()),
                            q["text"].as_str().unwrap_or(""),
                        )
                        .await
                    {
                        Ok(_) => {
                            reply(&q, Value::Null);
                            return Ok(());
                        }
                        Err(_) => error(&q, "Không xác nhận được mật khẩu Telegram. Thử lại."),
                    }
                }
            }
            _ => bail!("Telegram QR"),
        }
    }
}
#[path = "telegram_media.rs"]
mod attachments;
#[path = "telegram_ext.rs"]
mod ext;
fn service(m: &Message) -> Option<String> {
    let who = m
        .sender()
        .and_then(|p| p.name())
        .filter(|s| !s.is_empty())
        .unwrap_or("Một thành viên");
    let sender = m.sender_id().map(|id| id.bare_id_unchecked());
    membership(m.action()?, who, sender)
}
fn membership(action: &tl::enums::MessageAction, who: &str, sender: Option<i64>) -> Option<String> {
    use tl::enums::MessageAction as A;
    match action {
        A::ChatJoinedByLink(_) | A::ChatJoinedByRequest | A::ChatJoinedViaCommunity(_) => {
            Some(format!("{who} đã tham gia nhóm"))
        }
        A::ChatAddUser(a) if a.users.len() == 1 && a.users.first() == sender.as_ref() => {
            Some(format!("{who} đã tham gia nhóm"))
        }
        A::ChatAddUser(a) => Some(format!(
            "{who} đã thêm {} thành viên vào nhóm",
            a.users.len()
        )),
        A::ChatDeleteUser(a) if Some(a.user_id) == sender => Some(format!("{who} đã rời nhóm")),
        A::ChatDeleteUser(_) => Some(format!("{who} đã gỡ một thành viên khỏi nhóm")),
        _ => None,
    }
}
fn list_preview(m: &Message) -> String {
    if let Some(notice) = service(m) {
        return notice;
    }
    if m.text().is_empty() {
        if let Some(doc) = m.media().as_ref().and_then(attachments::file) {
            return format!("📎 {}", doc["name"].as_str().unwrap_or("Tệp"));
        }
    }
    preview(m).to_owned()
}
fn preview(m: &Message) -> &str {
    if !m.text().is_empty() {
        m.text()
    } else if let Some(media) = m.media() {
        match attachments::describe(&media)
            .as_ref()
            .and_then(|v| v["kind"].as_str())
        {
            Some("photo") => "[Ảnh]",
            Some("video") => "[Video]",
            Some("sticker") => "[Sticker]",
            _ if attachments::file(&media).is_some() => "[Tệp]",
            _ => "[Tệp đa phương tiện]",
        }
    } else {
        "[Thông báo]"
    }
}
async fn avatar(c: Client, d: Dialog) -> Result<Value> {
    let Some(photo) = d.peer().photo(false).await? else {
        return Ok(Value::Null);
    };
    let mut dl = c.iter_download(&photo);
    let mut data = Vec::new();
    while let Some(chunk) = dl.next().await? {
        data.extend(chunk);
        ensure!(data.len() <= 256 * 1024)
    }
    Ok(json!(format!(
        "data:image/jpeg;base64,{}",
        STANDARD.encode(data)
    )))
}
fn markup(value: Option<tl::enums::ReplyMarkup>) -> Value {
    use tl::enums::{
        ButtonType, InlineButtonType as I, KeyboardButton, KeyboardButtonRow, KeyboardInlineButton,
        KeyboardInlineButtonRow, ReplyMarkup as R,
    };
    match value {
        Some(R::ReplyInlineMarkup(m)) => {
            let rows = m
                .rows
                .into_iter()
                .map(|KeyboardInlineButtonRow::Row(row)| {
                    row.buttons
                        .into_iter()
                        .map(|KeyboardInlineButton::Button(b)| {
                            let mut button = match b.r#type {
                                I::Callback(v) if !v.requires_password => {
                                    json!({"kind":"callback","data":STANDARD.encode(v.data)})
                                }
                                I::Url(v) => json!({"kind":"url","data":v.url}),
                                I::Copy(v) => json!({"kind":"copy","data":v.copy_text}),
                                _ => json!({"kind":"unsupported"}),
                            };
                            button["text"] = json!(b.text);
                            button
                        })
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>();
            json!({"type":"inline","rows":rows})
        }
        Some(R::ReplyKeyboardMarkup(m)) => {
            let rows = m
                .rows
                .into_iter()
                .map(|KeyboardButtonRow::Row(row)| {
                    row.buttons
                        .into_iter()
                        .map(|KeyboardButton::Button(b)| {
                            let kind = if matches!(b.r#type, ButtonType::Default) {
                                "text"
                            } else {
                                "unsupported"
                            };
                            json!({"kind":kind,"text":b.text})
                        })
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>();
            json!({"type":"keyboard","rows":rows,"once":m.single_use})
        }
        Some(R::ReplyKeyboardHide(_)) => json!({"type":"hide"}),
        _ => Value::Null,
    }
}

async fn bot_menu(c: &Client, d: &Dialog) -> Result<Value> {
    ensure!(matches!(d.peer(),Peer::User(u) if u.is_bot()));
    let full: tl::types::users::UserFull = c
        .invoke(&tl::functions::users::GetFullUser {
            id: (&d.peer_ref()).into(),
        })
        .await?
        .into();
    let tl::enums::UserFull::Full(user) = full.full_user;
    let mut commands = vec![];
    if let Some(tl::enums::BotInfo::Info(info)) = user.bot_info {
        if let Some(tl::enums::BotMenuButton::Button(menu)) = info.menu_button {
            commands.push(json!({"kind":"miniApp","text":menu.text,"data":menu.url}));
        }
        for tl::enums::BotCommand::Command(cmd) in info.commands.unwrap_or_default() {
            commands.push(json!({"kind":"text","text":format!("/{}",cmd.command),"description":cmd.description}));
        }
    }
    Ok(Value::Array(commands))
}

type Dialogs = Arc<std::sync::RwLock<HashMap<String, Dialog>>>;

// Return recent chats as soon as the first batch is available. The iterator
// continues on a separate task so opening a chat never waits for older pages.
fn user_status(peer: &Peer) -> Value {
    let Peer::User(user) = peer else {
        return Value::Null;
    };
    use tl::enums::UserStatus::*;
    match user.status() {
        Online(status) => json!({"onlineUntil":status.expires}),
        Offline(status) => json!({"lastSeen":status.was_online}),
        Recently(_) => json!({"label":"Truy cập gần đây"}),
        LastWeek(_) => json!({"label":"Truy cập trong tuần"}),
        LastMonth(_) => json!({"label":"Truy cập trong tháng"}),
        _ => Value::Null,
    }
}

async fn list_dialogs(c: Client, dialogs: Dialogs, q: Value) {
    let full = q["detail"] == true;
    let mut it = c.iter_dialogs().limit(if full { usize::MAX } else { 30 });
    let mut first = true;
    let mut rows = Vec::new();
    let mut seen = Vec::new();
    loop {
        let d = match it.next().await {
            Ok(Some(d)) => d,
            Ok(None) => break,
            Err(_) => {
                if first {
                    error(&q, "Không tải được danh sách Telegram.")
                } else {
                    emit(
                        "warning",
                        json!("Chưa tải hết hội thoại Telegram. Bấm đồng bộ để thử lại."),
                    )
                }
                return;
            }
        };
        let id = d.peer_id().to_string();
        let (unread, pinned, archived, muted, unread_mark) = match &d.raw {
            tl::enums::Dialog::Dialog(r) => {
                let tl::enums::PeerNotifySettings::Settings(settings) = &r.notify_settings;
                let now = std::time::UNIX_EPOCH.elapsed().map_or(0, |t| t.as_secs());
                (
                    r.unread_count,
                    r.pinned,
                    r.folder_id == Some(1),
                    settings
                        .mute_until
                        .is_some_and(|until| until as i64 > now as i64),
                    r.unread_mark,
                )
            }
            _ => continue,
        };
        let kind = match d.peer() {
            Peer::User(_) => "direct",
            Peer::Channel(_) => "channel",
            _ => "group",
        };
        let last = d.last_message.as_ref();
        rows.push(json!({"id":id,"name":d.peer().name().unwrap_or_default(),"kind":kind,"bot":matches!(d.peer(),Peer::User(u) if u.is_bot()),"username":d.peer().username(),"group":kind=="group","last":last.map(list_preview).unwrap_or_default().chars().take(140).collect::<String>(),"lastTs":last.map(|m|m.date().as_millisecond()).unwrap_or(0),"unread":unread,"pinned":pinned,"archived":archived,"muted":muted,"unreadMark":unread_mark,"status":user_status(d.peer()),"contact":matches!(d.peer(),Peer::User(user) if user.contact()),"forum":matches!(d.peer(),Peer::Group(group) if matches!(&group.raw, tl::enums::Chat::Channel(channel) if channel.forum))}));

        seen.push(id.clone());
        let mut dialog = d;
        dialog.last_message = None;
        dialogs.write().unwrap().insert(id, dialog);
        if rows.len() >= if first { 30 } else { 100 } {
            let batch = Value::Array(std::mem::take(&mut rows));
            if first {
                reply(&q, batch);
                first = false;
            } else {
                emit("telegramPage", batch);
            }
        }
    }
    if first {
        reply(&q, Value::Array(rows));
    } else if !rows.is_empty() {
        emit("telegramPage", Value::Array(rows));
    }
    if full {
        emit("telegramComplete", json!(seen));
    }
}

fn random_id() -> Result<i64> {
    let mut bytes = [0; 8];
    fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(i64::from_ne_bytes(bytes))
}

async fn public_peer(client: &Client, name: &str) -> Result<Peer> {
    let name = name.trim().trim_start_matches('@');
    ensure!(
        !name.is_empty()
            && name.len() <= 64
            && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'),
        "Tên Telegram không hợp lệ."
    );
    client
        .resolve_username(name)
        .await?
        .context("Không tìm thấy tên Telegram.")
}

async fn discussion(client: &Client, peer: PeerRef, mid: i32) -> Result<(PeerRef, i32)> {
    use grammers_session::types::{PeerAuth, PeerId};
    let tl::enums::messages::DiscussionMessage::Message(result) = client
        .invoke(&tl::functions::messages::GetDiscussionMessage {
            peer: (&peer).into(),
            msg_id: mid,
        })
        .await?;
    for message in result.messages.iter().rev() {
        let tl::enums::Message::Message(message) = message else {
            continue;
        };
        let tl::enums::Peer::Channel(message_peer) = &message.peer_id else {
            continue;
        };
        let id = PeerId::channel_unchecked(message_peer.channel_id);
        if id == peer.id {
            continue;
        }
        if let Some(channel) = result.chats.iter().find_map(|chat| match chat {
            tl::enums::Chat::Channel(channel) if channel.id == message_peer.channel_id => {
                Some(channel)
            }
            _ => None,
        }) {
            if let Some(hash) = channel.access_hash {
                return Ok((
                    PeerRef {
                        id,
                        auth: PeerAuth::from_hash(hash),
                    },
                    message.id,
                ));
            }
        }
    }
    bail!("Bài đăng chưa có nhóm thảo luận khả dụng.")
}

async fn thread(client: &Client, peer: PeerRef, q: &Value) -> Result<Value> {
    let mid = message_id(q)?;
    let (target, root) = if q["detail"]["discussion"] == true {
        discussion(client, peer, mid).await?
    } else {
        (peer, mid)
    };
    if q["op"] == "tgThreadSend" {
        client
            .send_message(
                target,
                InputMessage::new()
                    .text(q["text"].as_str().context("Nội dung")?)
                    .reply_to(Some(root)),
            )
            .await?;
        return Ok(Value::Null);
    }
    use tl::enums::messages::Messages::*;
    let response = client
        .invoke(&tl::functions::messages::GetReplies {
            peer: (&target).into(),
            msg_id: root,
            offset_id: 0,
            offset_date: 0,
            add_offset: 0,
            limit: 40,
            max_id: 0,
            min_id: 0,
            hash: 0,
        })
        .await?;
    let (messages, users) = match response {
        Messages(value) => (value.messages, value.users),
        Slice(value) => (value.messages, value.users),
        ChannelMessages(value) => (value.messages, value.users),
        NotModified(_) => return Ok(json!([])),
    };
    let names: HashMap<_, _> = users
        .into_iter()
        .filter_map(|user| match user {
            tl::enums::User::User(user) => Some((
                user.id,
                [user.first_name, user.last_name]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(" "),
            )),
            _ => None,
        })
        .collect();
    Ok(json!(messages
        .into_iter()
        .rev()
        .filter_map(|message| {
            let tl::enums::Message::Message(message) = message else {
                return None;
            };
            let sender = match &message.from_id {
                Some(tl::enums::Peer::User(user)) => names
                    .get(&user.user_id)
                    .map(String::as_str)
                    .unwrap_or_default(),
                _ => "",
            };
            Some(json!({"text":message.message,"sender":sender,"ts":i64::from(message.date)*1000}))
        })
        .collect::<Vec<_>>()))
}

fn input_peer_id(peer: &tl::enums::InputPeer) -> Option<String> {
    use grammers_session::types::PeerId;
    Some(
        match peer {
            tl::enums::InputPeer::User(value) => PeerId::user_unchecked(value.user_id),
            tl::enums::InputPeer::Chat(value) => PeerId::chat_unchecked(value.chat_id),
            tl::enums::InputPeer::Channel(value) => PeerId::channel_unchecked(value.channel_id),
            _ => return None,
        }
        .to_string(),
    )
}

async fn folders(client: &Client) -> Result<Value> {
    let tl::enums::messages::DialogFilters::Filters(result) = client
        .invoke(&tl::functions::messages::GetDialogFilters {})
        .await?;
    Ok(json!(result.filters.into_iter().filter_map(|filter| {
        use tl::enums::DialogFilter::*;
        let title = |value: tl::enums::TextWithEntities| match value { tl::enums::TextWithEntities::Entities(value) => value.text };
        let ids = |peers: &[tl::enums::InputPeer]| peers.iter().filter_map(input_peer_id).collect::<Vec<_>>();
        match filter {
            Filter(filter) => Some(json!({
                "id":filter.id,"name":title(filter.title),"contacts":filter.contacts,"nonContacts":filter.non_contacts,
                "groups":filter.groups,"channels":filter.broadcasts,"bots":filter.bots,
                "excludeMuted":filter.exclude_muted,"excludeRead":filter.exclude_read,"excludeArchived":filter.exclude_archived,
                "include":ids(&filter.include_peers),"exclude":ids(&filter.exclude_peers),"pinned":ids(&filter.pinned_peers),
            })),
            Chatlist(filter) => Some(json!({
                "id":filter.id,"name":title(filter.title),"include":ids(&filter.include_peers),"pinned":ids(&filter.pinned_peers),
            })),
            _ => None,
        }
    }).collect::<Vec<_>>()))
}

fn message_row(m: &Message, read_max: i32) -> Value {
    let links = m
        .fmt_entities()
        .into_iter()
        .flatten()
        .filter_map(|e| match e {
            tl::enums::MessageEntity::TextUrl(v) => {
                Some(json!({"start":v.offset,"length":v.length,"url":v.url}))
            }
            tl::enums::MessageEntity::Url(v) => Some(json!({"start":v.offset,"length":v.length})),
            _ => None,
        })
        .collect::<Vec<_>>();
    let media = m.media();
    let web = match &media {
        Some(grammers_client::media::Media::WebPage(page)) => match &page.raw.webpage {
            tl::enums::WebPage::Page(page) => Some(
                json!({"url":page.url,"title":page.title,"site":page.site_name,"description":page.description}),
            ),
            _ => None,
        },
        _ => None,
    };
    let reactions = match &m.raw {
        tl::enums::Message::Message(raw) => raw.reactions.as_ref().map(|reactions| {
            let tl::enums::MessageReactions::Reactions(reactions) = reactions;
            reactions.results.iter().filter_map(|count| {
                let tl::enums::ReactionCount::Count(count) = count;
                if let tl::enums::Reaction::Emoji(emoji) = &count.reaction {
                    Some(json!({"emoji":emoji.emoticon,"count":count.count,"mine":count.chosen_order.is_some()}))
                } else { None }
            }).take(12).collect::<Vec<_>>()
        }),
        _ => None,
    };
    let tg = media.as_ref().and_then(attachments::describe);
    let file = media.as_ref().and_then(attachments::file);
    let notice = service(&m);
    let tg_poll = ext::poll_data(m);
    let text = if tg.is_some() || file.is_some() || tg_poll.is_some() {
        m.text()
    } else {
        preview(&m)
    };
    json!({"mid":format!("{:010}",m.id()),"from":if m.outgoing(){"me"}else{"peer"},"sender":m.sender().and_then(|p|p.name()).unwrap_or_default(),"ts":m.date().as_millisecond(),"markup":markup(m.reply_markup()),"links":links,"notice":notice,"file":file,"tg":tg,"tgPoll":tg_poll,"text":text,"msg_type":"text","web":web,"reactions":reactions,"album":m.grouped_id().map(|id|id.to_string()),"replyMid":m.reply_to_message_id().map(|id|format!("{id:010}")),"pinned":m.pinned(),"seen":m.outgoing() && m.id()<=read_max})
}

fn mention_entities(text: &str, tags: &Value) -> Result<Vec<tl::enums::MessageEntity>> {
    let mut entities = Vec::new();
    let units = text.encode_utf16().collect::<Vec<_>>();
    for tag in tags.as_array().into_iter().flatten() {
        let user_id = tag["id"].as_str().context("Thiếu ID Telegram")?.parse::<i64>()?;
        let start = tag["start"].as_u64().context("Thiếu vị trí tag")? as usize;
        let len = tag["length"].as_u64().context("Thiếu độ dài tag")? as usize;
        ensure!(user_id > 0 && units.get(start) == Some(&64) && len > 1 && len <= units.len()-start,
            "Tag Telegram không hợp lệ");
        entities.push(tl::types::MessageEntityMentionName {
            offset: start as i32, length: len as i32, user_id,
        }.into());
    }
    Ok(entities)
}

fn message_id(q: &Value) -> Result<i32> {
    let id = q["detail"]["mid"].as_str().context("mid")?.parse()?;
    ensure!(id > 0);
    Ok(id)
}

async fn request(c: &Client, d: &Dialog, q: &Value) -> Result<Value> {
    let op = q["op"].as_str().unwrap_or_default();
    let peer = d.peer_ref();
    let read_max = match &d.raw {
        tl::enums::Dialog::Dialog(raw) => raw.read_outbox_max_id,
        _ => 0,
    };
    match op {
        "tgTopics" => {
            let tl::enums::messages::ForumTopics::Topics(result) = c
                .invoke(&tl::functions::messages::GetForumTopics {
                    peer: (&peer).into(),
                    q: None,
                    offset_date: 0,
                    offset_id: 0,
                    offset_topic: 0,
                    limit: 30,
                })
                .await?;
            return Ok(json!(result
                .topics
                .into_iter()
                .filter_map(|topic| match topic {
                    tl::enums::ForumTopic::Topic(topic) if !topic.hidden =>
                        Some(json!({"id":topic.id,"name":topic.title,"closed":topic.closed})),
                    _ => None,
                })
                .collect::<Vec<_>>()));
        }
        "tgThread" | "tgThreadSend" => return thread(c, peer, q).await,
        "tgInvite" | "tgKick" => {
            ensure!(!matches!(d.peer(), Peer::User(_)));
            let user = public_peer(c, q["text"].as_str().context("Tên người dùng")?).await?;
            ensure!(matches!(user, Peer::User(_)));
            let user = user
                .to_ref()
                .await
                .map_err(|err| anyhow::anyhow!(err))?
                .context("Thiếu người dùng")?;
            if op == "tgKick" {
                ensure!(
                    user.id != c.get_me().await?.id(),
                    "Dùng Rời nhóm để thoát tài khoản hiện tại."
                );
                c.kick_participant(peer, user).await?;
            } else if peer.id.kind() == grammers_session::types::PeerKind::Chat {
                c.invoke(&tl::functions::messages::AddChatUser {
                    chat_id: peer.into(),
                    user_id: user.into(),
                    fwd_limit: 0,
                })
                .await?;
            } else {
                c.invoke(&tl::functions::channels::InviteToChannel {
                    channel: peer.into(),
                    users: vec![user.into()],
                })
                .await?;
            }
        }
        "tgInlineQuery" => {
            let bot = public_peer(c, q["detail"]["bot"].as_str().context("bot")?).await?;
            ensure!(matches!(&bot,Peer::User(user) if user.is_bot()));
            let bot = bot
                .to_ref()
                .await
                .map_err(|err| anyhow::anyhow!(err))?
                .context("Thiếu bot")?;
            let query = q["text"].as_str().unwrap_or_default();
            ensure!(query.len() <= 1024);
            let tl::enums::messages::BotResults::Results(result) = c
                .invoke(&tl::functions::messages::GetInlineBotResults {
                    peer: (&peer).into(),
                    bot: bot.into(),
                    query: query.into(),
                    offset: String::new(),
                    geo_point: None,
                })
                .await?;
            let rows = result.results.into_iter().take(25).map(|row| match row {
                tl::enums::BotInlineResult::Result(row) => json!({"id":row.id,"title":row.title,"description":row.description,"type":row.r#type}),
                tl::enums::BotInlineResult::BotInlineMediaResult(row) => json!({"id":row.id,"title":row.title,"description":row.description,"type":row.r#type}),
            }).collect::<Vec<_>>();
            return Ok(json!({"query":result.query_id.to_string(),"rows":rows}));
        }
        "tgInlineSend" => {
            let id = q["detail"]["result"].as_str().context("Kết quả bot")?;
            ensure!(id.len() <= 256);
            c.invoke(&tl::functions::messages::SendInlineBotResult {
                silent: false,
                background: false,
                clear_draft: false,
                hide_via: false,
                peer: (&peer).into(),
                reply_to: None,
                random_id: random_id()?,
                query_id: q["detail"]["query"].as_str().context("query")?.parse()?,
                id: id.to_owned(),
                schedule_date: None,
                send_as: None,
                quick_reply_shortcut: None,
                allow_paid_stars: None,
            })
            .await?;
        }
        "react" => {
            let emoji = q["detail"]["emoji"].as_str().context("emoji")?;
            ensure!(matches!(
                emoji,
                "" | "👍" | "❤️" | "🔥" | "😂" | "😮" | "😢"
            ));
            c.invoke(&tl::functions::messages::SendReaction {
                big: false,
                add_to_recent: false,
                peer: (&peer).into(),
                msg_id: message_id(q)?,
                reaction: Some(if emoji.is_empty() {
                    vec![]
                } else {
                    vec![tl::types::ReactionEmoji {
                        emoticon: emoji.into(),
                    }
                    .into()]
                }),
            })
            .await?;
        }
        "tgUnread" => {
            c.invoke(&tl::functions::messages::MarkDialogUnread {
                unread: q["detail"]["enabled"] == true,
                parent_peer: None,
                peer: tl::types::InputDialogPeer {
                    peer: (&peer).into(),
                }
                .into(),
            })
            .await?;
        }
        "pin" => {
            c.invoke(&tl::functions::messages::ToggleDialogPin {
                pinned: q["detail"]["enabled"] == true,
                peer: tl::types::InputDialogPeer {
                    peer: (&peer).into(),
                }
                .into(),
            })
            .await?;
        }
        "tgArchive" => {
            c.invoke(&tl::functions::folders::EditPeerFolders {
                folder_peers: vec![tl::types::InputFolderPeer {
                    peer: (&peer).into(),
                    folder_id: i32::from(q["detail"]["enabled"] == true),
                }
                .into()],
            })
            .await?;
        }
        "mute" => {
            c.invoke(&tl::functions::account::UpdateNotifySettings {
                peer: tl::types::InputNotifyPeer {
                    peer: (&peer).into(),
                }
                .into(),
                settings: tl::types::InputPeerNotifySettings {
                    show_previews: None,
                    silent: None,
                    sound: None,
                    mute_until: Some(if q["detail"]["enabled"] == true {
                        i32::MAX
                    } else {
                        0
                    }),
                    stories_muted: None,
                    stories_hide_sender: None,
                    stories_sound: None,
                }
                .into(),
            })
            .await?;
        }
        "typing" => {
            c.invoke(&tl::functions::messages::SetTyping {
                peer: (&peer).into(),
                top_msg_id: None,
                action: if q["input"] == false {
                    tl::enums::SendMessageAction::SendMessageCancelAction
                } else {
                    tl::enums::SendMessageAction::SendMessageTypingAction
                },
            })
            .await?;
        }
        "tgInfo" => {
            let mut members = Vec::new();
            if !matches!(d.peer(), Peer::User(_)) {
                let mut iter = c.iter_participants(peer);
                let tags = q["detail"]["mentions"] == true;
                if let Some(query) = q["detail"]["query"].as_str().filter(|v| tags && !v.is_empty()) {
                    iter = iter.filter(tl::types::ChannelParticipantsSearch { q: query.to_string() }.into());
                }
                for _ in 0..if tags { 200 } else { 30 } {
                    let Some(member) = iter.next().await? else {
                        break;
                    };
                    let user = member.user;
                    if tags {
                        if user.is_self() { continue; }
                        members.push(json!({"id":user.id().bare_id_unchecked().to_string(),
                            "name":user.full_name(),"username":user.username()}));
                    } else {
                        members.push(json!(user.full_name()));
                    }
                }
            }
            return Ok(json!(members));
        }
        "clearHistory" => {
            ensure!(matches!(d.peer(), Peer::User(_)));
            loop {
                let result = c.invoke(&tl::functions::messages::DeleteHistory {
                    just_clear: true,
                    revoke: false,
                    peer: peer.into(),
                    max_id: 0,
                    min_date: None,
                    max_date: None,
                }).await?;
                let tl::enums::messages::AffectedHistory::History(page) = result;
                if page.offset == 0 { break; }
            }
        }
        "tgLeave" => {
            ensure!(!matches!(d.peer(), Peer::User(_)));
            c.delete_dialog(peer).await?;
        }
        "search" => {
            let query = q["text"].as_str().context("query")?.trim();
            ensure!(!query.is_empty() && query.len() <= 1024);
            let mut results = c.search_messages(peer).query(query).limit(30);
            let mut rows = Vec::new();
            while let Some(m) = results.next().await? {
                rows.push(message_row(&m, read_max));
            }
            return Ok(json!(rows));
        }
        "tgJump" => {
            let id = message_id(q)?;
            let mut messages = c
                .iter_messages(peer)
                .offset_id(id.saturating_add(1))
                .limit(40);
            let mut rows = Vec::new();
            while let Some(m) = messages.next().await? {
                rows.push(message_row(&m, read_max));
            }
            rows.reverse();
            return Ok(json!(rows));
        }
        "tgEdit" => {
            c.edit_message(peer, message_id(q)?, q["text"].as_str().context("text")?)
                .await?
        }
        "tgDelete" => {
            c.delete_messages(peer, &[message_id(q)?]).await?;
        }
        "tgPinMessage" => {
            if q["detail"]["pinned"] == true {
                c.unpin_message(peer, message_id(q)?).await?;
            } else {
                c.pin_message(peer, message_id(q)?).await?;
            }
        }
        "botMenu" => return bot_menu(c, d).await,
        "tgMiniApp" => {
            ensure!(matches!(d.peer(),Peer::User(user) if user.is_bot()));
            let original_url = q["text"].as_str().context("URL Mini App")?;
            let app_url = url::Url::parse(original_url)?;
            ensure!(
                app_url.scheme() == "https"
                    && app_url.host_str().is_some()
                    && app_url.username().is_empty()
                    && app_url.password().is_none()
            );
            let from_menu = q["detail"]["mid"].is_null();
            let launch_allowed = if from_menu {
                bot_menu(c, d).await?.as_array().is_some_and(|buttons| {
                    buttons
                        .iter()
                        .any(|button| button["kind"] == "miniApp" && button["data"] == original_url)
                })
            } else {
                let msg_id = message_id(q)?;
                let msg = c
                    .get_messages_by_id(peer, &[msg_id])
                    .await?
                    .into_iter()
                    .next()
                    .flatten()
                    .context("Tin nhắn Mini App")?;
                ensure!(msg.peer_id() == d.peer_id());
                markup(msg.reply_markup())["rows"]
                    .as_array()
                    .is_some_and(|rows| {
                        rows.iter()
                            .filter_map(Value::as_array)
                            .flatten()
                            .any(|button| {
                                button["kind"] == "miniApp" && button["data"] == original_url
                            })
                    })
            };
            ensure!(launch_allowed, "Nút Mini App không còn khả dụng.");
            let tl::enums::WebViewResult::Url(result) = c
                .invoke(&tl::functions::messages::RequestWebView {
                    from_bot_menu: from_menu,
                    silent: false,
                    compact: false,
                    fullscreen: false,
                    peer: (&peer).into(),
                    bot: (&peer).into(),
                    url: Some(original_url.to_owned()),
                    start_param: None,
                    theme_params: None,
                    platform: "macos".into(),
                    reply_to: None,
                    send_as: None,
                })
                .await?;
            let launch = url::Url::parse(&result.url)?;
            ensure!(
                launch.scheme() == "https"
                    && launch.host_str().is_some()
                    && launch.username().is_empty()
                    && launch.password().is_none()
            );
            ensure!(
                tokio::task::spawn_blocking(move || std::process::Command::new("/usr/bin/open")
                    .arg(launch.as_str())
                    .status())
                .await??
                .success()
            );
        }
        "botCallback" => {
            let detail = &q["detail"];
            let msg_id = detail["mid"].as_str().context("mid")?.parse::<i32>()?;
            let data = STANDARD.decode(detail["data"].as_str().context("data")?)?;
            ensure!(msg_id > 0 && data.len() <= 64);
            let answer: tl::types::messages::BotCallbackAnswer = c
                .invoke(&tl::functions::messages::GetBotCallbackAnswer {
                    peer: (&peer).into(),
                    msg_id,
                    data: Some(data),
                    game: false,
                    password: None,
                })
                .await?
                .into();
            return Ok(json!({"message":answer.message,"url":answer.url,"alert":answer.alert}));
        }
        "botLink" => {
            let url = url::Url::parse(q["text"].as_str().context("url")?)?;
            ensure!(
                matches!(url.scheme(), "https" | "http")
                    && url.host_str().is_some()
                    && url.username().is_empty()
                    && url.password().is_none()
            );
            ensure!(std::process::Command::new("/usr/bin/open")
                .arg(url.as_str())
                .status()?
                .success());
        }
        "open" | "history" => {
            let before = q["before"]["mid"]
                .as_str()
                .and_then(|x| x.parse().ok())
                .unwrap_or(0);
            let mut it = c.iter_messages(peer).offset_id(before).limit(60);
            let mut rows = vec![];
            while let Some(m) = it.next().await? {
                rows.push(message_row(&m, read_max));
            }
            if op == "open" {
                let client = c.clone();
                tokio::spawn(async move {
                    let _ = client.mark_as_read(peer).await;
                });
            }
            rows.reverse();
            return Ok(Value::Array(rows));
        }
        "read" => {
            c.mark_as_read(peer).await?;
        }
        "send" => {
            let seconds = q["detail"]["schedule"]
                .as_u64()
                .filter(|value| *value <= i32::MAX as u64);
            let text = q["text"].as_str().context("text")?;
            let message = InputMessage::new()
                .text(text)
                .fmt_entities(mention_entities(text, &q["detail"]["mentions"])?)
                .reply_to(message_id(q).ok())
                .silent(q["detail"]["silent"] == true)
                .schedule_date(
                    seconds.map(|time| std::time::UNIX_EPOCH + Duration::from_secs(time)),
                );
            c.send_message(peer, message).await?;
        }
        _ => {
            if let Some(v) = ext::handle_peer_op(c, peer, d.peer(), q).await? {
                return Ok(v);
            }
            bail!("Unsupported");
        }
    }
    Ok(Value::Null)
}
enum TelegramTarget {
    Public(String),
    Invite(String),
}

fn telegram_target(input: &str) -> Result<TelegramTarget> {
    let input = input.trim();
    let name = if let Ok(url) = url::Url::parse(input) {
        ensure!(
            url.scheme() == "https" && matches!(url.host_str(), Some("t.me" | "telegram.me"))
                && url.username().is_empty() && url.password().is_none() && url.port().is_none(),
            "Liên kết Telegram không hợp lệ."
        );
        url.path().trim_matches('/').to_owned()
    } else {
        input.trim_start_matches('@').to_owned()
    };
    if let Some(hash) = name.strip_prefix('+').or_else(|| name.strip_prefix("joinchat/")) {
        ensure!(!hash.is_empty() && hash.len() <= 128 &&
            hash.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')),
            "Mã mời Telegram không hợp lệ.");
        Ok(TelegramTarget::Invite(hash.to_owned()))
    } else {
        ensure!(!name.is_empty() && name.len() <= 64 &&
            name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'),
            "Tên nhóm hoặc kênh không hợp lệ.");
        Ok(TelegramTarget::Public(name))
    }
}

fn telegram_peer_card(peer: &Peer, joined: bool) -> Value {
    json!({"id":peer.id().to_string(),"title":peer.name().unwrap_or_default(),
        "joined":joined,"direct":matches!(peer,Peer::User(_))})
}

async fn inspect_invite(client: &Client, hash: &str) -> Result<Value> {
    use tl::enums::ChatInvite;
    Ok(match client.invoke(&tl::functions::messages::CheckChatInvite { hash: hash.to_owned() }).await? {
        ChatInvite::Already(v) => telegram_peer_card(&Peer::from_raw(client, v.chat), true),
        ChatInvite::Peek(v) => telegram_peer_card(&Peer::from_raw(client, v.chat), false),
        ChatInvite::Invite(v) => json!({"title":v.title,"count":v.participants_count,
            "joined":false,"approval":v.request_needed,"paid":v.subscription_pricing.is_some()}),
    })
}

async fn telegram_link(client: &Client, q: &Value) -> Result<Value> {
    let preview = q["op"] == "tgResolveLink";
    match telegram_target(q["text"].as_str().context("Thiếu liên kết Telegram")?)? {
        TelegramTarget::Invite(hash) => {
            let card = inspect_invite(client, &hash).await?;
            if preview || card["joined"] == true { return Ok(card); }
            ensure!(card["paid"] != true, "Hãy mở Telegram để xem điều kiện đăng ký.");
            let result = client.invoke(&tl::functions::messages::ImportChatInvite {hash:hash.clone()}).await?;
            ensure!(matches!(result, tl::enums::messages::ChatInviteJoinResult::Ok(_)),
                "Liên kết này cần mở trong Telegram.");
            let joined = inspect_invite(client, &hash).await?;
            ensure!(joined["joined"] == true, "Telegram chưa xác nhận tư cách thành viên. Hãy kiểm tra lại sau.");
            Ok(joined)
        }
        TelegramTarget::Public(name) => {
            let peer = public_peer(client, &name).await?;
            let joined = match &peer {
                Peer::Channel(c) => !c.raw.left,
                Peer::Group(g) => matches!(&g.raw,tl::enums::Chat::Channel(c) if !c.left),
                _ => false,
            };
            if preview || joined { return Ok(telegram_peer_card(&peer, joined)); }
            ensure!(matches!(peer, Peer::Group(_) | Peer::Channel(_)), "Đây không phải nhóm hoặc kênh.");
            if let Some(expected) = q["detail"]["expected"].as_str() {
                ensure!(peer.id().to_string() == expected, "Tên Telegram đã đổi chủ. Hãy mở lại liên kết.");
            }
            let reference = peer.to_ref().await.map_err(|err| anyhow::anyhow!(err))?
                .context("Không tìm thấy nhóm hoặc kênh.")?;
            let result = client.invoke(&tl::functions::channels::JoinChannel {
                channel: reference.into(),
            }).await?;
            ensure!(matches!(result, tl::enums::messages::ChatInviteJoinResult::Ok(_)),
                "Liên kết này cần mở trong Telegram.");
            Ok(telegram_peer_card(&peer, true))
        }
    }
}

async fn directory(c: &Client, q: &Value, people: &mut HashMap<String, PeerRef>) -> Result<Value> {
    use grammers_session::types::{PeerAuth, PeerId};
    match q["op"].as_str() {
        Some("people") => {
            let contacts = c.invoke(&tl::functions::contacts::GetContacts { hash: 0 }).await?;
            let mut rows = Vec::new();
            if let tl::enums::contacts::Contacts::Contacts(contacts) = contacts {
                for user in contacts.users {
                    let tl::enums::User::User(u) = user else { continue };
                    let Some(hash) = u.access_hash else { continue };
                    if u.deleted || u.is_self || u.bot { continue }
                    let id = PeerId::user_unchecked(u.id);
                    let name = format!("{} {}",u.first_name.unwrap_or_default(),u.last_name.unwrap_or_default());
                    people.insert(id.to_string(), PeerRef {id,auth:PeerAuth::from_hash(hash)});
                    rows.push(json!({"id":id.to_string(),"name":name.trim(),"username":u.username,"phone":u.phone}));
                }
            }
            Ok(Value::Array(rows))
        }
        Some("newPeer") => {
            let user = public_peer(c,q["text"].as_str().unwrap_or_default()).await?;
            ensure!(matches!(user,Peer::User(_)), "Hãy nhập tên người dùng cá nhân.");
            let peer = user.to_ref().await.map_err(|e|anyhow::anyhow!(e))?.context("Không tìm thấy người dùng")?;
            let id = peer.id.to_string();
            people.insert(id.clone(),peer);
            Ok(json!({"id":id,"name":user.name().unwrap_or_default(),"username":user.username()}))
        }
        Some("tgAddContact") => {
            let peer = people.get(q["id"].as_str().unwrap_or_default()).context("Chọn lại người nhận")?;
            let name = q["text"].as_str().unwrap_or_default().trim();
            ensure!(!name.is_empty(), "Thiếu tên liên hệ");
            c.invoke(&tl::functions::contacts::AddContact {
                add_phone_privacy_exception: false,
                id: peer.into(), first_name: name.to_string(), last_name: String::new(),
                phone: String::new(), note: None,
            }).await?;
            Ok(Value::Null)
        }
        Some("tgIntro") => {
            let id = q["id"].as_str().context("Thiếu người nhận")?;
            let peer = people.get(id).context("Hãy chọn lại người nhận")?;
            let text = q["text"].as_str().unwrap_or_default();
            ensure!(!text.trim().is_empty(), "Tin nhắn trống");
            c.send_message(*peer, InputMessage::new().text(text)).await?;
            Ok(Value::Null)
        }
        _ => bail!("Thao tác không hợp lệ"),
    }
}

async fn worker() -> Result<()> {
    let (id, hash) = match config() {
        Ok(config) => config,
        Err(_) => {
            emit(
                "failed",
                json!("Thiếu cấu hình Telegram trong Sam-AIO-Developer/api.conf."),
            );
            return Ok(());
        }
    };
    let mut key = [0; 32];
    io::stdin().lock().read_exact(&mut key)?;
    let mut media_key = [0;32];
    io::stdin().lock().read_exact(&mut media_key)?;
    let vault = Vault {
        file: PathBuf::from(std::env::args_os().nth(3).context("Profile")?).join("telegram.enc"),
        cipher: Aes256Gcm::new((&key).into()),
    };
    let (tx, mut rx) = tokio::sync::mpsc::channel(32);
    std::thread::spawn(move || {
        for s in io::stdin().lock().lines().map_while(Result::ok) {
            if let Ok(q) = serde_json::from_str(&s) {
                if tx.blocking_send(q).is_err() {
                    break;
                }
            }
        }
    });
    let session = Arc::new(MemorySession::default());
    let saved = vault.restore()?;
    if let Some(dc) = &saved {
        session.set_dc_option(dc).await?;
        session.set_home_dc_id(dc.id).await?
    }
    let SenderPool {
        runner,
        handle,
        mut updates,
    } = SenderPool::with_configuration(
        session.clone(),
        id,
        ConnectionParams {
            device_model: "Sam-AIO macOS".into(),
            ..Default::default()
        },
    );
    let c = Client::new(handle);
    tokio::spawn(runner.run());
    // GetUsers(self) also validates a restored session. Only a 401 requires login.
    let restored = if saved.is_some() {
        match c.get_me().await {
            Ok(user) => Some(user),
            Err(InvocationError::Rpc(e)) if e.code == 401 => None,
            Err(err) => return Err(err.into()),
        }
    } else {
        None
    };
    let me = if let Some(user) = restored {
        user
    } else {
        login(&c, &session, &mut updates, &mut rx, id, hash).await?;
        c.get_me().await?
    };
    vault.save(&session.dc_option(session.home_dc_id()?)?.context("DC")?)?;
    session
        .cache_peer(PeerInfo::User {
            id: me.id().bare_id_unchecked(),
            auth: me
                .to_ref()
                .await
                .map_err(|e| anyhow::anyhow!(e))?
                .map(|p| p.auth),
            bot: Some(false),
            is_self: Some(true),
        })
        .await?;
    let mut stream = c
        .stream_updates(updates, UpdatesConfiguration { catch_up: false })
        .await
        .map_err(|e| anyhow::anyhow!(e))?;
    tokio::spawn(async move {
        while let Ok((u, _, _)) = stream.next_raw().await {
            use grammers_session::types::PeerId;
            use tl::enums::Update::*;
            let typing = match &u {
                UserTyping(v) => Some((PeerId::user_unchecked(v.user_id), &v.action)),
                ChatUserTyping(v) => Some((PeerId::chat_unchecked(v.chat_id), &v.action)),
                ChannelUserTyping(v) if v.top_msg_id.is_none() => {
                    Some((PeerId::channel_unchecked(v.channel_id), &v.action))
                }
                _ => None,
            };
            if let UserStatus(update) = &u {
                let id = PeerId::user_unchecked(update.user_id);
                let status = match &update.status {
                    tl::enums::UserStatus::Online(raw) => json!({"onlineUntil":raw.expires}),
                    tl::enums::UserStatus::Offline(raw) => json!({"lastSeen":raw.was_online}),
                    _ => Value::Null,
                };
                emit("tgStatus", json!({"id":id.to_string(),"status":status}));
            }
            if let Some((id, action)) = typing {
                use tl::enums::SendMessageAction::*;
                if matches!(action, SendMessageTypingAction | SendMessageCancelAction) {
                    emit(
                        "typing",
                        json!({"id":id.to_string(),"active":matches!(action,SendMessageTypingAction)}),
                    );
                }
            }
            if matches!(
                u,
                NewMessage(_)
                    | NewChannelMessage(_)
                    | EditMessage(_)
                    | EditChannelMessage(_)
                    | DeleteMessages(_)
                    | DeleteChannelMessages(_)
                    | ReadHistoryInbox(_)
                    | ReadChannelInbox(_)
                    | ReadHistoryOutbox(_)
                    | ReadChannelOutbox(_)
                    | MessageReactions(_)
                    | PinnedMessages(_)
                    | PinnedChannelMessages(_)
                    | DialogPinned(_)
                    | FolderPeers(_)
                    | DialogUnreadMark(_)
            ) {
                emit("changed", Value::Null)
            }
        }
        emit("failed", json!("Telegram đã ngắt kết nối."));
    });
    let dialogs = Dialogs::default();
    let mut people = HashMap::new();
    let stickers = attachments::Stickers::default();
    let playback = Arc::new(attachments::Playback::new(media_key)?);
    let downloads = Arc::new(tokio::sync::Semaphore::new(1));
    let mut background = None::<tokio::task::JoinHandle<()>>;
    let mut upload = None::<(Value, tokio::task::JoinHandle<()>)>;
    emit("ready", Value::Null);
    while let Some(q) = rx.recv().await {
        if q["op"] == "tgCancel" {
            if let Some((request, task)) = upload.take() {
                if !task.is_finished() {
                    task.abort();
                    error(&request, "Đã hủy gửi tệp Telegram.");
                }
            }
            continue;
        }
        if matches!(
            q["op"].as_str(),
            Some("tgSaved" | "tgSearchGlobal" | "tgSessions" | "tgSessionKill" | "tgStories" | "tgSavedGifs")
        ) {
            let client = c.clone();
            tokio::spawn(async move {
                match ext::handle_global_op(&client, &q).await {
                    Ok(Some(v)) => reply(&q, v),
                    Ok(None) => error(&q, "Lệnh Telegram không hợp lệ."),
                    Err(e) => error(&q, &e.to_string()),
                }
            });
            continue;
        }
        if q["op"] == "tgFolders" {
            match folders(&c).await {
                Ok(value) => reply(&q, value),
                Err(_) => error(&q, "Không tải được thư mục Telegram."),
            }
            continue;
        }
        if matches!(q["op"].as_str(),Some("people"|"newPeer"|"tgIntro"|"tgAddContact")) {
            match directory(&c,&q,&mut people).await {
                Ok(v) => reply(&q,v),
                Err(e) => error(&q,&e.to_string()),
            }
            continue;
        }
        if q["op"] == "tgCreateChat" {
            let title = q["text"].as_str().unwrap_or_default().trim();
            let group = q["detail"]["group"] == true;
            if title.is_empty() || title.chars().count() > 128 {
                error(&q, "Tên phải có từ 1 đến 128 ký tự.");
            } else {
                match c
                    .invoke(&tl::functions::channels::CreateChannel {
                        broadcast: !group,
                        megagroup: group,
                        for_import: false,
                        forum: false,
                        title: title.to_owned(),
                        about: String::new(),
                        geo_point: None,
                        address: None,
                        ttl_period: None,
                    })
                    .await
                {
                    Ok(_) => reply(&q, Value::Null),
                    Err(_) => error(&q, "Telegram không tạo được nhóm hoặc kênh."),
                }
            }
            continue;
        }
        if matches!(q["op"].as_str(), Some("tgJoin" | "tgResolveLink")) {
            let client = c.clone();
            tokio::spawn(async move {
                match tokio::time::timeout(Duration::from_secs(20), telegram_link(&client, &q)).await {
                    Ok(Ok(card)) => reply(&q, card),
                    Ok(Err(err)) if err.to_string().contains("INVITE_REQUEST_SENT") =>
                        reply(&q, json!({"pending":true})),
                    Ok(Err(err)) => error(&q, &err.to_string()),
                    Err(_) => error(&q, "Telegram chưa phản hồi. Hãy thử lại."),
                }
            });
            continue;
        }
        if q["op"] == "list" {
            if q["detail"] == true {
                if let Some(task) = background.take() {
                    task.abort();
                }
                background = Some(tokio::spawn(list_dialogs(c.clone(), dialogs.clone(), q)));
            } else {
                tokio::spawn(list_dialogs(c.clone(), dialogs.clone(), q));
            }
            continue;
        }
        let dialog = dialogs
            .read()
            .unwrap()
            .get(q["id"].as_str().unwrap_or_default())
            .cloned();
        if q["op"] == "avatar" {
            let c = c.clone();
            let d = dialog;
            tokio::spawn(async move {
                let res = if let Some(d) = d {
                    tokio::time::timeout(Duration::from_secs(12), avatar(c, d))
                        .await
                        .ok()
                        .and_then(Result::ok)
                        .unwrap_or_default()
                } else {
                    Value::Null
                };
                reply(&q, res)
            });
            continue;
        }
        if q["op"] == "logout" {
            if let Some((_, task)) = upload.take() {
                task.abort();
            }
            let ok = c.sign_out().await.is_ok();
            fs::remove_file(&vault.file)?;
            reply(&q, Value::Null);
            emit(
                "relink",
                if ok {
                    json!("Liên kết lại Telegram")
                } else {
                    json!("Đã thoát cục bộ. Kiểm tra thiết bị trên Telegram.")
                },
            );
            return Ok(());
        }
        let Some(d) = dialog else {
            error(&q, "Không tìm thấy hội thoại Telegram");
            continue;
        };
        if q["op"] == "file" || q["op"] == "tgInlineFile" {
            if upload.as_ref().is_some_and(|(_, task)| !task.is_finished()) {
                error(&q, "Telegram đang gửi tệp.");
                continue;
            }
            let client = c.clone();
            let request = q.clone();
            upload = Some((
                q,
                tokio::spawn(async move {
                    let result = if request["op"] == "tgInlineFile" {
                        attachments::upload_inline(&client, &d, &request).await
                    } else {
                        attachments::upload(&client, &d, &request).await
                    };
                    match result {
                        Ok(()) => reply(&request, Value::Null),
                        Err(err) => error(&request, &err.to_string()),
                    }
                }),
            ));
            continue;
        }
        if q["op"] == "tgForward" {
            let target = dialogs
                .read()
                .unwrap()
                .get(q["detail"]["target"].as_str().unwrap_or_default())
                .map(Dialog::peer_ref);
            let result = async {
                let target = target.context("Không tìm thấy hội thoại nhận.")?;
                let ids = q["detail"]["ids"]
                    .as_array()
                    .context("Chưa chọn tin nhắn.")?;
                ensure!((1..=100).contains(&ids.len()));
                let ids: Vec<i32> = ids
                    .iter()
                    .map(|id| id.as_str().context("mid")?.parse().map_err(Into::into))
                    .collect::<Result<_>>()?;
                ensure!(ids.iter().all(|id| *id > 0));
                let drop_author = q["detail"]["dropAuthor"] == true;
                let drop_caption = q["detail"]["dropCaption"] == true;
                let silent = q["detail"]["silent"] == true;
                ext::forward_with_options(&c, d.peer_ref(), target, ids, drop_author, drop_caption, silent).await?;
                Ok::<_, anyhow::Error>(())
            }
            .await;
            if result.is_ok() {
                reply(&q, Value::Null);
            } else {
                error(&q, "Không chuyển tiếp được tin nhắn.");
            }
            continue;
        }
        if matches!(
            q["op"].as_str(),
            Some("save" | "tgMedia" | "tgStickers" | "tgStickerPacks" | "tgSendSticker")
        ) {
            let (client, library, slots, player) = (
                c.clone(),
                stickers.clone(),
                downloads.clone(),
                playback.clone(),
            );
            tokio::spawn(async move {
                let _permit = if q["op"] == "tgMedia" || q["op"] == "save" {
                    slots.acquire().await.ok()
                } else {
                    None
                };
                match tokio::time::timeout(
                    Duration::from_secs(if q["op"] == "save" || q["detail"]["play"] == true {
                        7200
                    } else {
                        180
                    }),
                    attachments::handle(&client, &d, &q, library, &player),
                )
                .await
                {
                    Ok(Ok(v)) => reply(&q, v),
                    _ => error(&q, "Không xử lý được tệp Telegram."),
                }
            });
            continue;
        }
        if matches!(
            q["op"].as_str(),
            Some(
                "open"
                    | "history"
                    | "botMenu"
                    | "read"
                    | "search"
                    | "tgJump"
                    | "tgInfo"
                    | "typing"
                    | "tgTopics"
                    | "tgThread"
                    | "tgInlineQuery"
                    | "tgTranslate"
                    | "tgScheduled"
                    | "tgPeerMeta"
                    | "tgDraft"
            )
        ) {
            let client = c.clone();
            tokio::spawn(async move {
                match request(&client, &d, &q).await {
                    Ok(v) => reply(&q, v),
                    Err(_) => error(&q, "Không tải được dữ liệu Telegram."),
                }
            });
            continue;
        }
        match request(&c, &d, &q).await {
            Ok(v) => reply(&q, v),
            Err(_) => error(
                &q,
                "Telegram không thực hiện được thao tác. Kiểm tra mạng hoặc quyền trong hội thoại.",
            ),
        }
    }
    Ok(())
}
pub fn run() {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(3)
        .enable_all()
        .build()
        .unwrap();
    if rt.block_on(worker()).is_err() {
        emit(
            "failed",
            json!("Không kết nối được Telegram. Kiểm tra mạng và thử lại."),
        );
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn telegram_links_are_scoped_to_chat_targets() {
        assert!(matches!(telegram_target("https://t.me/sharetuttrickmmoa06"), Ok(TelegramTarget::Public(s)) if s=="sharetuttrickmmoa06"));
        for link in ["https://t.me/+AbC-d_1","https://telegram.me/joinchat/AbC-d_1"] {
            assert!(matches!(telegram_target(link), Ok(TelegramTarget::Invite(s)) if s=="AbC-d_1"));
        }
        for link in ["https://t.me.example.org/name","https://foo@t.me/name","https://t.me/share/url","https://t.me/+"] {
            assert!(telegram_target(link).is_err());
        }
    }

    use super::*;
    #[test]
    fn membership_messages() {
        use tl::enums::MessageAction as A;
        let added = A::ChatAddUser(tl::types::MessageActionChatAddUser { users: vec![7] });
        assert_eq!(
            membership(&added, "An", Some(7)).unwrap(),
            "An đã tham gia nhóm"
        );
        assert_eq!(
            membership(&added, "Chi", Some(9)).unwrap(),
            "Chi đã thêm 1 thành viên vào nhóm"
        );
        assert_eq!(
            membership(&A::ChatJoinedByRequest, "An", Some(7)).unwrap(),
            "An đã tham gia nhóm"
        );
    }
    #[test]
    fn session_roundtrip_and_wrong_key() -> Result<()> {
        let file = std::env::temp_dir().join(format!(
            "sam-telegram-{}-{}.enc",
            std::process::id(),
            chrono::Utc::now().timestamp_micros()
        ));
        let mut vault = Vault {
            file,
            cipher: Aes256Gcm::new(&[1; 32].into()),
        };
        let mut dc = MemorySession::default().dc_option(2)?.unwrap();
        dc.auth_key = Some([9; 256]);
        assert!(vault.restore()?.is_none());
        vault.save(&dc)?;
        assert!(vault.restore()?.as_ref() == Some(&dc));
        vault.cipher = Aes256Gcm::new(&[2; 32].into());
        assert!(vault.restore().is_err());
        fs::remove_file(vault.file)?;
        Ok(())
    }
    #[test]
    fn keyboard_is_distinct_from_inline_callback() {
        use tl::{enums as e, types as t};
        let inline = t::ReplyInlineMarkup {
            force_reply: false,
            rows: vec![t::KeyboardInlineButtonRow {
                buttons: vec![t::KeyboardInlineButton {
                    style: None,
                    text: "Next".into(),
                    r#type: e::InlineButtonType::Callback(t::InlineButtonTypeCallback {
                        requires_password: false,
                        data: vec![0, 255, 128],
                    }),
                }
                .into()],
            }
            .into()],
        };
        let parsed = markup(Some(inline.into()));
        assert_eq!(parsed["type"], "inline");
        assert_eq!(parsed["rows"][0][0]["kind"], "callback");
        assert_eq!(parsed["rows"][0][0]["data"], "AP+A");
        let reply = t::ReplyKeyboardMarkup {
            resize: true,
            single_use: true,
            selective: false,
            persistent: false,
            force_reply: false,
            placeholder: None,
            rows: vec![t::KeyboardButtonRow {
                buttons: vec![t::KeyboardButton {
                    style: None,
                    text: "Menu".into(),
                    r#type: e::ButtonType::Default,
                }
                .into()],
            }
            .into()],
        };
        let parsed = markup(Some(reply.into()));
        assert_eq!(parsed["type"], "keyboard");
        assert_eq!(parsed["rows"][0][0]["kind"], "text");
        assert_eq!(parsed["once"], true);
    }
}


#[test]
fn mention_after_emoji() -> Result<()> {
    let tags = json!([{"start":3,"length":3,"id":"23456789"}]);
    let entities = mention_entities("🙂 @An", &tags)?;
    assert!(matches!(&entities[0], tl::enums::MessageEntity::MentionName(t)
        if t.user_id == 23456789 && t.offset == 3 && t.length == 3));
    assert!(mention_entities("a @An", &tags).is_err());
    Ok(())
}
