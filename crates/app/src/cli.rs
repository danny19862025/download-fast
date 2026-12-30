use anyhow::{anyhow, bail, Context, Result};
use clap::{Args, CommandFactory, Parser, Subcommand};
use serde_json::Value;
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;
use tokio_util::sync::CancellationToken;
use downloadfast_core::ipc::{self, Client, Request};
use downloadfast_core::util::{fmt_bytes, fmt_eta, fmt_speed, parse_size};
use downloadfast_core::*;

#[derive(Parser)]
#[command(name = "downloadfast", version, about = "Download Fast: a fast, polite download manager")]
pub struct Cli {
    #[command(subcommand)]
    pub cmd: Option<Cmd>,
}

#[derive(Subcommand)]
pub enum Cmd {
    /// Download now, in the foreground, with a progress bar
    Get(AddArgs),
    /// Add to the queue of the background service (starts it if needed)
    Add(AddArgs),
    /// Show all downloads
    List {
        #[arg(long)]
        json: bool,
    },
    /// Pause a download by ID, or `all`
    Pause { target: String },
    /// Resume (or retry) a download by ID, or `all`
    Resume { target: String },
    /// Remove a download from the list (its partial file is deleted)
    Remove {
        id: i64,
        /// Also delete the finished file from disk
        #[arg(long)]
        delete_file: bool,
    },
    /// Move a download in the queue, e.g. `move 4 -1` (up) or `move 4 1` (down)
    Move {
        id: i64,
        #[arg(allow_hyphen_values = true)]
        delta: i32,
    },
    /// Show or change settings
    Config(ConfigArgs),
    /// Run the background service without a window
    Daemon,
    /// Stop the running service or window
    Stop,
    /// Open the window (also what plain `downloadfast` does)
    Gui {
        /// Start minimized, as when opened at sign-in
        #[arg(long)]
        minimized: bool,
    },
    /// Connect the browser extension: register Download Fast with Firefox, Chrome, Chromium, Brave and Edge
    SetupBrowser {
        /// Undo the registration
        #[arg(long)]
        remove: bool,
    },
}

#[derive(Args, Clone)]
pub struct AddArgs {
    /// Link(s) to download
    #[arg(required = true)]
    urls: Vec<String>,
    /// Another mirror of the same file (repeatable; only with a single link)
    #[arg(short, long = "mirror")]
    mirrors: Vec<String>,
    /// Expected SHA-256 of the file
    #[arg(long)]
    sha256: Option<String>,
    /// Save into this folder instead of the automatic one
    #[arg(short = 'o', long)]
    dir: Option<PathBuf>,
    /// Connections for this download (1-32)
    #[arg(short = 'c', long, value_parser = clap::value_parser!(u8).range(1..=32))]
    connections: Option<u8>,
    /// Save under this file name
    #[arg(long)]
    name: Option<String>,
}

#[derive(Args)]
pub struct ConfigArgs {
    /// Global speed limit, e.g. 2M or 500K; 0 for unlimited
    #[arg(long)]
    limit: Option<String>,
    /// Downloads running at the same time
    #[arg(long)]
    parallel: Option<usize>,
    /// Default connections per download (1-32)
    #[arg(long, value_parser = clap::value_parser!(u8).range(1..=32))]
    connections: Option<u8>,
    /// Base download folder
    #[arg(long)]
    dir: Option<PathBuf>,
    /// Only download inside this daily window, e.g. 23:00-07:00, or `off`
    #[arg(long)]
    schedule: Option<String>,
    /// Sort into Video/Music/Archives/... folders: on or off
    #[arg(long)]
    sort: Option<String>,
    /// Window theme: dark, light, system (match Windows) or custom (your own colours)
    #[arg(long)]
    theme: Option<String>,
}

impl AddArgs {
    fn requests(&self) -> Result<Vec<AddRequest>> {
        if !self.mirrors.is_empty() && self.urls.len() > 1 {
            bail!("--mirror can only be used with a single link");
        }
        if self.name.is_some() && self.urls.len() > 1 {
            bail!("--name can only be used with a single link");
        }
        let dir = match &self.dir {
            Some(d) => Some(std::path::absolute(d)?),
            None => None,
        };
        let base = AddRequest {
            sha256: self.sha256.clone(),
            dir,
            connections: self.connections,
            file_name: self.name.clone(),
            ..Default::default()
        };
        Ok(if self.urls.len() == 1 {
            let mut urls = self.urls.clone();
            urls.extend(self.mirrors.iter().cloned());
            vec![AddRequest { urls, ..base }]
        } else {
            self.urls.iter().map(|u| AddRequest { urls: vec![u.clone()], ..base.clone() }).collect()
        })
    }
}

/// Either a running Download Fast instance, or the database opened directly.
enum Backend {
    Remote(Client),
    Local(Manager),
}

impl Backend {
    async fn open() -> Result<Backend> {
        if let Some(c) = Client::connect().await {
            return Ok(Backend::Remote(c));
        }
        let store = Store::open(&paths::db_path())?;
        let cfg = Config::load(&store)?;
        Ok(Backend::Local(Manager::new(store, cfg)?))
    }

    async fn call(&self, req: Request) -> Result<Value> {
        match self {
            Backend::Remote(c) => c.request(req).await,
            Backend::Local(m) => ipc::handle(m, req, None, None).await,
        }
    }

    async fn get(&self, id: i64) -> Result<DownloadInfo> {
        Ok(serde_json::from_value(self.call(Request::Get { id }).await?)?)
    }
}

pub async fn run(cli: Cli) -> Result<i32> {
    let Some(cmd) = cli.cmd else {
        Cli::command().print_help()?;
        return Ok(0);
    };
    match cmd {
        Cmd::Get(a) => get(a).await,
        Cmd::Add(a) => {
            let c = ensure_service().await?;
            for req in a.requests()? {
                let v = c.request(Request::Add(req)).await?;
                println!("Added #{}", v["id"]);
            }
            Ok(0)
        }
        Cmd::List { json } => {
            let b = Backend::open().await?;
            let list: Vec<DownloadInfo> = serde_json::from_value(b.call(Request::List).await?)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&list)?);
            } else {
                print_table(&list);
            }
            Ok(0)
        }
        Cmd::Pause { target } => {
            let b = Backend::open().await?;
            b.call(Request::Pause { id: parse_target(&target)? }).await?;
            Ok(0)
        }
        Cmd::Resume { target } => {
            let b = Backend::open().await?;
            b.call(Request::Resume { id: parse_target(&target)? }).await?;
            if matches!(b, Backend::Local(_)) {
                println!("Queued. It will start when Download Fast runs (`downloadfast daemon` or `downloadfast gui`).");
            }
            Ok(0)
        }
        Cmd::Remove { id, delete_file } => {
            Backend::open().await?.call(Request::Remove { id, delete_file }).await?;
            Ok(0)
        }
        Cmd::Move { id, delta } => {
            Backend::open().await?.call(Request::Move { id, delta }).await?;
            Ok(0)
        }
        Cmd::Config(a) => config(a).await,
        Cmd::Daemon => {
            daemon().await?;
            Ok(0)
        }
        Cmd::Stop => {
            match Client::connect().await {
                Some(c) => {
                    c.request(Request::Shutdown).await?;
                    println!("Download Fast stopped.");
                }
                None => println!("Download Fast is not running."),
            }
            Ok(0)
        }
        Cmd::Gui { .. } => unreachable!("the window is started from main"),
        Cmd::SetupBrowser { remove } => {
            let lines = crate::browsers::setup(remove)?;
            if lines.is_empty() {
                println!("Nothing to do.");
            }
            for l in lines {
                println!("{l}");
            }
            if !remove {
                println!("Done. Install the Download Fast extension in your browser, then right-click a link.");
            }
            Ok(0)
        }
    }
}

fn parse_target(t: &str) -> Result<Option<i64>> {
    if t.eq_ignore_ascii_case("all") {
        Ok(None)
    } else {
        Ok(Some(t.trim_start_matches('#').parse().map_err(|_| anyhow!("expected an ID or `all`"))?))
    }
}

fn percent(d: &Download) -> String {
    match d.total {
        Some(0) => "100%".into(),
        Some(t) => format!("{:.1}%", d.done as f64 * 100.0 / t as f64),
        None => "?".into(),
    }
}

fn print_table(list: &[DownloadInfo]) {
    if list.is_empty() {
        println!("No downloads.");
        return;
    }
    println!("{:>4}  {:<8}  {:>6}  {:>10}  {:>12}  NAME", "ID", "STATUS", "DONE", "SIZE", "SPEED");
    for i in list {
        let d = &i.download;
        let size = d.total.map(fmt_bytes).unwrap_or_else(|| "?".into());
        let speed = if i.speed > 0 { fmt_speed(i.speed) } else { String::new() };
        println!(
            "{:>4}  {:<8}  {:>6}  {:>10}  {:>12}  {}",
            d.id,
            d.status.as_str(),
            percent(d),
            size,
            speed,
            d.final_path().display()
        );
        if let Some(e) = &d.error {
            println!("{:>4}  error: {e}", "");
        }
    }
}

fn progress_line(i: &DownloadInfo) -> String {
    let d = &i.download;
    if !d.probed {
        return "Connecting…".into();
    }
    let bar_w = 28usize;
    let (bar, pct) = match d.total {
        Some(t) if t > 0 => {
            let f = (d.done as f64 / t as f64).clamp(0.0, 1.0);
            let n = (f * bar_w as f64).round() as usize;
            (format!("{}{}", "█".repeat(n), "░".repeat(bar_w - n)), format!("{:5.1}%", f * 100.0))
        }
        _ => ("░".repeat(bar_w), "  ?  ".into()),
    };
    let size = match d.total {
        Some(t) => format!("{} / {}", fmt_bytes(d.done), fmt_bytes(t)),
        None => fmt_bytes(d.done),
    };
    let eta = d.total.map(|t| fmt_eta(t.saturating_sub(d.done), i.speed)).unwrap_or_default();
    format!("{bar} {pct}  {size}  {}  ETA {eta}", fmt_speed(i.speed))
}

async fn follow(b: &Backend, id: i64) -> Result<i32> {
    let mut err = std::io::stderr();
    let mut named = false;
    loop {
        let i = b.get(id).await?;
        if !named && i.download.probed {
            eprintln!("Saving to {}", i.download.final_path().display());
            named = true;
        }
        match i.download.status {
            Status::Done => {
                write!(err, "\r\x1b[2K{}\n", progress_line(&i))?;
                eprintln!("Done: {}", i.download.final_path().display());
                return Ok(0);
            }
            Status::Failed => {
                eprintln!("\r\x1b[2KFailed: {}", i.download.error.unwrap_or_default());
                eprintln!("Retry with: downloadfast resume {id}");
                return Ok(1);
            }
            Status::Paused => {
                eprintln!("\r\x1b[2KPaused. Continue with: downloadfast resume {id}");
                return Ok(0);
            }
            _ => {
                write!(err, "\r\x1b[2K{}", progress_line(&i))?;
                err.flush()?;
            }
        }
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {
                b.call(Request::Pause { id: Some(id) }).await?;
                eprintln!("\r\x1b[2KPaused. Continue with: downloadfast resume {id}");
                return Ok(130);
            }
            _ = tokio::time::sleep(Duration::from_millis(300)) => {}
        }
    }
}

async fn get(a: AddArgs) -> Result<i32> {
    let reqs = a.requests()?;
    if reqs.len() != 1 {
        bail!("`get` takes one link; use `add` to queue several");
    }
    let req = reqs.into_iter().next().unwrap();
    if let Some(c) = Client::connect().await {
        let id = c.request(Request::Add(req)).await?["id"].as_i64().unwrap_or_default();
        return follow(&Backend::Remote(c), id).await;
    }
    // No instance running: become one for the duration of this download.
    let (m, server, _shutdown) = start_instance().await?;
    let id = m.add(req)?;
    let backend = Backend::Local(m.clone());
    let code = follow(&backend, id).await;
    m.shutdown().await;
    server.cleanup();
    code
}

async fn start_instance() -> Result<(Manager, ipc::Server, CancellationToken)> {
    let store = Store::open(&paths::db_path())
        .with_context(|| format!("cannot open {}", paths::db_path().display()))?;
    let cfg = Config::load(&store)?;
    let m = Manager::new(store, cfg)?;
    m.start();
    let shutdown = CancellationToken::new();
    let server = ipc::start_server(m.clone(), shutdown.clone(), None).await?;
    Ok((m, server, shutdown))
}

async fn daemon() -> Result<()> {
    if Client::connect().await.is_some() {
        println!("Download Fast is already running.");
        return Ok(());
    }
    let (m, server, shutdown) = start_instance().await?;
    eprintln!("Download Fast {} running. Stop with `downloadfast stop` or Ctrl+C.", VERSION);
    wait_for_stop(&shutdown).await;
    m.shutdown().await;
    server.cleanup();
    Ok(())
}

pub async fn wait_for_stop(token: &CancellationToken) {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        let mut term = signal(SignalKind::terminate()).expect("signal handler");
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = term.recv() => {}
            _ = token.cancelled() => {}
        }
    }
    #[cfg(not(unix))]
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = token.cancelled() => {}
    }
}

/// Connect to the running instance, starting the background service if there is none.
async fn ensure_service() -> Result<Client> {
    if let Some(c) = Client::connect().await {
        return Ok(c);
    }
    crate::spawn::detached(&["daemon"])?;
    for _ in 0..100 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        if let Some(c) = Client::connect().await {
            return Ok(c);
        }
    }
    bail!("could not start the Download Fast service")
}


async fn config(a: ConfigArgs) -> Result<i32> {
    let b = Backend::open().await?;
    let mut cfg: Config = serde_json::from_value(b.call(Request::GetConfig).await?)?;
    let mut changed = false;
    if let Some(l) = &a.limit {
        let v = parse_size(l).ok_or_else(|| anyhow!("cannot read speed limit `{l}` (try 2M or 500K)"))?;
        cfg.speed_limit = (v > 0).then_some(v);
        changed = true;
    }
    if let Some(p) = a.parallel {
        cfg.max_parallel = p;
        changed = true;
    }
    if let Some(c) = a.connections {
        cfg.connections = c;
        changed = true;
    }
    if let Some(d) = &a.dir {
        cfg.base_dir = std::path::absolute(d)?;
        changed = true;
    }
    if let Some(s) = &a.schedule {
        cfg.schedule = if s.eq_ignore_ascii_case("off") {
            None
        } else {
            Some(Schedule::parse(s).ok_or_else(|| anyhow!("schedule must look like 23:00-07:00"))?)
        };
        changed = true;
    }
    if let Some(s) = &a.sort {
        cfg.sort_by_category = matches!(s.to_ascii_lowercase().as_str(), "on" | "yes" | "true" | "1");
        changed = true;
    }
    if let Some(t) = &a.theme {
        if !cfg.set_theme(t) {
            bail!("--theme must be dark, light, system or custom");
        }
        changed = true;
    }
    if changed {
        b.call(Request::SetConfig { config: cfg.clone() }).await?;
    }
    let cfg = cfg.normalized();
    println!("download folder   {}", cfg.base_dir.display());
    println!("sort by type      {}", if cfg.sort_by_category { "on" } else { "off" });
    println!("parallel          {}", cfg.max_parallel);
    println!("connections       {}", cfg.connections);
    println!("speed limit       {}", cfg.speed_limit.map(fmt_speed).unwrap_or_else(|| "unlimited".into()));
    println!("schedule          {}", cfg.schedule.map(|s| s.label()).unwrap_or_else(|| "always".into()));
    println!("theme             {}", cfg.theme());
    Ok(0)
}
