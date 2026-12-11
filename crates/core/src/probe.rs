use reqwest::header::{HeaderMap, CONTENT_DISPOSITION, CONTENT_RANGE, CONTENT_TYPE, ETAG, RANGE, RETRY_AFTER};
use reqwest::Client;
use std::time::{Duration, SystemTime};

pub const MAX_RETRY_AFTER: Duration = Duration::from_secs(300);

#[derive(Debug, Clone, thiserror::Error)]
pub enum FetchError {
    #[error("HTTP error {0}")]
    Http(u16),
    #[error("server asked us to slow down")]
    RateLimited(Option<Duration>),
    #[error("network error: {0}")]
    Network(String),
    #[error("server did not honour the byte range")]
    BadRange,
    #[error("connection closed before the data was complete")]
    Short,
    #[error("timed out waiting for data")]
    Timeout,
    #[error("disk error: {0}")]
    Io(String),
    #[error("cancelled")]
    Cancelled,
}

impl FetchError {
    /// Errors that will not go away by retrying the same mirror.
    pub fn is_permanent(&self) -> bool {
        match self {
            FetchError::Http(c) => (400..500).contains(c) && *c != 408 && *c != 429,
            FetchError::BadRange => true,
            _ => false,
        }
    }
}

impl From<reqwest::Error> for FetchError {
    fn from(e: reqwest::Error) -> Self {
        if e.is_timeout() {
            FetchError::Timeout
        } else {
            FetchError::Network(e.to_string())
        }
    }
}

#[derive(Debug, Clone)]
pub struct Probe {
    pub len: Option<u64>,
    pub ranges: bool,
    pub name: String,
    pub mime: Option<String>,
    pub etag: Option<String>,
}

/// Parse `Retry-After` (seconds or HTTP date), capped at 5 minutes.
pub fn retry_after(h: &HeaderMap) -> Option<Duration> {
    let v = h.get(RETRY_AFTER)?.to_str().ok()?.trim();
    let d = if let Ok(secs) = v.parse::<u64>() {
        Duration::from_secs(secs)
    } else {
        let at = httpdate::parse_http_date(v).ok()?;
        at.duration_since(SystemTime::now()).unwrap_or(Duration::ZERO)
    };
    Some(d.min(MAX_RETRY_AFTER))
}

/// Parse `Content-Range: bytes a-b/total` into (a, b, Some(total)) (`*` total gives None).
pub fn content_range(h: &HeaderMap) -> Option<(u64, u64, Option<u64>)> {
    let v = h.get(CONTENT_RANGE)?.to_str().ok()?;
    let rest = v.trim().strip_prefix("bytes")?.trim();
    let (range, total) = rest.split_once('/')?;
    let (a, b) = range.split_once('-')?;
    let total = if total.trim() == "*" { None } else { Some(total.trim().parse().ok()?) };
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?, total))
}

fn header_str(h: &HeaderMap, k: reqwest::header::HeaderName) -> Option<String> {
    h.get(k).and_then(|v| v.to_str().ok()).map(|s| s.to_string())
}

/// Ask the server for the first byte to learn length, range support and the file name.
pub async fn probe(client: &Client, url: &str) -> Result<Probe, FetchError> {
    let mut resp = client.get(url).header(RANGE, "bytes=0-0").send().await?;
    let mut status = resp.status().as_u16();
    if status == 416 {
        // Range not satisfiable: typically an empty file. Ask again without a range.
        resp = client.get(url).send().await?;
        status = resp.status().as_u16();
    }
    if status == 429 || status == 503 {
        return Err(FetchError::RateLimited(retry_after(resp.headers())));
    }
    let h = resp.headers().clone();
    let (len, ranges) = match status {
        206 => match content_range(&h) {
            Some((0, _, total)) => (total, total.is_some()),
            _ => return Err(FetchError::BadRange),
        },
        200..=299 => (resp.content_length(), false),
        other => return Err(FetchError::Http(other)),
    };
    let name = crate::naming::filename_from(
        resp.url().as_str(),
        header_str(&h, CONTENT_DISPOSITION).as_deref(),
    );
    drop(resp);
    Ok(Probe {
        len,
        ranges,
        name,
        mime: header_str(&h, CONTENT_TYPE),
        etag: header_str(&h, ETAG),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use reqwest::header::HeaderValue;

    #[test]
    fn parses_headers() {
        let mut h = HeaderMap::new();
        h.insert(CONTENT_RANGE, HeaderValue::from_static("bytes 0-0/12345"));
        h.insert(RETRY_AFTER, HeaderValue::from_static("7"));
        assert_eq!(content_range(&h), Some((0, 0, Some(12345))));
        assert_eq!(retry_after(&h), Some(Duration::from_secs(7)));
        h.insert(RETRY_AFTER, HeaderValue::from_static("99999"));
        assert_eq!(retry_after(&h), Some(MAX_RETRY_AFTER));
        h.insert(CONTENT_RANGE, HeaderValue::from_static("bytes 5-9/*"));
        assert_eq!(content_range(&h), Some((5, 9, None)));
    }

    #[test]
    fn permanence() {
        assert!(FetchError::Http(404).is_permanent());
        assert!(!FetchError::Http(429).is_permanent());
        assert!(!FetchError::Http(500).is_permanent());
        assert!(FetchError::BadRange.is_permanent());
    }
}
