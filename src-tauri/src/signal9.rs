use tauri::Webview;

/// Every app command must come from the bundled Sam Messenger UI. Remote pages
/// (Messenger, ChatGPT, Gemini, DeepSeek, Drive) run in `chat_*` webviews and
/// are rejected here even if they ever gain IPC access.
pub fn shell(w: &Webview) -> Result<(), String> {
    if w.label() != "shell" {
        return Err("Chỉ dùng được từ giao diện Sam Messenger.".into());
    }
    let url = w.url().map_err(|e| e.to_string())?;
    if !crate::local_ui(&url) {
        return Err("Nguồn giao diện không hợp lệ.".into());
    }
    Ok(())
}
