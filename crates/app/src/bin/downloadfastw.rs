//! Windows: the same program without a console window, for shortcuts.
#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() {
    let code = downloadfast_app::run().unwrap_or_else(|e| {
        downloadfast_app::report_fatal(&format!("{e:#}"), true);
        1
    });
    std::process::exit(code);
}
