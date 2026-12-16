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
