use super::{message_id, random_id, tl, Message};
use anyhow::{Context, Result, ensure};
use base64::{engine::general_purpose::STANDARD, Engine};
use grammers_client::{
    peer::Peer,
    session::types::PeerRef,
    Client,
};
use serde_json::{json, Value};
use std::collections::HashMap;

pub(crate) fn poll_data(m: &Message) -> Option<Value> {
    let tl::enums::Message::Message(raw) = &m.raw else {
        return None;
    };
    let Some(tl::enums::MessageMedia::Poll(mp)) = &raw.media else {
        return None;
    };
    let tl::enums::Poll::Poll(poll) = &mp.poll;
    let tl::enums::PollResults::Results(res) = &mp.results;
    let mut voters_by_opt: HashMap<&[u8], (i32, bool, bool)> = HashMap::new();
    if let Some(list) = &res.results {
        for v in list {
            let tl::enums::PollAnswerVoters::Voters(v) = v;
            voters_by_opt.insert(
                v.option.as_slice(),
                (v.voters.unwrap_or(0), v.chosen, v.correct),
            );
        }
    }
    let tl::enums::TextWithEntities::Entities(q) = &poll.question;
    let options: Vec<Value> = poll
        .answers
        .iter()
        .filter_map(|a| {
            let tl::enums::PollAnswer::Answer(a) = a else {
                return None;
            };
            let tl::enums::TextWithEntities::Entities(t) = &a.text;
            let (votes, chosen, correct) = voters_by_opt
                .get(a.option.as_slice())
                .copied()
                .unwrap_or((0, false, false));
            Some(json!({
                "option": STANDARD.encode(&a.option),
                "text": t.text,
                "votes": votes,
                "mine": chosen,
                "correct": correct,
            }))
        })
        .collect();
    Some(json!({
        "question": q.text,
        "allowMultiple": poll.multiple_choice,
        "quiz": poll.quiz,
        "closed": poll.closed,
        "totalVotes": res.total_voters.unwrap_or(0),
        "options": options,
    }))
}

pub(crate) async fn handle_peer_op(
    c: &Client,
    peer: PeerRef,
    raw_peer: &Peer,
    q: &Value,
) -> Result<Option<Value>> {
    let op = q["op"].as_str().unwrap_or_default();
    match op {
        "tgPollCreate" => {
            let question = q["detail"]["question"].as_str().unwrap_or("").trim();
            let opts: Vec<String> = q["detail"]["options"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(|s| s.trim().to_owned()))
                        .filter(|s| !s.is_empty())
                        .take(10)
                        .collect()
                })
                .unwrap_or_default();
            ensure!(
                !question.is_empty() && opts.len() >= 2,
                "Cần câu hỏi và ít nhất 2 lựa chọn"
            );
            let quiz = q["detail"]["quiz"].as_bool().unwrap_or(false);
            let multiple = !quiz && q["detail"]["allowMultiple"].as_bool().unwrap_or(false);
            let answers: Vec<tl::enums::PollAnswer> = opts
                .into_iter()
                .enumerate()
                .map(|(i, text)| {
                    tl::enums::PollAnswer::Answer(tl::types::PollAnswer {
                        text: tl::enums::TextWithEntities::Entities(tl::types::TextWithEntities {
                            text,
                            entities: vec![],
                        }),
                        option: vec![i as u8],
                        media: None,
                        added_by: None,
                        date: None,
                    })
                })
                .collect();
            let correct_answers = if quiz {
                let idx = q["detail"]["correct"].as_u64().unwrap_or(0) as i32;
                Some(vec![idx])
            } else {
                None
            };
            let poll = tl::enums::Poll::Poll(tl::types::Poll {
                id: 0,
                closed: false,
                public_voters: q["detail"]["publicVoters"].as_bool().unwrap_or(false),
                multiple_choice: multiple,
                quiz,
                open_answers: false,
                revoting_disabled: false,
                shuffle_answers: false,
                hide_results_until_close: false,
                creator: false,
                subscribers_only: false,
                question: tl::enums::TextWithEntities::Entities(tl::types::TextWithEntities {
                    text: question.to_owned(),
                    entities: vec![],
                }),
                answers,
                close_period: None,
                close_date: None,
                countries_iso2: None,
                hash: 0,
            });
            c.invoke(&tl::functions::messages::SendMedia {
                silent: false,
                background: false,
                clear_draft: true,
                noforwards: false,
                update_stickersets_order: false,
                invert_media: false,
                allow_paid_floodskip: false,
                peer: peer.into(),
                reply_to: None,
                media: tl::enums::InputMedia::Poll(Box::new(tl::types::InputMediaPoll {
                    poll,
                    correct_answers,
                    attached_media: None,
                    solution: None,
                    solution_entities: None,
                    solution_media: None,
                })),
                message: String::new(),
                random_id: random_id()?,
                reply_markup: None,
                entities: None,
                schedule_date: None,
                schedule_repeat_period: None,
                send_as: None,
                quick_reply_shortcut: None,
                effect: None,
                allow_paid_stars: None,
                suggested_post: None,
            })
            .await?;
            Ok(Some(json!(true)))
        }
        "tgPollVote" => {
            let mid = message_id(q)?;
            let options: Vec<Vec<u8>> = q["detail"]["options"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().and_then(|s| STANDARD.decode(s).ok()))
                        .collect()
                })
                .unwrap_or_default();
            c.invoke(&tl::functions::messages::SendVote {
                peer: peer.into(),
                msg_id: mid,
                options,
            })
            .await?;
            Ok(Some(json!(true)))
        }
        "tgTranslate" => {
            let mid = message_id(q)?;
            let to_lang = q["detail"]["lang"].as_str().unwrap_or("vi").to_owned();
            let res = c
                .invoke(&tl::functions::messages::TranslateText {
                    peer: Some(peer.into()),
                    id: Some(vec![mid]),
                    text: None,
                    to_lang,
                    tone: None,
                })
                .await?;
            let tl::enums::messages::TranslatedText::TranslateResult(res) = res;
            let translated = res
                .result
                .into_iter()
                .map(|t| {
                    let tl::enums::TextWithEntities::Entities(t) = t;
                    t.text
                })
                .collect::<Vec<_>>()
                .join("\n");
            Ok(Some(json!(translated)))
        }
        "tgScheduled" => {
            let res = c
                .invoke(&tl::functions::messages::GetScheduledHistory {
                    peer: peer.into(),
                    hash: 0,
                })
                .await?;
            let msgs = match res {
                tl::enums::messages::Messages::Messages(m) => m.messages,
                tl::enums::messages::Messages::Slice(m) => m.messages,
                tl::enums::messages::Messages::ChannelMessages(m) => m.messages,
                tl::enums::messages::Messages::NotModified(_) => vec![],
            };
            let rows: Vec<Value> = msgs
                .into_iter()
                .filter_map(|m| match m {
                    tl::enums::Message::Message(raw) => Some(json!({
                        "mid": format!("{:010}", raw.id),
                        "text": if raw.message.is_empty() { "[Media hẹn giờ]".to_owned() } else { raw.message },
                        "ts": (raw.date as i64) * 1000,
                    })),
                    _ => None,
                })
                .collect();
            Ok(Some(Value::Array(rows)))
        }
        "tgScheduledSendNow" => {
            let mid = message_id(q)?;
            c.invoke(&tl::functions::messages::SendScheduledMessages {
                peer: peer.into(),
                id: vec![mid],
            })
            .await?;
            Ok(Some(json!(true)))
        }
        "tgScheduledDelete" => {
            let mid = message_id(q)?;
            c.invoke(&tl::functions::messages::DeleteScheduledMessages {
                peer: peer.into(),
                id: vec![mid],
            })
            .await?;
            Ok(Some(json!(true)))
        }
        "tgDraft" => {
            let message = q["text"].as_str().unwrap_or("").to_owned();
            let _ = c
                .invoke(&tl::functions::messages::SaveDraft {
                    no_webpage: false,
                    invert_media: false,
                    reply_to: None,
                    peer: peer.into(),
                    message,
                    entities: None,
                    media: None,
                    effect: None,
                    suggested_post: None,
                    rich_message: None,
                })
                .await;
            Ok(Some(json!(true)))
        }
        "tgTtl" => {
            let period = history_ttl(&q["detail"]["seconds"])?;
            c.invoke(&tl::functions::messages::SetHistoryTtl {
                peer: peer.into(),
                period,
            })
            .await?;
            Ok(Some(json!(true)))
        }
        "tgSendGif" => {
            let id: i64 = q["detail"]["docId"]
                .as_str()
                .and_then(|s| s.parse().ok())
                .context("docId")?;
            let access_hash: i64 = q["detail"]["accessHash"]
                .as_str()
                .and_then(|s| s.parse().ok())
                .context("accessHash")?;
            let file_reference = STANDARD
                .decode(q["detail"]["fileRef"].as_str().unwrap_or(""))
                .unwrap_or_default();
            c.invoke(&tl::functions::messages::SendMedia {
                silent: false,
                background: false,
                clear_draft: false,
                noforwards: false,
                update_stickersets_order: false,
                invert_media: false,
                allow_paid_floodskip: false,
                peer: peer.into(),
                reply_to: None,
                media: tl::enums::InputMedia::Document(tl::types::InputMediaDocument {
                    spoiler: false,
                    id: tl::enums::InputDocument::Document(tl::types::InputDocument {
                        id,
                        access_hash,
                        file_reference,
                    }),
                    video_cover: None,
                    video_timestamp: None,
                    ttl_seconds: None,
                    query: None,
                }),
                message: String::new(),
                random_id: random_id()?,
                reply_markup: None,
                entities: None,
                schedule_date: None,
                schedule_repeat_period: None,
                send_as: None,
                quick_reply_shortcut: None,
                effect: None,
                allow_paid_stars: None,
                suggested_post: None,
            })
            .await?;
            Ok(Some(json!(true)))
        }
        "tgPeerMeta" => {
            let (verified, scam, fake, bot, phone) = match raw_peer {
                Peer::User(u) => match &u.raw {
                    tl::enums::User::User(r) => {
                        (r.verified, r.scam, r.fake, r.bot, r.phone.clone())
                    }
                    _ => (false, false, false, false, None),
                },
                Peer::Group(g) => match &g.raw {
                    tl::enums::Chat::Channel(ch) => (ch.verified, ch.scam, ch.fake, false, None),
                    _ => (false, false, false, false, None),
                },
                Peer::Channel(ch) => (ch.raw.verified, ch.raw.scam, ch.raw.fake, false, None),
                _ => (false, false, false, false, None),
            };
            Ok(Some(json!({
                "id": raw_peer.id().bare_id_unchecked().to_string(),
                "peerId": raw_peer.id().to_string(),
                "name": raw_peer.name().unwrap_or_default(),
                "username": raw_peer.username(),
                "phone": phone,
                "bot": bot,
                "verified": verified,
                "scam": scam,
                "fake": fake,
            })))
        }
        _ => Ok(None),
    }
}

pub(crate) async fn handle_global_op(c: &Client, q: &Value) -> Result<Option<Value>> {
    let op = q["op"].as_str().unwrap_or_default();
    match op {
        "tgSaved" => {
            let me = c.get_me().await?;
            Ok(Some(json!({
                "id": me.id().to_string(),
                "name": "Tin nhắn đã lưu",
                "bareId": me.id().bare_id_unchecked().to_string(),
            })))
        }
        "tgSearchGlobal" => {
            let query = q["text"].as_str().unwrap_or("").trim();
            ensure!(!query.is_empty(), "Nhập từ khóa tìm kiếm");
            let res = c
                .invoke(&tl::functions::messages::SearchGlobal {
                    broadcasts_only: false,
                    groups_only: false,
                    users_only: false,
                    folder_id: None,
                    community: None,
                    q: query.to_owned(),
                    filter: tl::enums::MessagesFilter::InputMessagesFilterEmpty,
                    min_date: 0,
                    max_date: 0,
                    offset_rate: 0,
                    offset_peer: tl::enums::InputPeer::Empty,
                    offset_id: 0,
                    limit: 40,
                })
                .await?;
            let (msgs, chats, users) = match res {
                tl::enums::messages::Messages::Messages(m) => (m.messages, m.chats, m.users),
                tl::enums::messages::Messages::Slice(m) => (m.messages, m.chats, m.users),
                tl::enums::messages::Messages::ChannelMessages(m) => (m.messages, m.chats, m.users),
                tl::enums::messages::Messages::NotModified(_) => (vec![], vec![], vec![]),
            };
            let mut names: HashMap<i64, String> = HashMap::new();
            for u in users {
                if let tl::enums::User::User(u) = u {
                    let full = format!(
                        "{} {}",
                        u.first_name.as_deref().unwrap_or(""),
                        u.last_name.as_deref().unwrap_or("")
                    )
                    .trim()
                    .to_owned();
                    names.insert(u.id, if full.is_empty() { u.id.to_string() } else { full });
                }
            }
            for ch in chats {
                match ch {
                    tl::enums::Chat::Chat(g) => {
                        names.insert(g.id, g.title);
                    }
                    tl::enums::Chat::Channel(ch) => {
                        names.insert(ch.id, ch.title);
                    }
                    _ => {}
                }
            }
            let mut out = Vec::new();
            for m in msgs {
                if let tl::enums::Message::Message(raw) = m {
                    let (peer_key, bare) = match &raw.peer_id {
                        tl::enums::Peer::User(u) => (format!("user:{}", u.user_id), u.user_id),
                        tl::enums::Peer::Chat(g) => (format!("chat:{}", g.chat_id), g.chat_id),
                        tl::enums::Peer::Channel(ch) => {
                            (format!("channel:{}", ch.channel_id), ch.channel_id)
                        }
                    };
                    out.push(json!({
                        "chatId": peer_key,
                        "bareId": bare.to_string(),
                        "chatName": names.get(&bare).cloned().unwrap_or_else(|| bare.to_string()),
                        "mid": format!("{:010}", raw.id),
                        "text": if raw.message.is_empty() { "[Media]".to_owned() } else { raw.message },
                        "ts": (raw.date as i64) * 1000,
                    }));
                }
            }
            Ok(Some(Value::Array(out)))
        }
        "tgSessions" => {
            let res = c
                .invoke(&tl::functions::account::GetAuthorizations {})
                .await?;
            let tl::enums::account::Authorizations::Authorizations(auths) = res;
            let rows: Vec<Value> = auths
                .authorizations
                .into_iter()
                .map(|a| {
                    let tl::enums::Authorization::Authorization(a) = a;
                    json!({
                        "hash": a.hash.to_string(),
                        "current": a.current,
                        "device": a.device_model,
                        "platform": a.platform,
                        "system": a.system_version,
                        "app": format!("{} {}", a.app_name, a.app_version),
                        "ip": a.ip,
                        "country": a.country,
                        "region": a.region,
                        "active": (a.date_active as i64) * 1000,
                    })
                })
                .collect();
            Ok(Some(Value::Array(rows)))
        }
        "tgSessionKill" => {
            let hash: i64 = q["detail"]["hash"]
                .as_str()
                .and_then(|s| s.parse().ok())
                .context("Thiếu mã phiên")?;
            let ok = c
                .invoke(&tl::functions::account::ResetAuthorization { hash })
                .await?;
            Ok(Some(json!(ok)))
        }
        "tgStories" => {
            let res = c
                .invoke(&tl::functions::stories::GetAllStories {
                    next: false,
                    hidden: false,
                    state: None,
                })
                .await?;
            let mut out = Vec::new();
            if let tl::enums::stories::AllStories::Stories(all) = res {
                let mut names: HashMap<i64, String> = HashMap::new();
                for u in all.users {
                    if let tl::enums::User::User(u) = u {
                        let full = format!(
                            "{} {}",
                            u.first_name.as_deref().unwrap_or(""),
                            u.last_name.as_deref().unwrap_or("")
                        )
                        .trim()
                        .to_owned();
                        names.insert(u.id, if full.is_empty() { u.id.to_string() } else { full });
                    }
                }
                for ch in all.chats {
                    match ch {
                        tl::enums::Chat::Chat(g) => {
                            names.insert(g.id, g.title);
                        }
                        tl::enums::Chat::Channel(ch) => {
                            names.insert(ch.id, ch.title);
                        }
                        _ => {}
                    }
                }
                for ps in all.peer_stories {
                    let tl::enums::PeerStories::Stories(ps) = ps;
                    let bare = match ps.peer {
                        tl::enums::Peer::User(u) => u.user_id,
                        tl::enums::Peer::Chat(g) => g.chat_id,
                        tl::enums::Peer::Channel(ch) => ch.channel_id,
                    };
                    let name = names.get(&bare).cloned().unwrap_or_else(|| bare.to_string());
                    let max_read = ps.max_read_id.unwrap_or(0);
                    for st in ps.stories {
                        if let tl::enums::StoryItem::Item(item) = st {
                            out.push(json!({
                                "id": item.id,
                                "name": name,
                                "ts": (item.date as i64) * 1000,
                                "viewed": item.id <= max_read,
                                "caption": item.caption.unwrap_or_else(|| "[Story ảnh/video]".into()),
                            }));
                        }
                    }
                }
            }
            Ok(Some(Value::Array(out)))
        }
        "tgSavedGifs" => {
            let res = c
                .invoke(&tl::functions::messages::GetSavedGifs { hash: 0 })
                .await?;
            let mut out = Vec::new();
            if let tl::enums::messages::SavedGifs::Gifs(g) = res {
                for doc in g.gifs.into_iter().take(48) {
                    if let tl::enums::Document::Document(d) = doc {
                        let mut label = String::new();
                        for attr in &d.attributes {
                            if let tl::enums::DocumentAttribute::Filename(f) = attr {
                                label = f.file_name.clone();
                            }
                        }
                        out.push(json!({
                            "docId": d.id.to_string(),
                            "accessHash": d.access_hash.to_string(),
                            "fileRef": STANDARD.encode(&d.file_reference),
                            "mime": d.mime_type,
                            "size": d.size,
                            "name": if label.is_empty() { format!("GIF #{}", d.id % 10000) } else { label },
                        }));
                    }
                }
            }
            Ok(Some(Value::Array(out)))
        }
        _ => Ok(None),
    }
}

pub(crate) async fn forward_with_options(
    c: &Client,
    from: PeerRef,
    to: PeerRef,
    ids: Vec<i32>,
    drop_author: bool,
    drop_caption: bool,
    silent: bool,
) -> Result<()> {
    if !drop_author && !drop_caption && !silent {
        let sent = c.forward_messages(to, &ids, from).await?;
        ensure!(sent.iter().all(Option::is_some));
        return Ok(());
    }
    let mut random_ids = Vec::with_capacity(ids.len());
    for _ in &ids {
        random_ids.push(random_id()?);
    }
    c.invoke(&tl::functions::messages::ForwardMessages {
        silent,
        background: false,
        with_my_score: false,
        drop_author,
        drop_media_captions: drop_caption,
        noforwards: false,
        allow_paid_floodskip: false,
        from_ephemeral: false,
        from_peer: from.into(),
        id: ids,
        random_id: random_ids,
        to_peer: to.into(),
        top_msg_id: None,
        reply_to: None,
        schedule_date: None,
        schedule_repeat_period: None,
        send_as: None,
        quick_reply_shortcut: None,
        effect: None,
        video_timestamp: None,
        allow_paid_stars: None,
        suggested_post: None,
    })
    .await?;
    Ok(())
}

fn history_ttl(seconds: &serde_json::Value) -> anyhow::Result<i32> {
    seconds.as_u64()
        .filter(|&n| n <= 366 * 86400)
        .map(|n| n as i32)
        .ok_or_else(|| anyhow::anyhow!("Thời gian không hợp lệ"))
}

#[test]
fn history_ttl_validates_before_narrowing() {
    use serde_json::json;
    assert_eq!(history_ttl(&json!(0)).unwrap(), 0);
    assert_eq!(history_ttl(&json!(366 * 86400)).unwrap(), 366 * 86400);
    for invalid in [json!(null), json!(-1), json!(366 * 86400 + 1), json!(1_u64 << 32)] {
        assert!(history_ttl(&invalid).is_err());
    }
}
