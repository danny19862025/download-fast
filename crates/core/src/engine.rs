//! The segmented download engine: one `run_job` call drives one download to completion,
//! pause, or failure.

use crate::category::category_for;
use crate::config::Config;
use crate::limiter::Limiter;
use crate::model::{Download, Segment};
use crate::naming;
use crate::probe::{self, FetchError, Probe};
use crate::segment::{plan_segments, take_work, Slot};
use crate::store::Store;
use anyhow::{anyhow, bail, Context, Result};
use futures_util::StreamExt;
use reqwest::header::RANGE;
use reqwest::Client;
use serde::Serialize;
use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;

#[derive(Clone, Debug)]
pub struct Tuning {
    pub min_segment: u64,
    pub backoff_base: Duration,
    pub max_attempts: u32,
    pub persist_every: Duration,
    pub chunk_timeout: Duration,
    pub mirror_max_failures: u32,
    pub progress_every: Duration,
}

impl Default for Tuning {
    fn default() -> Self {
        Tuning {
            min_segment: 1 << 20,
            backoff_base: Duration::from_secs(1),
            max_attempts: 5,
            persist_every: Duration::from_secs(1),
            chunk_timeout: Duration::from_secs(30),
            mirror_max_failures: 3,
            progress_every: Duration::from_millis(500),
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Progress {
    pub id: i64,
    pub done: u64,
    pub total: Option<u64>,
    pub speed: u64,
}

pub type ProgressFn = Arc<dyn Fn(Progress) + Send + Sync>;

/// How long a lowered per-host limit lasts before the full count is tried again.
const HOST_PENALTY: Duration = Duration::from_secs(600);

#[derive(Default)]
struct HostState {
    /// Lowered limit after the server said it is overloaded, and when.
    reduced: Option<(usize, Instant)>,
    /// Connections open to this host, across every download.
    open: usize,
    /// Downloads currently using this host.
    jobs: usize,
    /// Workers waiting for a connection slot.
    waiting: usize,
}

/// Connections per host, shared by all downloads: the total never exceeds the
/// cap, downloads to the same server split it fairly, and the cap is halved
/// for a while when a server refuses or stalls.
#[derive(Default)]
pub struct HostLimits {
    m: Mutex<HashMap<String, HostState>>,
    freed: tokio::sync::Notify,
}

impl HostLimits {
    /// The lowered limit for `host`, if one is in force.
    pub fn get(&self, host: &str) -> Option<usize> {
        let m = self.m.lock().unwrap();
        m.get(host).and_then(|s| s.reduced).filter(|(_, t)| t.elapsed() < HOST_PENALTY).map(|(l, _)| l)
    }

    pub fn limit(&self, host: &str, default: usize) -> usize {
        self.get(host).map_or(default, |l| l.min(default)).max(1)
    }

    /// Halve the allowed connections for `host` (minimum 1). Returns the new limit.
    pub fn reduce(&self, host: &str, default: usize) -> usize {
        let current = self.limit(host, default);
        let mut m = self.m.lock().unwrap();
        let s = m.entry(host.to_string()).or_default();
        let l = (current / 2).max(1);
        s.reduced = Some((l, Instant::now()));
        l
    }

    fn join(&self, host: &str) {
        self.m.lock().unwrap().entry(host.to_string()).or_default().jobs += 1;
    }

    fn leave(&self, host: &str) {
        if let Some(s) = self.m.lock().unwrap().get_mut(host) {
            s.jobs = s.jobs.saturating_sub(1);
        }
        self.freed.notify_waiters();
    }

    fn share(s: &HostState, cap: usize) -> usize {
        cap.div_ceil(s.jobs.max(1)).max(1)
    }

    /// Take a connection slot. A download with no connection to the host always
    /// gets one, so a busy server never starves a newcomer completely.
    fn try_open(&self, host: &str, cap: usize, mine: usize) -> bool {
        let mut m = self.m.lock().unwrap();
        let s = m.entry(host.to_string()).or_default();
        if mine == 0 || (s.open < cap && mine < Self::share(s, cap)) {
            s.open += 1;
            true
        } else {
            false
        }
    }

    fn close(&self, host: &str) {
        if let Some(s) = self.m.lock().unwrap().get_mut(host) {
            s.open = s.open.saturating_sub(1);
        }
        self.freed.notify_waiters();
    }

    /// Should a download holding `mine` connections give one up for someone waiting?
    fn should_yield(&self, host: &str, cap: usize, mine: usize) -> bool {
        let m = self.m.lock().unwrap();
        m.get(host).is_some_and(|s| {
            mine > 1 && (s.open > cap || (s.waiting > 0 && s.open >= cap && mine > Self::share(s, cap)))
        })
    }

    fn set_waiting(&self, host: &str, delta: isize) {
        let mut m = self.m.lock().unwrap();
        let s = m.entry(host.to_string()).or_default();
        s.waiting = s.waiting.saturating_add_signed(delta);
    }

    /// Open connections to `host` (for tests and diagnostics).
    pub fn open(&self, host: &str) -> usize {
        self.m.lock().unwrap().get(host).map_or(0, |s| s.open)
    }
}

pub fn host_key(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .map(|u| format!("{}:{}", u.host_str().unwrap_or(""), u.port_or_known_default().unwrap_or(0)))
        .unwrap_or_default()
}

pub fn build_client() -> Client {
    Client::builder()
        .user_agent(format!("DownloadFast/{} (+download manager)", crate::VERSION))
        .connect_timeout(Duration::from_secs(15))
        .pool_max_idle_per_host(crate::MAX_CONNECTIONS as usize)
        .build()
        .expect("HTTP client")
}

#[derive(Clone)]
pub struct JobEnv {
    pub client: Client,
    pub store: Store,
    pub limiter: Arc<Limiter>,
    pub hosts: Arc<HostLimits>,
    pub tuning: Tuning,
    pub config: Config,
    pub progress: ProgressFn,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Completed,
    Stopped,
}

struct MirrorState {
    id: i64,
    url: String,
    host: String,
    failures: u32,
    bad: bool,
    usable: bool,
}

struct Job {
    id: i64,
    resumable: bool,
    total: Option<u64>,
    connections: usize,
    slots: Mutex<Vec<Slot>>,
    mirrors: Mutex<Vec<MirrorState>>,
    rr: AtomicUsize,
    active: AtomicUsize,
    /// This download's open connections per host.
    host_open: Mutex<HashMap<String, usize>>,
    file: File,
}

impl Job {
    fn pos(&self, idx: usize) -> u64 {
        self.slots.lock().unwrap()[idx].seg.pos
    }

    /// Connections allowed to `host` across all downloads: the configured
    /// default, or this download's own count if it asked for more.
    fn host_cap(&self, env: &JobEnv, host: &str) -> usize {
        let want = (env.config.connections as usize).max(self.connections);
        env.hosts.limit(host, want)
    }

    fn mine(&self, host: &str) -> usize {
        self.host_open.lock().unwrap().get(host).copied().unwrap_or(0)
    }

    fn try_open(&self, env: &JobEnv, host: &str, cap: usize) -> bool {
        let mut mine = self.host_open.lock().unwrap();
        let n = mine.entry(host.to_string()).or_insert(0);
        if env.hosts.try_open(host, cap, *n) {
            *n += 1;
            true
        } else {
            false
        }
    }

    fn close(&self, env: &JobEnv, host: &str) {
        if let Some(n) = self.host_open.lock().unwrap().get_mut(host) {
            *n = n.saturating_sub(1);
        }
        env.hosts.close(host);
    }

    fn written(&self) -> u64 {
        self.slots.lock().unwrap().iter().map(|s| s.seg.pos - s.seg.start).sum()
    }

    fn unfinished(&self) -> usize {
        self.slots.lock().unwrap().iter().filter(|s| !s.done()).count()
    }

    fn take_work(&self, min: u64) -> Option<usize> {
        take_work(&mut self.slots.lock().unwrap(), min, self.resumable)
    }

    fn release(&self, idx: usize) {
        let mut slots = self.slots.lock().unwrap();
        let s = &mut slots[idx];
        s.busy = false;
        s.claimed = s.seg.pos;
    }

    fn segments(&self) -> Vec<Segment> {
        self.slots.lock().unwrap().iter().map(|s| s.seg).collect()
    }

    fn pick_mirror(&self) -> Option<(usize, String, String)> {
        let m = self.mirrors.lock().unwrap();
        let ok: Vec<usize> = (0..m.len()).filter(|&i| m[i].usable && !m[i].bad).collect();
        if ok.is_empty() {
            return None;
        }
        let i = ok[self.rr.fetch_add(1, Ordering::Relaxed) % ok.len()];
        Some((i, m[i].url.clone(), m[i].host.clone()))
    }

    fn mirror_failed(&self, env: &JobEnv, i: usize, permanent: bool) {
        let mut m = self.mirrors.lock().unwrap();
        let healthy = m.iter().filter(|x| x.usable && !x.bad).count();
        let max = env.tuning.mirror_max_failures;
        let x = &mut m[i];
        x.failures += 1;
        // A lone mirror is only dropped for permanent errors; retries decide the rest.
        if permanent || (x.failures >= max && healthy > 1) {
            x.bad = true;
        }
        let _ = env.store.set_mirror(x.id, x.failures, x.bad);
    }

    /// Give up one connection if more are running than the host allows.
    fn shed(&self, limit: usize) -> bool {
        let mut cur = self.active.load(Ordering::SeqCst);
        loop {
            if cur <= limit || cur <= 1 {
                return false;
            }
            match self.active.compare_exchange(cur, cur - 1, Ordering::SeqCst, Ordering::SeqCst) {
                Ok(_) => return true,
                Err(c) => cur = c,
            }
        }
    }
}

struct HostsGuard {
    hosts: Arc<HostLimits>,
    names: Vec<String>,
}

impl HostsGuard {
    fn join(hosts: Arc<HostLimits>, job: &Job) -> HostsGuard {
        let mut names: Vec<String> = job.mirrors.lock().unwrap().iter().filter(|m| m.usable).map(|m| m.host.clone()).collect();
        names.sort();
        names.dedup();
        for h in &names {
            hosts.join(h);
        }
        HostsGuard { hosts, names }
    }
}

impl Drop for HostsGuard {
    fn drop(&mut self) {
        for h in &self.names {
            self.hosts.leave(h);
        }
    }
}

fn backoff(env: &JobEnv, attempt: u32) -> Duration {
    let b = env.tuning.backoff_base * 2u32.saturating_pow(attempt.saturating_sub(1).min(10));
    b.min(Duration::from_secs(60))
}

async fn sleep_or_cancel(d: Duration, cancel: &CancellationToken) -> bool {
    tokio::select! {
        _ = cancel.cancelled() => false,
        _ = tokio::time::sleep(d) => true,
    }
}

fn write_at(file: &File, buf: &[u8], off: u64) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::FileExt;
        file.write_all_at(buf, off)
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::FileExt;
        let mut done = 0usize;
        while done < buf.len() {
            let n = file.seek_write(&buf[done..], off + done as u64)?;
            if n == 0 {
                return Err(std::io::ErrorKind::WriteZero.into());
            }
            done += n;
        }
        Ok(())
    }
}

async fn probe_with_retry(env: &JobEnv, url: &str, cancel: &CancellationToken) -> Result<Probe, FetchError> {
    let host = host_key(url);
    let mut attempt = 0;
    loop {
        let r = tokio::select! {
            _ = cancel.cancelled() => return Err(FetchError::Cancelled),
            r = probe::probe(&env.client, url) => r,
        };
        let wait = match r {
            Ok(p) => return Ok(p),
            Err(FetchError::RateLimited(after)) => {
                env.hosts.reduce(&host, env.config.connections as usize);
                attempt += 1;
                if attempt >= env.tuning.max_attempts * 2 {
                    return Err(FetchError::RateLimited(after));
                }
                after.unwrap_or_else(|| backoff(env, attempt))
            }
            Err(e) if e.is_permanent() => return Err(e),
            Err(e) => {
                attempt += 1;
                if attempt >= env.tuning.max_attempts {
                    return Err(e);
                }
                backoff(env, attempt)
            }
        };
        if !sleep_or_cancel(wait, cancel).await {
            return Err(FetchError::Cancelled);
        }
    }
}

/// Run one download until it completes, is cancelled (`Outcome::Stopped`) or fails.
pub async fn run_job(env: Arc<JobEnv>, id: i64, cancel: CancellationToken) -> Result<Outcome> {
    match run_inner(&env, id, &cancel).await {
        Err(_) if cancel.is_cancelled() => Ok(Outcome::Stopped),
        other => other,
    }
}

async fn run_inner(env: &Arc<JobEnv>, id: i64, cancel: &CancellationToken) -> Result<Outcome> {
    let mut d: Download = env.store.get(id)?;
    let mirrors: Vec<_> = env.store.mirrors(id)?.into_iter().filter(|m| !m.bad).collect();
    if mirrors.is_empty() {
        bail!("all mirrors have failed");
    }

    // 1. Probe every mirror; the first that answers is the reference.
    let results = futures_util::future::join_all(
        mirrors.iter().map(|m| probe_with_retry(env, &m.url, cancel)),
    )
    .await;
    if cancel.is_cancelled() {
        return Ok(Outcome::Stopped);
    }
    let reference = match results.iter().find_map(|r| r.as_ref().ok()) {
        Some(p) => p.clone(),
        None => {
            let e = results.into_iter().find_map(|r| r.err()).unwrap();
            for m in &mirrors {
                let _ = env.store.set_mirror(m.id, m.failures + 1, e.is_permanent());
            }
            bail!("{e}");
        }
    };
    let mut states = Vec::new();
    for (m, r) in mirrors.iter().zip(&results) {
        let (usable, bad) = match r {
            Ok(p) if p.len != reference.len => (false, true), // different file: never mix bytes
            Ok(p) => (p.ranges || !reference.ranges, false),
            Err(e) => (false, e.is_permanent()),
        };
        if bad {
            let _ = env.store.set_mirror(m.id, m.failures, true);
        }
        states.push(MirrorState {
            id: m.id,
            url: m.url.clone(),
            host: host_key(&m.url),
            failures: m.failures,
            bad,
            usable,
        });
    }

    // 2. Decide the file name and folder (first run), or check the file did not change.
    let mut fresh = false;
    if !d.probed {
        let name = if d.custom_name { d.file_name.clone() } else { naming::sanitize(&reference.name) };
        let category = category_for(&name, reference.mime.as_deref());
        if d.auto_dir {
            d.dir = if env.config.sort_by_category {
                env.config.base_dir.join(category.folder())
            } else {
                env.config.base_dir.clone()
            };
        }
        let name = naming::reserve(&d.dir, &name)
            .with_context(|| format!("cannot create file in {}", d.dir.display()))?;
        env.store.set_probe(id, &name, &d.dir, reference.len, reference.ranges, reference.etag.as_deref(), category)?;
        d = env.store.get(id)?;
        fresh = true;
    } else {
        let changed = d.total != reference.len
            || d.resumable != reference.ranges
            || (d.etag.is_some() && reference.etag.is_some() && d.etag != reference.etag);
        if changed {
            env.store.set_probe(id, &d.file_name, &d.dir, reference.len, reference.ranges, reference.etag.as_deref(), d.category)?;
            d = env.store.get(id)?;
            fresh = true;
        }
    }

    // 3. Prepare the .part file and the segment list.
    std::fs::create_dir_all(&d.dir)?;
    let part = d.part_path();
    let mut segs = if fresh || !d.resumable || !part.exists() {
        Vec::new()
    } else {
        env.store.segments(id)?
    };
    let file = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&part)
        .with_context(|| format!("cannot open {}", part.display()))?;
    if segs.is_empty() {
        file.set_len(0)?;
        segs = match (d.total, d.resumable) {
            (Some(0), _) => Vec::new(),
            (Some(t), true) => plan_segments(t, d.connections as usize, env.tuning.min_segment),
            (Some(t), false) => vec![Segment::new(0, t - 1)],
            (None, _) => vec![Segment::new(0, u64::MAX)],
        };
        env.store.save_segments(id, &segs)?;
    }
    if let Some(t) = d.total {
        if file.metadata()?.len() != t {
            file.set_len(t)?;
        }
    }

    let job = Arc::new(Job {
        id,
        resumable: d.resumable,
        total: d.total,
        connections: (d.connections as usize).clamp(1, crate::MAX_CONNECTIONS as usize),
        slots: Mutex::new(segs.into_iter().map(Slot::new).collect()),
        mirrors: Mutex::new(states),
        rr: AtomicUsize::new(0),
        active: AtomicUsize::new(0),
        host_open: Mutex::new(HashMap::new()),
        file,
    });
    // Count this download on each server it uses, so they share connections fairly.
    let _hosts = HostsGuard::join(env.hosts.clone(), &job);

    // 4. Run workers; a ticker reports progress and a saver persists it along the way.
    let ticker_stop = CancellationToken::new();
    let ticker = tokio::spawn(ticker(env.clone(), job.clone(), ticker_stop.clone()));
    let job_cancel = cancel.child_token();
    let saver = tokio::spawn(saver(env.clone(), job.clone(), ticker_stop.clone(), job_cancel.clone()));
    let primary_host = host_key(&d.url);
    let mut err: Option<anyhow::Error> = None;
    for _round in 0..8 {
        if job.unfinished() == 0 || job_cancel.is_cancelled() || err.is_some() {
            break;
        }
        let n = if job.resumable {
            job.connections.min(env.hosts.limit(&primary_host, job.connections)).max(1)
        } else {
            1
        };
        job.active.store(n, Ordering::SeqCst);
        let mut set = JoinSet::new();
        for _ in 0..n {
            set.spawn(worker(env.clone(), job.clone(), job_cancel.clone()));
        }
        while let Some(r) = set.join_next().await {
            let e = match r {
                Ok(Ok(())) => continue,
                Ok(Err(e)) => e,
                Err(je) => anyhow!("worker crashed: {je}"),
            };
            if err.is_none() && !cancel.is_cancelled() {
                err = Some(e);
                job_cancel.cancel();
            }
        }
    }
    ticker_stop.cancel();
    let _ = ticker.await;
    let saved = match saver.await? {
        Ok(()) => save_progress(env, &job).await,
        failed => failed,
    };

    if cancel.is_cancelled() {
        return Ok(Outcome::Stopped);
    }
    if let Some(e) = err {
        return Err(e);
    }
    saved?;
    if job.unfinished() > 0 {
        bail!("download stopped before all data arrived");
    }

    // 5. Verify and move into place.
    let written = job.written();
    job.file.sync_all()?;
    drop(job); // closes the file (needed before rename on some platforms)
    let total = d.total.unwrap_or(written);
    let on_disk = std::fs::metadata(&part)?.len();
    if on_disk != total || written != total {
        bail!("size mismatch: expected {total} bytes, got {written}");
    }
    if let Some(expected) = d.sha256.clone() {
        let p = part.clone();
        let actual = tokio::task::spawn_blocking(move || crate::util::sha256_file(&p)).await??;
        if !actual.eq_ignore_ascii_case(&expected) {
            bail!("checksum mismatch (expected {expected}, got {actual})");
        }
    }
    let final_name = naming::free_final_name(&d.dir, &d.file_name);
    std::fs::rename(&part, d.dir.join(&final_name))
        .with_context(|| format!("cannot rename {}", part.display()))?;
    env.store.set_finished(id, &final_name, total)?;
    (env.progress)(Progress { id, done: total, total: Some(total), speed: 0 });
    Ok(Outcome::Completed)
}

/// Record how much of the file is safely on disk. The positions are read first and stored only
/// after the data behind them is synced, so a power loss can leave the database behind the
/// file but never ahead of it.
fn checkpoint(store: &Store, job: &Job, sync: impl FnOnce(&File) -> std::io::Result<()>) -> Result<()> {
    let segs = job.segments();
    if job.resumable {
        sync(&job.file).context("cannot save the download to disk")?;
        let _ = store.save_segments(job.id, &segs);
    }
    let _ = store.set_done_bytes(job.id, segs.iter().map(|s| s.pos - s.start).sum());
    Ok(())
}

/// Run a checkpoint off the async threads: a sync can take seconds on a slow disk.
async fn save_progress(env: &Arc<JobEnv>, job: &Arc<Job>) -> Result<()> {
    let (env, job) = (env.clone(), job.clone());
    tokio::task::spawn_blocking(move || checkpoint(&env.store, &job, File::sync_data)).await?
}

/// Save progress regularly. A failed sync ends the download: the system may have dropped the
/// unsaved data, and a later sync that succeeds would not bring it back.
async fn saver(env: Arc<JobEnv>, job: Arc<Job>, stop: CancellationToken, job_cancel: CancellationToken) -> Result<()> {
    while sleep_or_cancel(env.tuning.persist_every, &stop).await {
        if let Err(e) = save_progress(&env, &job).await {
            job_cancel.cancel();
            return Err(e);
        }
    }
    Ok(())
}

async fn ticker(env: Arc<JobEnv>, job: Arc<Job>, stop: CancellationToken) {
    let mut iv = tokio::time::interval(env.tuning.progress_every);
    let mut last_done = job.written();
    let mut last_t = Instant::now();
    let mut speed = 0f64;
    loop {
        tokio::select! {
            _ = stop.cancelled() => break,
            _ = iv.tick() => {}
        }
        let done = job.written();
        let now = Instant::now();
        let dt = now.duration_since(last_t).as_secs_f64();
        if dt > 0.0 {
            let inst = done.saturating_sub(last_done) as f64 / dt;
            speed = if speed == 0.0 { inst } else { 0.7 * speed + 0.3 * inst };
        }
        last_done = done;
        last_t = now;
        (env.progress)(Progress { id: job.id, done, total: job.total, speed: speed as u64 });
    }
    (env.progress)(Progress { id: job.id, done: job.written(), total: job.total, speed: 0 });
}

/// Wait for a connection slot to `host`. Returns false if cancelled.
async fn open_conn(env: &JobEnv, job: &Job, host: &str, cap: usize, cancel: &CancellationToken) -> bool {
    let mut waiting = false;
    let ok = loop {
        let freed = env.hosts.freed.notified();
        if job.try_open(env, host, cap) {
            break true;
        }
        if !waiting {
            env.hosts.set_waiting(host, 1);
            waiting = true;
        }
        tokio::select! {
            _ = cancel.cancelled() => break false,
            _ = freed => {}
            _ = tokio::time::sleep(Duration::from_millis(500)) => {}
        }
    };
    if waiting {
        env.hosts.set_waiting(host, -1);
    }
    ok
}

async fn worker(env: Arc<JobEnv>, job: Arc<Job>, cancel: CancellationToken) -> Result<()> {
    let mut idx: Option<usize> = None;
    let mut attempt = 0u32;
    let give_back = |idx: Option<usize>| {
        if let Some(i) = idx {
            job.release(i);
        }
    };
    loop {
        if cancel.is_cancelled() {
            give_back(idx);
            return Ok(());
        }
        let Some((mi, url, host)) = job.pick_mirror() else {
            give_back(idx);
            bail!("no working mirror left");
        };
        // Connection first, then work: a waiting worker holds no segment.
        let cap = job.host_cap(&env, &host);
        if !open_conn(&env, &job, &host, cap, &cancel).await {
            give_back(idx);
            return Ok(());
        }
        let i = match idx {
            Some(i) => i,
            None => match job.take_work(env.tuning.min_segment) {
                Some(i) => {
                    attempt = 0;
                    i
                }
                None => {
                    job.close(&env, &host);
                    return Ok(());
                }
            },
        };
        idx = Some(i);
        let before = job.pos(i);
        let r = fetch_segment(&env, &job, i, &url, &host, cap, &cancel).await;
        job.close(&env, &host);
        if job.pos(i) > before {
            attempt = 0; // it was moving; only consecutive failures count
        }
        match r {
            // Finished, or gave the connection up for another download.
            Ok(_) => {
                job.release(i);
                idx = None;
            }
            Err(FetchError::Cancelled) => {
                job.release(i);
                return Ok(());
            }
            Err(FetchError::RateLimited(after)) => {
                let limit = env.hosts.reduce(&host, cap);
                attempt += 1;
                if attempt >= env.tuning.max_attempts * 2 {
                    job.release(i);
                    bail!("server keeps refusing connections (rate limited)");
                }
                let wait = after.unwrap_or_else(|| backoff(&env, attempt));
                if !sleep_or_cancel(wait, &cancel).await {
                    job.release(i);
                    return Ok(());
                }
                if job.shed(limit) {
                    job.release(i);
                    return Ok(());
                }
            }
            Err(e) => {
                let permanent = e.is_permanent();
                job.mirror_failed(&env, mi, permanent);
                if matches!(e, FetchError::Timeout) {
                    // A stalled connection usually means the server wants fewer of them.
                    env.hosts.reduce(&host, cap);
                }
                if !permanent {
                    attempt += 1;
                    if attempt >= env.tuning.max_attempts {
                        job.release(i);
                        bail!("{e}");
                    }
                    if !sleep_or_cancel(backoff(&env, attempt), &cancel).await {
                        job.release(i);
                        return Ok(());
                    }
                }
            }
        }
    }
}

async fn fetch_segment(
    env: &JobEnv,
    job: &Job,
    idx: usize,
    url: &str,
    host: &str,
    cap: usize,
    cancel: &CancellationToken,
) -> Result<bool, FetchError> {
    let (pos, end) = {
        let mut slots = job.slots.lock().unwrap();
        let s = &mut slots[idx];
        if !job.resumable {
            s.seg.pos = s.seg.start; // no ranges: every attempt starts over
        }
        s.claimed = s.seg.pos;
        (s.seg.pos, s.seg.end)
    };
    if pos > end {
        return Ok(true);
    }
    let mut rb = env.client.get(url);
    if job.resumable {
        rb = rb.header(RANGE, format!("bytes={pos}-{end}"));
    }
    let resp = tokio::select! {
        _ = cancel.cancelled() => return Err(FetchError::Cancelled),
        r = rb.send() => r?,
    };
    let status = resp.status().as_u16();
    if status == 429 || status == 503 {
        return Err(FetchError::RateLimited(probe::retry_after(resp.headers())));
    }
    if job.resumable {
        if status == 200 {
            return Err(FetchError::BadRange);
        }
        if status != 206 {
            return Err(FetchError::Http(status));
        }
        match probe::content_range(resp.headers()) {
            Some((start, _, total)) if start == pos && total == job.total => {}
            _ => return Err(FetchError::BadRange),
        }
    } else if !(200..300).contains(&status) {
        return Err(FetchError::Http(status));
    }

    let mut stream = resp.bytes_stream();
    loop {
        let next = tokio::select! {
            _ = cancel.cancelled() => return Err(FetchError::Cancelled),
            r = tokio::time::timeout(env.tuning.chunk_timeout, stream.next()) => r.map_err(|_| FetchError::Timeout)?,
        };
        let bytes = match next {
            None => break,
            Some(Ok(b)) => b,
            Some(Err(e)) => return Err(e.into()),
        };
        tokio::select! {
            _ = cancel.cancelled() => return Err(FetchError::Cancelled),
            _ = env.limiter.acquire(bytes.len()) => {}
        }
        let (off, n, reached_end) = {
            let mut slots = job.slots.lock().unwrap();
            let s = &mut slots[idx];
            let avail = if s.seg.end == u64::MAX {
                bytes.len() as u64
            } else {
                (s.seg.end + 1).saturating_sub(s.claimed).min(bytes.len() as u64)
            };
            let off = s.claimed;
            s.claimed += avail;
            (off, avail as usize, s.seg.end != u64::MAX && s.claimed > s.seg.end)
        };
        if n > 0 {
            write_at(&job.file, &bytes[..n], off).map_err(|e| FetchError::Io(e.to_string()))?;
            job.slots.lock().unwrap()[idx].seg.pos = off + n as u64;
        }
        if reached_end || n < bytes.len() {
            return Ok(true);
        }
        // Hand the connection to another download waiting for this server.
        if job.resumable && env.hosts.should_yield(host, cap, job.mine(host)) {
            return Ok(false);
        }
    }
    let mut slots = job.slots.lock().unwrap();
    let s = &mut slots[idx];
    if s.seg.end == u64::MAX {
        s.finished = true;
        Ok(true)
    } else if s.seg.is_done() {
        Ok(true)
    } else {
        Err(FetchError::Short)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::NewDownload;

    /// A half-finished 100-byte download: the database knows about 10 bytes, the workers have written 40.
    fn half_done() -> (Store, Job) {
        let store = Store::open_in_memory().unwrap();
        let id = store
            .insert_download(&NewDownload {
                urls: vec!["http://example.com/a.bin".into()],
                file_name: None,
                dir: None,
                sha256: None,
                connections: 1,
                category: category_for("a.bin", None),
            })
            .unwrap();
        let mut seg = Segment::new(0, 99);
        seg.pos = 10;
        store.save_segments(id, &[seg]).unwrap();
        store.set_done_bytes(id, 10).unwrap();
        seg.pos = 40;
        let job = Job {
            id,
            resumable: true,
            total: Some(100),
            connections: 1,
            slots: Mutex::new(vec![Slot::new(seg)]),
            mirrors: Mutex::new(Vec::new()),
            rr: AtomicUsize::new(0),
            active: AtomicUsize::new(0),
            host_open: Mutex::new(HashMap::new()),
            file: tempfile::tempfile().unwrap(),
        };
        (store, job)
    }

    fn saved(store: &Store, id: i64) -> (u64, u64) {
        (store.segments(id).unwrap()[0].pos, store.get(id).unwrap().done)
    }

    #[test]
    fn checkpoint_never_claims_unsynced_bytes() {
        let (store, job) = half_done();
        checkpoint(&store, &job, |_| {
            assert_eq!(saved(&store, job.id), (10, 10), "progress stored before the data was synced");
            job.slots.lock().unwrap()[0].seg.pos = 70; // a worker keeps writing during the sync
            Ok(())
        })
        .unwrap();
        assert_eq!(saved(&store, job.id), (40, 40), "bytes written during the sync were counted as safe");
    }

    #[test]
    fn failed_sync_keeps_the_last_checkpoint() {
        let (store, job) = half_done();
        assert!(checkpoint(&store, &job, |_| Err(std::io::Error::other("disk gone"))).is_err());
        assert_eq!(saved(&store, job.id), (10, 10));
    }
}
