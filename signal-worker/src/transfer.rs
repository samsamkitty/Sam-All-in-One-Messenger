// Link-and-sync archives are authenticated by libsignal before any frame is read.
// Decode only the fields used by the local timeline. Unknown frames are skipped.
use super::*;
use libsignal_account_keys::BackupKey;
use libsignal_message_backup::{
    frame::{CursorFactory, FramesReader, VerifyHmac},
    key::MessageBackupKey,
    parse::VarintDelimitedReader,
};
use presage::libsignal_service::{
    configuration::Endpoint,
    push_service::{HttpAuth, HttpAuthOverride, PushService},
};
use prost::Message;

#[derive(Clone, Message)]
struct Frame {
    #[prost(message, optional, tag = "2")]
    recipient: Option<Recipient>,
    #[prost(message, optional, tag = "3")]
    chat: Option<Chat>,
    #[prost(message, optional, tag = "4")]
    item: Option<Item>,
}
#[derive(Clone, Message)]
struct Recipient {
    #[prost(uint64, tag = "1")]
    id: u64,
    #[prost(message, optional, tag = "2")]
    contact: Option<Contact>,
    #[prost(message, optional, tag = "3")]
    group: Option<Group>,
    #[prost(bytes = "vec", optional, tag = "5")]
    own: Option<Vec<u8>>,
}
#[derive(Clone, Message)]
struct Contact {
    #[prost(bytes = "vec", tag = "1")]
    aci: Vec<u8>,
    #[prost(string, tag = "11")]
    given: String,
    #[prost(string, tag = "12")]
    family: String,
    #[prost(string, tag = "18")]
    system_given: String,
    #[prost(string, tag = "19")]
    system_family: String,
}
#[derive(Clone, Message)]
struct Group {
    #[prost(bytes = "vec", tag = "1")]
    master: Vec<u8>,
    #[prost(message, optional, tag = "5")]
    snapshot: Option<Snapshot>,
}
#[derive(Clone, Message)]
struct Snapshot {
    #[prost(message, optional, tag = "2")]
    title: Option<Text>,
}
#[derive(Clone, Message)]
struct Chat {
    #[prost(uint64, tag = "1")]
    id: u64,
    #[prost(uint64, tag = "2")]
    recipient: u64,
}
#[derive(Clone, Message)]
struct Item {
    #[prost(uint64, tag = "1")]
    chat: u64,
    #[prost(uint64, tag = "2")]
    author: u64,
    #[prost(uint64, tag = "3")]
    sent: u64,
    #[prost(uint64, tag = "5")]
    expires: u64,
    #[prost(message, optional, tag = "8")]
    incoming: Option<Incoming>,
    #[prost(bytes = "vec", optional, tag = "9")]
    outgoing: Option<Vec<u8>>,
    #[prost(message, optional, tag = "11")]
    standard: Option<Standard>,
    #[prost(message, optional, tag = "13")]
    sticker: Option<StickerMessage>,
}
#[derive(Clone, Message)]
struct Incoming {
    #[prost(bool, tag = "3")]
    read: bool,
}
#[derive(Clone, Message)]
struct Standard {
    #[prost(message, optional, tag = "2")]
    text: Option<Text>,
    #[prost(message, repeated, tag = "3")]
    attachments: Vec<Attachment>,
}
#[derive(Clone, Message)]
struct Text {
    #[prost(string, tag = "1")]
    body: String,
}

#[derive(Clone, Message)]
struct Attachment {
    #[prost(message, optional, tag = "1")]
    pointer: Option<File>,
}
#[derive(Clone, Message)]
struct File {
    #[prost(string, optional, tag = "4")]
    mime: Option<String>,
    #[prost(string, optional, tag = "7")]
    name: Option<String>,
    #[prost(string, optional, tag = "10")]
    caption: Option<String>,
    #[prost(message, optional, tag = "13")]
    locator: Option<Locator>,
}
#[derive(Clone, Message)]
struct Locator {
    #[prost(bytes = "vec", tag = "1")]
    key: Vec<u8>,
    #[prost(uint32, tag = "3")]
    size: u32,
    #[prost(string, optional, tag = "4")]
    cdn_key: Option<String>,
    #[prost(uint32, optional, tag = "5")]
    cdn: Option<u32>,
    #[prost(bytes = "vec", optional, tag = "10")]
    hash: Option<Vec<u8>>,
    #[prost(bytes = "vec", optional, tag = "11")]
    digest: Option<Vec<u8>>,
}
#[derive(Clone, Message)]
struct StickerMessage {
    #[prost(message, optional, tag = "1")]
    sticker: Option<Sticker>,
}
#[derive(Clone, Message)]
struct Sticker {
    #[prost(bytes = "vec", tag = "1")]
    pack: Vec<u8>,
    #[prost(bytes = "vec", tag = "2")]
    key: Vec<u8>,
    #[prost(uint32, tag = "3")]
    id: u32,
    #[prost(string, optional, tag = "4")]
    emoji: Option<String>,
    #[prost(message, optional, tag = "5")]
    data: Option<File>,
}

type Hashes = Vec<(Vec<u8>, Vec<u8>)>;
impl File {
    fn pointer(self, hashes: &mut Hashes) -> Option<presage::proto::AttachmentPointer> {
        use presage::proto::{AttachmentPointer, attachment_pointer::AttachmentIdentifier};
        let loc = self.locator?;
        let key = loc.cdn_key?;
        if key.is_empty()
            || !key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_=".contains(&b))
            || loc.key.len() != 64
        {
            return None;
        }
        let ptr = AttachmentPointer {
            attachment_identifier: Some(AttachmentIdentifier::CdnKey(key)),
            cdn_number: Some(loc.cdn?),
            key: Some(loc.key),
            size: Some(loc.size),
            content_type: self.mime,
            file_name: self.name,
            caption: self.caption,
            digest: loc.digest.filter(|d| d.len() == 32),
            ..Default::default()
        };
        if ptr.digest.is_none() {
            hashes.push((media::pointer_id(&ptr), loc.hash.filter(|h| h.len() == 32)?));
        }
        Some(ptr)
    }
}

fn imported_message(item: Item) -> Option<(DataMessage, Hashes)> {
    let mut hashes = vec![];
    let mut d = DataMessage {
        timestamp: Some(item.sent),
        ..Default::default()
    };
    if let Some(s) = item.sticker.and_then(|m| m.sticker) {
        let ptr = s.data.and_then(|f| f.pointer(&mut hashes));
        d.sticker = Some(presage::proto::data_message::Sticker {
            pack_id: Some(s.pack),
            pack_key: Some(s.key),
            sticker_id: Some(s.id),
            emoji: s.emoji,
            data: ptr,
        });
    } else {
        let standard = item.standard?;
        let mut body = standard.text.map(|t| t.body).unwrap_or_default();
        for a in standard.attachments {
            if let Some(p) = a.pointer.and_then(|f| f.pointer(&mut hashes)) {
                if let Some(caption) = p.caption.as_deref().filter(|s| !s.is_empty() && *s != body)
                {
                    if !body.is_empty() {
                        body.push('\n')
                    }
                    body.push_str(caption);
                }
                d.attachments.push(p);
            } else {
                if !body.is_empty() {
                    body.push('\n')
                }
                body.push_str("[Tệp chỉ có trên điện thoại]");
            }
        }
        if body.trim().is_empty() && d.attachments.is_empty() {
            return None;
        }
        d.body = Some(body);
    }
    Some((d, hashes))
}

fn recipient(r: Recipient, me: ServiceId) -> Option<(Thread, String)> {
    if r.own.is_some() {
        return Some((Thread::Contact(me), "Ghi chú cá nhân".into()));
    }
    if let Some(c) = r.contact {
        let uid = uuid::Uuid::from_slice(&c.aci).ok()?;
        let mut name = format!("{} {}", c.system_given, c.system_family);
        if name.trim().is_empty() {
            name = format!("{} {}", c.given, c.family)
        }
        return Some((
            Thread::Contact(ServiceId::Aci(uid.into())),
            name.trim().to_owned(),
        ));
    }
    let g = r.group?;
    Some((
        Thread::Group(g.master.try_into().ok()?),
        g.snapshot
            .and_then(|s| s.title)
            .map(|t| t.body)
            .unwrap_or_default(),
    ))
}

async fn import<R: futures::AsyncRead + Unpin + VerifyHmac>(
    reader: R,
    db: &SqlitePool,
    me: ServiceId,
) -> Result<usize> {
    let mut frames = VarintDelimitedReader::new(reader);
    frames
        .read_next_with_max_len(1024 * 1024)
        .await?
        .context("Thiếu đầu tệp")?;
    let mut tx = db.begin().await?;
    let mut recipients = HashMap::new();
    let mut chats = HashMap::new();
    let mut count = 0;
    while let Some(bytes) = frames.read_next_with_max_len(16 * 1024 * 1024).await? {
        let frame = Frame::decode(bytes.as_ref())?;
        if let Some(r) = frame.recipient {
            let id = r.id;
            if let Some((t, name)) = recipient(r, me) {
                if !name.is_empty() {
                    sqlx::query("INSERT OR REPLACE INTO sam_names(id,name) VALUES(?,?)")
                        .bind(key(&t))
                        .bind(name)
                        .execute(&mut *tx)
                        .await?;
                }
                recipients.insert(id, t);
            }
        }
        if let Some(c) = frame.chat {
            let Some(t) = recipients.get(&c.recipient) else {
                continue;
            };
            let thread:i64=match t{
            Thread::Contact(s)=>sqlx::query_scalar("INSERT INTO threads(recipient_id) VALUES(?) ON CONFLICT DO UPDATE SET recipient_id=excluded.recipient_id RETURNING id").bind(s.raw_uuid()).fetch_one(&mut *tx).await?,
            Thread::Group(g)=>sqlx::query_scalar("INSERT INTO threads(group_master_key) VALUES(?) ON CONFLICT DO UPDATE SET group_master_key=excluded.group_master_key RETURNING id").bind(g.as_slice()).fetch_one(&mut *tx).await?,
        };
            chats.insert(c.id, thread);
        }
        let Some(item) = frame.item else { continue };
        if item.expires != 0 || item.sent == 0 || item.sent > now().saturating_add(86400000) {
            continue;
        }
        let Some(&thread) = chats.get(&item.chat) else {
            continue;
        };

        let sender = if item.outgoing.is_some() {
            me
        } else if let Some(Thread::Contact(who)) = recipients.get(&item.author) {
            *who
        } else {
            continue;
        };
        let sent = item.sent;
        let read = item.incoming.as_ref().is_some_and(|i| i.read);
        let Some((message, hashes)) = imported_message(item) else {
            continue;
        };
        let raw = ContentBody::DataMessage(message)
            .into_proto()
            .encode_to_vec();
        let added=sqlx::query("INSERT OR IGNORE INTO thread_messages(ts,thread_id,sender_service_id,sender_device_id,destination_service_id,needs_receipt,unidentified_sender,content_body,was_plaintext,pni_verified) VALUES(?,?,?,1,?,0,0,?,0,NULL)")
        .bind(sent as i64).bind(thread).bind(sender.service_id_string()).bind(me.service_id_string()).bind(raw).execute(&mut *tx).await?.rows_affected();
        if added == 0 {
            continue;
        }
        count += 1;
        sqlx::query("DELETE FROM sam_expiry WHERE thread_id=? AND ts=?")
            .bind(thread)
            .bind(sent as i64)
            .execute(&mut *tx)
            .await?;
        for (id, hash) in hashes {
            sqlx::query(
                "INSERT OR REPLACE INTO sam_transfer_hash(id,hash,thread_id,ts) VALUES(?,?,?,?)",
            )
            .bind(id)
            .bind(hash)
            .bind(thread)
            .bind(sent as i64)
            .execute(&mut *tx)
            .await?;
        }
        if read {
            sqlx::query("INSERT INTO sam_read(thread_id,ts) VALUES(?,?) ON CONFLICT(thread_id) DO UPDATE SET ts=max(ts,excluded.ts)").bind(thread).bind(sent as i64).execute(&mut *tx).await?;
        }
    }
    frames.into_inner().verify_hmac().await?;
    tx.commit().await?;
    Ok(count)
}

pub(super) async fn receive(client: &Client, db: &SqlitePool, secret: [u8; 32]) -> Result<usize> {
    let reg = client.registration_data();
    let service = PushService::new(reg.signal_servers, None, "Sam-AIO");
    // Presage doesn't yet expose transfer_archive. Use this linked device's own
    // registration only for the authenticated Signal service, never the CDN.
    let mut registration = serde_json::to_value(reg)?;
    let auth = HttpAuthOverride::Identified(HttpAuth {
        username: format!(
            "{}.{}",
            reg.service_ids.aci,
            reg.device_id.context("Thiếu thiết bị")?
        ),
        password: registration["password"]
            .take()
            .as_str()
            .context("Thiếu phiên")?
            .to_owned(),
    });
    drop(registration);
    let info: Value = loop {
        let response = service
            .request(
                reqwest::Method::GET,
                Endpoint::service("/v1/devices/transfer_archive?timeout=40"),
                auth.clone(),
            )?
            .send()
            .await?
            .error_for_status()?;
        if response.status() == reqwest::StatusCode::NO_CONTENT {
            tokio::time::sleep(Duration::from_secs(1)).await;
            continue;
        }
        break serde_json::from_slice(&response.bytes().await?)?;
    };
    if info["error"] == "CONTINUE_WITHOUT_UPLOAD" {
        return Ok(0);
    }
    let cdn = u32::try_from(info["cdn"].as_u64().context("Thiếu CDN")?)?;
    let path = info["key"].as_str().context("Thiếu tệp")?;
    ensure!(
        !path.is_empty()
            && path
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_=".contains(&b))
    );
    let mut response = service
        .request(
            reqwest::Method::GET,
            Endpoint::cdn(cdn, format!("attachments/{path}")),
            HttpAuthOverride::Unidentified,
        )?
        .send()
        .await?
        .error_for_status()?;
    let mut encrypted = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        ensure!(
            encrypted.len() + chunk.len() <= 256 * 1024 * 1024,
            "Gói tin quá lớn"
        );
        encrypted.extend_from_slice(&chunk);
    }
    let key: &BackupKey = (&secret).into();
    let aci = reg.service_ids.aci();
    let message_key = MessageBackupKey::derive(key, &key.derive_backup_id(&aci), None);
    let reader = FramesReader::new(&message_key, CursorFactory::new(&encrypted)).await?;
    import(reader, db, aci.into()).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use hmac::{Hmac, KeyInit, Mac};
    use presage::store::Store;
    use std::io::Write;
    #[tokio::test]
    async fn encrypted_link_archive() -> Result<()> {
        let me = ServiceId::Aci(uuid::Uuid::from_u128(1).into());
        let peer = uuid::Uuid::from_u128(2);
        let mut raw = vec![2, 8, 1];
        for recipient in [
            Recipient {
                id: 1,
                own: Some(vec![]),
                ..Default::default()
            },
            Recipient {
                id: 2,
                contact: Some(Contact {
                    aci: peer.as_bytes().to_vec(),
                    given: "An".into(),
                    ..Default::default()
                }),
                ..Default::default()
            },
            Recipient {
                id: 3,
                group: Some(Group {
                    master: vec![7; 32],
                    ..Default::default()
                }),
                ..Default::default()
            },
        ] {
            Frame {
                recipient: Some(recipient),
                ..Default::default()
            }
            .encode_length_delimited(&mut raw)?;
        }
        for chat in 2..=3 {
            Frame {
                chat: Some(Chat {
                    id: chat,
                    recipient: chat,
                }),
                ..Default::default()
            }
            .encode_length_delimited(&mut raw)?;
            let media_file = |name: &str| Attachment {
                pointer: Some(File {
                    name: Some(name.into()),
                    locator: Some(Locator {
                        cdn_key: Some("example".into()),
                        cdn: Some(3),
                        key: vec![7; 64],
                        size: 20,
                        hash: Some(vec![3; 32]),
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
            };
            for sent in 100..104 {
                Frame {
                    item: Some(Item {
                        chat,
                        author: if sent == 101 { 1 } else { 2 },
                        sent,
                        expires: if sent == 102 { 1000 } else { 0 },
                        incoming: (sent != 101).then_some(Incoming { read: true }),
                        outgoing: (sent == 101).then(Vec::new),
                        sticker: (sent == 103).then(|| StickerMessage {
                            sticker: Some(Sticker {
                                pack: vec![1; 16],
                                key: vec![2; 32],
                                id: 3,
                                ..Default::default()
                            }),
                        }),
                        standard: (sent != 103).then(|| Standard {
                            attachments: vec![media_file("pic.jpg"), media_file("clip.mp4")],
                            text: Some(Text {
                                body: format!("Tin {sent}"),
                            }),
                        }),
                    }),
                    ..Default::default()
                }
                .encode_length_delimited(&mut raw)?;
            }
        }
        let k = MessageBackupKey {
            aes_key: [2; 32],
            hmac_key: [4; 32],
        };
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        gz.write_all(&raw)?;
        let mut encrypted = vec![5; 16];
        let cipher =
            signal_crypto::aes_256_cbc_encrypt(&gz.finish()?, &k.aes_key, &encrypted).unwrap();
        encrypted.extend(cipher);
        let mut mac = Hmac::<Sha256>::new_from_slice(&k.hmac_key).unwrap();
        mac.update(&encrypted);
        encrypted.extend(mac.finalize().into_bytes());
        let file =
            std::env::temp_dir().join(format!("sam-transfer-{}-{}.db", std::process::id(), now()));
        let (store, db) = database(&file, "sample").await?;
        for expected in [6, 0] {
            let reader = FramesReader::new(&k, CursorFactory::new(&encrypted)).await?;
            assert_eq!(import(reader, &db, me).await?, expected);
        }
        encrypted[25] ^= 1;
        assert!(
            FramesReader::new(&k, CursorFactory::new(&encrypted))
                .await
                .is_err()
        );
        let mut inbox = Inbox {
            db,
            peers: HashMap::new(),
            names: HashMap::new(),
            summaries: HashMap::new(),
            last_directory_sync: None,
            me,
        };
        let list = inbox.list(&store).await?;
        assert_eq!(list.as_array().unwrap().len(), 2);
        assert!(list.as_array().unwrap().iter().any(|r| r["name"] == "An"));
        for t in [
            Thread::Contact(ServiceId::Aci(peer.into())),
            Thread::Group([7; 32]),
        ] {
            let rows = inbox.history(&store, &t, 999).await?;
            assert_eq!(rows.as_array().unwrap().len(), 3);
            assert_eq!(rows[0]["signal"]["items"][0]["kind"], "photo");
            assert_eq!(rows[0]["signal"]["items"][1]["kind"], "video");
            assert_eq!(rows[2]["signal"]["items"][0]["kind"], "sticker");
            let content = store.message(&t, 100).await?.unwrap();
            let ptr = &data(&content).unwrap().attachments[0];
            let hash: Vec<u8> =
                sqlx::query_scalar("SELECT hash FROM sam_transfer_hash WHERE id=? LIMIT 1")
                    .bind(media::pointer_id(ptr))
                    .fetch_one(&inbox.db)
                    .await?;
            assert_eq!(hash, vec![3; 32]);
            assert_eq!(rows[1]["from"], "me");
            assert_eq!(rows[0]["text"], "Tin 100");
            assert_eq!(list[0]["unread"], 0);
        }
        inbox.db.close().await;
        store.close().await?;
        std::fs::remove_file(file)?;
        Ok(())
    }
}
