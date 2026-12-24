use super::*;
use std::{
    fs::{self, OpenOptions},
    io::Write,
    os::unix::fs::OpenOptionsExt,
    time::{Duration, Instant},
};

static LOG_LOCK: Mutex<()> = Mutex::new(());
static LAST_REQUEST: Mutex<Option<Instant>> = Mutex::new(None);

// Only pass fixed labels, enum codes and counters. Never log errors verbatim.
pub(super) fn log(base: &Path, event: impl std::fmt::Display) {
    let Ok(_guard) = LOG_LOCK.lock() else { return };
    let path = base.join("worker.log");
    if fs::metadata(&path).is_ok_and(|m| m.len() >= 1 << 20) {
        let _ = fs::rename(&path, base.join("worker.log.1"));
    }
    if let Ok(mut file) = OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(path)
    {
        let _ = writeln!(file, "{} {event}", chrono::Utc::now().to_rfc3339());
    }
}

pub(super) async fn monitor(client: Arc<Client>, base: std::path::PathBuf) {
    let mut dropped = 0;
    loop {
        tokio::time::sleep(Duration::from_secs(60)).await;
        let stats = client.stats();
        log(&base, format!(
            "health socket={} ready={} frames={} received={} duplicates={} dropped={} reconnects={} errors={}",
            client.is_socket_connected(), client.is_session_ready(), stats.frames_received,
            stats.messages_received, stats.messages_suppressed_duplicate, stats.events_dropped,
            stats.reconnects, stats.reconnect_errors
        ));
        if stats.events_dropped > dropped && client.is_session_ready() {
            // The library's ordered queue overflowed. Refresh persisted rows and request replay.
            emit("changed", Value::Null);
            if matches!(recover(&client, &base, false).await, Ok(Duration::ZERO)) {
                dropped = stats.events_dropped;
            }
        }
    }
}

fn reserve(last: &mut Option<Instant>, now: Instant, manual: bool) -> Duration {
    let cooldown = Duration::from_secs(if manual { 60 } else { 900 });
    if let Some(previous) = *last {
        let wait = cooldown.saturating_sub(now.saturating_duration_since(previous));
        if !wait.is_zero() {
            return wait;
        }
    }
    *last = Some(now);
    Duration::ZERO
}

pub(super) async fn recover(client: &Arc<Client>, base: &Path, manual: bool) -> Result<Duration> {
    if client
        .wait_for_session_ready(Duration::from_secs(20))
        .await
        .is_err()
    {
        log(base, "history_not_ready");
        return Err(anyhow!("WhatsApp chưa kết nối lại."));
    }
    let now = Instant::now();
    let wait = reserve(&mut LAST_REQUEST.lock().unwrap(), now, manual);
    if !wait.is_zero() {
        log(
            base,
            format!("history_cooldown remaining_ms={}", wait.as_millis()),
        );
        return Ok(wait);
    }
    let from = chrono::Utc::now()
        .timestamp()
        .saturating_sub(7 * 86400)
        .max(0) as u64;
    log(base, format!("history_request days=7 manual={manual}"));
    let result = tokio::time::timeout(
        Duration::from_secs(20),
        client.request_full_history_sync(Some(from), Some(7)),
    )
    .await;
    let status = match result {
        Ok(Ok(_)) => {
            log(base, "history_sent");
            return Ok(Duration::ZERO);
        }
        Ok(Err(_)) => "history_send_failed",
        Err(_) => "history_send_timeout",
    };
    log(base, status);
    *LAST_REQUEST.lock().unwrap() = None;
    Err(anyhow!(
        "Chưa gửi được yêu cầu đồng bộ WhatsApp. Kiểm tra mạng và thử lại."
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn throttle_reconnect_and_manual_requests() {
        let mut last = None;
        let t = Instant::now();
        assert_eq!(reserve(&mut last, t, false), Duration::ZERO);
        assert_eq!(
            reserve(&mut last, t + Duration::from_secs(4), true),
            Duration::from_secs(56)
        );
        assert_eq!(
            reserve(&mut last, t + Duration::from_secs(59), true),
            Duration::from_secs(1)
        );
        assert_eq!(
            reserve(&mut last, t + Duration::from_secs(60), true),
            Duration::ZERO
        );
        assert_eq!(
            reserve(&mut last, t + Duration::from_secs(70), false),
            Duration::from_secs(890)
        );
        assert_eq!(
            reserve(&mut last, t + Duration::from_secs(960), false),
            Duration::ZERO
        );
    }
    #[test]
    fn rotates_private_log() -> Result<()> {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("worker.log");
        fs::write(&file, vec![0; 1 << 20])?;
        log(dir.path(), "connected");
        assert!(dir.path().join("worker.log.1").exists());
        assert_eq!(fs::metadata(&file)?.permissions().mode() & 0o777, 0o600);
        assert!(fs::read_to_string(file)?.contains("connected"));
        Ok(())
    }
}
