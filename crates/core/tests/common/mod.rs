//! A local HTTP server with several misbehaving modes, for engine tests.
#![allow(dead_code)]

use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use bytes::Bytes;
use serde::Deserialize;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::SeqCst};
use std::sync::Arc;
use std::time::Duration;

pub fn byte_at(i: u64) -> u8 {
    ((i.wrapping_mul(31).wrapping_add(7)) % 251) as u8
}

pub fn content(len: u64) -> Vec<u8> {
    (0..len).map(byte_at).collect()
}

#[derive(Default)]
pub struct Stats {
    pub requests: AtomicUsize,
    pub active: AtomicUsize,
    pub max_active: AtomicUsize,
    pub bytes: AtomicU64,
    pub flaky_left: AtomicUsize,
    pub ratelimit_left: AtomicUsize,
}

pub struct TestServer {
    pub base: String,
    pub stats: Arc<Stats>,
}

impl TestServer {
    pub fn url(&self, p: &str) -> String {
        format!("{}{}", self.base, p)
    }
}

#[derive(Deserialize, Default)]
pub struct Opts {
    delay_ms: Option<u64>,
    chunk: Option<usize>,
}

type St = State<Arc<Stats>>;

pub async fn start() -> TestServer {
    let stats = Arc::new(Stats::default());
    let app = Router::new()
        .route("/file/:size", get(file))
        .route("/norange/:size", get(norange))
        .route("/nolen/:size", get(nolen))
        .route("/flaky/:size", get(flaky))
        .route("/broken/:size", get(broken))
        .route("/ratelimit/:size", get(ratelimit))
        .route("/named/:size", get(named))
        .route("/missing", get(|| async { StatusCode::NOT_FOUND }))
        .with_state(stats.clone());
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    TestServer { base: format!("http://{addr}"), stats }
}

struct Guard(Arc<Stats>);
impl Drop for Guard {
    fn drop(&mut self) {
        self.0.active.fetch_sub(1, SeqCst);
    }
}

fn stream_body(stats: Arc<Stats>, start: u64, end: u64, o: &Opts, fail_after: Option<u64>) -> Body {
    // One-byte probes don't count: the client is done with them before their body is dropped here.
    let g = (end - start > 1).then(|| {
        let n = stats.active.fetch_add(1, SeqCst) + 1;
        stats.max_active.fetch_max(n, SeqCst);
        Guard(stats.clone())
    });
    let chunk = o.chunk.unwrap_or(16 * 1024) as u64;
    let delay = o.delay_ms.unwrap_or(0);
    let s = futures_util::stream::unfold((start, 0u64, (g, stats)), move |(pos, sent, g)| async move {
        if pos >= end {
            return None;
        }
        if fail_after.is_some_and(|f| sent >= f) {
            let e = std::io::Error::new(std::io::ErrorKind::Other, "simulated drop");
            return Some((Err(e), (end, sent, g)));
        }
        if delay > 0 {
            tokio::time::sleep(Duration::from_millis(delay)).await;
        }
        let e = (pos + chunk).min(end);
        g.1.bytes.fetch_add(e - pos, SeqCst);
        let data: Vec<u8> = (pos..e).map(byte_at).collect();
        Some((Ok::<Bytes, std::io::Error>(Bytes::from(data)), (e, sent + (e - pos), g)))
    });
    Body::from_stream(s)
}

fn parse_range(h: &HeaderMap, size: u64) -> Option<(u64, u64)> {
    let v = h.get(header::RANGE)?.to_str().ok()?.strip_prefix("bytes=")?;
    let (a, b) = v.split_once('-')?;
    let a: u64 = a.parse().ok()?;
    let b: u64 = if b.is_empty() { size.saturating_sub(1) } else { b.parse().ok()? };
    Some((a, b.min(size.saturating_sub(1))))
}

fn ranged(stats: Arc<Stats>, h: &HeaderMap, size: u64, o: &Opts, fail_after: Option<u64>) -> Response {
    stats.requests.fetch_add(1, SeqCst);
    let mut r = match parse_range(h, size) {
        Some((a, b)) if a < size && a <= b => {
            let mut r = Response::new(stream_body(stats, a, b + 1, o, fail_after));
            *r.status_mut() = StatusCode::PARTIAL_CONTENT;
            let hm = r.headers_mut();
            hm.insert(header::CONTENT_RANGE, format!("bytes {a}-{b}/{size}").parse().unwrap());
            hm.insert(header::CONTENT_LENGTH, (b - a + 1).into());
            r
        }
        Some(_) => return StatusCode::RANGE_NOT_SATISFIABLE.into_response(),
        None => {
            let mut r = Response::new(stream_body(stats, 0, size, o, fail_after));
            r.headers_mut().insert(header::CONTENT_LENGTH, size.into());
            r
        }
    };
    r.headers_mut().insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    r.headers_mut().insert(header::ETAG, HeaderValue::from_static("\"v1\""));
    r
}

async fn file(State(s): St, Path(size): Path<u64>, Query(o): Query<Opts>, h: HeaderMap) -> Response {
    ranged(s, &h, size, &o, None)
}

async fn named(State(s): St, Path(size): Path<u64>, Query(o): Query<Opts>, h: HeaderMap) -> Response {
    let mut r = ranged(s, &h, size, &o, None);
    r.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"report final.pdf\""),
    );
    r
}

async fn norange(State(s): St, Path(size): Path<u64>, Query(o): Query<Opts>) -> Response {
    s.requests.fetch_add(1, SeqCst);
    let mut r = Response::new(stream_body(s, 0, size, &o, None));
    r.headers_mut().insert(header::CONTENT_LENGTH, size.into());
    r
}

async fn nolen(State(s): St, Path(size): Path<u64>, Query(o): Query<Opts>) -> Response {
    s.requests.fetch_add(1, SeqCst);
    Response::new(stream_body(s, 0, size, &o, None))
}

async fn flaky(State(s): St, Path(size): Path<u64>, Query(o): Query<Opts>, h: HeaderMap) -> Response {
    let fail = s
        .flaky_left
        .try_update(SeqCst, SeqCst, |v| v.checked_sub(1))
        .is_ok();
    ranged(s, &h, size, &o, fail.then_some(100_000))
}

async fn broken(State(s): St, Path(size): Path<u64>, Query(o): Query<Opts>, h: HeaderMap) -> Response {
    ranged(s, &h, size, &o, Some(50_000))
}

async fn ratelimit(State(s): St, Path(size): Path<u64>, Query(o): Query<Opts>, h: HeaderMap) -> Response {
    if s.ratelimit_left.try_update(SeqCst, SeqCst, |v| v.checked_sub(1)).is_ok() {
        s.requests.fetch_add(1, SeqCst);
        let mut r = StatusCode::TOO_MANY_REQUESTS.into_response();
        r.headers_mut().insert(header::RETRY_AFTER, HeaderValue::from_static("2"));
        return r;
    }
    ranged(s, &h, size, &o, None)
}
