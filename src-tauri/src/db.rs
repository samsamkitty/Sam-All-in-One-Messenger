#[cfg(test)]
use std::path::Path;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;

pub struct DbState(pub Mutex<Connection>);

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Account {
    pub id: String,
    pub platform: String,
    pub name: String,
    pub url: String,
    pub sort_order: i64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Note {
    pub id: i64,
    pub source: String,
    pub content: String,
    pub created_at: String,
}

#[cfg(test)]
fn init_db(path: &Path) -> rusqlite::Result<Connection> {
    initialize(Connection::open(path)?)
}

pub fn initialize(conn: Connection) -> rusqlite::Result<Connection> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS accounts (
            id TEXT PRIMARY KEY,
            platform TEXT NOT NULL,
            name TEXT NOT NULL,
            url TEXT NOT NULL,
            sort_order INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE IF NOT EXISTS removed_profiles (id TEXT PRIMARY KEY);
        CREATE TABLE IF NOT EXISTS notes (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            source TEXT NOT NULL DEFAULT 'Manual',
            content TEXT NOT NULL,
            pinned INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL
        );
        ",
    )?;

    let _ = conn.execute("ALTER TABLE accounts ADD COLUMN sort_order INTEGER NOT NULL DEFAULT 0", []);
    let _ = conn.execute("DELETE FROM accounts WHERE platform = 'viber'", []);
    let _ = conn.execute("UPDATE accounts SET url = 'native://signal' WHERE platform = 'signal'", []);
    conn.execute("UPDATE accounts SET url = 'native://whatsapp' WHERE platform = 'whatsapp'", [])?;
    conn.execute("UPDATE accounts SET url = 'native://telegram' WHERE platform = 'telegram'", [])?;
    conn.execute("UPDATE accounts SET url = 'native://zalo' WHERE platform = 'zalo'", [])?;

    conn.execute("UPDATE accounts SET url='https://www.messenger.com' WHERE platform='messenger' AND url='native://messenger'", [])?;
    conn.execute("UPDATE accounts SET platform='qqmail_cli', url='native://qqmail_cli' WHERE platform IN ('qqmail','qqmail_imap','qqmail_cli')", [])?;
    let defaults = [
        ("zalo_1", "zalo", "Zalo", "native://zalo"),
        ("tg_1", "telegram", "Telegram", "native://telegram"),
        ("wa_1", "whatsapp", "WhatsApp", "native://whatsapp"),
        ("signal_1", "signal", "Signal", "native://signal"),
        ("mess_1", "messenger", "Messenger", "https://www.messenger.com"),
        ("qq_1", "qqmail_cli", "QQ Mail", "native://qqmail_cli"),
        ("gdrive_1", "gdrive", "Google Drive", "https://drive.google.com"),
        ("gemini_1", "gemini", "Gemini", "https://gemini.google.com"),
        ("deepseek_1", "deepseek", "DeepSeek", "https://chat.deepseek.com"),
        ("chatgpt_1", "chatgpt", "ChatGPT", "https://chatgpt.com"),
    ];

    for (idx, (id, platform, name, url)) in defaults.iter().enumerate() {
        conn.execute(
            "INSERT OR IGNORE INTO accounts (id, platform, name, url, sort_order) SELECT ?1, ?2, ?3, ?4, ?5 WHERE NOT EXISTS (SELECT 1 FROM removed_profiles WHERE id=?1)",
            params![id, platform, name, url, idx as i64],
        )?;
    }

    Ok(conn)
}

#[test]
fn upgrades_zalo_in_place() {
    let path = std::env::temp_dir().join(format!("sam-zalo-{}.db", std::process::id()));
    let db = init_db(&path).unwrap();
    db.execute("UPDATE accounts SET url='https://chat.zalo.me', name='Work' WHERE id='zalo_1'", []).unwrap();
    drop(db);
    let db = init_db(&path).unwrap();
    let row: (String, String) = db.query_row("SELECT url,name FROM accounts WHERE id='zalo_1'", [], |r| Ok((r.get(0)?,r.get(1)?))).unwrap();
    assert_eq!(row, ("native://zalo".into(), "Work".into()));
    drop(db);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn upgrades_whatsapp_in_place() {
    let path = std::env::temp_dir().join(format!("sam-wa-profile-{}.db", std::process::id()));
    let db = init_db(&path).unwrap();
    db.execute("UPDATE accounts SET url='https://web.whatsapp.com', name='Work' WHERE id='wa_1'", []).unwrap();
    drop(db);
    let db = init_db(&path).unwrap();
    let row: (String, String) = db.query_row("SELECT url,name FROM accounts WHERE id='wa_1'", [], |r| Ok((r.get(0)?,r.get(1)?))).unwrap();
    assert_eq!(row, ("native://whatsapp".into(), "Work".into()));
    drop(db);
    std::fs::remove_file(path).unwrap();
}


#[test]
fn upgrades_messenger_in_place() {
    let path = std::env::temp_dir().join(format!("sam-messenger-{}.db", std::process::id()));
    let db = init_db(&path).unwrap();
    db.execute("UPDATE accounts SET url='native://messenger' WHERE id='mess_1'", []).unwrap();
    drop(db);
    let db = init_db(&path).unwrap();
    let url: String = db.query_row("SELECT url FROM accounts WHERE id='mess_1'", [], |r| r.get(0)).unwrap();
    assert_eq!(url, "https://www.messenger.com");
    drop(db);
    std::fs::remove_file(path).unwrap();
}

pub fn remove_profile(conn: &mut Connection, id: &str) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
    tx.execute("INSERT OR IGNORE INTO removed_profiles SELECT id FROM accounts WHERE id=?1", [id])?;
    tx.execute("DELETE FROM accounts WHERE id=?1", [id])?;
    tx.commit()
}

#[test]
fn removed_profiles_stay_removed() {
    let path = std::env::temp_dir().join(format!("sam-remove-{}.db", uuid::Uuid::new_v4()));
    let mut conn = init_db(&path).unwrap();
    conn.execute("INSERT INTO accounts SELECT 'zalo_2',platform,name,url,23 FROM accounts WHERE id='zalo_1'", []).unwrap();
    remove_profile(&mut conn, "zalo_2").unwrap();
    drop(conn);
    let conn = init_db(&path).unwrap();
    let left:String=conn.query_row("SELECT group_concat(id) FROM accounts WHERE platform = 'zalo'",[],|r|r.get(0)).unwrap();
    assert_eq!(left,"zalo_1");
    drop(conn);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn migrates_all_qq_profiles_without_duplication() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("profiles.db");
    let conn = init_db(&path).unwrap();
    conn.execute("UPDATE accounts SET platform='qqmail',url='https://mail.qq.com',name='Work',sort_order=21 WHERE id='qq_1'",[]).unwrap();
    conn.execute("INSERT INTO accounts VALUES ('other','qqmail_imap','Home','native://qqmail_imap',22)",[]).unwrap();
    drop(conn);
    drop(init_db(&path).unwrap());
    let conn = init_db(&path).unwrap();
    let rows = conn.prepare("SELECT id,name,sort_order FROM accounts WHERE platform='qqmail_cli' AND url='native://qqmail_cli' ORDER BY sort_order").unwrap()
        .query_map([], |r| Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,i64>(2)?))).unwrap().collect::<rusqlite::Result<Vec<_>>>().unwrap();
    assert_eq!(rows, vec![("qq_1".into(),"Work".into(),21),("other".into(),"Home".into(),22)]);
}
