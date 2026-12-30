#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod telegram;
mod telegram_cache;
mod qqmail;
mod wa_export;
mod tools;
mod local_key;
mod sam_bridge;
// Sam-V7 warm
// Sam-V9 portable
#[path="signal9.rs"] mod sam_signal;
#[path="chat9.rs"] mod sam_chat;

mod db;

use chrono::Local;
mod vault;
use db::{Account, DbState, Note};
use rusqlite::params;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{
    webview::WebviewBuilder, window::WindowBuilder, AppHandle, LogicalPosition, LogicalSize,
    Manager, State, Webview, WebviewUrl, WindowEvent,
};
use sam_signal::shell;

const INJECT_SCRIPT: &str = include_str!("inject.js");

pub struct AppState {
    pub active_account: Mutex<Option<String>>,
    pub note_open: Mutex<bool>,
    pub modal_open: Mutex<bool>,
    pub data_dir: PathBuf,
}

fn chat_bounds(win_w: f64, win_h: f64, note_open: bool) -> (LogicalPosition<f64>, LogicalSize<f64>) {
    let top = if cfg!(target_os = "macos") { 34.0 } else { 0.0 };
    // Match the bottom navigation and notes rows in styles.css.
    let notes = if note_open { (win_h * 0.24).clamp(164.0, 208.0) } else { 0.0 };
    let bottom = 64.0 + notes;
    (
        LogicalPosition::new(0.0, top),
        LogicalSize::new(win_w.max(1.0), (win_h - top - bottom).max(1.0)),
    )
}

fn relayout_webviews(app: &AppHandle) {
    let Some(win) = app.get_window("main") else { return };
    let Ok(size) = win.inner_size() else { return };
    let scale = win.scale_factor().unwrap_or(1.0);
    let win_w = size.width as f64 / scale;
    let win_h = size.height as f64 / scale;

    if let Some(shell) = app.get_webview("shell") {
        let _ = shell.set_position(LogicalPosition::new(0.0, 0.0));
        let _ = shell.set_size(LogicalSize::new(win_w, win_h));
    }

    let state = app.state::<AppState>();
    let active_id = state.active_account.lock().unwrap().clone();
    let note_open = *state.note_open.lock().unwrap();
    let modal_open = *state.modal_open.lock().unwrap();
    let (pos, chat_size) = chat_bounds(win_w, win_h, note_open);

    for (label, wv) in app.webviews() {
        if !label.starts_with("chat_") {
            continue;
        }
        let is_target = !modal_open && active_id.as_deref() == Some(label.trim_start_matches("chat_"));
        if is_target {
            if let Err(e) = wv.set_bounds(tauri::Rect {
                position: pos.into(),
                size: chat_size.into(),
            }) {
                eprintln!("Sam-V4 layout: {}", e);
            }
            let _ = wv.show();
        } else {
            let _ = wv.hide();
        }
    }
}

/// Clean single-line label: no control characters, bounded length.
fn label(value: &str, max: usize) -> Result<String, String> {
    let v: String = value.trim().chars().filter(|c| !c.is_control()).take(max).collect();
    if v.is_empty() { Err("Tên không hợp lệ".into()) } else { Ok(v) }
}

#[tauri::command]
fn set_modal_open(webview: Webview, app: AppHandle, state: State<AppState>, open: bool) -> Result<(), String> {
    shell(&webview)?;
    *state.modal_open.lock().unwrap() = open;
    relayout_webviews(&app);
    Ok(())
}

#[tauri::command]
fn delete_account(webview: Webview, app: AppHandle, db: State<DbState>, account_id: String) -> Result<(), String> {
    shell(&webview)?;
    db::remove_profile(&mut *db.0.lock().map_err(|_| "Không mở được dữ liệu profile")?, &account_id)
        .map_err(|e| e.to_string())?;
    let state = app.state::<AppState>();
    let mut active = state.active_account.lock().unwrap();
    if active.as_deref() == Some(account_id.as_str()) {
        *active = None;
    }
    drop(active);

    qqmail::remove_config(&app, &account_id);
    app.state::<std::sync::Arc<sam_chat::Chats>>().remove(&account_id);
    let label = format!("chat_{}", account_id);
    if let Some(wv) = app.get_webview(&label) {
        let _ = wv.close();
    }
    if sam_chat::valid_profile(&account_id) {
        let _ = fs::remove_dir_all(state.data_dir.join("sam-chat").join(&account_id));
        let _ = fs::remove_dir_all(state.data_dir.join("profiles").join(&account_id));
    }
    relayout_webviews(&app);
    Ok(())
}

#[tauri::command]
fn get_accounts(webview: Webview, db: State<DbState>) -> Result<Vec<Account>, String> {
    shell(&webview)?;
    let conn = db.0.lock().unwrap();
    let mut stmt = conn
        .prepare("SELECT id, platform, name, url, sort_order FROM accounts ORDER BY sort_order ASC, rowid ASC")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(Account {
                id: r.get(0)?,
                platform: r.get(1)?,
                name: r.get(2)?,
                url: r.get(3)?,
                sort_order: r.get(4)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(|e| e.to_string())
}

// Sam-V4 native shortcuts
fn mac_bundle(platform: &str) -> Option<&'static str> {
    match platform {


        "mac_safari" => Some("com.apple.Safari"),
        "mac_calendar" => Some("com.apple.iCal"),
        "mac_notes" => Some("com.apple.Notes"),
        "mac_reminders" => Some("com.apple.reminders"),
        "mac_mail" => Some("com.apple.mail"),
        "mac_finder" => Some("com.apple.finder"),
        _ => None,
    }
}

#[tauri::command]
fn launch_mac_app(webview: Webview, platform: String) -> Result<(), String> {
    shell(&webview)?;
    if !cfg!(target_os = "macos") {
        return Err("Chỉ mở được từ Sam Messenger trên macOS".into());
    }
    let bundle = mac_bundle(&platform).ok_or("Ứng dụng không được hỗ trợ")?;
    let result = std::process::Command::new("/usr/bin/open")
        .args(["-b", bundle]).output().map_err(|e| e.to_string())?;
    if !result.status.success() {
        return Err(String::from_utf8_lossy(&result.stderr).into_owned());
    }
    Ok(())
}

#[tauri::command]
fn add_account(
    webview: Webview,
    app: AppHandle,
    db: State<DbState>,
    platform: String,
    name: String,
) -> Result<Account, String> {
    shell(&webview)?;
    let name = label(&name, 80)?;
    let url = match platform.as_str() {
        key if mac_bundle(key).is_some() => "native://mac",
        "signal" => "native://signal",
        "zalo" => "native://zalo",
        "telegram" => "native://telegram",
        "whatsapp" => "native://whatsapp",
        "messenger" => "https://www.messenger.com",


        "qqmail_cli" => "native://qqmail_cli",
        "gdrive" => "https://drive.google.com",
        "gemini" => "https://gemini.google.com",
        "deepseek" => "https://chat.deepseek.com",
        "chatgpt" => "https://chatgpt.com",
        _ => return Err("Unsupported platform".into()),
    };
    let id = format!("{}_{}", platform, Local::now().timestamp_millis());
    let conn = db.0.lock().unwrap();
    let max_order: i64 = conn
        .query_row("SELECT COALESCE(MAX(sort_order), -1) + 1 FROM accounts", [], |r| r.get(0))
        .unwrap_or(0);
    conn.execute(
        "INSERT INTO accounts (id, platform, name, url, sort_order) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![id, platform, name, url, max_order],
    )
    .map_err(|e| e.to_string())?;
    drop(conn);

    let state = app.state::<AppState>();
    *state.modal_open.lock().unwrap() = false;

    let acc = Account {
        id: id.clone(),
        platform,
        name,
        url: url.to_string(),
        sort_order: max_order,
    };
    // Navigation is owned by the shell. Creating a profile does not start a WebView.
    Ok(acc)
}

#[tauri::command]
fn switch_account(webview: Webview, app: AppHandle, db: State<DbState>, account_id: String) -> Result<(), String> {
    shell(&webview)?;
    prepare_account(app, db, account_id, false)
}
#[tauri::command]
fn sam_preload(webview: Webview, app: AppHandle, db: State<DbState>, account_id: String) -> Result<(), String> {
    shell(&webview)?;
    prepare_account(app, db, account_id, true)
}
fn prepare_account(app:AppHandle,db:State<DbState>,account_id:String,warm:bool)->Result<(),String>{
    if app.get_webview(&format!("chat_{}",account_id)).is_some(){
        if !warm {
            let state=app.state::<AppState>();
            *state.modal_open.lock().unwrap()=false;
            *state.active_account.lock().unwrap()=Some(account_id);
            relayout_webviews(&app);
        }
        return Ok(());
    }
    let acc: Account = {
        let conn = db.0.lock().unwrap();
        conn.query_row(
            "SELECT id, platform, name, url, sort_order FROM accounts WHERE id = ?1",
            params![account_id],
            |r| {
                Ok(Account {
                    id: r.get(0)?,
                    platform: r.get(1)?,
                    name: r.get(2)?,
                    url: r.get(3)?,
                    sort_order: r.get(4)?,
                })
            },
        )
        .map_err(|e| e.to_string())?
    };

    let state = app.state::<AppState>();
    if warm && (!matches!(acc.platform.as_str(),"messenger"|"gdrive"|"gemini"|"deepseek"|"chatgpt") || !acc.url.starts_with("https://")) {return Err("Không hỗ trợ tải trước".into())}
    if matches!(acc.platform.as_str(),"telegram"|"zalo"|"whatsapp"|"qqmail_cli"){return Err("Không hỗ trợ WebView".into())}
    if acc.url == "native://signal" {
        if acc.platform != "signal" {
            return Err("Đường dẫn Signal không hợp lệ cho tài khoản này".into());
        }
        *state.active_account.lock().unwrap() = Some(account_id);
        relayout_webviews(&app);
        return Ok(());
    }

    if acc.url == "native://mac" { return Err("Hãy mở bằng lối tắt macOS".into()); }
    let label = format!("chat_{}", acc.id);
    if app.get_webview(&label).is_none() {
        let win = app.get_window("main").ok_or("No main window")?;
        let profile_dir = state.data_dir.join("profiles").join(&acc.id);
        fs::create_dir_all(&profile_dir).map_err(|e| e.to_string())?;

        let init_js = format!(
            "window.__LOCALCHAT_ACCOUNT_ID__ = {:?}; window.__LOCALCHAT_PLATFORM__ = {:?};\n{}",
            acc.id, acc.platform, INJECT_SCRIPT
        );

        let parsed_url: tauri::Url = acc.url.parse().map_err(|e: url::ParseError| e.to_string())?;
        let builder = WebviewBuilder::new(&label, WebviewUrl::External(parsed_url))
            .data_directory(profile_dir)
            .initialization_script(&init_js);

        let scale = win.scale_factor().unwrap_or(1.0);
        let size = win.inner_size().map_err(|e| e.to_string())?;
        let notes_visible = *state.note_open.lock().unwrap();
        let (origin, extent) = chat_bounds(size.width as f64 / scale, size.height as f64 / scale, notes_visible);
        let pos=if warm {tauri::LogicalPosition::new(-32000.0,-32000.0)} else {origin};
        let child=win.add_child(builder, pos, extent)
        .map_err(|e| e.to_string())?;
        if warm {child.hide().map_err(|e|e.to_string())?;}
    }
    if warm {return Ok(())}
    *state.modal_open.lock().unwrap()=false;
    *state.active_account.lock().unwrap() = Some(acc.id);
    relayout_webviews(&app);
    Ok(())
}


#[tauri::command]
fn reorder_accounts(webview: Webview, db: State<DbState>, ordered_ids: Vec<String>) -> Result<(), String> {
    shell(&webview)?;
    let mut conn = db.0.lock().unwrap();
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    for (idx, id) in ordered_ids.iter().take(500).enumerate() {
        tx.execute(
            "UPDATE accounts SET sort_order = ?1 WHERE id = ?2",
            params![idx as i64, id],
        )
        .map_err(|e| e.to_string())?;
    }
    tx.commit().map_err(|e| e.to_string())
}

#[tauri::command]
fn toggle_note_panel(webview: Webview, app: AppHandle, open: bool) -> Result<(), String> {
    shell(&webview)?;
    let state = app.state::<AppState>();
    *state.note_open.lock().unwrap() = open;
    relayout_webviews(&app);
    Ok(())
}

#[tauri::command]
fn get_notes(webview: Webview, db: State<DbState>) -> Result<Vec<Note>, String> {
    shell(&webview)?;
    let conn = db.0.lock().unwrap();
    let mut stmt = conn
        .prepare("SELECT id, source, content, created_at FROM notes ORDER BY id DESC")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(Note {
                id: r.get(0)?,
                source: r.get(1)?,
                content: r.get(2)?,
                created_at: r.get(3)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(|e| e.to_string())
}

fn note_content(content: &str) -> Result<&str, String> {
    let content = content.trim();
    if content.is_empty() {
        return Err("Nhập nội dung ghi chú.".into());
    }
    if content.chars().count() > 20_000 {
        return Err("Ghi chú quá dài (tối đa 20.000 ký tự)".into());
    }
    Ok(content)
}

#[tauri::command]
fn add_note(webview: Webview, db: State<DbState>, source: String, content: String) -> Result<(), String> {
    shell(&webview)?;
    let content = content.trim();
    if content.is_empty() {
        return Ok(());
    }
    let content = note_content(content)?;
    let source = label(&source, 120).unwrap_or_else(|_| "Ghi chú".into());
    let conn = db.0.lock().unwrap();
    let now = Local::now().format("%d/%m %H:%M").to_string();
    conn.execute(
        "INSERT INTO notes (source, content, pinned, created_at) VALUES (?1, ?2, 0, ?3)",
        params![source, content, now],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn update_note(webview: Webview, db: State<DbState>, id: i64, source: String, content: String) -> Result<(), String> {
    shell(&webview)?;
    let content = note_content(&content)?;
    let source = label(&source, 120).unwrap_or_else(|_| "Ghi chú".into());
    let conn = db.0.lock().unwrap();
    let updated = conn.execute(
        "UPDATE notes SET source = ?1, content = ?2 WHERE id = ?3",
        params![source, content, id],
    )
    .map_err(|e| e.to_string())?;
    if updated == 0 {
        return Err("Không tìm thấy ghi chú.".into());
    }
    Ok(())
}

#[tauri::command]
fn delete_note(webview: Webview, db: State<DbState>, id: i64) -> Result<(), String> {
    shell(&webview)?;
    let conn = db.0.lock().unwrap();
    conn.execute("DELETE FROM notes WHERE id = ?1", params![id])
        .map_err(|e| e.to_string())?;
    Ok(())
}

mod zalo;
mod whatsapp;
mod clip;

/// Forward native drops to the chat UI. Drags that carry only image data
/// (some screenshot thumbnails) are written to a temp PNG first.
fn forward_drop(shell: &tauri::Webview, drop: &tauri::DragDropEvent) {
    use tauri::DragDropEvent::{Drop, Enter, Leave, Over};
    let (kind, position, paths) = match drop {
        Enter { position, .. } | Over { position } => ("over", Some(position), Vec::new()),
        Drop { paths, position } => ("drop", Some(position), if paths.is_empty() { clip::drag_files() } else { paths.clone() }),
        Leave => ("leave", None, Vec::new()),
        _ => return,
    };
    let paths: Vec<String> = paths.iter().map(|p| p.to_string_lossy().into_owned()).collect();
    if kind == "drop" {
        clip::grant(&paths);
    }
    // Wry's macOS draggingLocation is already in window points, even on Retina.
    let payload = serde_json::json!({ "kind": kind, "paths": paths, "position": position });
    if shell.eval(format!("window.dispatchEvent(new CustomEvent('sam-drag-drop',{{detail:{payload}}}))")).is_err() {
        eprintln!("Could not deliver drag event to shell");
    }
}
/// The shell may only ever show the bundled UI (or the Vite dev server).
fn local_ui(url: &tauri::Url) -> bool {
    if !url.username().is_empty() || url.password().is_some() {
        return false;
    }
    // WKWebView uses the custom Tauri scheme. Loopback HTTP belongs to Vite only.
    let origin = (url.scheme(), url.host_str(), url.port());
    origin == ("tauri", Some("localhost"), None)
        || (cfg!(debug_assertions) && origin == ("http", Some("127.0.0.1"), Some(1426)))
}

#[test]
fn shell_only_accepts_bundled_origin_or_debug_vite() {
    let allowed = |url| local_ui(&tauri::Url::parse(url).unwrap());
    assert!(allowed("tauri://localhost/index.html#chat"));
    assert_eq!(allowed("http://127.0.0.1:1426/"), cfg!(debug_assertions));
    for url in [
        "http://localhost:1426/", "https://localhost/", "http://tauri.localhost/",
        "http://127.0.0.1:1427/", "tauri://localhost:1426/",
        "tauri://name@localhost/", "https://example.org/",
    ] {
        assert!(!allowed(url), "{url}");
    }
}

/// Owner-only access for everything this process and its workers create.
#[cfg(unix)]
fn private_umask() {
    #[cfg(target_os = "macos")]
    type Mode = u16;
    #[cfg(not(target_os = "macos"))]
    type Mode = u32;
    extern "C" {
        fn umask(mask: Mode) -> Mode;
    }
    unsafe { umask(0o077) };
}

/// Tighten files left world-readable by older builds (dirs 0700, files 0600).
#[cfg(unix)]
fn harden_tree(dir: &std::path::Path, depth: u8) {
    use std::os::unix::fs::PermissionsExt;
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let Ok(meta) = entry.path().symlink_metadata() else { continue };
        let mode = meta.permissions().mode() & 0o777;
        if meta.is_dir() {
            if mode & 0o077 != 0 {
                let _ = fs::set_permissions(entry.path(), fs::Permissions::from_mode(0o700));
            }
            if depth > 0 {
                harden_tree(&entry.path(), depth - 1);
            }
        } else if meta.is_file() && mode & 0o077 != 0 {
            let _ = fs::set_permissions(entry.path(), fs::Permissions::from_mode(0o600));
        }
    }
}

/// Exit sub-workers cleanly if Sam Messenger dies unexpectedly so SQLite locks never stay orphaned.
#[cfg(unix)]
fn watch_parent() {
    let parent = std::os::unix::process::parent_id();
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(2));
        if std::os::unix::process::parent_id() != parent {
            std::process::exit(0);
        }
    });
}

#[cfg(target_os = "macos")]
fn set_dock_icon() {
    use objc2::{AllocAnyThread, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSImage};
    use objc2_foundation::NSData;

    let Some(main) = MainThreadMarker::new() else {
        return;
    };
    let data = NSData::with_bytes(include_bytes!("../icons/dock.png"));
    if let Some(icon) = NSImage::initWithData(NSImage::alloc(), &data) {
        // SAFETY: AppKit receives a non-null image on the main thread.
        unsafe { NSApplication::sharedApplication(main).setApplicationIconImage(Some(&icon)) };
    }
}

fn main() {
    #[cfg(unix)]
    private_umask();
    if let Some(flag) = std::env::args_os().nth(1) {
        match flag.to_str() {
            Some("--telegram-worker") => {
                #[cfg(unix)]
                watch_parent();
                return telegram::run();
            }
            Some("--whatsapp-worker") => {
                #[cfg(unix)]
                watch_parent();
                return whatsapp::run();
            }
            Some("--zalo-worker") => {
                #[cfg(unix)]
                watch_parent();
                return zalo::run();
            }
            _ => {}
        }
    }
    tauri::Builder::default()
        .register_asynchronous_uri_scheme_protocol("tgplay", sam_chat::telegram_playback)
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            fs::create_dir_all(&data_dir)?;
            let conn = vault::open(&data_dir)?;
            #[cfg(unix)]
            harden_tree(&data_dir, 8);

            app.manage(DbState(Mutex::new(conn)));
            app.manage(AppState {
                active_account: Mutex::new(None),
                note_open: Mutex::new(false),
                modal_open: Mutex::new(false),
                data_dir,
            });

            let win = WindowBuilder::new(app, "main")
                .title("Sam Messenger")
                .inner_size(1360.0, 860.0)
                .min_inner_size(960.0, 640.0)
                .build()?;

            win.add_child(
                WebviewBuilder::new("shell", WebviewUrl::App("index.html".into()))
                    .on_navigation(local_ui),
                LogicalPosition::new(0.0, 0.0),
                LogicalSize::new(1360.0, 860.0),
            )?;
            let handle = app.handle().clone();
            win.on_window_event(move |event| {
                #[cfg(target_os = "macos")]
                if let WindowEvent::CloseRequested { api, .. } = event {
                    if let Some(main) = handle.get_window("main") {
                        api.prevent_close();
                        let _ = main.hide();
                    }
                }
                if let WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } = event {
                    relayout_webviews(&handle);
                }
            });

            Ok(())
        })

        .manage(std::sync::Arc::new(sam_chat::Chats::default()))
        .invoke_handler(tauri::generate_handler![
            clip::stage_drop, clip::drop_chunk, clip::release_drop,
            get_accounts,
            add_account,
            launch_mac_app,
            sam_bridge::sam_release,
            sam_preload, qqmail::qq_mail, sam_chat::sam_chat, tools::sam_tool, tools::sam_print,
            switch_account,
            reorder_accounts,
            delete_account,
            toggle_note_panel,
            set_modal_open,
            get_notes,
            add_note,
            update_note,
            delete_note,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = &event {
                if let Some(main) = app.get_window("main") {
                    let _ = main.unminimize();
                    let _ = main.show();
                    let _ = main.set_focus();
                }
            }
            #[cfg(target_os = "macos")]
            if matches!(event, tauri::RunEvent::Ready) {
                set_dock_icon();
            }
            if let tauri::RunEvent::WebviewEvent { label, event: tauri::WebviewEvent::DragDrop(drop), .. } = &event {
                if label == "shell" {
                    if let Some(shell) = app.get_webview(label) {
                        forward_drop(&shell, drop);
                    }
                }
            }
            if matches!(event, tauri::RunEvent::Exit) {
                clip::clear_drops();
                app.state::<std::sync::Arc<sam_chat::Chats>>().clear();
            }
        });
}
