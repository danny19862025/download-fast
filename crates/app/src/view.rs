//! Pure mapping between the engine's data and what the window shows.
//! Kept free of Slint types so it can be tested without a display.

use anyhow::{anyhow, bail, Result};
use std::path::PathBuf;
use downloadfast_core::util::{fmt_bytes, fmt_eta, fmt_speed, parse_size};
use downloadfast_core::{AddRequest, Category, Config, DownloadInfo, Schedule, Status};

/// Status kinds as the UI colours them.
pub const KIND_QUEUED: i32 = 0;
pub const KIND_RUNNING: i32 = 1;
pub const KIND_PAUSED: i32 = 2;
pub const KIND_DONE: i32 = 3;
pub const KIND_FAILED: i32 = 4;

#[derive(Clone, Debug, PartialEq)]
pub struct RowView {
    pub id: i64,
    pub name: String,
    pub size: String,
    /// 0.0..=1.0, or -1.0 when the size is unknown.
    pub progress: f32,
    pub percent: String,
    pub speed: String,
    pub eta: String,
    pub status: String,
    pub kind: i32,
    pub category: String,
    pub error: String,
    pub folder: String,
}

pub fn kind(s: Status) -> i32 {
    match s {
        Status::Queued => KIND_QUEUED,
        Status::Running => KIND_RUNNING,
        Status::Paused => KIND_PAUSED,
        Status::Done => KIND_DONE,
        Status::Failed => KIND_FAILED,
    }
}

pub fn row_view(i: &DownloadInfo) -> RowView {
    let d = &i.download;
    let running = d.status == Status::Running;
    let progress = match d.total {
        Some(0) => 1.0,
        Some(t) => (d.done as f64 / t as f64).clamp(0.0, 1.0) as f32,
        None if d.status == Status::Done => 1.0,
        None => -1.0,
    };
    let size = match d.total {
        Some(t) if d.status == Status::Done => fmt_bytes(t),
        Some(t) => format!("{} / {}", fmt_bytes(d.done), fmt_bytes(t)),
        None if d.done > 0 => fmt_bytes(d.done),
        None => "—".into(),
    };
    let percent = if progress < 0.0 { String::new() } else { format!("{:.0}%", progress * 100.0) };
    let status = match d.status {
        Status::Running if !d.probed => "Connecting",
        Status::Running => "Downloading",
        Status::Queued => "Queued",
        Status::Paused => "Paused",
        Status::Done => "Done",
        Status::Failed => "Failed",
    };
    RowView {
        id: d.id,
        name: d.file_name.clone(),
        size,
        progress,
        percent,
        speed: if running && d.probed { fmt_speed(i.speed) } else { String::new() },
        eta: match d.total {
            Some(t) if running && d.probed => fmt_eta(t.saturating_sub(d.done), i.speed),
            _ => String::new(),
        },
        status: status.into(),
        kind: kind(d.status),
        category: d.category.folder().into(),
        error: d.error.clone().unwrap_or_default(),
        folder: d.dir.display().to_string(),
    }
}

/// Sidebar filters. Category keys are `cat:<name>`.
pub fn matches(filter: &str, i: &DownloadInfo) -> bool {
    let s = i.download.status;
    match filter {
        "all" | "" => true,
        "active" => s == Status::Running,
        "queued" => matches!(s, Status::Queued | Status::Paused),
        "done" => s == Status::Done,
        "failed" => s == Status::Failed,
        f => f.strip_prefix("cat:").is_some_and(|c| i.download.category.as_str() == c),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct NavView {
    pub key: String,
    pub label: String,
    pub count: usize,
    /// Section headings are not clickable.
    pub heading: bool,
}

pub fn nav_items(list: &[DownloadInfo]) -> Vec<NavView> {
    let count = |k: &str| list.iter().filter(|i| matches(k, i)).count();
    let mut v: Vec<NavView> = [("all", "All"), ("active", "Active"), ("queued", "Queued"), ("done", "Done"), ("failed", "Failed")]
        .into_iter()
        .filter(|(k, _)| *k != "failed" || count(k) > 0)
        .map(|(k, l)| NavView { key: k.into(), label: l.into(), count: count(k), heading: false })
        .collect();
    v.push(NavView { key: String::new(), label: "Types".into(), count: 0, heading: true });
    for c in Category::ALL {
        let key = format!("cat:{}", c.as_str());
        v.push(NavView { count: count(&key), key, label: c.folder().into(), heading: false });
    }
    v
}

/// A dark background preset: the background, the panels on it, and its two glows (0xRRGGBB).
pub struct Backdrop {
    pub key: &'static str,
    pub label: &'static str,
    pub bg: u32,
    pub panel: u32,
    pub glow: u32,
    pub glow2: u32,
    /// Black and Ink (the website's look) are flat; the coloured presets glow.
    pub glows: bool,
}

/// The first preset is the default, and stands in for any key no longer offered
/// (such as "space", the starry background of earlier versions).
pub const BACKDROPS: &[Backdrop] = &[
    Backdrop { key: "black", label: "Black", bg: 0x000000, panel: 0x1a1a1a, glow: 0x3a3a3a, glow2: 0x3a3a3a, glows: false },
    Backdrop { key: "ink", label: "Ink", bg: 0x0b0e15, panel: 0x111520, glow: 0x2dd4bf, glow2: 0x2dd4bf, glows: false },
    Backdrop { key: "midnight", label: "Midnight", bg: 0x000000, panel: 0x111114, glow: 0x3b82f6, glow2: 0x64748b, glows: true },
    Backdrop { key: "ocean", label: "Ocean", bg: 0x02161a, panel: 0x0a242a, glow: 0x0ea5e9, glow2: 0x2dd4bf, glows: true },
    Backdrop { key: "plum", label: "Plum", bg: 0x0e0716, panel: 0x1a1026, glow: 0xc026d3, glow2: 0x6366f1, glows: true },
    Backdrop { key: "ember", label: "Ember", bg: 0x140904, panel: 0x22140c, glow: 0xef4444, glow2: 0xf97316, glows: true },
    Backdrop { key: "forest", label: "Forest", bg: 0x04120a, panel: 0x0b2014, glow: 0x22c55e, glow2: 0x14b8a6, glows: true },
];

/// Colours offered for the dock and the window frame.
pub const TINTS: &[(&str, &str, u32)] = &[
    ("teal", "Teal", 0x14b8a6),
    ("sky", "Sky", 0x38bdf8),
    ("violet", "Violet", 0x8b5cf6),
    ("rose", "Rose", 0xf43f5e),
    ("amber", "Amber", 0xf59e0b),
    ("slate", "Slate", 0x64748b),
];

/// One round colour button in Settings.
#[derive(Clone, Debug, PartialEq)]
pub struct SwatchView {
    pub key: String,
    pub label: String,
    pub rgb: u32,
}

fn swatch(key: &str, label: &str, rgb: u32) -> SwatchView {
    SwatchView { key: key.into(), label: label.into(), rgb }
}

pub fn backdrop(key: &str) -> &'static Backdrop {
    BACKDROPS.iter().find(|b| b.key == key).unwrap_or(&BACKDROPS[0])
}

pub fn tint(key: &str) -> Option<u32> {
    TINTS.iter().find(|t| t.0 == key).map(|t| t.2)
}

/// Background swatches show each preset's glow, since the dark bases look alike.
pub fn background_swatches() -> Vec<SwatchView> {
    BACKDROPS.iter().map(|b| swatch(b.key, b.label, b.glow)).collect()
}

pub fn dock_swatches() -> Vec<SwatchView> {
    let mut v = vec![swatch("glass", "Glass", 0x1e293b)];
    v.extend(TINTS.iter().map(|t| swatch(t.0, t.1, t.2)));
    v
}

pub fn frame_swatches() -> Vec<SwatchView> {
    let mut v = vec![swatch("match", "Match", 0x111520)];
    v.extend(TINTS.iter().map(|t| swatch(t.0, t.1, t.2)));
    v.push(swatch("system", "System", 0x3a3a3a));
    v
}

/// The title bar colour: Some(rgb) to paint it, None to leave the system's own.
/// "match" is the window's own background.
pub fn frame_rgb(frame: &str, background: u32) -> Option<u32> {
    match frame {
        "system" => None,
        f => Some(tint(f).unwrap_or(background)),
    }
}

/// Readable text colour on top of `rgb`: near-black on light colours, white on dark ones.
pub fn text_on(rgb: u32) -> u32 {
    let c = |s: u32| ((rgb >> s) & 0xff) as f32 / 255.0;
    let lum = 0.2126 * c(16) + 0.7152 * c(8) + 0.0722 * c(0);
    if lum > 0.5 { 0x0f172a } else { 0xffffff }
}

/// The big title and the numbers at the top of the window.
#[derive(Clone, Debug, PartialEq)]
pub struct Header {
    pub title: String,
    pub downloads: String,
    pub active: String,
    pub speed: String,
    pub done: String,
}

pub fn header(filter: &str, nav: &[NavView], list: &[DownloadInfo]) -> Header {
    let title = match filter {
        "all" | "" => "All downloads".to_string(),
        f => nav.iter().find(|n| n.key == f).map(|n| n.label.clone()).unwrap_or_else(|| "Downloads".into()),
    };
    let running: Vec<_> = list.iter().filter(|i| i.download.status == Status::Running).collect();
    let speed: u64 = running.iter().map(|i| i.speed).sum();
    Header {
        title,
        downloads: list.len().to_string(),
        active: running.len().to_string(),
        speed: if running.is_empty() { "—".into() } else { fmt_speed(speed) },
        done: list.iter().filter(|i| i.download.status == Status::Done).count().to_string(),
    }
}

/// The message shown when the chosen sidebar filter has nothing in it.
pub fn empty_text(filter: &str, list_is_empty: bool) -> String {
    const HINT: &str = "Click Add, or right-click a link in your browser and choose “Save with Download Fast”.";
    let what = match filter {
        "all" | "" => "No downloads yet.".to_string(),
        "active" => "Nothing is downloading right now.".to_string(),
        "queued" => "Nothing is waiting or paused.".to_string(),
        "done" => "No finished downloads yet.".to_string(),
        "failed" => "No failed downloads.".to_string(),
        f => match Category::ALL.iter().find(|c| f.strip_prefix("cat:") == Some(c.as_str())) {
            Some(c) => format!("No downloads in {}.", c.folder()),
            None => "Nothing here.".to_string(),
        },
    };
    if list_is_empty {
        format!("{what}\n{HINT}")
    } else {
        what
    }
}

/// The question in the Remove dialog.
pub fn remove_text(items: &[&DownloadInfo]) -> String {
    let unfinished = items.iter().any(|i| i.download.status != Status::Done);
    match items {
        [one] if unfinished => {
            format!("Remove “{}”? The partly downloaded data will be deleted.", one.download.file_name)
        }
        [one] => format!("Remove “{}” from the list?", one.download.file_name),
        _ if unfinished => {
            format!("Remove {} downloads? Partly downloaded data will be deleted.", items.len())
        }
        _ => format!("Remove {} downloads from the list?", items.len()),
    }
}

/// One line for the bottom of the window.
pub fn status_line(list: &[DownloadInfo], cfg: &Config) -> String {
    let running: Vec<_> = list.iter().filter(|i| i.download.status == Status::Running).collect();
    let speed: u64 = running.iter().map(|i| i.speed).sum();
    let mut parts = vec![if running.is_empty() {
        "Idle".to_string()
    } else {
        format!("{} downloading · {}", running.len(), fmt_speed(speed))
    }];
    let queued = list.iter().filter(|i| i.download.status == Status::Queued).count();
    if queued > 0 {
        parts.push(format!("{queued} queued"));
    }
    if let Some(l) = cfg.speed_limit {
        parts.push(format!("limit {}", fmt_speed(l)));
    }
    if let Some(s) = cfg.schedule {
        let now = chrono::Local::now().time();
        parts.push(if s.contains(now) {
            format!("schedule {} (open)", s.label())
        } else {
            format!("schedule {} (waiting)", s.label())
        });
    }
    parts.join("  ·  ")
}

/// What the Add dialog holds.
#[derive(Clone, Debug, Default)]
pub struct AddForm {
    pub urls: String,
    pub mirrors: bool,
    pub sha256: String,
    pub folder: String,
    pub name: String,
    pub connections: i32,
    pub paused: bool,
}

/// Turn the Add dialog into requests: one per line, or one request with
/// mirrors when "mirrors of one file" is on.
pub fn parse_add(f: &AddForm) -> Result<Vec<AddRequest>> {
    let urls: Vec<String> = f
        .urls
        .split(|c: char| c == '\n' || c == '\r' || c.is_whitespace())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect();
    if urls.is_empty() {
        bail!("Paste at least one link.");
    }
    for u in &urls {
        let ok = url::Url::parse(u).map(|p| matches!(p.scheme(), "http" | "https")).unwrap_or(false);
        if !ok {
            bail!("Not an http(s) link: {u}");
        }
    }
    let sha = f.sha256.trim();
    if !sha.is_empty() && !downloadfast_core::util::is_sha256_hex(sha) {
        bail!("SHA-256 must be 64 hexadecimal characters.");
    }
    let single = f.mirrors || urls.len() == 1;
    if !sha.is_empty() && !single {
        bail!("A SHA-256 applies to one file: add one link, or mark the links as mirrors.");
    }
    let name = f.name.trim();
    if !name.is_empty() && !single {
        bail!("A file name applies to one file: add one link, or mark the links as mirrors.");
    }
    let base = AddRequest {
        urls: vec![],
        sha256: (!sha.is_empty()).then(|| sha.to_string()),
        dir: match f.folder.trim() {
            "" => None,
            d => Some(PathBuf::from(d)),
        },
        connections: Some(f.connections.clamp(1, 32) as u8),
        file_name: (!name.is_empty()).then(|| name.to_string()),
        paused: f.paused,
    };
    Ok(if single {
        vec![AddRequest { urls, ..base }]
    } else {
        urls.into_iter().map(|u| AddRequest { urls: vec![u], ..base.clone() }).collect()
    })
}

/// What the Settings dialog holds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SettingsForm {
    pub folder: String,
    pub sort: bool,
    pub parallel: i32,
    pub connections: i32,
    pub limit: String,
    pub schedule_on: bool,
    pub start: String,
    pub stop: String,
    /// "dark", "light", "system" or "custom".
    pub theme: String,
    pub custom_background: u32,
    pub custom_panel: u32,
    pub custom_accent: u32,
    /// Open Download Fast (minimized) at sign-in. Kept by the system, not in Config.
    pub autostart: bool,
    pub background: String,
    pub dock: String,
    pub frame: String,
    pub clipboard: bool,
}

pub fn settings_form(c: &Config) -> SettingsForm {
    SettingsForm {
        folder: c.base_dir.display().to_string(),
        sort: c.sort_by_category,
        parallel: c.max_parallel as i32,
        connections: c.connections as i32,
        limit: c.speed_limit.map(fmt_limit).unwrap_or_default(),
        schedule_on: c.schedule.is_some(),
        start: c.schedule.map(|s| s.start.format("%H:%M").to_string()).unwrap_or_else(|| "23:00".into()),
        stop: c.schedule.map(|s| s.stop.format("%H:%M").to_string()).unwrap_or_else(|| "07:00".into()),
        theme: c.theme().into(),
        custom_background: c.custom_background,
        custom_panel: c.custom_panel,
        custom_accent: c.custom_accent,
        autostart: false,
        background: backdrop(&c.background).key.into(),
        dock: c.dock_color.clone(),
        frame: c.frame_color.clone(),
        clipboard: c.watch_clipboard,
    }
}

fn fmt_limit(v: u64) -> String {
    const M: u64 = 1024 * 1024;
    if v % M == 0 {
        format!("{}M", v / M)
    } else if v % 1024 == 0 {
        format!("{}K", v / 1024)
    } else {
        v.to_string()
    }
}

pub fn apply_settings(f: &SettingsForm, base: &Config) -> Result<Config> {
    let folder = f.folder.trim();
    if folder.is_empty() {
        bail!("Choose a download folder.");
    }
    let limit = match f.limit.trim() {
        "" => None,
        l => {
            let v = parse_size(l).ok_or_else(|| anyhow!("Speed limit must look like 2M or 500K, or be empty."))?;
            (v > 0).then_some(v)
        }
    };
    let schedule = if f.schedule_on {
        Some(
            Schedule::parse(&format!("{}-{}", f.start.trim(), f.stop.trim()))
                .ok_or_else(|| anyhow!("Schedule times must look like 23:00 and 07:00."))?,
        )
    } else {
        None
    };
    let mut themed = base.clone();
    if !themed.set_theme(&f.theme) {
        bail!("Choose Dark, Light, Match Windows or My own.");
    }
    Ok(Config {
        max_parallel: f.parallel.clamp(1, 16) as usize,
        connections: f.connections.clamp(1, 32) as u8,
        speed_limit: limit,
        base_dir: PathBuf::from(folder),
        sort_by_category: f.sort,
        schedule,
        dark_mode: themed.dark_mode,
        follow_system_theme: themed.follow_system_theme,
        custom_theme: themed.custom_theme,
        custom_background: f.custom_background,
        custom_panel: f.custom_panel,
        custom_accent: f.custom_accent,
        background: f.background.clone(),
        dock_color: f.dock.clone(),
        frame_color: f.frame.clone(),
        watch_clipboard: f.clipboard,
        ..base.clone()
    }
    .normalized())
}

/// File links in copied text, for the clipboard catcher. Only text made of nothing
/// but links counts (a copied paragraph that mentions a link does not), and only
/// links whose name looks like a file worth downloading: not web pages or images.
pub fn clipboard_links(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if lines.is_empty() || lines.len() > 50 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for line in lines {
        let Ok(u) = url::Url::parse(line) else { return Vec::new() };
        if !matches!(u.scheme(), "http" | "https") || line.contains(char::is_whitespace) {
            return Vec::new();
        }
        let name = u.path_segments().and_then(|mut s| s.next_back()).unwrap_or("");
        let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
        let wanted = !matches!(ext.as_str(), "txt" | "md" | "csv")
            && !matches!(downloadfast_core::category::category_for(name, None), Category::Other | Category::Images);
        if wanted && !out.iter().any(|o| o == line) {
            out.push(line.to_string());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use downloadfast_core::Download;

    fn info(status: Status, done: u64, total: Option<u64>, speed: u64) -> DownloadInfo {
        DownloadInfo {
            download: Download {
                id: 7,
                url: "https://example.com/film.mkv".into(),
                file_name: "film.mkv".into(),
                dir: PathBuf::from("/home/me/Downloads/Video"),
                auto_dir: true,
                total,
                done,
                status,
                error: None,
                sha256: None,
                connections: 8,
                category: Category::Video,
                created_at: 0,
                etag: None,
                resumable: true,
                probed: true,
                custom_name: false,
            },
            speed,
        }
    }

    #[test]
    fn view_model_formats_rows() {
        let r = row_view(&info(Status::Running, 512 * 1024 * 1024, Some(1024 * 1024 * 1024), 4 * 1024 * 1024));
        assert_eq!(r.id, 7);
        assert_eq!(r.name, "film.mkv");
        assert_eq!(r.size, "512.0 MiB / 1.0 GiB");
        assert!((r.progress - 0.5).abs() < 1e-6);
        assert_eq!(r.percent, "50%");
        assert_eq!(r.speed, "4.0 MiB/s");
        assert_eq!(r.eta, "2:08");
        assert_eq!(r.status, "Downloading");
        assert_eq!(r.kind, KIND_RUNNING);
        assert_eq!(r.category, "Video");

        let r = row_view(&info(Status::Done, 1024, Some(1024), 0));
        assert_eq!((r.size.as_str(), r.percent.as_str(), r.speed.as_str(), r.eta.as_str()), ("1.0 KiB", "100%", "", ""));
        assert_eq!(r.kind, KIND_DONE);

        let r = row_view(&info(Status::Running, 300, None, 100));
        assert_eq!(r.progress, -1.0);
        assert_eq!((r.size.as_str(), r.percent.as_str(), r.eta.as_str()), ("300 B", "", ""));

        let mut i = info(Status::Running, 0, None, 0);
        i.download.probed = false;
        assert_eq!(row_view(&i).status, "Connecting");

        let mut i = info(Status::Failed, 10, Some(100), 0);
        i.download.error = Some("HTTP 404".into());
        let r = row_view(&i);
        assert_eq!((r.status.as_str(), r.error.as_str(), r.kind), ("Failed", "HTTP 404", KIND_FAILED));
    }

    #[test]
    fn filters_and_sidebar_counts() {
        let list = vec![
            info(Status::Running, 0, Some(10), 0),
            info(Status::Queued, 0, Some(10), 0),
            info(Status::Paused, 0, Some(10), 0),
            info(Status::Done, 10, Some(10), 0),
        ];
        assert!(matches("cat:video", &list[0]) && !matches("cat:music", &list[0]));
        let nav = nav_items(&list);
        let get = |k: &str| nav.iter().find(|n| n.key == k).map(|n| n.count);
        assert_eq!(get("all"), Some(4));
        assert_eq!(get("active"), Some(1));
        assert_eq!(get("queued"), Some(2));
        assert_eq!(get("done"), Some(1));
        assert_eq!(get("failed"), None, "Failed is hidden when empty");
        assert_eq!(get("cat:video"), Some(4));
        assert!(nav.iter().any(|n| n.heading && n.label == "Types"));
    }

    #[test]
    fn remove_dialog_says_what_goes() {
        let done = info(Status::Done, 10, Some(10), 0);
        let half = info(Status::Paused, 5, Some(10), 0);
        assert_eq!(remove_text(&[&done]), "Remove “film.mkv” from the list?");
        assert_eq!(remove_text(&[&half]), "Remove “film.mkv”? The partly downloaded data will be deleted.");
        assert_eq!(remove_text(&[&done, &done]), "Remove 2 downloads from the list?");
        assert_eq!(remove_text(&[&done, &half]), "Remove 2 downloads? Partly downloaded data will be deleted.");
    }

    #[test]
    fn add_form_splits_links_or_mirrors() {
        let mut f = AddForm { urls: "https://a.example/x.iso\n\nhttps://b.example/y.zip ".into(), connections: 8, ..Default::default() };
        let r = parse_add(&f).unwrap();
        assert_eq!(r.len(), 2);
        assert_eq!(r[1].urls, vec!["https://b.example/y.zip"]);

        f.mirrors = true;
        f.sha256 = "A".repeat(64);
        let r = parse_add(&f).unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].urls.len(), 2);
        assert_eq!(r[0].connections, Some(8));

        f.mirrors = false;
        assert!(parse_add(&f).is_err(), "a checksum cannot apply to two different files");
        assert!(parse_add(&AddForm { urls: "ftp://x/y".into(), ..Default::default() }).is_err());
        assert!(parse_add(&AddForm { urls: "  ".into(), ..Default::default() }).is_err());
        let one = AddForm { urls: "https://a.example/x".into(), sha256: "xyz".into(), connections: 99, ..Default::default() };
        assert!(parse_add(&one).is_err());
        let one = AddForm { sha256: String::new(), ..one };
        assert_eq!(parse_add(&one).unwrap()[0].connections, Some(32));
    }

    #[test]
    fn settings_round_trip() {
        let mut c = Config::default();
        c.speed_limit = Some(2 * 1024 * 1024);
        c.schedule = Schedule::parse("23:00-07:00");
        let f = settings_form(&c);
        assert_eq!(f.limit, "2M");
        assert_eq!((f.start.as_str(), f.stop.as_str()), ("23:00", "07:00"));
        assert_eq!(apply_settings(&f, &c).unwrap(), c.clone().normalized());

        let bad = SettingsForm { limit: "fast".into(), ..f.clone() };
        assert!(apply_settings(&bad, &c).is_err());
        let bad = SettingsForm { start: "25:00".into(), ..f.clone() };
        assert!(apply_settings(&bad, &c).is_err());
        let off = SettingsForm { schedule_on: false, limit: String::new(), ..f.clone() };
        let c2 = apply_settings(&off, &c).unwrap();
        assert_eq!((c2.schedule, c2.speed_limit), (None, None));

        assert_eq!(f.theme, "dark");
        let light = apply_settings(&SettingsForm { theme: "light".into(), ..f.clone() }, &c).unwrap();
        assert_eq!(light.theme(), "light");
        let system = apply_settings(&SettingsForm { theme: "system".into(), ..f.clone() }, &c).unwrap();
        assert_eq!(system.theme(), "system");
        let own = SettingsForm { theme: "custom".into(), custom_background: 0x102030, custom_panel: 0x203040, custom_accent: 0xffcc00, ..f.clone() };
        let own = apply_settings(&own, &c).unwrap();
        assert_eq!((own.theme(), own.custom_background, own.custom_panel, own.custom_accent), ("custom", 0x102030, 0x203040, 0xffcc00));
        assert_eq!(apply_settings(&settings_form(&own), &c).unwrap(), own);
        assert!(apply_settings(&SettingsForm { theme: "".into(), ..f }, &c).is_err());
    }

    #[test]
    fn each_filter_explains_an_empty_list() {
        assert_eq!(empty_text("active", false), "Nothing is downloading right now.");
        assert_eq!(empty_text("queued", false), "Nothing is waiting or paused.");
        assert_eq!(empty_text("done", false), "No finished downloads yet.");
        assert_eq!(empty_text("failed", false), "No failed downloads.");
        assert_eq!(empty_text("cat:programs", false), "No downloads in Programs.");
        assert_eq!(empty_text("cat:nonsense", false), "Nothing here.");
        assert!(empty_text("all", true).starts_with("No downloads yet.\nClick Add"));
        assert!(empty_text("cat:video", true).starts_with("No downloads in Video.\nClick Add"));
    }

    #[test]
    fn header_titles_follow_the_filter() {
        let nav = nav_items(&[]);
        let h = header("all", &nav, &[]);
        assert_eq!((h.title.as_str(), h.downloads.as_str(), h.active.as_str(), h.speed.as_str(), h.done.as_str()), ("All downloads", "0", "0", "—", "0"));
        assert_eq!(header("cat:music", &nav, &[]).title, "Music");
        assert_eq!(header("queued", &nav, &[]).title, "Queued");
        assert_eq!(header("failed", &nav, &[]).title, "Downloads"); // hidden when empty
    }

    #[test]
    fn colour_presets() {
        assert_eq!(backdrop("plum").bg, 0x0e0716);
        assert_eq!(backdrop("nonsense").key, "black");
        // Earlier versions saved "space"; it now opens as the default.
        assert_eq!(backdrop("space").key, "black");
        assert_eq!(Config::default().background, BACKDROPS[0].key);
        assert!(!backdrop("ink").glows && backdrop("ocean").glows);
        assert_eq!(frame_rgb("match", 0x02161a), Some(0x02161a));
        assert_eq!(frame_rgb("violet", 0x0b0e15), Some(0x8b5cf6));
        assert_eq!(frame_rgb("system", 0x0b0e15), None);
        assert_eq!(frame_rgb("unknown", 0x0b0e15), Some(0x0b0e15));
        assert_eq!(text_on(0x060a12), 0xffffff);
        assert_eq!(text_on(0xeef2f7), 0x0f172a);
        assert_eq!(text_on(0xf59e0b), 0x0f172a);
        assert_eq!(dock_swatches()[0].key, "glass");
        assert_eq!(frame_swatches().last().unwrap().key, "system");
        assert_eq!(background_swatches().len(), BACKDROPS.len());
        // Every preset key round-trips through the saved settings.
        let c = Config { background: "forest".into(), dock_color: "rose".into(), frame_color: "teal".into(), ..Config::default() };
        let f = settings_form(&c);
        assert_eq!((f.background.as_str(), f.dock.as_str(), f.frame.as_str()), ("forest", "rose", "teal"));
        let back = apply_settings(&f, &Config::default()).unwrap();
        assert_eq!((back.background, back.dock_color, back.frame_color), (c.background, c.dock_color, c.frame_color));
    }
}

#[cfg(test)]
mod clipboard_tests {
    use super::clipboard_links;

    #[test]
    fn copied_file_links_are_caught() {
        assert_eq!(clipboard_links("https://example.com/files/setup.exe"), vec!["https://example.com/files/setup.exe"]);
        assert_eq!(
            clipboard_links(" https://a.org/x.iso?mirror=1 \r\nhttp://b.org/y.mkv\n\nhttps://a.org/x.iso?mirror=1\n"),
            vec!["https://a.org/x.iso?mirror=1", "http://b.org/y.mkv"]
        );
        assert_eq!(clipboard_links("https://example.com/Report.PDF#page=2"), vec!["https://example.com/Report.PDF#page=2"]);
    }

    #[test]
    fn pages_pictures_and_prose_are_left_alone() {
        assert!(clipboard_links("https://example.com/").is_empty());
        assert!(clipboard_links("https://example.com/watch?v=abc").is_empty());
        assert!(clipboard_links("https://example.com/index.html").is_empty());
        assert!(clipboard_links("https://example.com/cat.jpg").is_empty());
        assert!(clipboard_links("https://example.com/README.md").is_empty());
        assert!(clipboard_links("get it at https://example.com/a.zip today").is_empty());
        assert!(clipboard_links("https://example.com/a.zip\nand some notes").is_empty());
        assert!(clipboard_links("ftp://example.com/a.zip").is_empty());
        assert!(clipboard_links(r"C:\Users\me\a.zip").is_empty());
        assert!(clipboard_links("").is_empty());
    }
}
