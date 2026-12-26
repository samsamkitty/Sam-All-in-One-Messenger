use super::{now, user};
use presage::libsignal_service::push_service::ServiceError;
use std::{io::ErrorKind, time::Instant};

#[derive(Debug, PartialEq)]
enum Failure {
    Timeout,
    Network,
    Http(u16),
    Other,
}

impl Failure {
    fn classify(err: &anyhow::Error) -> Self {
        use ServiceError as S;
        for cause in err.chain() {
            if let Some(service) = cause.downcast_ref::<S>() {
                return match service {
                    S::Timeout { .. } => Self::Timeout,
                    S::WsClosing { .. } => Self::Network,
                    S::RateLimitExceeded { .. } => Self::Http(429),
                    S::Unauthorized => Self::Http(401),
                    S::AttachmentTooLarge => Self::Http(413),
                    S::UnhandledResponseCode { status, .. } => Self::Http(status.as_u16()),
                    S::Http(e) if e.is_timeout() => Self::Timeout,
                    S::Http(e) if e.status().is_some() => {
                        e.status().map_or(Self::Other, |s| Self::Http(s.as_u16()))
                    }
                    S::Http(e) if e.is_connect() || e.is_body() || e.is_request() => Self::Network,
                    S::Http(_) | S::IO(_) | S::WsError(_) => continue,
                    _ => Self::Other,
                };
            }
            if let Some(io) = cause.downcast_ref::<std::io::Error>() {
                return match io.kind() {
                    ErrorKind::TimedOut => Self::Timeout,
                    ErrorKind::ConnectionReset
                    | ErrorKind::ConnectionAborted
                    | ErrorKind::ConnectionRefused
                    | ErrorKind::BrokenPipe
                    | ErrorKind::UnexpectedEof
                    | ErrorKind::NetworkUnreachable
                    | ErrorKind::HostUnreachable => Self::Network,
                    _ => Self::Other,
                };
            }
        }
        Self::Other
    }

    fn message(&self) -> String {
        match self {
            Self::Timeout | Self::Http(408) => "Hết thời gian chờ tải tệp lên Signal.".into(),
            Self::Network => "Mất kết nối khi tải tệp lên Signal.".into(),
            Self::Http(429) => "Signal đang giới hạn tốc độ tải tệp. Thử lại sau.".into(),
            Self::Http(413) => "Tệp vượt giới hạn tải lên của Signal.".into(),
            Self::Http(code @ 500..=599) => {
                format!("Máy chủ Signal lỗi khi tải tệp (HTTP {code}).")
            }
            Self::Http(code) => format!("Signal từ chối tải tệp (HTTP {code})."),
            Self::Other => "Không tải được tệp lên Signal. Xem worker.log để kiểm tra.".into(),
        }
    }
}

// Keep signed URLs, response bodies and credentials out of worker.log.
pub(super) fn diagnostic(err: &anyhow::Error) -> String {
    use ServiceError as S;
    let mut parts = Vec::new();
    for cause in err.chain() {
        if let Some(service) = cause.downcast_ref::<S>() {
            parts.push(match service {
                S::Http(e) => format!(
                    "reqwest status={:?} connect={} timeout={} body={} request={}",
                    e.status(),
                    e.is_connect(),
                    e.is_timeout(),
                    e.is_body(),
                    e.is_request()
                ),
                S::UnhandledResponseCode { status, .. } => format!("HTTP {status}"),
                S::Timeout { .. } => "timeout".into(),
                S::WsClosing { .. } => "websocket closed".into(),
                S::RateLimitExceeded { .. } => "rate limited".into(),
                S::Unauthorized => "unauthorized".into(),
                S::AttachmentTooLarge => "attachment too large".into(),
                _ => "service error".into(),
            });
        } else if let Some(io) = cause.downcast_ref::<std::io::Error>() {
            parts.push(format!("io {:?} os={:?}", io.kind(), io.raw_os_error()));
        }
    }
    if parts.is_empty() {
        "unknown error".into()
    } else {
        parts.join(": ")
    }
}

pub(super) fn failure(e: &anyhow::Error, index: usize) -> anyhow::Error {
    let kind = Failure::classify(e);
    diag!(
        "upload index={index} error={kind:?} cause={}",
        diagnostic(e)
    );
    user(kind.message())
}

// Pin the operation outside the loop: receiving a heartbeat must never restart
// the operation. Without upload activity this is an ordinary command timeout.
pub(super) async fn while_active<T>(
    idle: std::time::Duration,
    activity: &tokio::sync::Notify,
    job: impl std::future::Future<Output = T>,
) -> Result<T, tokio::time::error::Elapsed> {
    tokio::pin!(job);
    loop {
        tokio::select! {
            result = tokio::time::timeout(idle, &mut job) => return result,
            _ = activity.notified() => {}
        }
    }
}

#[derive(Default)]
pub(super) struct Meter {
    pub attempt: u32,
    last: Option<(Instant, u64)>,
    rate: f64,
}

impl Meter {
    pub fn reset(&mut self, offset: u64) {
        self.last = Some((Instant::now(), offset));
        self.rate = 0.0;
    }
    pub fn sample(&mut self, bytes: u64) -> u64 {
        let now = Instant::now();
        if let Some((at, prev)) = self.last {
            let elapsed = now.duration_since(at).as_secs_f64();
            if elapsed < 0.1 {
                return self.rate as u64;
            }
            let speed = bytes.saturating_sub(prev) as f64 / elapsed;
            self.rate = if self.rate == 0.0 {
                speed
            } else {
                0.7 * self.rate + 0.3 * speed
            };
        }
        self.last = Some((now, bytes));
        self.rate as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use presage::libsignal_service::push_service::{retry_upload, retryable_upload};
    use presage::libsignal_service::sender::AttachmentUploadError;
    use std::time::Duration;

    fn http(code: u16) -> anyhow::Error {
        AttachmentUploadError::ServiceError(ServiceError::UnhandledResponseCode {
            status: reqwest::StatusCode::from_u16(code).unwrap(),
            body: "private response".into(),
        })
        .into()
    }

    #[tokio::test]
    async fn cdn_request_errors() {
        use std::io::{Read, Write};
        for timeout in [false, true] {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!(
                "http://{}/video?token=secret",
                listener.local_addr().unwrap()
            );
            let server = std::thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buf = [0; 2048];
                let _ = stream.read(&mut buf).unwrap();
                if timeout {
                    std::thread::sleep(Duration::from_millis(300));
                } else {
                    stream
                        .write_all(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\n\r\n")
                        .unwrap();
                }
            });
            let client = reqwest::Client::builder().no_proxy().build().unwrap();
            let err = client
                .put(url)
                .timeout(Duration::from_millis(if timeout { 150 } else { 2000 }))
                .send()
                .await
                .and_then(reqwest::Response::error_for_status)
                .unwrap_err();
            server.join().unwrap();
            let err =
                anyhow::Error::new(AttachmentUploadError::ServiceError(ServiceError::Http(err)));
            assert_eq!(
                Failure::classify(&err),
                if timeout {
                    Failure::Timeout
                } else {
                    Failure::Http(503)
                }
            );
            assert!(!diagnostic(&err).contains("secret"));
        }
    }

    #[test]
    fn diagnostics_never_echo_free_form_errors() {
        let err = anyhow::anyhow!("private_token https://example.invalid/private");
        assert_eq!(diagnostic(&err), "unknown error");
        let io = std::io::Error::new(ErrorKind::TimedOut, "private/path");
        let summary = diagnostic(&io.into());
        assert!(summary.contains("TimedOut"));
        assert!(!summary.contains("private"));
    }

    #[test]
    fn server_errors_are_distinct_and_redacted() {
        let e = http(503);
        assert_eq!(Failure::classify(&e), Failure::Http(503));
        assert!(diagnostic(&e).contains("503"));
        assert!(!diagnostic(&e).contains("private"));
        assert!(Failure::classify(&e).message().contains("Máy chủ"));
        assert!(Failure::Timeout.message().contains("Hết thời gian"));
        assert!(!retryable_upload(&ServiceError::RateLimitExceeded {
            retry_after: None
        }));
        assert!(retryable_upload(&ServiceError::IO(
            ErrorKind::ConnectionReset.into()
        )));
    }

    fn status(code: u16) -> ServiceError {
        ServiceError::UnhandledResponseCode {
            status: reqwest::StatusCode::from_u16(code).unwrap(),
            body: String::new(),
        }
    }

    #[tokio::test]
    async fn permanent_failure_stops_immediately() {
        for code in [400, 401, 403, 413, 429, 501] {
            let mut calls = 0;
            let result = retry_upload(async |_| {
                calls += 1;
                Err::<(), _>(status(code))
            })
            .await;
            assert!(result.is_err());
            assert_eq!(calls, 1);
        }
    }

    #[tokio::test]
    async fn timeout_then_server_error_then_success() {
        let mut calls = 0;
        let result = retry_upload(async |_| {
            calls += 1;
            match calls {
                1 => Err(ServiceError::Timeout { reason: "test" }),
                2 => Err(status(503)),
                _ => Ok(42),
            }
        })
        .await;
        assert_eq!(result.unwrap(), 42);
        assert_eq!(calls, 3);
    }

    #[tokio::test]
    async fn retries_are_bounded() {
        let mut calls = 0;
        let result = retry_upload(async |_| {
            calls += 1;
            Err::<(), _>(status(502))
        })
        .await;
        assert!(
            matches!(result,Err(ServiceError::UnhandledResponseCode{status,..}) if status.as_u16()==502)
        );
        assert_eq!(calls, 3);
    }
}

#[cfg(test)]
mod resume_tests {
    use super::*;
    use presage::libsignal_service::push_service::{retry_upload, upload_resumable};
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::time::Duration;

    fn server() -> (TcpListener, reqwest::Url) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/upload", l.local_addr().unwrap())
            .parse()
            .unwrap();
        (l, url)
    }

    fn request(l: &TcpListener) -> (TcpStream, String) {
        let (mut c, _) = l.accept().unwrap();
        c.set_read_timeout(Some(Duration::from_secs(4))).unwrap();
        let mut header = Vec::new();
        while !header.ends_with(b"\r\n\r\n") {
            let mut b = [0];
            c.read_exact(&mut b).unwrap();
            header.push(b[0]);
        }
        (c, String::from_utf8(header).unwrap().to_lowercase())
    }

    fn respond(mut c: TcpStream, status: &str, fields: &str) {
        write!(
            c,
            "HTTP/1.1 {status}\r\n{fields}Content-Length: 0\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
    }

    #[tokio::test]
    async fn resume_after_disconnect_uses_server_offset_for_both_cdns() {
        for cdn in [2, 3] {
            let (l, url) = server();
            let handle = std::thread::spawn(move || {
                let mut received = [0; 10];
                for start in [0, 4] {
                    let (c, h) = request(&l);
                    if cdn == 2 {
                        assert!(h.contains("content-range: bytes */10"));
                        respond(
                            c,
                            "308 Resume Incomplete",
                            if start == 0 {
                                ""
                            } else {
                                "Range: bytes=0-3\r\n"
                            },
                        );
                    } else {
                        assert!(h.starts_with("head "));
                        respond(c, "200 OK", &format!("Upload-Offset: {start}\r\n"));
                    }
                    let (mut c, h) = request(&l);
                    assert!(h.contains(&format!("content-length: {}", 10 - start)));
                    if cdn == 2 {
                        assert!(h.contains(&format!("content-range: bytes {start}-9/10")));
                    } else {
                        assert!(h.contains(&format!("upload-offset: {start}")));
                        assert_eq!(h.contains("upload-length:"), start == 0);
                    }
                    let end = if start == 0 { 4 } else { 10 };
                    c.read_exact(&mut received[start..end]).unwrap();
                    if end == 10 {
                        respond(c, "204 No Content", "Upload-Offset: 10\r\n");
                    }
                }
                received
            });
            let client = reqwest::Client::builder().no_proxy().build().unwrap();
            retry_upload(async |_| {
                upload_resumable(
                    &client,
                    cdn,
                    url.clone(),
                    &Default::default(),
                    b"0123456789".to_vec().into(),
                    Duration::from_secs(2),
                )
                .await
            })
            .await
            .unwrap();
            assert_eq!(&handle.join().unwrap(), b"0123456789");
        }
    }

    #[tokio::test]
    async fn completed_or_invalid_offset_never_sends_another_body() {
        for offset in [10, 11] {
            let (l, url) = server();
            let handle = std::thread::spawn(move || {
                respond(
                    request(&l).0,
                    "200 OK",
                    &format!("Upload-Offset: {offset}\r\n"),
                );
            });
            let client = reqwest::Client::builder().no_proxy().build().unwrap();
            let result = upload_resumable(
                &client,
                3,
                url,
                &Default::default(),
                vec![1; 10].into(),
                Duration::from_secs(2),
            )
            .await;
            if offset == 10 {
                result.unwrap();
            } else {
                assert!(matches!(result, Err(ServiceError::InvalidFrame { .. })));
            }
            handle.join().unwrap();
        }
    }

    #[tokio::test]
    async fn idle_timer_allows_a_long_active_transfer_but_bounds_ack_wait() {
        for stall in [false, true] {
            let (l, url) = server();
            let handle = std::thread::spawn(move || {
                respond(request(&l).0, "200 OK", "Upload-Offset: 0\r\n");
                let (mut c, _) = request(&l);
                let mut part = [0; 65536];
                for _ in 0..256 {
                    c.read_exact(&mut part).unwrap();
                    if !stall {
                        std::thread::sleep(Duration::from_millis(4));
                    }
                }
                if stall {
                    std::thread::sleep(Duration::from_millis(900));
                } else {
                    respond(c, "204 No Content", "Upload-Offset: 16777216\r\n");
                }
            });
            let client = reqwest::Client::builder().no_proxy().build().unwrap();
            let result = upload_resumable(
                &client,
                3,
                url,
                &Default::default(),
                vec![1; 16777216].into(),
                Duration::from_millis(650),
            )
            .await;
            if stall {
                assert!(matches!(result, Err(ServiceError::Timeout { .. })));
            } else {
                result.unwrap();
            }
            handle.join().unwrap();
        }
    }

    #[tokio::test]
    async fn batch_watchdog_resets_without_restarting_the_job() {
        let activity = tokio::sync::Notify::new();
        let idle = Duration::from_millis(200);
        let mut starts = 0;
        let result = while_active(idle, &activity, async {
            starts += 1;
            for _ in 0..5 {
                tokio::time::sleep(Duration::from_millis(55)).await;
                activity.notify_one();
            }
            42
        })
        .await;
        assert_eq!(result.unwrap(), 42);
        assert_eq!(starts, 1);
        assert!(
            while_active(idle, &activity, std::future::pending::<()>())
                .await
                .is_err()
        );
    }

    #[test]
    fn speed_does_not_count_already_uploaded_bytes() {
        let mut m = Meter::default();
        m.reset(50_000_000);
        m.last.as_mut().unwrap().0 -= Duration::from_secs(1);
        assert!((990_000..=1_000_000).contains(&m.sample(51_000_000)));
        m.reset(49_000_000);
        assert_eq!(m.sample(49_000_000), 0);
    }
}
