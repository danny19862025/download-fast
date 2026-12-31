//! The window. It hosts the download manager and the control port, so the
//! command line and the browser extension talk to it while it is open.

use crate::view::{self, AddForm, SettingsForm};
use crate::{appearance, autostart, palette};
use anyhow::{Context, Result};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::collections::HashSet;
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::broadcast::error::RecvError;
use tokio_util::sync::CancellationToken;
use downloadfast_core::ipc::{self, Client, Request, ShowHook};
use downloadfast_core::*;

slint::include_modules!();

struct State {
    rows: Rc<VecModel<Row>>,
    nav: Rc<VecModel<NavItem>>,
    list: Vec<DownloadInfo>,
    checked: HashSet<i64>,
    /// What the open Remove dialog is about.
    removing: Vec<i64>,
}

fn to_row(r: view::RowView, checked: bool) -> Row {
    Row {
        id: r.id as i32,
        name: r.name.into(),
        size: r.size.into(),
        progress: r.progress,
        percent: r.percent.into(),
        speed: r.speed.into(),
        eta: r.eta.into(),
        status: r.status.into(),
        kind: r.kind,
        category: r.category.into(),
        error: r.error.into(),
        folder: r.folder.into(),
        checked,
    }
}

/// Replace a model's contents, touching only rows that changed so the
/// list keeps its scroll position.
fn sync<T: Clone + PartialEq + 'static>(model: &VecModel<T>, new: Vec<T>) {
    if model.row_count() != new.len() {
        model.set_vec(new);
        return;
    }
    for (i, v) in new.into_iter().enumerate() {
        if model.row_data(i).as_ref() != Some(&v) {
            model.set_row_data(i, v);
        }
    }
}

fn refresh(app: &AppWindow, m: &Manager, st: &mut State) {
    let list = match m.list() {
        Ok(l) => l,
        Err(e) => {
            app.set_notice(format!("Cannot read the download list: {e:#}").into());
            return;
        }
    };
    let cfg = m.config();
    // While Settings is open it shows a preview; leave that alone.
    if !app.get_settings_open() {
        apply_colors(app, &cfg);
    }

    let filter = app.get_filter().to_string();
    let nav_view = view::nav_items(&list);
    let at = |pred: &dyn Fn(&view::NavView) -> bool| nav_view.iter().position(pred).map_or(-1, |i| i as i32);
    app.set_nav_index(at(&|n| !n.heading && n.key == filter));
    app.set_nav_heading_index(at(&|n| n.heading));
    let h = view::header(&filter, &nav_view, &list);
    app.set_title_text(h.title.into());
    app.set_stat_downloads(h.downloads.into());
    app.set_stat_active(h.active.into());
    app.set_stat_speed(h.speed.into());
    app.set_stat_done(h.done.into());
    let nav = nav_view
        .into_iter()
        .map(|n| NavItem { key: n.key.into(), label: n.label.into(), count: n.count as i32, heading: n.heading })
        .collect();
    sync(&st.nav, nav);

    let shown: Vec<&DownloadInfo> = list.iter().filter(|i| view::matches(&filter, i)).collect();
    // Forget ticks on rows the filter hides, so nothing out of sight gets removed.
    st.checked = shown.iter().map(|i| i.download.id).filter(|id| st.checked.contains(id)).collect();
    app.set_checked_count(st.checked.len() as i32);
    sync(&st.rows, shown.iter().map(|i| to_row(view::row_view(i), st.checked.contains(&i.download.id))).collect());

    let sel = app.get_selected_id() as i64;
    match shown.iter().find(|i| i.download.id == sel) {
        Some(i) => app.set_selected_kind(view::kind(i.download.status)),
        None => {
            app.set_selected_id(-1);
            app.set_selected_kind(-1);
        }
    }
    app.set_empty_text(view::empty_text(&filter, list.is_empty()).into());
    app.set_status_text(view::status_line(&list, &cfg).into());
    st.list = list;
}

fn open_path(p: &Path) {
    #[cfg(windows)]
    let cmd = "explorer";
    #[cfg(target_os = "macos")]
    let cmd = "open";
    #[cfg(all(unix, not(target_os = "macos")))]
    let cmd = "xdg-open";
    let _ = std::process::Command::new(cmd).arg(p).spawn();
}

/// "Check for updates" and "Download and install" in Settings, About.
fn wire_updates(app: &AppWindow) {
    use crate::updates;
    let latest: Arc<std::sync::Mutex<Option<updates::Release>>> = Default::default();
    {
        let (weak, latest) = (app.as_weak(), latest.clone());
        app.on_check_updates(move || {
            let app = weak.unwrap();
            app.set_update_busy(true);
            app.set_update_problem(false);
            app.set_update_action("".into());
            app.set_update_progress(-1.0);
            app.set_update_status("Checking GitHub for the latest release…".into());
            let (weak, latest) = (weak.clone(), latest.clone());
            tokio::spawn(async move {
                let result = updates::check().await;
                let _ = weak.upgrade_in_event_loop(move |app| {
                    app.set_update_busy(false);
                    match result {
                        Ok(r) => {
                            let current = updates::current_version();
                            let mut status = updates::summary(&r, current);
                            if r.version > current {
                                let install = r.can_install() && updates::is_installed_copy();
                                app.set_update_action(
                                    if install { format!("Download and install {}", updates::show(r.version)) } else { "Open download page".into() }.into(),
                                );
                                if !install && cfg!(windows) && r.can_install() {
                                    status += " This is a portable copy, so get the new zip from the download page.";
                                }
                            }
                            app.set_update_status(status.into());
                            *latest.lock().unwrap() = Some(r);
                        }
                        Err(e) => {
                            app.set_update_problem(true);
                            app.set_update_status(e.into());
                        }
                    }
                });
            });
        });
    }
    {
        let (weak, latest) = (app.as_weak(), latest);
        app.on_update_act(move || {
            let Some(r) = latest.lock().unwrap().clone() else { return };
            if !(r.can_install() && updates::is_installed_copy()) {
                open_url(&r.page_url);
                return;
            }
            let app = weak.unwrap();
            app.set_update_busy(true);
            app.set_update_problem(false);
            app.set_update_progress(0.0);
            app.set_update_status(format!("Downloading Download Fast {}…", updates::show(r.version)).into());
            let weak = weak.clone();
            tokio::spawn(async move {
                let dir = std::env::temp_dir().join("DownloadFast-update");
                let w = weak.clone();
                let result = updates::download_verified(&r, &dir, move |p| {
                    let _ = w.upgrade_in_event_loop(move |app| app.set_update_progress(p));
                })
                .await
                .and_then(|path| updates::run_installer(&path));
                let _ = weak.upgrade_in_event_loop(move |app| match result {
                    Ok(()) => app.set_update_status(
                        "Checksum verified. Download Fast will close, update and reopen in a few seconds. Downloads in progress pick up where they left off.".into(),
                    ),
                    Err(e) => {
                        app.set_update_busy(false);
                        app.set_update_progress(-1.0);
                        app.set_update_problem(true);
                        app.set_update_status(format!("The update didn't finish: {e}. You can download it from Releases instead.").into());
                    }
                });
            });
        });
    }
}

/// Open a web page in the default browser.
fn open_url(url: &str) {
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer").arg(url).spawn();
    #[cfg(not(windows))]
    open_path(Path::new(url));
}

/// The unpacked Chrome extension that ships with the program, if it is there.
fn chrome_extension_dir() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let mut candidates = vec![exe.parent()?.join("extension").join("chrome")];
    if cfg!(unix) {
        candidates.push("/usr/share/downloadfast/extension/chrome".into());
    }
    candidates.into_iter().find(|d| d.join("manifest.json").is_file())
}

/// The last text the program itself put on the clipboard, so the clipboard
/// catcher doesn't open Add for a link copied from the program's own menu.
static OWN_COPY: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// Put text on the clipboard.
fn copy_text(text: &str) {
    if let Ok(mut own) = OWN_COPY.lock() {
        *own = text.to_string();
    }
    #[cfg(windows)]
    {
        use std::ffi::c_void;
        #[link(name = "user32")]
        extern "system" {
            fn OpenClipboard(owner: *mut c_void) -> i32;
            fn EmptyClipboard() -> i32;
            fn SetClipboardData(format: u32, mem: *mut c_void) -> *mut c_void;
            fn CloseClipboard() -> i32;
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GlobalAlloc(flags: u32, bytes: usize) -> *mut c_void;
            fn GlobalLock(mem: *mut c_void) -> *mut c_void;
            fn GlobalUnlock(mem: *mut c_void) -> i32;
            fn GlobalFree(mem: *mut c_void) -> *mut c_void;
        }
        const GMEM_MOVEABLE: u32 = 0x0002;
        const CF_UNICODETEXT: u32 = 13;
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: plain Win32 clipboard calls; the buffer is sized for `wide` and,
        // once SetClipboardData succeeds, owned by the system.
        unsafe {
            if OpenClipboard(std::ptr::null_mut()) == 0 {
                return;
            }
            EmptyClipboard();
            let mem = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2);
            if !mem.is_null() {
                let p = GlobalLock(mem) as *mut u16;
                if p.is_null() {
                    GlobalFree(mem);
                } else {
                    std::ptr::copy_nonoverlapping(wide.as_ptr(), p, wide.len());
                    GlobalUnlock(mem);
                    if SetClipboardData(CF_UNICODETEXT, mem).is_null() {
                        GlobalFree(mem);
                    }
                }
            }
            CloseClipboard();
        }
    }
    #[cfg(not(windows))]
    {
        use std::io::Write;
        use std::process::{Command, Stdio};
        for (cmd, args) in [("wl-copy", &[][..]), ("xclip", &["-selection", "clipboard"][..])] {
            let child = Command::new(cmd).args(args).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
            if let Ok(mut child) = child {
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(text.as_bytes());
                }
                let _ = child.wait();
                return;
            }
        }
    }
}

/// Open the browser's extensions page. Browsers refuse chrome:// links from other
/// programs unless the browser itself is started with the page, so start it directly.
fn open_extensions_page(browser: &str) -> bool {
    let edge = browser == "edge";
    let page = if edge { "edge://extensions/" } else { "chrome://extensions/" };
    #[cfg(windows)]
    {
        let env = |k: &str| std::env::var_os(k).map(std::path::PathBuf::from);
        let (sub, exe) = if edge {
            ("Microsoft\\Edge\\Application", "msedge.exe")
        } else {
            ("Google\\Chrome\\Application", "chrome.exe")
        };
        let found = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
            .iter()
            .filter_map(|k| env(k))
            .map(|base| base.join(sub).join(exe))
            .find(|p| p.is_file());
        match found {
            Some(p) => std::process::Command::new(p).arg(page).spawn().is_ok(),
            None => false,
        }
    }
    #[cfg(not(windows))]
    {
        let names: &[&str] = if edge {
            &["microsoft-edge", "microsoft-edge-stable"]
        } else {
            &["google-chrome", "google-chrome-stable", "chromium", "chromium-browser"]
        };
        names.iter().any(|n| std::process::Command::new(n).arg(page).spawn().is_ok())
    }
}

/// Run an async manager call off the UI thread; report failures in the status bar.
fn spawn_action<F>(app: &AppWindow, dirty: &Arc<AtomicBool>, fut: F)
where
    F: std::future::Future<Output = Result<()>> + Send + 'static,
{
    let weak = app.as_weak();
    let dirty = dirty.clone();
    tokio::spawn(async move {
        let r = fut.await;
        dirty.store(true, Ordering::Relaxed);
        let msg: SharedString = match r {
            Ok(()) => "".into(),
            Err(e) => format!("{e:#}").into(),
        };
        let _ = weak.upgrade_in_event_loop(move |w| w.set_notice(msg));
    });
}

fn rgb(v: u32) -> slint::Color {
    slint::Color::from_rgb_u8((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

fn rgb_of(c: slint::Color) -> u32 {
    u32::from_be_bytes([0, c.red(), c.green(), c.blue()])
}

/// Apply the chosen theme: dark presets, light or the person's own colours, plus dock and window frame.
fn apply_colors(app: &AppWindow, c: &Config) {
    let t = app.global::<Theme>();
    let dock = view::tint(&c.dock_color);
    t.set_dock_tinted(dock.is_some());
    if let Some(d) = dock {
        t.set_dock_tint(rgb(d));
    }
    if !c.custom_theme && appearance::config_is_dark(c) {
        let b = view::backdrop(&c.background);
        t.set_built(false);
        t.set_dark(true);
        t.set_bg_dark(rgb(b.bg));
        t.set_panel_dark(rgb(b.panel));
        t.set_glow_dark(rgb(b.glow));
        t.set_glow2_dark(rgb(b.glow2));
        t.set_glows(b.glows);
        paint_frame(app.window(), view::frame_rgb(&c.frame_color, b.bg), true);
        return;
    }
    let (bg, panel, accent) =
        if c.custom_theme { (c.custom_background, c.custom_panel, c.custom_accent) } else { palette::LIGHT };
    let p = palette::build(bg, panel, accent, dock);
    t.set_colors(BuiltColors {
        bg: rgb(p.bg),
        panel: rgb(p.panel),
        raised: rgb(p.raised),
        dock: rgb(p.dock),
        text: rgb(p.text),
        muted: rgb(p.muted),
        faint: rgb(p.faint),
        accent: rgb(p.accent),
        accent_hover: rgb(p.accent_hover),
        on_accent: rgb(p.on_accent),
        primary_hover: rgb(p.primary_hover),
        on_primary: rgb(p.on_primary),
        warn: rgb(p.warn),
        danger: rgb(p.danger),
        on_danger: rgb(p.on_danger),
        ok: rgb(p.ok),
    });
    t.set_glows(false);
    t.set_built(true);
    t.set_dark(p.dark);
    paint_frame(app.window(), view::frame_rgb(&c.frame_color, p.bg), p.dark);
}

/// A number that changes whenever anything is copied (Windows). Cheap to ask, so the
/// clipboard text is only read when something new was copied.
fn clipboard_serial() -> Option<u32> {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        extern "system" {
            fn GetClipboardSequenceNumber() -> u32;
        }
        // SAFETY: no arguments, no side effects.
        Some(unsafe { GetClipboardSequenceNumber() })
    }
    #[cfg(not(windows))]
    None
}

/// The clipboard's text, if it holds any.
fn clipboard_text() -> Option<String> {
    #[cfg(windows)]
    {
        use std::ffi::c_void;
        #[link(name = "user32")]
        extern "system" {
            fn OpenClipboard(owner: *mut c_void) -> i32;
            fn GetClipboardData(format: u32) -> *mut c_void;
            fn CloseClipboard() -> i32;
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GlobalLock(mem: *mut c_void) -> *mut c_void;
            fn GlobalUnlock(mem: *mut c_void) -> i32;
            fn GlobalSize(mem: *mut c_void) -> usize;
        }
        const CF_UNICODETEXT: u32 = 13;
        // SAFETY: plain Win32 clipboard calls; reading stays within GlobalSize and
        // stops at the first NUL.
        unsafe {
            if OpenClipboard(std::ptr::null_mut()) == 0 {
                return None;
            }
            let mut out = None;
            let mem = GetClipboardData(CF_UNICODETEXT);
            if !mem.is_null() {
                let p = GlobalLock(mem) as *const u16;
                if !p.is_null() {
                    let max = (GlobalSize(mem) / 2).min(64 * 1024);
                    let s = std::slice::from_raw_parts(p, max);
                    let len = s.iter().position(|&c| c == 0).unwrap_or(max);
                    out = Some(String::from_utf16_lossy(&s[..len]));
                    GlobalUnlock(mem);
                }
            }
            CloseClipboard();
            out
        }
    }
    #[cfg(not(windows))]
    None
}

/// Show the window again, even when it is minimized.
fn unminimize(w: &slint::Window) {
    #[cfg(target_os = "linux")]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let handle = w.window_handle();
        let wayland = HasWindowHandle::window_handle(&handle).is_ok_and(|h| matches!(h.as_raw(), RawWindowHandle::Wayland(_)));
        if wayland {
            // Wayland has no way to un-minimize, so close the window and open it again.
            // shortcut: a maximized window comes back at normal size, until Slint can restore that.
            let _ = w.hide();
            let _ = w.show();
            return;
        }
    }
    w.set_minimized(false);
    let _ = w.show();
}

/// Bring the window up in front of other windows without stealing the keyboard
/// from what the person is typing in (Windows): briefly make it topmost.
fn raise_window(w: &slint::Window) {
    unminimize(w);
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        use std::ffi::c_void;
        #[link(name = "user32")]
        extern "system" {
            fn SetWindowPos(hwnd: *mut c_void, after: isize, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
            fn SetForegroundWindow(hwnd: *mut c_void) -> i32;
        }
        let handle = w.window_handle();
        let Ok(h) = HasWindowHandle::window_handle(&handle) else { return };
        let RawWindowHandle::Win32(h) = h.as_raw() else { return };
        let hwnd = h.hwnd.get() as *mut c_void;
        const NOSIZE_NOMOVE_SHOW: u32 = 0x0001 | 0x0002 | 0x0040;
        // SAFETY: hwnd is this window's own handle.
        unsafe {
            SetWindowPos(hwnd, -1, 0, 0, 0, 0, NOSIZE_NOMOVE_SHOW); // HWND_TOPMOST
            SetWindowPos(hwnd, -2, 0, 0, 0, 0, NOSIZE_NOMOVE_SHOW); // HWND_NOTOPMOST
            SetForegroundWindow(hwnd);
        }
    }
}

thread_local! {
    /// The frame last painted, so the 2-second refresh doesn't repaint it needlessly.
    static PAINTED: std::cell::Cell<Option<(Option<u32>, bool)>> = const { std::cell::Cell::new(None) };
}

/// Colour the window's title bar and border (Windows 11). Does nothing elsewhere,
/// or before the window is on screen; the next refresh retries.
fn paint_frame(w: &slint::Window, rgb: Option<u32>, dark: bool) {
    if PAINTED.get() == Some((rgb, dark)) {
        return;
    }
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        #[link(name = "dwmapi")]
        extern "system" {
            fn DwmSetWindowAttribute(hwnd: *mut std::ffi::c_void, attr: u32, value: *const std::ffi::c_void, size: u32) -> i32;
        }
        let handle = w.window_handle();
        let Ok(h) = HasWindowHandle::window_handle(&handle) else { return };
        let RawWindowHandle::Win32(h) = h.as_raw() else { return };
        let hwnd = h.hwnd.get() as *mut std::ffi::c_void;
        // COLORREF is 0x00BBGGRR; 0xFFFFFFFF means "the system's default".
        let colorref = |c: u32| ((c & 0xff) << 16) | (c & 0xff00) | ((c >> 16) & 0xff);
        let (caption, text) = match rgb {
            Some(c) => (colorref(c), colorref(view::text_on(c))),
            None => (0xFFFF_FFFF, 0xFFFF_FFFF),
        };
        let dark_bar = u32::from(rgb.map_or(dark, |c| view::text_on(c) == 0xffffff));
        // 20 = dark title bar, 34 = border, 35 = caption, 36 = caption text.
        for (attr, value) in [(20u32, dark_bar), (34, caption), (35, caption), (36, text)] {
            unsafe { DwmSetWindowAttribute(hwnd, attr, &value as *const u32 as *const _, 4) };
        }
    }
    #[cfg(not(windows))]
    let _ = w;
    PAINTED.set(Some((rgb, dark)));
}

/// How long the logo splash plays before the window appears.
const SPLASH_TIME: Duration = Duration::from_millis(1650);

/// Put a square window of `logical` size in the middle of the main screen.
fn center_on_screen(w: &slint::Window, logical: f32) {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        extern "system" {
            fn GetSystemMetrics(index: i32) -> i32;
            fn GetDpiForSystem() -> u32;
        }
        // SM_CXSCREEN, SM_CYSCREEN: the primary screen in physical pixels.
        let (sw, sh, dpi) = unsafe { (GetSystemMetrics(0), GetSystemMetrics(1), GetDpiForSystem()) };
        let px = (logical * dpi as f32 / 96.0).round() as i32;
        w.set_position(slint::PhysicalPosition::new((sw - px) / 2, (sh - px) / 2));
    }
    // Other systems: the window manager places it (usually centred for a frameless window).
    #[cfg(not(windows))]
    let _ = (w, logical);
}

/// Open the window; `minimized` (sign-in launch) skips the splash and starts in the taskbar.
pub fn run(minimized: bool) -> Result<i32> {
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    let _guard = rt.enter();

    // One instance at a time: raise an open window, or take over from a window-less service.
    let already_open = rt.block_on(async {
        let Some(c) = Client::connect().await else { return Ok::<_, anyhow::Error>(false) };
        let ping = c.request(Request::Ping).await?;
        if ping["gui"].as_bool() == Some(true) {
            c.request(Request::Show).await?;
            return Ok(true);
        }
        c.request(Request::Shutdown).await?;
        for _ in 0..100 {
            if !paths::ipc_file().exists() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        Ok(false)
    })?;
    if already_open {
        println!("Download Fast is already open.");
        return Ok(0);
    }

    let store = Store::open(&paths::db_path()).with_context(|| format!("cannot open {}", paths::db_path().display()))?;
    let mut cfg = Config::load(&store)?;
    match autostart::apply_default(&mut cfg, crate::updates::is_installed_copy()) {
        Ok(true) => cfg.save(&store)?,
        Ok(false) => {}
        Err(e) => eprintln!("Could not turn on opening at sign-in: {e:#}"),
    }
    let m = Manager::new(store, cfg.clone())?;
    m.start();

    let app = AppWindow::new()?;
    apply_colors(&app, &cfg);
    app.global::<ColorText>().on_to_hex(|c| format!("#{:06x}", rgb_of(c)).into());
    app.global::<ColorText>().on_parse(|s| match palette::parse_hex(&s) {
        Some(c) => ParsedColor { ok: true, color: rgb(c) },
        None => ParsedColor::default(),
    });
    app.set_can_follow_system(appearance::CAN_FOLLOW_SYSTEM);
    let swatches = |v: Vec<view::SwatchView>| -> ModelRc<Swatch> {
        ModelRc::new(VecModel::from(v.into_iter().map(|s| Swatch { key: s.key.into(), label: s.label.into(), color: rgb(s.rgb) }).collect::<Vec<_>>()))
    };
    app.set_bg_swatches(swatches(view::background_swatches()));
    app.set_dock_swatches(swatches(view::dock_swatches()));
    app.set_frame_swatches(swatches(view::frame_swatches()));
    app.set_app_version(env!("CARGO_PKG_VERSION").into());
    app.on_open_url(|url| open_url(&url));
    wire_updates(&app);

    let shutdown = CancellationToken::new();
    let weak = app.as_weak();
    let show: ShowHook = Arc::new(move || {
        let _ = weak.upgrade_in_event_loop(|w| {
            unminimize(w.window());
            w.set_started(true);
        });
    });
    let server = rt.block_on(ipc::start_server(m.clone(), shutdown.clone(), Some(show)))?;
    {
        let s = shutdown.clone();
        tokio::spawn(async move {
            s.cancelled().await;
            let _ = slint::invoke_from_event_loop(|| {
                let _ = slint::quit_event_loop();
            });
        });
    }

    // Engine events only mark the view stale; the timer redraws at most 4 times a second.
    let dirty = Arc::new(AtomicBool::new(true));
    {
        let d = dirty.clone();
        let mut rx = m.subscribe();
        tokio::spawn(async move {
            loop {
                match rx.recv().await {
                    Ok(_) | Err(RecvError::Lagged(_)) => d.store(true, Ordering::Relaxed),
                    Err(RecvError::Closed) => break,
                }
            }
        });
    }

    let st = Rc::new(RefCell::new(State {
        rows: Rc::new(VecModel::default()),
        nav: Rc::new(VecModel::default()),
        list: Vec::new(),
        checked: HashSet::new(),
        removing: Vec::new(),
    }));
    app.set_rows(ModelRc::from(st.borrow().rows.clone()));
    app.set_nav(ModelRc::from(st.borrow().nav.clone()));
    refresh(&app, &m, &mut st.borrow_mut());

    let find = {
        let st = st.clone();
        move |id: i32| st.borrow().list.iter().find(|i| i.download.id == id as i64).cloned()
    };

    // Sidebar and selection
    {
        let (weak, m, st) = (app.as_weak(), m.clone(), st.clone());
        app.on_filter_chosen(move |_| {
            let app = weak.unwrap();
            refresh(&app, &m, &mut st.borrow_mut());
        });
    }
    {
        let (weak, find) = (app.as_weak(), find.clone());
        app.on_row_chosen(move |id| {
            let app = weak.unwrap();
            app.set_selected_kind(find(id).map(|i| view::kind(i.download.status)).unwrap_or(-1));
        });
    }
    {
        let (weak, m, st) = (app.as_weak(), m.clone(), st.clone());
        app.on_check_toggled(move |id| {
            let app = weak.unwrap();
            let mut st = st.borrow_mut();
            if !st.checked.remove(&(id as i64)) {
                st.checked.insert(id as i64);
            }
            refresh(&app, &m, &mut st);
        });
    }
    {
        let (weak, m, st) = (app.as_weak(), m.clone(), st.clone());
        app.on_check_all_toggled(move || {
            let app = weak.unwrap();
            let mut st = st.borrow_mut();
            let shown: HashSet<i64> = st.rows.iter().map(|r| r.id as i64).collect();
            st.checked = if st.checked == shown { HashSet::new() } else { shown };
            refresh(&app, &m, &mut st);
        });
    }
    {
        let find = find.clone();
        app.on_row_opened(move |id| {
            if let Some(i) = find(id) {
                let d = &i.download;
                if d.status == Status::Done && d.final_path().exists() {
                    open_path(&d.final_path());
                } else if d.dir.exists() {
                    open_path(&d.dir);
                }
            }
        });
    }

    // Toolbar
    {
        let (weak, m, dirty, find) = (app.as_weak(), m.clone(), dirty.clone(), find.clone());
        app.on_act(move |what| {
            let app = weak.unwrap();
            let id = app.get_selected_id() as i64;
            let m = m.clone();
            match what.as_str() {
                "pause" => spawn_action(&app, &dirty, async move { m.pause(id).await }),
                "resume" => spawn_action(&app, &dirty, async move { m.resume(id).await }),
                "pause-all" => spawn_action(&app, &dirty, async move { m.pause_all().await }),
                "resume-all" => spawn_action(&app, &dirty, async move { m.resume_all().await }),
                "up" | "down" => {
                    let delta = if what == "up" { -1 } else { 1 };
                    if let Err(e) = m.move_in_queue(id, delta) {
                        app.set_notice(format!("{e:#}").into());
                    }
                    dirty.store(true, Ordering::Relaxed);
                }
                "open" => {
                    if let Some(i) = find(id as i32) {
                        let path = i.download.final_path();
                        if i.download.status == Status::Done && path.exists() {
                            open_path(&path);
                        } else {
                            app.set_notice(format!("{} is not there any more", path.display()).into());
                        }
                    }
                }
                "copy-link" => {
                    if let Some(i) = find(id as i32) {
                        copy_text(&i.download.url);
                    }
                }
                "folder" => {
                    if let Some(i) = find(id as i32) {
                        let dir = &i.download.dir;
                        if dir.exists() {
                            open_path(dir);
                        } else {
                            app.set_notice(format!("{} does not exist yet", dir.display()).into());
                        }
                    }
                }
                _ => {}
            }
        });
    }

    // Add dialog
    {
        let (weak, m) = (app.as_weak(), m.clone());
        app.on_add_requested(move || {
            let app = weak.unwrap();
            app.set_add_urls("".into());
            app.set_add_mirrors(false);
            app.set_add_sha("".into());
            app.set_add_folder("".into());
            app.set_add_name("".into());
            app.set_add_paused(false);
            app.set_add_error("".into());
            app.set_add_connections(m.config().connections as i32);
            app.set_add_open(true);
        });
    }
    {
        let (weak, m, dirty) = (app.as_weak(), m.clone(), dirty.clone());
        app.on_add_submit(move || {
            let app = weak.unwrap();
            let form = AddForm {
                urls: app.get_add_urls().into(),
                mirrors: app.get_add_mirrors(),
                sha256: app.get_add_sha().into(),
                folder: app.get_add_folder().into(),
                name: app.get_add_name().into(),
                connections: app.get_add_connections(),
                paused: app.get_add_paused(),
            };
            let result = view::parse_add(&form).and_then(|reqs| {
                let mut last = None;
                for mut r in reqs {
                    if let Some(d) = r.dir.take() {
                        r.dir = Some(std::path::absolute(d)?);
                    }
                    last = Some(m.add(r)?);
                }
                Ok(last)
            });
            match result {
                Ok(last) => {
                    app.set_add_open(false);
                    if let Some(id) = last {
                        app.set_selected_id(id as i32);
                    }
                    dirty.store(true, Ordering::Relaxed);
                }
                Err(e) => app.set_add_error(format!("{e:#}").into()),
            }
        });
    }

    // Colour preview while Settings is open, and back to the saved colours when it closes.
    {
        let (weak, m) = (app.as_weak(), m.clone());
        app.on_colors_preview(move || {
            let app = weak.unwrap();
            let mut c = m.config();
            c.set_theme(&app.get_s_theme());
            c.custom_background = rgb_of(app.get_s_custom_bg());
            c.custom_panel = rgb_of(app.get_s_custom_panel());
            c.custom_accent = rgb_of(app.get_s_custom_accent());
            c.background = app.get_s_bg().into();
            c.dock_color = app.get_s_dock().into();
            c.frame_color = app.get_s_frame().into();
            apply_colors(&app, &c);
        });
    }
    {
        let (weak, m) = (app.as_weak(), m.clone());
        app.on_colors_reset(move || {
            apply_colors(&weak.unwrap(), &m.config());
        });
    }

    // Browser setup guide: Chrome and Edge only load an unpacked extension by hand,
    // so copy its folder path, open the extensions page and the folder, and explain.
    {
        let weak = app.as_weak();
        app.on_guide_start(move |browser| {
            let app = weak.unwrap();
            let edge = browser.as_str() == "edge";
            app.set_guide_browser(if edge { "Edge" } else { "Chrome" }.into());
            let mut notes = Vec::new();
            match chrome_extension_dir() {
                Some(dir) => {
                    let s = dir.display().to_string();
                    copy_text(&s);
                    open_path(&dir);
                    app.set_guide_folder(s.into());
                }
                None => {
                    app.set_guide_folder("".into());
                    notes.push("The extension folder is missing. Reinstall Download Fast to get it back.");
                }
            }
            if !open_extensions_page(&browser) {
                notes.push(if edge {
                    "Edge wasn't found. Open it and go to edge://extensions yourself."
                } else {
                    "Chrome wasn't found. Open it and go to chrome://extensions yourself."
                });
            }
            app.set_guide_note(notes.join(" ").into());
            app.set_guide_open(true);
        });
    }
    {
        let weak = app.as_weak();
        app.on_guide_copy(move || copy_text(&weak.unwrap().get_guide_folder()));
    }
    {
        let weak = app.as_weak();
        app.on_guide_reopen(move || {
            let app = weak.unwrap();
            let browser = app.get_guide_browser().to_lowercase();
            open_extensions_page(&browser);
        });
    }

    // Settings dialog
    {
        let (weak, m) = (app.as_weak(), m.clone());
        app.on_settings_requested(move || {
            let app = weak.unwrap();
            let f = view::settings_form(&m.config());
            app.set_s_folder(f.folder.into());
            app.set_s_sort(f.sort);
            app.set_s_parallel(f.parallel);
            app.set_s_connections(f.connections);
            app.set_s_limit(f.limit.into());
            app.set_s_schedule(f.schedule_on);
            app.set_s_start(f.start.into());
            app.set_s_stop(f.stop.into());
            app.set_s_theme(f.theme.into());
            app.set_s_custom_bg(rgb(f.custom_background));
            app.set_s_custom_panel(rgb(f.custom_panel));
            app.set_s_custom_accent(rgb(f.custom_accent));
            app.set_s_autostart(autostart::is_enabled());
            app.set_s_bg(f.background.into());
            app.set_s_dock(f.dock.into());
            app.set_s_frame(f.frame.into());
            app.set_s_clipboard(f.clipboard);
            app.set_s_error("".into());
            app.set_s_tab("general".into());
            app.set_settings_open(true);
        });
    }
    {
        let (weak, m, dirty) = (app.as_weak(), m.clone(), dirty.clone());
        app.on_settings_submit(move || {
            let app = weak.unwrap();
            let f = SettingsForm {
                folder: app.get_s_folder().into(),
                sort: app.get_s_sort(),
                parallel: app.get_s_parallel(),
                connections: app.get_s_connections(),
                limit: app.get_s_limit().into(),
                schedule_on: app.get_s_schedule(),
                start: app.get_s_start().into(),
                stop: app.get_s_stop().into(),
                theme: app.get_s_theme().into(),
                custom_background: rgb_of(app.get_s_custom_bg()),
                custom_panel: rgb_of(app.get_s_custom_panel()),
                custom_accent: rgb_of(app.get_s_custom_accent()),
                autostart: app.get_s_autostart(),
                background: app.get_s_bg().into(),
                dock: app.get_s_dock().into(),
                frame: app.get_s_frame().into(),
                clipboard: app.get_s_clipboard(),
            };
            let result = view::apply_settings(&f, &m.config()).and_then(|mut c| {
                c.base_dir = std::path::absolute(&c.base_dir)?;
                m.set_config(c.clone())?;
                if f.autostart != autostart::is_enabled() {
                    autostart::set(f.autostart)?;
                }
                Ok(c)
            });
            match result {
                Ok(_) => {
                    // Closing Settings re-applies the colours just saved.
                    app.set_settings_open(false);
                    dirty.store(true, Ordering::Relaxed);
                }
                Err(e) => app.set_s_error(format!("{e:#}").into()),
            }
        });
    }

    // Remove dialog
    {
        let (weak, st) = (app.as_weak(), st.clone());
        app.on_remove_requested(move |ticked| {
            let app = weak.unwrap();
            let mut st = st.borrow_mut();
            let selected = app.get_selected_id() as i64;
            let mut items: Vec<&DownloadInfo> = st
                .list
                .iter()
                .filter(|i| if ticked { st.checked.contains(&i.download.id) } else { i.download.id == selected })
                .collect();
            if items.is_empty() {
                return;
            }
            // Running ones go last: removing one frees a slot, which would start a queued one.
            items.sort_by_key(|i| i.download.status == Status::Running);
            app.set_remove_text(view::remove_text(&items).into());
            app.set_remove_count(items.len() as i32);
            app.set_remove_finished(items.iter().any(|i| i.download.status == Status::Done));
            app.set_remove_delete_file(false);
            let ids = items.iter().map(|i| i.download.id).collect();
            st.removing = ids;
            app.set_remove_open(true);
        });
    }
    {
        let (weak, m, dirty, st) = (app.as_weak(), m.clone(), dirty.clone(), st.clone());
        app.on_remove_submit(move || {
            let app = weak.unwrap();
            let ids = std::mem::take(&mut st.borrow_mut().removing);
            let delete = app.get_remove_delete_file();
            let m = m.clone();
            app.set_remove_open(false);
            app.set_selected_id(-1);
            app.set_selected_kind(-1);
            spawn_action(&app, &dirty, async move {
                let mut result = Ok(());
                for id in ids {
                    if let Err(e) = m.remove(id, delete).await {
                        result = Err(e);
                    }
                }
                result
            });
        });
    }

    // Redraw when something changed, and at least every 2 s for the schedule clock.
    let timer = slint::Timer::default();
    {
        let (weak, m, st, dirty) = (app.as_weak(), m.clone(), st.clone(), dirty.clone());
        let mut ticks = 0u32;
        timer.start(slint::TimerMode::Repeated, Duration::from_millis(250), move || {
            ticks += 1;
            if dirty.swap(false, Ordering::Relaxed) || ticks % 8 == 0 {
                if let Some(app) = weak.upgrade() {
                    refresh(&app, &m, &mut st.borrow_mut());
                }
            }
        });
    }

    // The logo splash plays first, then the window takes over. Opened at sign-in,
    // the window goes straight to the taskbar instead.
    let splash = Splash::new()?;
    center_on_screen(splash.window(), 260.0);
    if !minimized {
        splash.show()?;
    }
    // Clipboard catcher: copying a link to a file opens Add with it filled in.
    // What was on the clipboard before the window opened is ignored.
    let clip_timer = slint::Timer::default();
    {
        let (weak, m) = (app.as_weak(), m.clone());
        let mut serial = clipboard_serial();
        let mut last = String::new();
        clip_timer.start(slint::TimerMode::Repeated, Duration::from_millis(600), move || {
            let now = clipboard_serial();
            if now == serial {
                return;
            }
            serial = now;
            let Some(app) = weak.upgrade() else { return };
            if !m.config().watch_clipboard
                || app.get_add_open()
                || app.get_settings_open()
                || app.get_remove_open()
                || app.get_guide_open()
            {
                return;
            }
            let Some(text) = clipboard_text() else { return };
            let links = view::clipboard_links(&text);
            let own = OWN_COPY.lock().map(|s| *s == text).unwrap_or(false);
            if links.is_empty() || text == last || own {
                return;
            }
            last = text;
            app.invoke_add_requested();
            app.set_add_urls(links.join("\n").into());
            raise_window(app.window());
        });
    }

    let handover = slint::Timer::default();
    {
        let (s, a) = (splash.as_weak(), app.as_weak());
        let wait = if minimized { Duration::ZERO } else { SPLASH_TIME };
        handover.start(slint::TimerMode::SingleShot, wait, move || {
            if let Some(a) = a.upgrade() {
                let _ = a.show();
                a.set_started(true);
                if minimized {
                    // The window only becomes visible after its first frame, which would
                    // undo an earlier minimize; so minimize once that frame is done.
                    let w = a.as_weak();
                    let mut done = false;
                    let _ = a.window().set_rendering_notifier(move |state, _| {
                        if done || !matches!(state, slint::RenderingState::AfterRendering) {
                            return;
                        }
                        done = true;
                        let w = w.clone();
                        slint::Timer::single_shot(Duration::from_millis(50), move || {
                            if let Some(a) = w.upgrade() {
                                a.window().set_minimized(true);
                            }
                        });
                    });
                }
            }
            if let Some(s) = s.upgrade() {
                let _ = s.hide();
            }
        });
    }
    // `unminimize` can leave no window open for a moment, so only closing the window quits.
    app.window().on_close_requested(|| {
        let _ = slint::quit_event_loop();
        slint::CloseRequestResponse::HideWindow
    });
    slint::run_event_loop_until_quit()?;
    drop(handover);
    drop(splash);

    // Closing the window stops Download Fast; unfinished downloads continue next time.
    drop(timer);
    shutdown.cancel();
    rt.block_on(m.shutdown());
    server.cleanup();
    Ok(0)
}
