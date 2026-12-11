//! Queue, scheduler and lifecycle of downloads. Cheap to clone.

use crate::category::category_for;
use crate::config::Config;
use crate::engine::{self, HostLimits, JobEnv, Outcome, Progress, Tuning};
use crate::limiter::Limiter;
use crate::model::{Download, NewDownload, Status};
use crate::store::Store;
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;
use tokio::sync::{broadcast, Notify};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AddRequest {
    pub urls: Vec<String>,
    #[serde(default)]
    pub sha256: Option<String>,
    #[serde(default)]
    pub dir: Option<PathBuf>,
    #[serde(default)]
    pub connections: Option<u8>,
    #[serde(default)]
    pub file_name: Option<String>,
    /// Add in the paused state instead of queueing.
    #[serde(default)]
    pub paused: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DownloadInfo {
    #[serde(flatten)]
    pub download: Download,
    pub speed: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Event {
    Progress(Progress),
    Changed { id: i64 },
    Removed { id: i64 },
    Config,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StopReason {
    Pause,
    Requeue,
    Remove,
}

struct Running {
    cancel: CancellationToken,
    reason: Arc<Mutex<StopReason>>,
    handle: Option<JoinHandle<()>>,
}

struct Inner {
    store: Store,
    config: RwLock<Config>,
    tuning: Tuning,
    client: reqwest::Client,
    limiter: Arc<Limiter>,
    hosts: Arc<HostLimits>,
    events: broadcast::Sender<Event>,
    running: Mutex<HashMap<i64, Running>>,
    live: Mutex<HashMap<i64, Progress>>,
    wake: Notify,
    shutdown: CancellationToken,
}

#[derive(Clone)]
pub struct Manager {
    inner: Arc<Inner>,
}

impl Manager {
    pub fn new(store: Store, config: Config) -> Result<Manager> {
        Self::with_tuning(store, config, Tuning::default())
    }

    pub fn with_tuning(store: Store, config: Config, tuning: Tuning) -> Result<Manager> {
        store.requeue_running()?;
        let config = config.normalized();
        let (events, _) = broadcast::channel(1024);
        Ok(Manager {
            inner: Arc::new(Inner {
                limiter: Arc::new(Limiter::new(config.speed_limit)),
                config: RwLock::new(config),
                store,
                tuning,
                client: engine::build_client(),
                hosts: Arc::new(HostLimits::default()),
                events,
                running: Mutex::new(HashMap::new()),
                live: Mutex::new(HashMap::new()),
                wake: Notify::new(),
                shutdown: CancellationToken::new(),
            }),
        })
    }

    /// Start the queue loop. Without it the manager only edits the database.
    pub fn start(&self) {
        let m = self.clone();
        tokio::spawn(async move {
            loop {
                m.pump();
                tokio::select! {
                    _ = m.inner.wake.notified() => {}
                    _ = tokio::time::sleep(Duration::from_secs(15)) => {}
                    _ = m.inner.shutdown.cancelled() => break,
                }
            }
        });
    }

    pub fn store(&self) -> &Store {
        &self.inner.store
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.inner.events.subscribe()
    }

    fn emit(&self, e: Event) {
        let _ = self.inner.events.send(e);
    }

    pub fn config(&self) -> Config {
        self.inner.config.read().unwrap().clone()
    }

    pub fn set_config(&self, config: Config) -> Result<()> {
        let config = config.normalized();
        config.save(&self.inner.store)?;
        self.inner.limiter.set_rate(config.speed_limit);
        *self.inner.config.write().unwrap() = config;
        self.emit(Event::Config);
        self.inner.wake.notify_one();
        Ok(())
    }

    pub fn host_limit(&self, host: &str) -> Option<usize> {
        self.inner.hosts.get(host)
    }

    pub fn add(&self, req: AddRequest) -> Result<i64> {
        let mut urls = Vec::new();
        for u in req.urls.iter().map(|u| u.trim()).filter(|u| !u.is_empty()) {
            let parsed = url::Url::parse(u).map_err(|e| anyhow::anyhow!("invalid URL {u}: {e}"))?;
            if !matches!(parsed.scheme(), "http" | "https") {
                bail!("only http and https links are supported: {u}");
            }
            if !urls.contains(&parsed.to_string()) {
                urls.push(parsed.to_string());
            }
        }
        if urls.is_empty() {
            bail!("no URL given");
        }
        let sha256 = match req.sha256.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(s) if crate::util::is_sha256_hex(s) => Some(s.to_ascii_lowercase()),
            Some(_) => bail!("SHA-256 must be 64 hexadecimal characters"),
            None => None,
        };
        let cfg = self.config();
        let name = req.file_name.as_deref().map(crate::naming::sanitize);
        let guess = name.clone().unwrap_or_else(|| crate::naming::filename_from(&urls[0], None));
        let id = self.inner.store.insert_download(&NewDownload {
            urls,
            file_name: name,
            dir: req.dir.clone(),
            sha256,
            connections: req.connections.unwrap_or(cfg.connections).clamp(1, crate::MAX_CONNECTIONS),
            category: category_for(&guess, None),
        })?;
        if req.paused {
            self.inner.store.set_status(id, Status::Paused, None)?;
        }
        self.emit(Event::Changed { id });
        self.inner.wake.notify_one();
        Ok(id)
    }

    pub fn get(&self, id: i64) -> Result<DownloadInfo> {
        let d = self.inner.store.get(id)?;
        Ok(self.with_live(d))
    }

    fn with_live(&self, mut d: Download) -> DownloadInfo {
        let live = self.inner.live.lock().unwrap();
        let speed = match live.get(&d.id) {
            Some(p) if d.status == Status::Running => {
                d.done = p.done;
                p.speed
            }
            _ => 0,
        };
        DownloadInfo { download: d, speed }
    }

    pub fn list(&self) -> Result<Vec<DownloadInfo>> {
        Ok(self.inner.store.list()?.into_iter().map(|d| self.with_live(d)).collect())
    }

    fn stop(&self, id: i64, reason: StopReason) -> Option<JoinHandle<()>> {
        let mut running = self.inner.running.lock().unwrap();
        let r = running.get_mut(&id)?;
        *r.reason.lock().unwrap() = reason;
        r.cancel.cancel();
        r.handle.take()
    }

    pub async fn pause(&self, id: i64) -> Result<()> {
        let d = self.inner.store.get(id)?;
        match d.status {
            Status::Running => {
                if let Some(h) = self.stop(id, StopReason::Pause) {
                    let _ = h.await;
                }
            }
            Status::Queued => {
                self.inner.store.set_status(id, Status::Paused, None)?;
                self.emit(Event::Changed { id });
            }
            _ => {}
        }
        Ok(())
    }

    pub async fn resume(&self, id: i64) -> Result<()> {
        let d = self.inner.store.get(id)?;
        if matches!(d.status, Status::Paused | Status::Failed) {
            if d.status == Status::Failed {
                self.inner.store.reset_mirrors(id)?;
            }
            self.inner.store.set_status(id, Status::Queued, None)?;
            self.emit(Event::Changed { id });
            self.inner.wake.notify_one();
        }
        Ok(())
    }

    pub async fn pause_all(&self) -> Result<()> {
        for d in self.inner.store.list()? {
            if matches!(d.status, Status::Running | Status::Queued) {
                self.pause(d.id).await?;
            }
        }
        Ok(())
    }

    pub async fn resume_all(&self) -> Result<()> {
        for d in self.inner.store.list()? {
            if matches!(d.status, Status::Paused | Status::Failed) {
                self.resume(d.id).await?;
            }
        }
        Ok(())
    }

    /// Remove from the list. The partial file is always deleted; the finished file only
    /// when `delete_file` is set.
    pub async fn remove(&self, id: i64, delete_file: bool) -> Result<()> {
        if let Some(h) = self.stop(id, StopReason::Remove) {
            let _ = h.await;
        }
        let d = self.inner.store.get(id)?;
        self.inner.store.delete(id)?;
        self.inner.live.lock().unwrap().remove(&id);
        if d.probed {
            let _ = std::fs::remove_file(d.part_path());
            if delete_file && d.status == Status::Done {
                let _ = std::fs::remove_file(d.final_path());
            }
        }
        self.emit(Event::Removed { id });
        self.inner.wake.notify_one();
        Ok(())
    }

    pub fn move_in_queue(&self, id: i64, delta: i32) -> Result<()> {
        self.inner.store.move_in_queue(id, delta)?;
        self.emit(Event::Changed { id });
        Ok(())
    }

    /// Stop everything, leaving running downloads queued so they continue next start.
    pub async fn shutdown(&self) {
        self.inner.shutdown.cancel();
        let ids: Vec<i64> = self.inner.running.lock().unwrap().keys().copied().collect();
        for id in ids {
            if let Some(h) = self.stop(id, StopReason::Requeue) {
                let _ = h.await;
            }
        }
    }

    fn in_window(cfg: &Config) -> bool {
        cfg.schedule.map_or(true, |s| s.contains(chrono::Local::now().time()))
    }

    fn pump(&self) {
        if self.inner.shutdown.is_cancelled() {
            return;
        }
        let cfg = self.config();
        if !Self::in_window(&cfg) {
            let ids: Vec<i64> = self.inner.running.lock().unwrap().keys().copied().collect();
            for id in ids {
                self.stop(id, StopReason::Requeue);
            }
            return;
        }
        let Ok(list) = self.inner.store.list() else { return };
        let mut running = self.inner.running.lock().unwrap();
        for d in list {
            if running.len() >= cfg.max_parallel {
                break;
            }
            if d.status != Status::Queued || running.contains_key(&d.id) {
                continue;
            }
            if self.inner.store.set_status(d.id, Status::Running, None).is_err() {
                continue;
            }
            let cancel = CancellationToken::new();
            let reason = Arc::new(Mutex::new(StopReason::Pause));
            let handle = tokio::spawn(self.clone().run(d.id, cancel.clone(), reason.clone()));
            running.insert(d.id, Running { cancel, reason, handle: Some(handle) });
            self.emit(Event::Changed { id: d.id });
        }
    }

    fn job_env(&self) -> Arc<JobEnv> {
        let me = Arc::downgrade(&self.inner);
        Arc::new(JobEnv {
            client: self.inner.client.clone(),
            store: self.inner.store.clone(),
            limiter: self.inner.limiter.clone(),
            hosts: self.inner.hosts.clone(),
            tuning: self.inner.tuning.clone(),
            config: self.config(),
            progress: Arc::new(move |p: Progress| {
                if let Some(inner) = me.upgrade() {
                    inner.live.lock().unwrap().insert(p.id, p);
                    let _ = inner.events.send(Event::Progress(p));
                }
            }),
        })
    }

    async fn run(self, id: i64, cancel: CancellationToken, reason: Arc<Mutex<StopReason>>) {
        let res = engine::run_job(self.job_env(), id, cancel.clone()).await;
        let why = *reason.lock().unwrap();
        let store = &self.inner.store;
        let stopped = matches!(res, Ok(Outcome::Stopped)) || cancel.is_cancelled();
        let result = match res {
            Ok(Outcome::Completed) => store.set_status(id, Status::Done, None),
            _ if stopped => match why {
                StopReason::Pause => store.set_status(id, Status::Paused, None),
                StopReason::Requeue => store.set_status(id, Status::Queued, None),
                StopReason::Remove => Ok(()),
            },
            Err(e) => store.set_status(id, Status::Failed, Some(&format!("{e:#}"))),
            Ok(Outcome::Stopped) => Ok(()),
        };
        let _ = result;
        if let Some(p) = self.inner.live.lock().unwrap().get_mut(&id) {
            p.speed = 0;
        }
        self.inner.running.lock().unwrap().remove(&id);
        self.emit(Event::Changed { id });
        self.inner.wake.notify_one();
    }
}
