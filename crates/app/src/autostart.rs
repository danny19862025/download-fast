//! Open Download Fast, minimized, when the person signs in.
//!
//! Windows (Microsoft Store): a Store app can't use the Run key, so the package declares
//! a start-up task (AppxManifest.xml, TaskId below), turned on by default. The window
//! switches it through Windows' StartupTask API, and the person can also turn it off in
//! Settings > Apps > Startup or Task Manager; Windows then keeps it off.
//! Linux: an XDG autostart entry.

use anyhow::{bail, Result};
use std::path::Path;
#[cfg(all(unix, not(target_os = "macos")))]
use std::path::PathBuf;

/// The arguments a sign-in launch uses on Linux.
pub const ARGS: &str = "gui --minimized";

/// The start-up task's TaskId in AppxManifest.xml.
#[cfg(windows)]
pub const TASK_ID: &str = "DownloadFastAtSignIn";

/// The XDG autostart file's contents.
pub fn desktop_entry(exe: &Path) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=Download Fast\nExec=\"{}\" {ARGS}\nIcon=downloadfast\nX-GNOME-Autostart-enabled=true\n",
        exe.display()
    )
}

#[cfg(windows)]
mod store {
    use anyhow::{bail, Result};
    use windows::core::HSTRING;
    use windows::ApplicationModel::Activation::ActivationKind;
    use windows::ApplicationModel::{AppInstance, StartupTask, StartupTaskState};

    fn task() -> windows::core::Result<StartupTask> {
        StartupTask::GetAsync(&HSTRING::from(super::TASK_ID))?.join()
    }

    fn on(state: StartupTaskState) -> bool {
        state == StartupTaskState::Enabled || state == StartupTaskState::EnabledByPolicy
    }

    /// Off outside the package (a developer build has no start-up task).
    pub fn is_enabled() -> bool {
        task().and_then(|t| t.State()).is_ok_and(on)
    }

    pub fn set(enabled: bool) -> Result<()> {
        let task = task().map_err(|e| anyhow::anyhow!("Windows start-up isn't available here ({e})"))?;
        if !enabled {
            task.Disable()?;
            return Ok(());
        }
        let state = task.RequestEnableAsync()?.join()?;
        if on(state) {
            return Ok(());
        }
        if state == StartupTaskState::DisabledByUser {
            bail!("Windows has Download Fast's start-up turned off. Turn it on in Windows Settings > Apps > Startup.");
        }
        bail!("Windows didn't allow Download Fast to start at sign-in ({state:?}).")
    }

    /// Did Windows start this copy from the start-up task?
    pub fn launched_at_sign_in() -> bool {
        AppInstance::GetActivatedEventArgs()
            .and_then(|a| a.Kind())
            .is_ok_and(|k| k == ActivationKind::StartupTask)
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn autostart_file() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("autostart").join("downloadfast.desktop"))
}

pub fn is_enabled() -> bool {
    #[cfg(windows)]
    return store::is_enabled();
    #[cfg(all(unix, not(target_os = "macos")))]
    return autostart_file().is_some_and(|f| f.exists());
    #[allow(unreachable_code)]
    false
}

pub fn set(enabled: bool) -> Result<()> {
    #[cfg(windows)]
    return store::set(enabled);
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let Some(file) = autostart_file() else { bail!("no config folder to put the autostart entry in") };
        if enabled {
            std::fs::create_dir_all(file.parent().expect("autostart file has a folder"))?;
            std::fs::write(&file, desktop_entry(&std::env::current_exe()?))?;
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

/// Windows started this copy at sign-in, so the window should start minimized.
pub fn launched_at_sign_in() -> bool {
    #[cfg(windows)]
    return store::launched_at_sign_in();
    #[allow(unreachable_code)]
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autostart_entry_quotes_the_path() {
        let entry = desktop_entry(Path::new("/opt/Download Fast/downloadfast"));
        assert!(entry.contains("Exec=\"/opt/Download Fast/downloadfast\" gui --minimized\n"));
        assert!(entry.starts_with("[Desktop Entry]\n"));
    }

    #[cfg(windows)]
    #[test]
    fn outside_the_package_start_up_is_off() {
        // A test run has no package identity, so there is no start-up task to read.
        assert!(!is_enabled());
        assert!(!launched_at_sign_in());
        assert!(set(true).is_err());
    }
}
