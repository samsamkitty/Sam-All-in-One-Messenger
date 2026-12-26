use super::*;
use whatsapp_rust::{
    features::GroupSubject,
    send::RevokeType,
    EditOptions,
};

pub(super) fn init_tables(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS wa_reactions(chat TEXT NOT NULL,mid TEXT NOT NULL,sender TEXT NOT NULL,emoji TEXT NOT NULL,PRIMARY KEY(chat,mid,sender));
         CREATE TABLE IF NOT EXISTS wa_archived(chat TEXT PRIMARY KEY,archived INTEGER NOT NULL DEFAULT 0);
         CREATE TABLE IF NOT EXISTS wa_edited(chat TEXT NOT NULL,mid TEXT NOT NULL,PRIMARY KEY(chat,mid));",
    )?;
    Ok(())
}

/// Handle incoming reactions, edits and revokes in local SQLCipher archive.
pub(super) fn ingest_special(
    db: &Connection,
    chat: &str,
    msg: &wa::Message,
    sender: &str,
) -> Result<bool> {
    let base = msg.get_base_message();
    if let Some(rx) = base.reaction_message.as_option() {
        if let Some(target_id) = rx.key.as_option().and_then(|k| k.id.as_deref()) {
            let emoji = rx.text.as_deref().unwrap_or("");
            if emoji.is_empty() {
                db.execute(
                    "DELETE FROM wa_reactions WHERE chat=? AND mid=? AND sender=?",
                    params![chat, target_id, sender],
                )?;
            } else {
                db.execute(
                    "INSERT INTO wa_reactions(chat,mid,sender,emoji) VALUES(?,?,?,?) ON CONFLICT(chat,mid,sender) DO UPDATE SET emoji=excluded.emoji",
                    params![chat, target_id, sender, emoji],
                )?;
            }
            return Ok(true);
        }
    }
    if let Some(pm) = base.protocol_message.as_option() {
        if pm.r#type == Some(wa::message::protocol_message::Type::REVOKE) {
            if let Some(target_id) = pm.key.as_option().and_then(|k| k.id.as_deref()) {
                db.execute(
                    "DELETE FROM messages WHERE chat=? AND mid=?",
                    params![chat, target_id],
                )?;
                db.execute(
                    "DELETE FROM media WHERE chat=? AND mid=?",
                    params![chat, target_id],
                )?;
                return Ok(true);
            }
        }
        if pm.r#type == Some(wa::message::protocol_message::Type::MESSAGE_EDIT) {
            if let (Some(target_id), Some(edited)) = (
                pm.key.as_option().and_then(|k| k.id.as_deref()),
                pm.edited_message.as_option().and_then(body),
            ) {
                db.execute(
                    "UPDATE messages SET body=? WHERE chat=? AND mid=?",
                    params![edited, chat, target_id],
                )?;
                db.execute(
                    "INSERT OR IGNORE INTO wa_edited(chat,mid) VALUES(?,?)",
                    params![chat, target_id],
                )?;
                return Ok(true);
            }
        }
    }
    Ok(false)
}

pub(super) fn reactions_for_chat(
    db: &Connection,
    chat: &str,
) -> std::collections::HashMap<String, Vec<String>> {
    let mut map: std::collections::HashMap<String, Vec<String>> = Default::default();
    let Ok(mut stmt) = db.prepare("SELECT mid,emoji FROM wa_reactions WHERE chat=?") else {
        return map;
    };
    if let Ok(rows) = stmt.query_map([chat], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))) {
        for (mid, emoji) in rows.flatten() {
            map.entry(mid).or_default().push(emoji);
        }
    }
    map
}

pub(super) fn edited_for_chat(db: &Connection, chat: &str) -> std::collections::HashSet<String> {
    let mut set = std::collections::HashSet::new();
    let Ok(mut stmt) = db.prepare("SELECT mid FROM wa_edited WHERE chat=?") else {
        return set;
    };
    if let Ok(rows) = stmt.query_map([chat], |r| r.get::<_, String>(0)) {
        for mid in rows.flatten() {
            set.insert(mid);
        }
    }
    set
}

pub(super) fn archived_chats(db: &Connection) -> std::collections::HashSet<String> {
    let mut set = std::collections::HashSet::new();
    let Ok(mut stmt) = db.prepare("SELECT chat FROM wa_archived WHERE archived=1") else {
        return set;
    };
    if let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(0)) {
        for c in rows.flatten() {
            set.insert(c);
        }
    }
    set
}

pub(super) async fn handle_op(
    db: &Archive,
    client: &Arc<Client>,
    id: &str,
    jid: &Jid,
    q: &Value,
) -> Result<Option<Value>> {
    let op = q["op"].as_str().unwrap_or("");
    match op {
        "react" => {
            let mid = q["detail"]["mid"]
                .as_str()
                .ok_or_else(|| anyhow!("Thiếu tin nhắn"))?;
            let emoji = q["detail"]["emoji"].as_str().unwrap_or("");
            let (mine, author): (bool, String) = with_db(db, |db| {
                Ok(db.query_row(
                    "SELECT mine,author FROM messages WHERE chat=? AND mid=?",
                    params![id, mid],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?)
            })?;
            let mut key = wa::MessageKey::default();
            key.remote_jid = Some(id.to_owned());
            key.from_me = Some(mine);
            key.id = Some(mid.to_owned());
            key.participant = if id.ends_with("@g.us") && !mine && !author.is_empty() {
                Some(author)
            } else {
                None
            };
            client.send_reaction_raw(jid.clone(), key, emoji).await?;
            with_db(db, |db| {
                if emoji.is_empty() {
                    db.execute(
                        "DELETE FROM wa_reactions WHERE chat=? AND mid=? AND sender='me'",
                        params![id, mid],
                    )?;
                } else {
                    db.execute(
                        "INSERT INTO wa_reactions(chat,mid,sender,emoji) VALUES(?,?,'me',?) ON CONFLICT(chat,mid,sender) DO UPDATE SET emoji=excluded.emoji",
                        params![id, mid, emoji],
                    )?;
                }
                Ok(json!(true))
            })
            .map(Some)
        }
        "waEdit" => {
            let mid = q["detail"]["mid"]
                .as_str()
                .ok_or_else(|| anyhow!("Thiếu tin nhắn"))?;
            let text = q["text"].as_str().unwrap_or("").trim();
            ensure!(!text.is_empty(), "Tin nhắn trống");
            client
                .edit_message_raw(jid.clone(), mid, wa::Message::text(text), EditOptions::default())
                .await?;
            with_db(db, |db| {
                db.execute(
                    "UPDATE messages SET body=? WHERE chat=? AND mid=?",
                    params![text, id, mid],
                )?;
                db.execute(
                    "INSERT OR IGNORE INTO wa_edited(chat,mid) VALUES(?,?)",
                    params![id, mid],
                )?;
                Ok(json!(true))
            })
            .map(Some)
        }
        "waDelete" => {
            let mid = q["detail"]["mid"]
                .as_str()
                .ok_or_else(|| anyhow!("Thiếu tin nhắn"))?;
            client
                .revoke_message_raw(jid.clone(), mid, RevokeType::Sender)
                .await?;
            with_db(db, |db| {
                db.execute("DELETE FROM messages WHERE chat=? AND mid=?", params![id, mid])?;
                db.execute("DELETE FROM media WHERE chat=? AND mid=?", params![id, mid])?;
                Ok(json!(true))
            })
            .map(Some)
        }
        "pin" => {
            let enabled = q["detail"]["enabled"].as_bool().unwrap_or(true);
            if enabled {
                client.chat_actions().pin_chat(jid).await?;
            } else {
                client.chat_actions().unpin_chat(jid).await?;
            }
            with_db(db, |db| {
                db.execute(
                    "UPDATE threads SET pinned=? WHERE chat=?",
                    params![enabled as i64, id],
                )?;
                Ok(json!(true))
            })
            .map(Some)
        }
        "waArchive" => {
            let enabled = q["detail"]["enabled"].as_bool().unwrap_or(true);
            if enabled {
                client.chat_actions().archive_chat(jid, None).await?;
            } else {
                client.chat_actions().unarchive_chat(jid, None).await?;
            }
            with_db(db, |db| {
                db.execute(
                    "INSERT INTO wa_archived(chat,archived) VALUES(?,?) ON CONFLICT(chat) DO UPDATE SET archived=excluded.archived",
                    params![id, enabled as i64],
                )?;
                Ok(json!(true))
            })
            .map(Some)
        }
        "waUnread" => {
            client.chat_actions().mark_chat_as_read(jid, false, None).await?;
            with_db(db, |db| {
                db.execute("UPDATE threads SET unread=MAX(unread,1) WHERE chat=?", [id])?;
                Ok(json!(true))
            })
            .map(Some)
        }
        "search" => {
            let needle = q["text"].as_str().unwrap_or("").trim();
            ensure!(!needle.is_empty(), "Nhập từ khóa");
            let pattern = format!("%{}%", needle.replace('%', "\\%").replace('_', "\\_"));
            with_db(db, |db| {
                let mut stmt = db.prepare(
                    "SELECT mid,ts,body FROM messages WHERE chat=? AND body LIKE ? ESCAPE '\\' ORDER BY ts DESC LIMIT 80",
                )?;
                let mut out: Vec<Value> = stmt
                    .query_map(params![id, pattern], |r| {
                        Ok(json!({
                            "mid": r.get::<_, String>(0)?,
                            "ts": r.get::<_, i64>(1)?,
                            "text": r.get::<_, String>(2)?,
                        }))
                    })?
                    .collect::<rusqlite::Result<_>>()?;
                out.reverse();
                Ok(Value::Array(out))
            })
            .map(Some)
        }
        "forward" => {
            let text = q["text"].as_str().unwrap_or("").trim();
            ensure!(!text.is_empty(), "Tin nhắn trống");
            let msg = wa::Message::text(text);
            let sent = client.send_message(jid.clone(), msg).await?;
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
                        body: text,
                    },
                    false,
                )?;
                Ok(json!(true))
            })
            .map(Some)
        }
        "waPollCreate" => {
            let question = q["detail"]["question"].as_str().unwrap_or("").trim();
            let options: Vec<String> = q["detail"]["options"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(|s| s.trim().to_owned()))
                        .filter(|s| !s.is_empty())
                        .take(12)
                        .collect()
                })
                .unwrap_or_default();
            ensure!(
                !question.is_empty() && options.len() >= 2,
                "Cần câu hỏi và ít nhất 2 lựa chọn"
            );
            let selectable = if q["detail"]["allowMultiple"].as_bool().unwrap_or(false) {
                0
            } else {
                1
            };
            let created = client
                .polls()
                .create(jid.clone(), question, &options, selectable)
                .await?;
            let summary = format!("📊 {} ({})", question, options.join(" · "));
            with_db(db, |db| {
                insert(
                    db,
                    Entry {
                        chat: id,
                        mid: created.send_result().message_id.as_str(),
                        ts: chrono::Utc::now().timestamp_millis(),
                        mine: true,
                        sender: "",
                        author: "",
                        body: &summary,
                    },
                    false,
                )?;
                Ok(json!(true))
            })
            .map(Some)
        }
        "waGroupInfo" => {
            ensure!(id.ends_with("@g.us"), "Chỉ áp dụng cho nhóm");
            let meta = client.groups().fetch_metadata(jid).await?;
            let my_pn = client.pn().map(|j| j.to_non_ad_string()).unwrap_or_default();
            let contacts: std::collections::HashMap<String, String> = with_db(db, |db| {
                let mut stmt = db.prepare("SELECT chat,name FROM contacts")?;
                let map: std::collections::HashMap<_, _> = stmt
                    .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
                    .flatten()
                    .collect();
                Ok(map)
            })
            .unwrap_or_default();
            let members: Vec<Value> = meta
                .participants
                .iter()
                .map(|p| {
                    let pid = p
                        .phone_number
                        .as_ref()
                        .unwrap_or(&p.jid)
                        .to_non_ad_string();
                    let name = contacts.get(&pid).cloned().unwrap_or_else(|| pid.clone());
                    let admin = format!("{:?}", p.participant_type).to_lowercase().contains("admin");
                    json!({
                        "id": p.jid.to_non_ad_string(),
                        "displayId": pid,
                        "name": name,
                        "admin": admin,
                        "isMe": pid == my_pn,
                    })
                })
                .collect();
            Ok(Some(json!({
                "title": meta.subject.unwrap_or_default(),
                "members": members,
            })))
        }
        "waGroupRename" => {
            ensure!(id.ends_with("@g.us"), "Chỉ áp dụng cho nhóm");
            let title = q["detail"]["title"].as_str().unwrap_or("").trim();
            ensure!(!title.is_empty(), "Tên nhóm không được trống");
            let subject = GroupSubject::new(title).map_err(|e| anyhow!("{e:?}"))?;
            client.groups().set_subject(jid.clone(), subject).await?;
            with_db(db, |db| {
                db.execute("UPDATE threads SET name=? WHERE chat=?", params![title, id])?;
                Ok(json!(title))
            })
            .map(Some)
        }
        "waGroupRemove" | "waGroupPromote" | "waGroupDemote" => {
            ensure!(id.ends_with("@g.us"), "Chỉ áp dụng cho nhóm");
            let target: Jid = q["detail"]["member"]
                .as_str()
                .ok_or_else(|| anyhow!("Thiếu thành viên"))?
                .parse()?;
            match op {
                "waGroupRemove" => {
                    client.groups().remove_participants(jid, &[target]).await?;
                }
                "waGroupPromote" => {
                    client.groups().promote_participants(jid, &[target]).await?;
                }
                _ => {
                    client.groups().demote_participants(jid, &[target]).await?;
                }
            }
            Ok(Some(json!(true)))
        }
        "waGroupLeave" => {
            ensure!(id.ends_with("@g.us"), "Chỉ áp dụng cho nhóm");
            client.groups().leave(jid.clone()).await?;
            Ok(Some(json!(true)))
        }
        "waGroupInviteLink" => {
            ensure!(id.ends_with("@g.us"), "Chỉ áp dụng cho nhóm");
            let link = client.groups().get_invite_link(jid.clone(), false).await?;
            Ok(Some(json!(link)))
        }
        "waEphemeral" => {
            let seconds = q["detail"]["seconds"].as_u64().unwrap_or(0) as u32;
            if id.ends_with("@g.us") {
                client.groups().set_ephemeral(jid.clone(), seconds).await?;
            } else {
                client
                    .set_chat_disappearing_timer(jid.clone(), seconds)
                    .await?;
            }
            Ok(Some(json!(true)))
        }
        "waBlock" => {
            ensure!(!id.ends_with("@g.us"), "Chỉ chặn được tài khoản cá nhân");
            let block = q["detail"]["block"].as_bool().unwrap_or(true);
            if block {
                client.blocking().block(jid).await?;
            } else {
                client.blocking().unblock(jid).await?;
            }
            Ok(Some(json!(true)))
        }
        _ => Ok(None),
    }
}
