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
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
const RUN_VALUE: &str = "Download Fast";

#[cfg(all(unix, not(target_os = "macos")))]
fn autostart_file() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("autostart").join("downloadfast.desktop"))
}

pub fn is_enabled() -> bool {
    #[cfg(windows)]
    return std::process::Command::new("reg")
        .args(["query", RUN_KEY, "/v", RUN_VALUE])
        .output()
        .is_ok_and(|o| o.status.success());
    #[cfg(all(unix, not(target_os = "macos")))]
    return autostart_file().is_some_and(|f| f.exists());
    #[allow(unreachable_code)]
    false
}

pub fn set(enabled: bool) -> Result<()> {
    #[cfg(windows)]
    {
        let args = if enabled {
            let cmd = command_line(&window_exe()?);
            vec!["add".to_string(), RUN_KEY.into(), "/v".into(), RUN_VALUE.into(), "/t".into(), "REG_SZ".into(), "/d".into(), cmd, "/f".into()]
        } else {
            vec!["delete".to_string(), RUN_KEY.into(), "/v".into(), RUN_VALUE.into(), "/f".into()]
        };
        let out = std::process::Command::new("reg").args(&args).output()?;
        // Deleting a value that isn't there is already the wanted state.
        if !out.status.success() && (enabled || is_enabled()) {
            bail!("could not change the Windows startup setting");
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
}
