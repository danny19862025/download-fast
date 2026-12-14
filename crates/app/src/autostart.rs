//! Open Download Fast, minimized, when the person signs in.
//! Windows: a value in the per-user Run key. Linux: an XDG autostart entry.
//! The system holds the setting, so the person can also turn it off there.

use anyhow::{bail, Result};
use std::path::{Path, PathBuf};

/// The arguments the sign-in launch uses.
pub const ARGS: &str = "gui --minimized";

/// The window program next to this one: `downloadfastw.exe` on Windows, so no console opens.
fn window_exe() -> Result<PathBuf> {
    let exe = std::env::current_exe()?;
    #[cfg(windows)]
    {
        let w = exe.with_file_name("downloadfastw.exe");
        if w.exists() {
            return Ok(w);
        }
    }
    Ok(exe)
}

/// The command line Windows runs at sign-in.
pub fn command_line(exe: &Path) -> String {
    format!("\"{}\" {ARGS}", exe.display())
}

/// The XDG autostart file's contents.
pub fn desktop_entry(exe: &Path) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=Download Fast\nExec=\"{}\" {ARGS}\nIcon=downloadfast\nX-GNOME-Autostart-enabled=true\n",
        exe.display()
    )
}

#[cfg(windows)]
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
const RUN_VALUE: &str = "Download Fast";

#[cfg(all(unix, not(target_os = "macos")))]
fn autostart_file() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("autostart").join("downloadfast.desktop"))
}

/// Turn opening at sign-in on the first time an installed copy runs. Returns whether
/// `cfg` changed and should be saved. A portable copy is left alone: its folder may move.
pub fn apply_default(cfg: &mut downloadfast_core::Config, installed: bool) -> Result<bool> {
    if cfg.autostart_defaulted || !installed {
        return Ok(false);
    }
    set(true)?;
    cfg.autostart_defaulted = true;
    Ok(true)
}

pub fn is_enabled() -> bool {
    #[cfg(windows)]
    return crate::winreg::has_value(RUN_KEY, RUN_VALUE);
    #[cfg(all(unix, not(target_os = "macos")))]
    return autostart_file().is_some_and(|f| f.exists());
    #[allow(unreachable_code)]
    false
}

pub fn set(enabled: bool) -> Result<()> {
    #[cfg(windows)]
    {
        if enabled {
            crate::winreg::set_string(RUN_KEY, RUN_VALUE, &command_line(&window_exe()?))?;
        } else {
            crate::winreg::delete_value(RUN_KEY, RUN_VALUE)?;
        }
        return Ok(());
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let Some(file) = autostart_file() else { bail!("no config folder to put the autostart entry in") };
        if enabled {
            std::fs::create_dir_all(file.parent().expect("autostart file has a folder"))?;
            std::fs::write(&file, desktop_entry(&window_exe()?))?;
        } else if file.exists() {
            std::fs::remove_file(&file)?;
        }
        return Ok(());
    }
    #[allow(unreachable_code)]
    {
        let _ = enabled;
        bail!("starting at sign-in isn't supported on this system")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launch_lines_quote_the_path() {
        let exe = Path::new(r"C:\Users\Ann Lee\AppData\Local\Programs\Download Fast\downloadfastw.exe");
        assert_eq!(
            command_line(exe),
            r#""C:\Users\Ann Lee\AppData\Local\Programs\Download Fast\downloadfastw.exe" gui --minimized"#
        );
        let entry = desktop_entry(Path::new("/opt/Download Fast/downloadfast"));
        assert!(entry.contains("Exec=\"/opt/Download Fast/downloadfast\" gui --minimized\n"));
        assert!(entry.starts_with("[Desktop Entry]\n"));
    }

    #[test]
    fn default_is_applied_once_and_only_to_installed_copies() {
        // Neither case may touch the system: a portable copy, or a choice already made.
        let mut portable = downloadfast_core::Config::default();
        assert!(!apply_default(&mut portable, false).unwrap());
        assert!(!portable.autostart_defaulted);
        let mut decided = downloadfast_core::Config { autostart_defaulted: true, ..Default::default() };
        assert!(!apply_default(&mut decided, true).unwrap());
        // Settings saved before this option existed load as not yet defaulted.
        let old: downloadfast_core::Config = serde_json::from_str(r#"{"dark_mode":true}"#).unwrap();
        assert!(!old.autostart_defaulted);
    }
}
