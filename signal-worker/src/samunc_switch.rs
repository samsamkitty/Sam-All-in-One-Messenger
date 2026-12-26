// Signal owns the control channel, independent of the model and reply queues.
use super::*;
use std::{cell::Cell, rc::Rc};

#[derive(Clone)]
pub(super) struct Control {
    group: Option<String>,
    last: Rc<Cell<u64>>,
}

fn parse(text: &str) -> Option<bool> {
    match text.trim().to_ascii_lowercase().as_str() {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}

impl Control {
    pub fn open(profile: &std::path::Path) -> Self {
        let group = std::fs::read_to_string(profile.join("samunc-control-group"))
            .ok()
            .map(|s| s.trim().to_owned())
            .filter(|s| {
                s.strip_prefix("group-")
                    .is_some_and(|id| id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit()))
            });
        if group.is_some() {
            eprintln!("[{}] samunc control: listening", now() / 1000);
        }
        Self {
            group,
            last: Rc::new(Cell::new(now().saturating_sub(1))),
        }
    }

    pub fn local(&self, t: &Thread, q: &Value) -> Option<(u64, bool)> {
        if q["op"] != "send"
            || !q["samunc"].is_null()
            || !q["groupRevision"].is_null()
            || !q["detail"]["replyTs"].is_null()
            || !matches!(t, Thread::Group(_))
            || self.group.as_ref()? != &key(t)
        {
            return None;
        }
        Some((q["detail"]["ts"].as_u64()?, parse(q["text"].as_str()?)?))
    }

    // Stop immediately, even when a previous upload blocks delivery. Only
    // enable after a successful send. The same timestamp deduplicates sync.
    pub fn before_queue(
        &self,
        t: &Thread,
        q: &mut Value,
        bot: &samunc::Shared,
        groups: &group_ai::Shared,
    ) {
        if q["op"] != "send" || !q["samunc"].is_null() || !q["groupRevision"].is_null() {
            return;
        }
        if !q["detail"].is_object() {
            q["detail"] = json!({});
        }
        q["detail"]["ts"] = json!(send_ts(&q["detail"], now()));
        if let Some(cmd @ (_, false)) = self.local(t, q) {
            self.apply(cmd, bot, groups);
        }
    }

    pub fn linked(&self, c: &Content, me: ServiceId) -> Option<(u64, bool)> {
        // Only an authenticated sent-sync from this account, never an inbound
        // group member, a forwarded quote, edit or a reaction.
        if c.metadata.sender != me || !matches!(c.body, ContentBody::SynchronizeMessage(_)) {
            return None;
        }
        let d = data(c)?;
        if d.flags() != 0
            || d.delete.is_some()
            || d.reaction.is_some()
            || d.quote.is_some()
            || d.sticker.is_some()
            || d.story_context.is_some()
            || d.is_view_once()
            || !d.attachments.is_empty()
        {
            return None;
        }
        let on = parse(d.body.as_deref()?)?;
        let g = d
            .group_v2
            .as_ref()?
            .master_key
            .as_deref()?
            .try_into()
            .ok()?;
        if self.group.as_ref()? != &key(&Thread::Group(g)) {
            return None;
        }
        Some((d.timestamp.unwrap_or_else(|| row_time(c)), on))
    }

    pub fn apply(&self, (ts, on): (u64, bool), bot: &samunc::Shared, groups: &group_ai::Shared) {
        if ts <= self.last.get() || ts > now() + 60_000 {
            return;
        }
        self.last.set(ts);
        toggle(on, bot, groups);
        eprintln!("[{}] samunc control: enabled={on}", now() / 1000);
    }
    pub fn ui(&self, on: bool, bot: &samunc::Shared, groups: &group_ai::Shared) {
        self.last.set(now().max(self.last.get()));
        toggle(on, bot, groups);
    }
}

fn toggle(on: bool, bot: &samunc::Shared, groups: &group_ai::Shared) {
    groups.borrow_mut().pause(!on);
    let mut chats = bot.borrow_mut();
    if chats.enabled() != on {
        chats.enable(on);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use presage::proto::{SyncMessage, sync_message::Sent};

    fn setup() -> (Control, Thread, ServiceId) {
        let t = Thread::Group([7; 32]);
        let me = crate::tests::sample(1).metadata.sender;
        (
            Control {
                group: Some(key(&t)),
                last: Rc::new(Cell::new(100)),
            },
            t,
            me,
        )
    }
    fn phone(ts: u64, text: &str) -> Content {
        let mut c = crate::tests::sample(ts);
        let message = DataMessage {
            body: Some(text.to_owned()),
            timestamp: Some(ts),
            group_v2: Some(GroupContextV2 {
                master_key: Some(vec![7; 32]),
                ..Default::default()
            }),
            ..Default::default()
        };
        c.body = ContentBody::SynchronizeMessage(SyncMessage {
            content: Some(SyncContent::Sent(Sent {
                message: Some(message),
                timestamp: Some(ts),
                ..Default::default()
            })),
            ..Default::default()
        });
        c
    }

    #[test]
    fn phone_off_on_replay() {
        let (control, _, me) = setup();
        let bot = samunc::Shared::default();
        let groups = group_ai::Shared::default();
        bot.borrow_mut()
            .select_priority(Some(key(&Thread::Group([9; 32]))));
        let send =
            |ts, text| control.apply(control.linked(&phone(ts, text), me).unwrap(), &bot, &groups);
        send(90, "on");
        assert!(!bot.borrow().enabled());
        send(101, " ON ");
        assert!(bot.borrow().enabled());
        send(102, "off");
        assert!(!bot.borrow().enabled());
        assert!(bot.borrow().priority().is_none());
        send(101, "on");
        assert!(!bot.borrow().enabled());
        send(103, "on");
        assert!(bot.borrow().priority().is_some());
        assert!(bot.borrow_mut().scan_due());
        send(103, "on");
        assert!(!bot.borrow_mut().scan_due());
    }

    #[test]
    fn queued_off_stops_before_delivery_and_on_waits_for_success() {
        let (control, t, _) = setup();
        let groups = group_ai::Shared::default();
        let bot = samunc::Shared::default();
        let group = [9; 32];
        let msg = json!({"op":"send","text":"hello","detail":{"ts":now()+100}});
        let can_reply = || {
            groups
                .borrow()
                .local_call(&Thread::Group(group), &msg)
                .is_some()
        };
        let ts = now();
        control.apply((ts, true), &bot, &groups);
        let mut off = json!({"op":"send","text":"off","detail":{"ts":ts+1}});
        control.before_queue(&t, &mut off, &bot, &groups);
        groups
            .borrow_mut()
            .set(group, &json!({"mode":"auto"}))
            .unwrap();
        assert!(!bot.borrow().enabled() && !can_reply());
        let mut on = json!({"op":"send","text":"on","detail":{"ts":ts+2}});
        control.before_queue(&t, &mut on, &bot, &groups);
        assert!(!bot.borrow().enabled() && !can_reply());
        control.apply(control.local(&t, &on).unwrap(), &bot, &groups);
        control.apply(control.local(&t, &off).unwrap(), &bot, &groups);
        assert!(bot.borrow().enabled() && can_reply());
    }

    #[test]
    fn scope_and_authorship() {
        let (ctl, t, me) = setup();
        let q = json!({"op":"send","text":"oFf","detail":{"ts":102}});
        assert_eq!(ctl.local(&t, &q), Some((102, false)));
        assert_eq!(ctl.local(&Thread::Group([1; 32]), &q), None);
        assert_eq!(ctl.local(&Thread::Contact(me), &q), None);
        for field in ["samunc", "groupRevision"] {
            let mut auto = q.clone();
            auto[field] = json!(3);
            assert!(ctl.local(&t, &auto).is_none());
        }
        for text in ["mai off nha", "online", "on!", "on off", ""] {
            assert!(ctl.linked(&phone(120, text), me).is_none());
        }
        let mut c = phone(121, "on");
        let other = ServiceId::Aci(uuid::Uuid::from_u128(12).into());
        assert!(ctl.linked(&c, other).is_none());
        let mut d = data(&c).unwrap().clone();
        c.body = ContentBody::DataMessage(d.clone());
        assert!(ctl.linked(&c, me).is_none());
        d.group_v2.as_mut().unwrap().master_key = Some(vec![8; 32]);
        c.body = ContentBody::SynchronizeMessage(SyncMessage {
            content: Some(SyncContent::Sent(Sent {
                message: Some(d),
                ..Default::default()
            })),
            ..Default::default()
        });
        assert!(ctl.linked(&c, me).is_none());
    }
}
