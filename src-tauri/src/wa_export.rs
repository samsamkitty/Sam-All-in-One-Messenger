// Local, read-only copies of WhatsApp text exports. These IDs never go to WhatsApp.
use anyhow::{ensure, Context, Result};
use chrono::{Local, NaiveDate};
use rusqlite::{params, Connection};
use sha2::{Digest, Sha256};
use std::{io::Read, path::Path};

pub fn load(db: &mut Connection, path: &Path) -> Result<String> {
    let file = std::fs::File::open(path)?;
    let mut text = String::new();
    const LIMIT: u64 = 32 * 1024 * 1024;
    if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
    {
        let mut zip = zip::ZipArchive::new(file)?;
        let index = zip
            .file_names()
            .enumerate()
            .filter_map(|(i, name)| name.ok().map(|n| (i, n.into_owned())))
            .filter(|(_, name)| {
                !name.starts_with("__MACOSX/") && name.to_lowercase().ends_with(".txt")
            })
            .min_by_key(|(_, name)| !name.ends_with("_chat.txt"))
            .map(|(i, _)| i)
            .context("ZIP không có tệp hội thoại .txt")?;
        zip.by_index(index)?
            .take(LIMIT + 1)
            .read_to_string(&mut text)?;
    } else {
        file.take(LIMIT + 1).read_to_string(&mut text)?;
    }
    ensure!(text.len() <= LIMIT as usize, "Văn bản vượt 32 MB");
    save(
        db,
        path.file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("WhatsApp"),
        &text,
    )
}

fn save(db: &mut Connection, title: &str, text: &str) -> Result<String> {
    let id = format!("export:{:x}", Sha256::digest(text.as_bytes()));
    let date = regex::Regex::new(
        r"(?i)^\[?(\d{1,4})[/.-](\d{1,2})[/.-](\d{1,4}),?\s+(\d{1,2}):(\d{2})(?::(\d{2}))?\s*(AM|PM)?(?:\]|\s+-)\s*(.*)$",
    )?;
    let mut records: Vec<(i64, String, String)> = Vec::new();
    let clean = text.replace(['\u{feff}', '\u{200e}', '\u{200f}'], "");
    let us = clean
        .lines()
        .filter_map(|l| date.captures(l))
        .find_map(|c| {
            let a = c[1].parse::<u32>().ok()?;
            let b = c[2].parse::<u32>().ok()?;
            if a > 12 {
                Some(false)
            } else if b > 12 {
                Some(true)
            } else {
                None
            }
        })
        .unwrap_or_else(|| {
            clean
                .lines()
                .take(20)
                .any(|l| date.captures(l).is_some_and(|c| c.get(7).is_some()))
        });
    for line in clean.lines() {
        let Some(c) = date.captures(line) else {
            if let Some((_, _, last)) = records.last_mut() {
                last.push('\n');
                last.push_str(line)
            }
            continue;
        };
        let mut day = c[1].parse::<u32>()?;
        let mut month = c[2].parse::<u32>()?;
        let mut year = c[3].parse::<u32>()?;
        if c[1].len() == 4 {
            std::mem::swap(&mut year, &mut day)
        } else if us {
            std::mem::swap(&mut month, &mut day)
        }
        if year < 100 {
            year += 2000
        }
        let mut hour = c[4].parse::<u32>()?;
        if let Some(period) = c.get(7) {
            hour = hour % 12
                + if period.as_str().eq_ignore_ascii_case("PM") {
                    12
                } else {
                    0
                }
        }
        let stamp = NaiveDate::from_ymd_opt(year as i32, month, day)
            .and_then(|d| {
                d.and_hms_opt(
                    hour,
                    c[5].parse().ok()?,
                    c.get(6).map_or(0, |s| s.as_str().parse().unwrap_or(0)),
                )
            })
            .and_then(|d| d.and_local_timezone(Local).earliest())
            .context("Không đọc được ngày giờ trong tệp")?;
        let (sender, body) = c[8].split_once(": ").unwrap_or(("WhatsApp", &c[8]));
        records.push((stamp.timestamp_millis(), sender.to_owned(), body.to_owned()));
    }
    ensure!(
        !records.is_empty(),
        "Không tìm thấy tin trong bản xuất WhatsApp."
    );
    let tx = db.transaction()?;
    tx.execute(
        "INSERT OR IGNORE INTO threads(chat,name) VALUES(?,?)",
        params![id, format!("📁 {title}")],
    )?;
    {
        let mut insert=tx.prepare("INSERT OR IGNORE INTO messages(chat,mid,ts,mine,sender,author,body) VALUES(?,?,?,0,?,'',?)")?;
        for (index, (ts, sender, body)) in records.into_iter().enumerate() {
            insert.execute(params![id, format!("{index:012}"), ts, sender, body])?;
        }
    }
    tx.commit()?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn export_import() -> Result<()> {
        let mut db = Connection::open_in_memory()?;
        db.execute_batch("CREATE TABLE threads(chat PRIMARY KEY,name);CREATE TABLE messages(chat,mid,ts,mine,sender,author,body,PRIMARY KEY(chat,mid));")?;
        let sample = "14/12/2026, 10:20 - An: Một\nHai\n14/12/2026, 10:21 - Sam: Chào";
        let id = save(&mut db, "An", sample)?;
        assert_eq!(id, save(&mut db, "An", sample)?);
        assert_eq!(
            db.query_row("SELECT count(*) FROM messages", [], |r| r.get::<_, i64>(0))?,
            2
        );
        assert_eq!(
            db.query_row("SELECT body FROM messages ORDER BY ts LIMIT 1", [], |r| {
                r.get::<_, String>(0)
            })?,
            "Một\nHai"
        );
        let ios = "\u{200e}[12/28/26, 1:25:02\u{202f}PM] Mai: Test";
        let path = std::env::temp_dir().join(format!("{}.zip", uuid::Uuid::new_v4()));
        let mut zip = zip::ZipWriter::new(std::fs::File::create_new(&path)?);
        zip.start_file("_chat.txt", zip::write::SimpleFileOptions::default())?;
        std::io::Write::write_all(&mut zip, ios.as_bytes())?;
        zip.finish()?;
        let second = load(&mut db, &path)?;
        std::fs::remove_file(path)?;
        assert_ne!(id, second);
        assert_eq!(
            db.query_row("SELECT sender FROM messages WHERE chat=?", [second], |r| {
                r.get::<_, String>(0)
            })?,
            "Mai"
        );
        assert!(save(&mut db, "bad", "bad").is_err());
        Ok(())
    }
}
