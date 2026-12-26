//! macOS pasteboard helpers for dropping or pasting files into chat composers.
//! Call these on the main thread.
use objc2::ClassType;
use objc2_app_kit::{NSPasteboard, NSPasteboardNameDrag};
use objc2_foundation::{NSArray, NSString, NSURL};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant, SystemTime};

/// Paths the user actually dropped or pasted. Only these may be sent as
/// attachments, so a compromised UI cannot exfiltrate arbitrary files.
static GRANTS: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
const GRANT_TTL: Duration = Duration::from_secs(15 * 60);

pub fn grant(paths: &[String]) {
    let Ok(mut g) = GRANTS.lock() else { return };
    g.retain(|_, t| t.elapsed() < GRANT_TTL);
    for p in paths {
        g.insert(p.clone(), Instant::now());
    }
}

pub fn granted(path: &str) -> bool {
    GRANTS
        .lock()
        .is_ok_and(|g| g.get(path).is_some_and(|t| t.elapsed() < GRANT_TTL))
}

/// Image dragged without a file URL, such as some screenshot thumbnails.
pub fn drag_files() -> Vec<PathBuf> {
    let pb = unsafe { NSPasteboard::pasteboardWithName(NSPasteboardNameDrag) };
    read(&pb)
}

/// Files copied in Finder, or an image copied to the clipboard (⌘⇧⌃4).
pub fn clipboard_files() -> Vec<PathBuf> {
    read(&NSPasteboard::generalPasteboard())
}

fn read(pb: &NSPasteboard) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let classes = NSArray::from_slice(&[NSURL::class()]);
    if let Some(items) = unsafe { pb.readObjectsForClasses_options(&classes, None) } {
        for item in items.iter() {
            let Some(url) = item.downcast_ref::<NSURL>() else { continue };
            if !url.isFileURL() {
                continue;
            }
            if let Some(path) = url.filePathURL().and_then(|u| u.path()) {
                out.push(PathBuf::from(path.to_string()));
            }
        }
    }
    if !out.is_empty() {
        return out;
    }
    for (uti, ext) in [("public.png", "png"), ("public.jpeg", "jpg"), ("public.tiff", "tiff")] {
        let Some(data) = pb.dataForType(&NSString::from_str(uti)) else { continue };
        if let Some(path) = save_image(&data.to_vec(), ext) {
            out.push(path);
        }
        break;
    }
    out
}

fn save_image(bytes: &[u8], ext: &str) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    if bytes.is_empty() {
        return None;
    }
    let dir = std::env::temp_dir().join("sam-aio-drops");
    std::fs::create_dir_all(&dir).ok()?;
    let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
    prune(&dir);
    let stamp = chrono::Local::now().format("%Y-%m-%d %H.%M.%S%.3f");
    if ext == "tiff" {
        // Signal and WhatsApp show PNG inline but treat TIFF as a document.
        let image = image::load_from_memory(bytes).ok()?;
        let path = dir.join(format!("Ảnh {stamp}.png"));
        image.save_with_format(&path, image::ImageFormat::Png).ok()?;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
        return Some(path);
    }
    let path = dir.join(format!("Ảnh {stamp}.{ext}"));
    std::fs::write(&path, bytes).ok()?;
    let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    Some(path)
}

fn prune(dir: &std::path::Path) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let cutoff = SystemTime::now() - Duration::from_secs(24 * 3600);
    for entry in entries.flatten() {
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .is_ok_and(|t| t < cutoff);
        if old {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_granted_paths_pass() {
        super::grant(&["/tmp/dropped.png".into()]);
        assert!(super::granted("/tmp/dropped.png"));
        assert!(!super::granted("/Users/x/.ssh/id_rsa"));
    }
}

// WebKit sometimes supplies only File bytes. Keep each file in its own private
// directory so duplicate names survive, and never accept a destination path.
struct Staged {
    _dir: tempfile::TempDir,
    path: PathBuf,
    file: std::fs::File,
    remaining: u64,
}
static STAGED: LazyLock<Mutex<HashMap<u32, Staged>>> = LazyLock::new(Default::default);
static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);

impl Staged {
    fn new(name: &str, size: u64) -> Result<Self, String> {
        if std::path::Path::new(name).file_name() != Some(std::ffi::OsStr::new(name))
            || name.contains(['/', '\\', '\0', '\r', '\n']) || !(1..=2_000_000_000).contains(&size)
        {
            return Err("Tên hoặc dung lượng tệp không hợp lệ".into());
        }
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let path = dir.path().join(name);
        let file = std::fs::File::create_new(&path).map_err(|e| e.to_string())?;
        Ok(Self { _dir: dir, path, file, remaining: size })
    }

    fn append(&mut self, bytes: &[u8]) -> Result<Option<String>, String> {
        use std::io::Write;
        if bytes.is_empty() || bytes.len() > 1024 * 1024 || bytes.len() as u64 > self.remaining {
            return Err("Dữ liệu tệp không hợp lệ".into());
        }
        self.file.write_all(bytes).map_err(|e| e.to_string())?;
        self.remaining -= bytes.len() as u64;
        if self.remaining != 0 { return Ok(None); }
        let path = self.path.to_string_lossy().into_owned();
        grant(std::slice::from_ref(&path));
        Ok(Some(path))
    }
}

#[tauri::command]
pub async fn stage_drop(webview: tauri::Webview, name: String, size: u64) -> Result<u32, String> {
    crate::sam_signal::shell(&webview)?;
    let mut files = STAGED.lock().map_err(|_| "Tệp đang bận")?;
    if files.len() >= 30 { return Err("Tối đa 30 tệp".into()); }
    let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    files.insert(id, Staged::new(&name, size)?);
    Ok(id)
}

#[tauri::command]
pub async fn drop_chunk(webview: tauri::Webview, request: tauri::ipc::Request<'_>) -> Result<Option<String>, String> {
    crate::sam_signal::shell(&webview)?;
    let tauri::ipc::InvokeBody::Raw(body) = request.body() else { return Err("Thiếu dữ liệu".into()); };
    let id = u32::from_le_bytes(body.get(..4).ok_or("Thiếu mã tệp")?.try_into().unwrap());
    STAGED.lock().map_err(|_| "Tệp đang bận")?.get_mut(&id).ok_or("Tệp đã đóng")?.append(&body[4..])
}

#[tauri::command]
pub async fn release_drop(webview: tauri::Webview, ids: Vec<u32>) -> Result<(), String> {
    crate::sam_signal::shell(&webview)?;
    let mut files = STAGED.lock().map_err(|_| "Tệp đang bận")?;
    for id in ids { files.remove(&id); }
    Ok(())
}

pub fn clear_drops() {
    if let Ok(mut files) = STAGED.lock() { files.clear(); }
}

#[cfg(test)]
mod drop_tests {
    use super::*;
    #[test]
    fn chunks_are_private_until_complete() {
        assert!(Staged::new("../secret", 1).is_err());
        assert!(Staged::new("empty", 0).is_err());
        let mut f = Staged::new("ảnh 1.png", 4).unwrap();
        let other = Staged::new("ảnh 1.png", 4).unwrap();
        assert_ne!(f.path, other.path);
        assert!(f.append(b"ab").unwrap().is_none());
        assert!(!granted(f.path.to_str().unwrap()));
        assert!(f.append(b"cde").is_err());
        let path = f.append(b"cd").unwrap().unwrap();
        assert!(granted(&path));
        assert_eq!(std::fs::read(&path).unwrap(), b"abcd");
        drop(f);
        assert!(!std::path::Path::new(&path).exists());
    }
}
