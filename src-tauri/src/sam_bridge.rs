use crate::{AppState, sam_signal::shell};
use tauri::{Manager, Webview};

#[tauri::command]
pub fn sam_release(webview: Webview, ids: Vec<String>) -> Result<Vec<String>, String> {
    shell(&webview)?;
    let state = webview.state::<AppState>();
    let active = state.active_account.lock().unwrap().clone();
    let hidden = *state.modal_open.lock().unwrap();
    let mut closed = Vec::new();
    for id in ids {
        if !hidden && active.as_ref() == Some(&id) {
            continue;
        }
        if let Some(wv) = webview.get_webview(&format!("chat_{}", id)) {
            if wv.close().is_err() {
                continue;
            }
        }
        closed.push(id);
    }
    Ok(closed)
}
