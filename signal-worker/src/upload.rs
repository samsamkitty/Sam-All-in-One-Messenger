use super::{now, user};
use anyhow::Result;
use presage::libsignal_service::push_service::ServiceError;
use std::{future::Future, io::ErrorKind, time::Duration};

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
                    S::Http(e) if e.is_connect() || e.is_body() => Self::Network,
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

    fn transient(&self) -> bool {
        matches!(
            self,
            Self::Timeout | Self::Network | Self::Http(408 | 500 | 502 | 503 | 504)
        )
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
fn diagnostic(err: &anyhow::Error) -> String {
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
                S::Timeout { .. }
                | S::WsClosing { .. }
                | S::RateLimitExceeded { .. }
                | S::Unauthorized
                | S::AttachmentTooLarge => service.to_string(),
                _ => variant(service),
            });
        } else if let Some(io) = cause.downcast_ref::<std::io::Error>() {
            parts.push(format!("io {:?} os={:?}", io.kind(), io.raw_os_error()));
        }
    }
    if parts.is_empty() {
        variant(err.root_cause())
    } else {
        parts.join(": ")
    }
}

fn variant(e: &dyn std::fmt::Debug) -> String {
    format!("{e:?}")
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or("Unknown")
        .to_owned()
}

pub(super) async fn retry<T, F: Future<Output = Result<T>>>(
    mut attempt: impl FnMut() -> F,
) -> Result<T> {
    for n in 1..=3 {
        let start = tokio::time::Instant::now();
        let (kind, detail) = match tokio::time::timeout(Duration::from_secs(240), attempt()).await {
            Ok(Ok(value)) => return Ok(value),
            Ok(Err(e)) => (Failure::classify(&e), diagnostic(&e)),
            Err(_) => (Failure::Timeout, "upload deadline 240s".into()),
        };
        let again = n < 3 && kind.transient();
        diag!(
            "upload attempt={n}/3 elapsed_ms={} error={kind:?} cause={detail} retry={again}",
            start.elapsed().as_millis()
        );
        if !again {
            return Err(user(kind.message()));
        }
        tokio::time::sleep(Duration::from_secs(if n == 1 { 1 } else { 3 })).await;
    }
    unreachable!()
}

#[cfg(test)]
mod tests {
    use super::*;
    use presage::libsignal_service::sender::AttachmentUploadError;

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
    fn server_errors_are_distinct_and_redacted() {
        let e = http(503);
        assert_eq!(Failure::classify(&e), Failure::Http(503));
        assert!(diagnostic(&e).contains("503"));
        assert!(!diagnostic(&e).contains("private"));
        assert!(Failure::classify(&e).message().contains("Máy chủ"));
        assert!(Failure::Timeout.message().contains("Hết thời gian"));
        assert!(
            !Failure::classify(&ServiceError::RateLimitExceeded { retry_after: None }.into())
                .transient()
        );
        assert!(
            Failure::classify(&ServiceError::IO(ErrorKind::ConnectionReset.into()).into())
                .transient()
        );
    }

    #[tokio::test]
    async fn permanent_failure_stops_immediately() {
        for code in [400, 401, 403, 413, 429, 501] {
            let mut calls = 0;
            let result = retry(|| {
                calls += 1;
                std::future::ready(Err::<(), _>(http(code)))
            })
            .await;
            assert!(result.is_err());
            assert_eq!(calls, 1);
        }
    }

    #[tokio::test]
    async fn timeout_then_server_error_then_success() {
        let mut calls = 0;
        let result = retry(|| {
            calls += 1;
            std::future::ready(match calls {
                1 => Err(ServiceError::Timeout { reason: "test" }.into()),
                2 => Err(http(503)),
                _ => Ok(42),
            })
        })
        .await;
        assert_eq!(result.unwrap(), 42);
        assert_eq!(calls, 3);
    }

    #[tokio::test]
    async fn retries_are_bounded() {
        let mut calls = 0;
        let result = retry(|| {
            calls += 1;
            std::future::ready(Err::<(), _>(http(502)))
        })
        .await;
        assert!(result.unwrap_err().to_string().contains("502"));
        assert_eq!(calls, 3);
    }
}
