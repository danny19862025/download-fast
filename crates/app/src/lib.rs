//! The `downloadfast` program: command line, window and browser bridge.
//! Two executables share this code: `downloadfast` (console) and, on Windows,
//! `downloadfastw` (no console window; used by the Start menu shortcut).

pub mod appearance;
pub mod autostart;
pub mod bridge;
pub mod cli;
pub mod gui;
pub mod host;
pub mod palette;
pub mod spawn;
pub mod view;
#[cfg(windows)]
pub mod winreg;

use anyhow::Result;
use clap::Parser;

/// Run with the process arguments; returns the exit code.
pub fn run() -> Result<i32> {
    // Started by a browser extension: speak native messaging on stdin/stdout.
    let raw: Vec<String> = std::env::args().collect();
    if host::is_browser_launch(&raw) {
        return host::run();
    }
    let args = cli::Cli::parse();
    match args.cmd {
        // No command, or `gui`: open the window. It needs the main thread for its event loop.
        // Windows starts the Store package with no arguments at sign-in; it says so instead.
        None => return gui::run(autostart::launched_at_sign_in()),
        Some(cli::Cmd::Gui { minimized }) => return gui::run(minimized),
        Some(_) => {}
    }
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    let code = rt.block_on(cli::run(args))?;
    drop(rt);
    Ok(code)
}

/// Report an error where the person will see it: a message box when there is no console.
pub fn report_fatal(message: &str, windowed: bool) {
    #[cfg(windows)]
    if windowed {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "user32")]
        extern "system" {
            fn MessageBoxW(hwnd: *mut std::ffi::c_void, text: *const u16, caption: *const u16, kind: u32) -> i32;
        }
        let wide = |s: &str| std::ffi::OsStr::new(s).encode_wide().chain(Some(0)).collect::<Vec<u16>>();
        let (text, caption) = (wide(message), wide("Download Fast"));
        // MB_OK | MB_ICONERROR
        unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), caption.as_ptr(), 0x10) };
        return;
    }
    let _ = windowed;
    eprintln!("Error: {message}");
}
