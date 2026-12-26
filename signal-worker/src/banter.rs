// Detect repeated fragments as well as whole turns. Preserve numbers and negation.
fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(|s| {
            let w = s.to_lowercase();
            match w.as_str() {
                "ko" | "khum" | "hok" | "k" => "không".into(),
                "đc" | "dc" => "được".into(),
                "r" | "rùi" => "rồi".into(),
                "j" => "gì".into(),
                "z" | "v" => "vậy".into(),
                _ => w,
            }
        })
        .collect()
}
fn core(text: &str) -> Vec<String> {
    words(text)
        .into_iter()
        .filter(|s| {
            !matches!(
                s.as_str(),
                "mày"
                    | "tao"
                    | "tui"
                    | "tôi"
                    | "tớ"
                    | "cậu"
                    | "mình"
                    | "bạn"
                    | "anh"
                    | "em"
                    | "t"
                    | "m"
                    | "a"
                    | "e"
                    | "à"
                    | "hả"
                    | "ha"
                    | "nha"
                    | "nhé"
                    | "á"
                    | "ơi"
                    | "vậy"
                    | "thế"
                    | "luôn"
                    | "rồi"
                    | "đấy"
                    | "đó"
                    | "ủa"
                    | "trời"
                    | "haha"
                    | "hehe"
                    | "ghê"
                    | "quá"
                    | "nè"
                    | "vẫn"
                    | "mà"
                    | "cũng"
            )
        })
        .collect()
}

pub fn echoes(answer: &str, source: &str) -> bool {
    let dst = words(answer);
    if dst.is_empty() || source.is_empty() {
        return false;
    }
    let body = core(answer);
    let repeats = |line: &str| {
        let raw = words(line);
        if raw == dst {
            return true;
        }
        let src = core(line);
        if src.is_empty() || body.is_empty() {
            return false;
        }
        if src == body {
            return true;
        }
        let same = body.iter().filter(|w| src.contains(w)).count();
        // Allow a shared topic or a short factual answer, reject near-verbatim retellings.
        (same >= 5 && same * 3 >= body.len() * 2)
            || (same >= 3 && same * 4 >= body.len() * 3)
            || (same >= 2 && same == src.len() && body.len() <= same + 1)
            || (src.len() >= 4 && body.windows(4).any(|p| src.windows(4).any(|q| p == q)))
    };
    repeats(source) || source.split(" / ").flat_map(str::lines).any(repeats)
}

pub fn playful(line: &str, previous: &str) -> bool {
    let lower = line.to_lowercase();
    let has = |list: &[&str]| list.iter().any(|p| lower.contains(p));
    if has(&[
        "nghiêm túc",
        "nói thật",
        "đừng đùa",
        "đừng trêu",
        "đừng chọc",
        "hết đùa",
        "buồn",
        "bệnh",
        "mất việc",
        "đám tang",
        "cấp cứu",
        "đau",
        "khóc",
        "lo quá",
        "stress",
        "xin lỗi",
        "mệt",
        "bực",
        "😭",
        "😢",
        "giúp",
        "mấy giờ",
        "bao nhiêu",
        "ở đâu",
        "khi nào",
        "được không",
        "đc ko",
    ]) {
        return false;
    }
    if has(&[
        "khịa",
        "trêu",
        "chọc",
        "hay quá ha",
        "giỏi quá ha",
        "ghê ta",
        "xạo",
        "nổ vừa",
        "hề hề",
        "tấu hài",
        "đốt chơi",
        "cho vui",
        "giàu rồi",
        "đại gia",
        "đẹp trai",
        "đỉnh chưa",
        "đỉnh không",
        "đỉnh ko",
        "ghê chưa",
        "sợ chưa",
        "haha",
        "hihi",
        "kkk",
        ":))",
        "=))",
        "🤣",
        "😂",
        "😆",
        "😜",
        "🤭",
    ]) {
        return true;
    }
    let prior = previous.to_lowercase();
    ["haha", "=))", ":))", "😂", "🤣", "khịa", "trêu"]
        .iter()
        .any(|s| prior.contains(s))
        && has(&[
            "lại nữa",
            "thua mày",
            "thua luôn",
            "mới ghê",
            "ai cho",
            "thế cơ",
            "vậy luôn",
            "làm gì căng",
            "thì sao",
        ])
}

// Only use a short comeback when the speaker and subject are unambiguous.
// Otherwise leave the conversation to the model. Never recycle a recent line.
pub fn comeback<'a>(line: &str, recent: impl Iterator<Item = &'a str>) -> Option<&'static str> {
    let lower = line.to_lowercase();
    let has = |terms: &[&str]| terms.iter().any(|w| lower.contains(w));
    if !playful(line, "")
        || has(&[
            "nhờ",
            "làm sao để",
            "tại sao",
            "deadline",
            "đừng",
            "giải thích",
            "cần",
            "lỗi",
            "cứu",
            "bị lừa",
        ])
    {
        return None;
    }
    let options = if has(&["đốt chơi", "đốt cho vui"])
        && has(&["đô", "$", "credit", "api", "token"])
    {
        [
            "ví nóng trước máy 🤣",
            "chừa tiền chữa cháy nha",
            "ai cứu cái ví đây",
        ]
    } else if has(&[
        "tao đẹp trai",
        "tui đẹp trai",
        "t đẹp trai",
        "tao đẹp gái",
        "tui đẹp gái",
    ]) {
        [
            "tha cái gương đi 🤣",
            "ai hỏi mà khai",
            "khiêm tốn dữ chưa 😂",
        ]
    } else if has(&[
        "mày giỏi quá ha",
        "mày hay quá ha",
        "ông giỏi quá ha",
        "m hay quá ha",
        "m giỏi quá ha",
    ]) {
        [
            "khen nữa tin thiệt giờ 🤣",
            "nghe mùi khịa nha",
            "khen mà thấy rén",
        ]
    } else if has(&["tao giàu rồi", "tui giàu rồi", "t giàu rồi"]) {
        [
            "bao cà phê nha 😏",
            "chụp màn hình rồi nha",
            "để kiếm quán trước đã 🤣",
        ]
    } else {
        return None;
    };
    let recent: Vec<_> = recent.collect();
    options
        .into_iter()
        .find(|s| !echoes(s, line) && !recent.iter().any(|r| echoes(s, r)))
}

pub fn poor_joke(reply: &str, line: &str) -> bool {
    let han = |c: char| matches!(c, '㐀'..='鿿');
    if reply.contains(han) && !line.contains(han) {
        return true;
    }
    let source = words(line);
    let answer = words(reply);
    if answer.len() > 8
        || answer
            .windows(2)
            .enumerate()
            .any(|(i, pair)| answer[i + 2..].windows(2).any(|other| other == pair))
    {
        return true;
    }
    if answer
        .iter()
        .any(|w| w.chars().any(|c| c.is_ascii_digit()) && !source.contains(w))
    {
        return true;
    }
    let first_person =
        |s: &String| matches!(s.as_str(), "tao" | "tui" | "tớ" | "tôi" | "mình" | "t");
    source.iter().any(first_person)
        && answer.first().is_some_and(first_person)
        && core(reply).iter().any(|w| source.contains(w))
}

// When both drafts fail, only use a short retort for clear self-contradiction.
pub fn contrast(line: &str) -> Option<&'static str> {
    let lower = line.to_lowercase();
    if lower.contains("ăn kiêng")
        && ["ăn", "đặt", "gọi", "mua"]
            .iter()
            .any(|v| lower.contains(&format!("lại {v}")))
    {
        return Some("mai kiêng tiếp ha 🤣");
    }
    if lower.contains("dậy sớm")
        && ["11h", "12h", "trưa", "chiều"]
            .iter()
            .any(|v| lower.contains(v))
    {
        return Some("sớm hơn bữa tối 🤣");
    }
    if ["mới mở máy", "vừa mở máy", "mới vào ca", "vừa đi làm"]
        .iter()
        .any(|s| lower.contains(s))
        && ["muốn tan làm", "muốn tan ca", "đòi về"]
            .iter()
            .any(|s| lower.contains(s))
    {
        return Some("chấm công bằng ý chí hả 🤣");
    }
    if lower.contains("vừa bảo") && lower.contains("lại") {
        return Some("quay xe nhanh dữ 🤣");
    }
    None
}

pub fn sympathy<'a>(line: &str, history: impl Iterator<Item = &'a str>) -> String {
    let lower = line.to_lowercase();
    let preferred = if lower.contains("cả đêm") || lower.contains("mất công") {
        "trời, công sức đổ sông hết 😭"
    } else if lower.contains("lỡ") || lower.contains("chạy mất") {
        "thiếu chút nữa thôi, tiếc ghê"
    } else {
        "nghe thôi cũng thấy mệt giùm"
    };
    let recent: Vec<_> = history.collect();
    [
        preferred,
        "trời ơi, nghe mà nản giùm",
        "gặp vậy ai mà vui nổi",
        "nghe thôi đã thấy oải",
    ]
    .into_iter()
    .find(|s| !echoes(s, line) && !recent.iter().any(|r| echoes(s, r)))
    .unwrap_or("ôi trời 😔")
    .into()
}

pub const HINT: &str = " Đang đùa với bạn thân. Chỉ một câu 3–6 từ, tối đa 8 từ, không giải thích. Bắt đúng một chi tiết rồi bẻ sang một hệ quả hài hước, giả vờ nghiêm túc hoặc tự trêu mình nếu bị chọc. Tạo ý mới ngắn và vui, đừng thuật lại chuyện, hỏi vặn hay chê ngoại hình. Không gượng ép, không bịa chuyện thật.";
pub const RETRY: &str = " Câu trước quá giống lời người ta. Đáp từ phía người nghe bằng một ý mới, bỏ phần tóm tắt. Đừng chỉ thay đại từ hoặc thêm dấu hỏi.";

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repeated_fragments() {
        for (reply, line) in [
            ("Ủa, mày mới mua cái gói à?", "tao mới mua cái gói"),
            (
                "Mai làm cả đêm mà khách vẫn dùng bản đầu 😭",
                "sửa cả đêm / sáng ra khách bảo dùng bản đầu 😭",
            ),
            (
                "cắm vô đốt chơi hả 😄",
                "mới mua / có 20$ / cắm vô đốt chơi",
            ),
            ("anh không đi được rồi à", "e ko đi đc r"),
            (
                "Xe chạy mất rồi à?",
                "tuyệt vời, vừa ra tới bến thì xe chạy mất",
            ),
        ] {
            assert!(echoes(reply, line), "{reply}");
        }
        assert!(!echoes("8h nha", "cà phê mấy giờ vậy?"));
        assert!(!echoes(
            "nhớ chừa tiền mua bình chữa cháy nha",
            "cắm vô đốt chơi"
        ));
        assert!(!echoes("đi được", "đi được không?"));
    }
    #[test]
    fn respects_role_and_recent_context() {
        let line = "mày hay quá ha";
        let first = comeback(line, std::iter::empty()).unwrap();
        let next = comeback(line, std::iter::once(first)).unwrap();
        assert_ne!(first, next);
        assert!(comeback("mày hay quá ha, tao đang buồn", std::iter::empty()).is_none());
        assert!(comeback("ông kia đẹp trai ghê", std::iter::empty()).is_none());
    }
    #[test]
    fn short_only() {
        assert!(!poor_joke("một hai ba bốn năm sáu bảy tám 😄", "haha"));
        assert!(poor_joke("một hai ba bốn năm sáu bảy tám chín", "haha"));
        for input in [
            "20 đô đốt chơi",
            "tao đẹp trai",
            "mày giỏi quá ha",
            "tao giàu rồi",
        ] {
            let mut recent = Vec::new();
            while let Some(reply) = comeback(input, recent.iter().copied()) {
                assert!(words(reply).len() <= 6);
                recent.push(reply);
            }
            assert_eq!(recent.len(), 3);
        }
    }

    #[test]
    fn workday_contrast_needs_both_cues() {
        assert!(contrast("vừa mở máy đã muốn tan ca =))").is_some());
        assert!(contrast("mới mở máy lên").is_none());
        assert!(contrast("muốn tan làm quá").is_none());
    }

    #[test]
    fn switches_tone() {
        assert!(poor_joke("giải馋", "trà sữa"));
        assert!(poor_joke("uống trà sữa thì trà sữa ngon", "ăn kiêng"));
        assert!(poor_joke("tao dậy lúc 10h", "tao dậy 11h"));
        assert!(poor_joke("tui dậy để tập thể dục", "tui dậy muộn"));
        assert!(!poor_joke("gà trống chắc đợi đến khản cổ", "tui dậy 11h"));
        assert!(playful("thế cơ", "lại trêu à 🤣"));
        assert!(!playful("thế cơ", "để xem"));
        assert!(!playful("haha đừng trêu nữa", "haha"));
        assert!(!playful("có chuyện buồn thật haha", ""));
        assert!(!playful("mấy giờ qua vậy 😂", ""));
    }
}
