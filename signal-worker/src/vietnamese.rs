use super::*;
use std::{
    collections::VecDeque,
    path::Path,
    sync::{Mutex, OnceLock},
};

static PACK: OnceLock<Value> = OnceLock::new();
static MANUAL: OnceLock<(PathBuf, Mutex<VecDeque<u64>>)> = OnceLock::new();

fn read_pack(path: &Path) -> Option<Value> {
    let raw = std::fs::read(path).ok()?;
    let pack: Value = serde_json::from_slice(&raw).ok()?;
    (pack["version"] == 1
        && ["lex", "emotion", "daily", "chat"]
            .iter()
            .all(|k| pack[k].as_object().is_some_and(|v| !v.is_empty())))
    .then_some(pack)
}

pub fn init(dir: &Path) {
    if let Some(pack) = read_pack(&dir.join("samunc-vi.json")) {
        eprintln!(
            "[{}] samunc vi: lex={} emotion={} dialogue=2",
            now() / 1000,
            pack["lex"].as_object().unwrap().len(),
            pack["emotion"].as_object().unwrap().len()
        );
        let _ = PACK.set(pack);
    }
    let file = dir.join("samunc-manual.json");
    let records = std::fs::read(&file)
        .ok()
        .and_then(|v| serde_json::from_slice(&v).ok())
        .unwrap_or_default();
    let _ = MANUAL.set((file, Mutex::new(records)));
}

pub fn manual(ts: u64) {
    let Some((file, lock)) = MANUAL.get() else {
        return;
    };
    let Ok(mut ids) = lock.lock() else { return };
    ids.push_front(ts);
    ids.truncate(1024);
    let tmp = file.with_extension("tmp");
    if std::fs::write(&tmp, serde_json::to_vec(&*ids).unwrap())
        .and_then(|_| std::fs::rename(tmp, file))
        .is_err()
    {
        eprintln!("samunc vi: cannot persist manual timestamps");
    }
}

fn tokens(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|v| !v.is_empty())
        .map(str::to_lowercase)
        .collect()
}

pub fn guide(text: &str) -> String {
    adapted(text, true)
}
pub fn adapted(text: &str, suggest_length: bool) -> String {
    #[cfg(test)]
    if let Some(p) = std::env::var_os("SAMUNC_VI_TEST") {
        PACK.get_or_init(|| read_pack(Path::new(&p)).unwrap());
    }
    let Some(pack) = PACK.get() else {
        return String::new();
    };
    hints(pack, text, suggest_length)
}

fn hints(pack: &Value, text: &str, suggest_length: bool) -> String {
    let words = tokens(text);
    if words.is_empty() || text.contains("[Sticker]") || text.contains("[Tệp đính kèm]") {
        return String::new();
    }
    let mut gloss = Vec::new();
    let mut expanded = Vec::new();
    for word in &words {
        if let Some(full) = pack["lex"][word]
            .as_str()
            .filter(|v| v.chars().all(char::is_alphabetic))
        {
            let g = format!("{word}≈{full}");
            if gloss.len() < 5 && !gloss.contains(&g) {
                gloss.push(g);
            }
            expanded.push(full);
        } else {
            expanded.push(word.as_str());
        }
    }
    let mut out = String::new();
    if !gloss.is_empty() {
        out.push_str(&format!(
            " Viết tắt có thể hiểu là {}. Không giải thích lại.",
            gloss.join(", ")
        ));
    }
    let phrase = format!(" {} ", expanded.join(" "));
    let mood = pack["emotion"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(k, _)| phrase.contains(&format!(" {k} ")))
        .max_by_key(|(k, _)| k.len())
        .and_then(|(_, v)| v.as_str());
    if !text.contains('?')
        && ![" không ", " chưa ", " chẳng ", " nhưng "]
            .iter()
            .any(|w| phrase.contains(w))
    {
        out.push_str(match mood {
            Some("Sadness" | "Fear") => " Có vẻ đang buồn hoặc lo, nghe và chia sẻ, đừng trêu.",
            Some("Anger") => " Có thể đang bực, tránh đổ thêm dầu vào lửa.",
            Some("Surprise") => " Có thể đang ngạc nhiên, chú ý ý ngầm.",
            Some("Enjoyment") if !text.contains('😭') => {
                " Nếu đang đùa vui thì bắt nhịp nhẹ, xem có phải nói ngược không."
            }
            _ => "",
        });
    }
    if !suggest_length {
        return out;
    }
    let kind = if text.contains('?') {
        "ask"
    } else if words.len() <= 5 {
        "short"
    } else {
        "tell"
    };
    if let (Some(d), Some(c)) = (
        pack["daily"][kind][1].as_u64(),
        pack["chat"][kind][1].as_u64(),
    ) {
        let size = ((d + c) / 2).clamp(4, 12);
        out.push_str(&format!(
            " Ưu tiên gọn khoảng {size} từ nếu hợp, có thể ngắn hơn."
        ));
    }
    out
}

fn style(lines: &[&str], personal: bool) -> String {
    if lines.len() < 3 {
        return String::new();
    }
    let mut sizes: Vec<_> = lines.iter().map(|s| s.split_whitespace().count()).collect();
    sizes.sort_unstable();
    let mut s = format!(
        " Trong chat này Sam thường nhắn khoảng {} từ.",
        sizes[sizes.len() / 2].clamp(2, 16)
    );
    if lines
        .iter()
        .filter(|l| l.starts_with(char::is_lowercase))
        .count()
        * 3
        >= lines.len() * 2
    {
        s.push_str(" Viết thường.");
    }
    if !lines
        .iter()
        .any(|l| l.chars().any(|c| ('🌀'..='🫿').contains(&c)))
    {
        s.push_str(" Hạn chế emoji.");
    }
    let tokens: Vec<_> = lines.iter().map(|l| tokens(l)).collect();
    let count = |w: &str| tokens.iter().filter(|r| r.iter().any(|v| v == w)).count();
    if let Some(end) = ["nha", "nè", "hen", "nhé", "á", "ha", "nhe"]
        .into_iter()
        .find(|w| {
            tokens
                .iter()
                .filter(|r| r.last().is_some_and(|v| v == w))
                .count()
                >= 3
        })
    {
        s.push_str(&format!(" Đôi khi kết bằng ‘{end}’."));
    }
    if count("ko") >= 3 {
        s.push_str(" Có thể viết ko.");
    }
    if personal {
        for (a, b) in [
            ("tao", "mày"),
            ("mình", "bạn"),
            ("tớ", "cậu"),
            ("anh", "em"),
            ("em", "anh"),
            ("a", "e"),
            ("e", "a"),
        ] {
            if tokens
                .iter()
                .filter(|r| r.first().is_some_and(|w| w == a) && r.iter().any(|w| w == b))
                .count()
                >= 3
            {
                s.push_str(&format!(" Sam thường xưng {a}, gọi {b} với người này."));
                break;
            }
        }
    }
    s
}

// Read a single thread. Raw old text stays out of the system prompt.
pub fn memory(
    page: &[(Content, bool)],
    me: ServiceId,
    peer: ServiceId,
    group: bool,
    latest: &str,
) -> (String, String) {
    let mut deleted = HashSet::new();
    let mut mine = Vec::new();
    let mut personal = Vec::new();
    let mut recall = String::new();
    let query = tokens(latest);
    let look_back = [
        "hôm trước",
        "lần trước",
        "hồi nãy",
        "hôm bữa",
        "bữa trước",
        "nhớ vụ",
        "lúc nãy",
        "hôm qua",
    ]
    .iter()
    .any(|s| latest.to_lowercase().contains(s));
    let mut visible = 0;
    let mut best = 1;
    let ids = MANUAL.get().and_then(|(_, lock)| lock.lock().ok());
    for (c, edited) in page {
        let Some(d) = data(c) else { continue };
        if let Some(ts) = d.delete.as_ref().and_then(|v| v.target_sent_timestamp) {
            deleted.insert(ts);
            continue;
        }
        if deleted.contains(&row_time(c))
            || d.is_view_once()
            || d.expire_timer() > 0
            || d.flags() != 0
            || d.reaction.is_some()
            || d.story_context.is_some()
        {
            continue;
        }
        if text(c).is_some() {
            visible += 1;
        }
        let Some(body) = d
            .body
            .as_deref()
            .filter(|s| !s.trim().is_empty() && s.len() <= 1200)
        else {
            continue;
        };
        let own = c.metadata.sender == me;
        let manual = own
            && (matches!(c.body, ContentBody::SynchronizeMessage(_))
                || *edited
                || ids.as_ref().is_some_and(|v| v.contains(&row_time(c))));
        if manual {
            mine.push(body);
            if !group
                || d.quote.as_ref().is_some_and(|q| {
                    q.author_aci.as_deref() == Some(peer.service_id_string().as_str())
                        || q.author_aci_binary.as_deref()
                            == Some(peer.service_id_binary().as_slice())
                })
            {
                personal.push(body);
            }
        }
        if look_back && visible > 10 && (manual || c.metadata.sender == peer) {
            let words = tokens(body);
            let score = query
                .iter()
                .filter(|w| {
                    w.chars().count() >= 3
                        && ![
                            "hôm", "trước", "qua", "nhớ", "bữa", "nãy", "cái", "không", "vậy",
                            "chưa", "lần", "lúc", "hồi",
                        ]
                        .contains(&w.as_str())
                        && words.contains(w)
                })
                .collect::<HashSet<_>>()
                .len();
            if score > best {
                best = score;
                let author = if manual {
                    "Sam"
                } else {
                    "người đang nhắn"
                };
                recall = format!(
                    "{author} từng nói: {}",
                    body.chars().take(180).collect::<String>()
                );
            }
        }
    }
    let tone = if personal.len() >= 3 {
        style(&personal, true)
    } else {
        style(&mine, false)
    };
    (tone, recall)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(ts: u64, who: ServiceId, body: &str, edited: bool) -> (Content, bool) {
        let mut c = crate::tests::sample(ts);
        c.metadata.sender = who;
        if let ContentBody::DataMessage(d) = &mut c.body {
            d.body = Some(body.into());
        }
        (c, edited)
    }
    fn who(id: u128) -> ServiceId {
        ServiceId::Aci(uuid::Uuid::from_u128(id).into())
    }

    #[test]
    fn distinct_speakers_and_unconfirmed_text() {
        let me = who(2);
        let a = who(3);
        let b = who(4);
        let mut rows = vec![];
        for i in 0..3 {
            let mut r = row(11 + i, me, "tao chờ mày nha", true);
            if let ContentBody::DataMessage(d) = &mut r.0.body {
                d.quote = Some(Quote {
                    author_aci: Some(a.service_id_string()),
                    ..Default::default()
                });
            }
            rows.push(r);
        }
        assert!(memory(&rows, me, a, true, "").0.contains("xưng tao"));
        assert!(!memory(&rows, me, b, true, "").0.contains("xưng tao"));
        for r in &mut rows {
            r.1 = false;
        }
        assert!(memory(&rows, me, a, false, "").0.is_empty());
        let other: Vec<_> = (1..=4)
            .map(|i| row(i, me, "mình chờ bạn nha", true))
            .collect();
        assert!(memory(&other, me, b, false, "").0.contains("xưng mình"));
        assert!(memory(&other[..2], me, b, false, "").0.is_empty());
    }

    #[test]
    fn recall_only_visible_and_specific() {
        let me = who(2);
        let peer = who(3);
        let mut rows: Vec<_> = (10..=20).rev().map(|i| row(i, peer, "ok", false)).collect();
        rows.push(row(5, peer, "đơn hàng bánh kem", false));
        let query = "nhớ vụ bánh kem hôm qua không";
        let recall = |rows: &[(Content, bool)]| memory(rows, me, peer, true, query).1;
        assert!(recall(&rows).contains("bánh kem"));
        assert!(memory(&rows, me, who(4), true, query).1.is_empty());
        assert!(
            memory(&rows, me, peer, true, "hôm qua bánh gì")
                .1
                .is_empty()
        );
        assert!(memory(&rows, me, peer, true, "bánh kem").1.is_empty());
        for flag in 0..3 {
            if let ContentBody::DataMessage(d) = &mut rows.last_mut().unwrap().0.body {
                d.is_view_once = Some(flag == 0);
                d.expire_timer = Some(if flag == 1 { 3600 } else { 0 });
            }
            if flag == 2 {
                let mut del = row(21, peer, "", false);
                if let ContentBody::DataMessage(d) = &mut del.0.body {
                    d.delete = Some(Delete {
                        target_sent_timestamp: Some(5),
                    });
                }
                rows.insert(0, del);
            }
            assert!(recall(&rows).is_empty());
        }
    }
    #[test]
    fn pack_signals() {
        let fixture = json!({"lex":{"đc":"được","ko":"không"},"emotion":{"buồn quá":"Sadness"},"daily":{"short":[50,8]},"chat":{"short":[14,5]}});
        let real = std::env::var_os("SAMUNC_VI_TEST").map(|p| read_pack(Path::new(&p)).unwrap());
        let p = real.as_ref().unwrap_or(&fixture);
        let hints = |p: &Value, t: &str| super::hints(p, t, true);
        let h = hints(p, "ko đi đc");
        assert!(
            h.contains("ko≈không") && h.contains("đc≈được") && h.contains("6 từ"),
            "{h}"
        );
        assert!(hints(p, "buồn quá").contains("chia sẻ"));
        assert!(!hints(p, "không buồn quá").contains("chia sẻ"));
        assert!(!hints(p, "t với a e").contains('≈'));
        assert!(hints(p, "[Sticker]").is_empty());
    }
}
