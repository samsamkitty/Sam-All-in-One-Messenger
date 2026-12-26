use std::{
    collections::HashMap,
    io::{self, Read},
};

use bytes::Bytes;
use futures::TryStreamExt;
use reqwest::{
    header::{CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, RANGE},
    multipart::Part,
    Method, StatusCode,
};
use std::time::{Duration, Instant};

use tracing::debug;
use url::Url;

use crate::{
    configuration::Endpoint, prelude::AttachmentIdentifier,
    proto::AttachmentPointer, push_service::HttpAuthOverride,
};

use super::{PushService, ServiceError};

#[derive(Clone, Copy)]
pub enum UploadEvent {
    Stage(&'static str, Duration),
    Attempt(u32),
    Retry(u32, &'static str, Option<u16>, u64),
    Offset(u64, u64),
    Progress(u64, u64),
}
type Progress = std::sync::Arc<dyn Fn(UploadEvent) + Send + Sync>;
tokio::task_local! { static UPLOAD_PROGRESS: Progress; }

pub async fn with_upload_progress<F: std::future::Future>(
    report: impl Fn(UploadEvent) + Send + Sync + 'static,
    upload: F,
) -> F::Output {
    UPLOAD_PROGRESS.scope(std::sync::Arc::new(report), upload).await
}

pub(crate) fn report_upload(event: UploadEvent) {
    let _ = UPLOAD_PROGRESS.try_with(|report| report(event));
}

pub fn retryable_upload(error: &ServiceError) -> bool {
    let status = match error {
        ServiceError::Http(e) => match e.status() {
            Some(s) => s,
            None => {
                return e.is_timeout()
                    || e.is_connect()
                    || e.is_request()
                    || e.is_body()
            }
        },
        ServiceError::UnhandledResponseCode { status, .. } => *status,
        ServiceError::IO(_)
        | ServiceError::Timeout { .. }
        | ServiceError::WsClosing { .. }
        | ServiceError::WsError(_) => return true,
        _ => return false,
    };
    matches!(status.as_u16(), 408 | 409 | 500 | 502 | 503 | 504)
}

pub async fn retry_upload<T>(
    mut attempt: impl AsyncFnMut(u32) -> Result<T, ServiceError>,
) -> Result<T, ServiceError> {
    // Give an offline connection time to return. A responding server gets
    // at most three attempts. Never retry authorization or throttling errors.
    const BACKOFF: [u64; 9] = [1, 3, 6, 10, 15, 20, 20, 20, 20];
    let mut server_errors = 0;
    for n in 1.. {
        report_upload(UploadEvent::Attempt(n));
        match attempt(n).await {
            Err(e) if retryable_upload(&e) => {
                let status = match &e {
                    ServiceError::Http(e) => e.status().map(|s| s.as_u16()),
                    ServiceError::UnhandledResponseCode { status, .. } => {
                        Some(status.as_u16())
                    }
                    _ => None,
                };
                let cause = match &e {
                    ServiceError::Timeout { reason } => *reason,
                    ServiceError::Http(e) if e.is_timeout() => "http_timeout",
                    ServiceError::Http(e) if e.is_connect() => "connect",
                    _ if status.is_some() => "http",
                    _ => "connection_interrupted",
                };
                if status.is_some() || matches!(cause, "CDN idle" | "http_timeout" | "upload form") {
                    server_errors += 1;
                    if server_errors >= 3 {
                        return Err(e);
                    }
                }
                let Some(&wait) = BACKOFF.get(n as usize - 1) else {
                    return Err(e);
                };
                report_upload(UploadEvent::Retry(n, cause, status, wait));
                tokio::time::sleep(Duration::from_secs(wait)).await;
            }
            result => return result,
        }
    }
    unreachable!()
}

// A request may outlive the body stream while the CDN confirms the upload.
// Keep the watch sender alive so that this phase gets the same idle deadline.
async fn transfer(
    request: reqwest::RequestBuilder,
    mut data: Bytes,
    total: u64,
    idle: Duration,
) -> Result<reqwest::Response, ServiceError> {
    let report = UPLOAD_PROGRESS.try_with(Clone::clone).ok();
    let (tick, mut progress) = tokio::sync::watch::channel(None);
    let body_tick = tick.clone();
    let mut last = Instant::now();
    let body =
        reqwest::Body::wrap_stream(futures::stream::poll_fn(move |_| {
            if data.is_empty() {
                return std::task::Poll::Ready(None);
            }
            let chunk = data.split_to(data.len().min(64 * 1024));
            body_tick.send_replace(data.is_empty().then(Instant::now));
            if data.is_empty() || last.elapsed() >= Duration::from_millis(250) {
                if let Some(report) = &report {
                    report(UploadEvent::Progress(
                        total - data.len() as u64,
                        total,
                    ));
                }
                last = Instant::now();
            }
            std::task::Poll::Ready(Some(Ok::<_, io::Error>(chunk)))
        }));
    let started = Instant::now();
    let send = request.body(body).send();
    tokio::pin!(send);
    let result = loop {
        tokio::select! {
            response = &mut send => break response.and_then(reqwest::Response::error_for_status).map_err(ServiceError::from),
            _ = progress.changed() => {},
            _ = tokio::time::sleep(idle) => break Err(ServiceError::Timeout { reason: "CDN idle" }),
        }
    };
    if let Some(done) = *progress.borrow() {
        report_upload(UploadEvent::Stage("body",done.duration_since(started)));
        report_upload(UploadEvent::Stage("cdn_ack",done.elapsed()));
    }
    result
}

#[derive(Debug, serde::Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentV2UploadAttributes {
    key: String,
    credential: String,
    acl: String,
    algorithm: String,
    date: String,
    policy: String,
    signature: String,
}

impl From<crate::proto::AvatarUploadAttributes>
    for AttachmentV2UploadAttributes
{
    fn from(form: crate::proto::AvatarUploadAttributes) -> Self {
        Self {
            key: form.key,
            credential: form.credential,
            acl: form.acl,
            algorithm: form.algorithm,
            date: form.date,
            policy: form.policy,
            signature: form.signature,
        }
    }
}

#[derive(Debug)]
pub struct AttachmentUploadForm {
    pub cdn: u32,
    pub key: String,
    pub headers: HashMap<String, String>,
    pub signed_upload_location: Url,
}

pub struct AttachmentDownload<R> {
    pub stream: R,
    pub content_length: Option<u64>,
}

impl PushService {
    pub async fn get_attachment(
        &mut self,
        ptr: &AttachmentPointer,
    ) -> Result<
        AttachmentDownload<impl futures::io::AsyncRead + Send + Unpin>,
        ServiceError,
    > {
        let path = match ptr.attachment_identifier.as_ref() {
            Some(AttachmentIdentifier::CdnId(id)) => {
                format!("attachments/{}", id)
            }
            Some(AttachmentIdentifier::CdnKey(key)) => {
                format!("attachments/{}", key)
            }
            None => {
                return Err(ServiceError::InvalidFrame {
                    reason: "no attachment identifier in pointer",
                });
            }
        };
        self.get_from_cdn(ptr.cdn_number(), &path).await
    }

    #[tracing::instrument(skip(self))]
    pub(crate) async fn get_from_cdn(
        &mut self,
        cdn_id: u32,
        path: &str,
    ) -> Result<
        AttachmentDownload<impl futures::io::AsyncRead + Send + Unpin>,
        ServiceError,
    > {
        let response = self
            .request(
                Method::GET,
                Endpoint::cdn(cdn_id, path),
                HttpAuthOverride::Unidentified, // CDN requests are always without authentication
            )?
            .send()
            .await?
            .error_for_status()?;
        let content_length = match response.headers().get(CONTENT_LENGTH) {
            Some(value) => {
                match value.to_str().ok().and_then(|value| value.parse().ok()) {
                    Some(value) => Some(value),
                    None => {
                        tracing::warn!("invalid Content-Length header");
                        None
                    }
                }
            }
            None => None,
        };
        let response_stream =
            response.bytes_stream().map_err(io::Error::other).into_async_read();

        Ok(AttachmentDownload { stream: response_stream, content_length })
    }

    #[tracing::instrument(skip(self), level=tracing::Level::TRACE)]
    pub(crate) async fn get_attachment_resumable_upload_url(
        &mut self,
        attachment_upload_form: &AttachmentUploadForm,
    ) -> Result<Url, ServiceError> {
        let mut request = self.request(
            Method::POST,
            Endpoint::Absolute(
                attachment_upload_form.signed_upload_location.clone(),
            ),
            HttpAuthOverride::Unidentified,
        )?;

        for (key, value) in &attachment_upload_form.headers {
            request = request.header(key, value);
        }
        request = request.header(CONTENT_LENGTH, "0");

        if attachment_upload_form.cdn == 2 {
            request = request.header(CONTENT_TYPE, "application/octet-stream");
        } else if attachment_upload_form.cdn == 3 {
            request = request
                .header("Upload-Defer-Length", "1")
                .header("Tus-Resumable", "1.0.0");
        } else {
            return Err(ServiceError::UnknownCdnVersion(
                attachment_upload_form.cdn,
            ));
        };

        Ok(request
            .send()
            .await?
            .error_for_status()?
            .headers()
            .get("location")
            .ok_or(ServiceError::InvalidFrame {
                reason: "missing location header in HTTP response",
            })?
            .to_str()
            .map_err(|_| ServiceError::InvalidFrame {
                reason: "invalid location header bytes in HTTP response",
            })?
            .parse()?)
    }

    pub(crate) async fn upload_attachment_v4(
        &mut self,
        form: &AttachmentUploadForm,
        url: &Url,
        contents: Bytes,
    ) -> Result<(), ServiceError> {
        let endpoint = Endpoint::cdn_url(form.cdn, url).into_url(&self.cfg)?;
        upload_resumable(
            &self.upload_client,
            form.cdn,
            endpoint,
            &form.headers,
            contents,
            Duration::from_secs(60),
        )
        .await
    }

    #[tracing::instrument(skip(self, upload_attributes, reader))]
    pub async fn upload_to_cdn0(
        &mut self,
        path: &str,
        upload_attributes: AttachmentV2UploadAttributes,
        filename: String,
        mut reader: impl Read + Send,
    ) -> Result<(), ServiceError> {
        let mut buf = Vec::new();
        reader.read_to_end(&mut buf).expect("infallible Read instance");

        // Amazon S3 expects multipart fields in a very specific order
        // DO NOT CHANGE THIS (or do it, but feel the wrath of the gods)
        let form = reqwest::multipart::Form::new()
            .text("acl", upload_attributes.acl)
            .text("key", upload_attributes.key)
            .text("policy", upload_attributes.policy)
            .text("Content-Type", "application/octet-stream")
            .text("x-amz-algorithm", upload_attributes.algorithm)
            .text("x-amz-credential", upload_attributes.credential)
            .text("x-amz-date", upload_attributes.date)
            .text("x-amz-signature", upload_attributes.signature)
            .part(
                "file",
                Part::stream(buf)
                    .mime_str("application/octet-stream")?
                    .file_name(filename),
            );

        let response = self
            .request(
                Method::POST,
                Endpoint::cdn(0, path),
                HttpAuthOverride::NoOverride,
            )?
            .multipart(form)
            .send()
            .await?
            .error_for_status()?;

        debug!("HyperPushService::PUT response: {:?}", response);

        Ok(())
    }
}

/// Probe the existing session and send only the unacknowledged ciphertext.
/// The caller resolves the service endpoint and retains the full-file digest.
pub async fn upload_resumable(
    client: &reqwest::Client,
    cdn: u32,
    endpoint: Url,
    headers: &HashMap<String, String>,
    contents: Bytes,
    idle: Duration,
) -> Result<(), ServiceError> {
    let total = contents.len() as u64;
    let started = Instant::now();
    let probe = match cdn {
        2 => client
            .put(endpoint.clone())
            .header(CONTENT_LENGTH, "0")
            .header(CONTENT_RANGE, format!("bytes */{total}")),
        3 => {
            let mut req =
                client.head(endpoint.clone()).header("Tus-Resumable", "1.0.0");
            for (k, v) in headers {
                req = req.header(k, v);
            }
            req
        }
        _ => return Err(ServiceError::UnknownCdnVersion(cdn)),
    };
    let response = probe.timeout(idle).send().await;
    report_upload(UploadEvent::Stage("probe", started.elapsed()));
    let response = response?.error_for_status()?;
    let invalid =
        || ServiceError::InvalidFrame { reason: "invalid CDN resume response" };
    let offset = match cdn {
        2 if response.status().is_success() => total,
        2 if response.status() == StatusCode::PERMANENT_REDIRECT => {
            match response.headers().get(RANGE) {
                None => 0,
                Some(value) => value
                    .to_str()
                    .ok()
                    .and_then(|v| v.strip_prefix("bytes=0-"))
                    .and_then(|v| v.parse::<u64>().ok())
                    .and_then(|v| v.checked_add(1))
                    .ok_or_else(invalid)?,
            }
        }
        3 if response.status().is_success() => response
            .headers()
            .get("Upload-Offset")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<u64>().ok())
            .ok_or_else(invalid)?,
        _ => return Err(invalid()),
    };
    // A deferred tus length is supplied exactly once.
    let deferred = response.headers().get("Upload-Length").is_none();
    drop(response);
    if offset > total {
        return Err(ServiceError::InvalidFrame {
            reason: "CDN offset beyond attachment",
        });
    }
    report_upload(UploadEvent::Offset(offset, total));
    if offset == total {
        return Ok(());
    }

    let mut request = if cdn == 2 {
        client.put(endpoint).header(
            CONTENT_RANGE,
            format!("bytes {offset}-{}/{total}", total - 1),
        )
    } else {
        let mut req = client.patch(endpoint);
        for (k, v) in headers {
            req = req.header(k, v);
        }
        req = req
            .header("Tus-Resumable", "1.0.0")
            .header("Upload-Offset", offset)
            .header(CONTENT_TYPE, "application/offset+octet-stream");
        if offset == 0 && deferred {
            req = req.header("Upload-Length", total);
        }
        req
    };
    request = request.header(CONTENT_LENGTH, total - offset);
    let started = Instant::now();
    let result =
        transfer(request, contents.slice(offset as usize..), total, idle).await;
    report_upload(UploadEvent::Stage("transfer", started.elapsed()));
    let response = result?;
    if !response.status().is_success()
        || (cdn == 3
            && response.headers().get("upload-offset").is_some_and(|v| {
                v.to_str().ok().and_then(|v| v.parse::<u64>().ok())
                    != Some(total)
            }))
    {
        return Err(ServiceError::IO(io::ErrorKind::UnexpectedEof.into()));
    }
    Ok(())
}
