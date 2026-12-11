//! Register the native-messaging bridge with the browsers of the current user.
//! (System packages install the same manifests system-wide.)

use crate::host::{chromium_ids, FIREFOX_ID, HOST_NAME};
#[cfg(test)]
use crate::host::CHROME_ID;
use anyhow::{bail, Result};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Firefox,
    Chromium,
}

pub fn manifest(family: Family, exe: &Path) -> Value {
    let mut m = json!({
        "name": HOST_NAME,
        "description": "Download Fast download manager",
        "path": exe.to_string_lossy(),
        "type": "stdio",
    });
    match family {
        Family::Firefox => m["allowed_extensions"] = json!([FIREFOX_ID]),
        Family::Chromium => {
            let origins: Vec<String> = chromium_ids().iter().map(|id| format!("chrome-extension://{id}/")).collect();
            m["allowed_origins"] = json!(origins);
        }
    }
    m
}

/// The program browsers should start: the AppImage itself when running from one.
pub fn host_exe() -> Result<PathBuf> {
    if let Some(a) = std::env::var_os("APPIMAGE") {
        return Ok(PathBuf::from(a));
    }
    let exe = std::env::current_exe()?;
    // Windows: prefer the console-less build, so no window flashes when a browser starts it.
    #[cfg(windows)]
    {
        let quiet = exe.with_file_name("downloadfastw.exe");
        if quiet.exists() {
            return Ok(quiet);
        }
    }
    Ok(exe)
}

/// Per-user manifest folders on Linux, relative to the home folder.
/// Chromium-family folders are only used when that browser's settings folder exists,
/// except Chrome itself, which is always set up.
#[cfg_attr(windows, allow(dead_code))]
pub const LINUX_DIRS: &[(&str, Family, &str)] = &[
    ("Firefox", Family::Firefox, ".mozilla/native-messaging-hosts"),
    ("Chrome", Family::Chromium, ".config/google-chrome/NativeMessagingHosts"),
    ("Chromium", Family::Chromium, ".config/chromium/NativeMessagingHosts"),
    ("Brave", Family::Chromium, ".config/BraveSoftware/Brave-Browser/NativeMessagingHosts"),
    ("Edge", Family::Chromium, ".config/microsoft-edge/NativeMessagingHosts"),
    ("Vivaldi", Family::Chromium, ".config/vivaldi/NativeMessagingHosts"),
];

/// Write (or remove) the manifests under `home`. Returns what was done, one line each.
#[cfg_attr(windows, allow(dead_code))]
pub fn setup_linux(home: &Path, exe: &Path, remove: bool) -> Result<Vec<String>> {
    let mut done = Vec::new();
    for (name, family, rel) in LINUX_DIRS {
        let dir = home.join(rel);
        let file = dir.join(format!("{HOST_NAME}.json"));
        if remove {
            if file.exists() {
                std::fs::remove_file(&file)?;
                done.push(format!("{name}: removed {}", file.display()));
            }
            continue;
        }
        let browser_dir = dir.parent().unwrap_or(&dir);
        if *name != "Chrome" && *name != "Firefox" && !browser_dir.exists() {
            continue;
        }
        std::fs::create_dir_all(&dir)?;
        std::fs::write(&file, serde_json::to_vec_pretty(&manifest(*family, exe))?)?;
        done.push(format!("{name}: {}", file.display()));
    }
    Ok(done)
}

/// Store installs to request on Windows: the registry key (under HKCU) that tells a
/// browser to add an extension from its store, and that store's update address.
/// The browser then shows "New extension added" and the person clicks Enable.
/// Nothing is listed for a store the extension isn't published in yet (empty ID).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn store_installs(chrome_id: &str, edge_id: &str) -> Vec<(&'static str, String, &'static str)> {
    let mut out = Vec::new();
    if !chrome_id.is_empty() {
        out.push(("Chrome", format!(r"Software\Google\Chrome\Extensions\{chrome_id}"), "https://clients2.google.com/service/update2/crx"));
        out.push(("Brave", format!(r"Software\BraveSoftware\Brave-Browser\Extensions\{chrome_id}"), "https://clients2.google.com/service/update2/crx"));
    }
    if !edge_id.is_empty() {
        out.push(("Edge", format!(r"Software\Microsoft\Edge\Extensions\{edge_id}"), "https://edge.microsoft.com/extensionwebstorebase/v1/crx"));
    }
    out
}

#[cfg(windows)]
fn setup_windows(exe: &Path, remove: bool) -> Result<Vec<String>> {
    let dir = downloadfast_core::paths::data_dir().join("native");
    std::fs::create_dir_all(&dir)?;
    let keys = [
        ("Firefox", Family::Firefox, r"Software\Mozilla\NativeMessagingHosts"),
        ("Chrome", Family::Chromium, r"Software\Google\Chrome\NativeMessagingHosts"),
        ("Edge", Family::Chromium, r"Software\Microsoft\Edge\NativeMessagingHosts"),
        ("Brave", Family::Chromium, r"Software\BraveSoftware\Brave-Browser\NativeMessagingHosts"),
    ];
    let mut done = Vec::new();
    for (name, family, key) in keys {
        let key = format!(r"HKCU\{key}\{HOST_NAME}");
        let file = dir.join(if family == Family::Firefox { "firefox.json" } else { "chromium.json" });
        let status = if remove {
            std::process::Command::new("reg").args(["delete", &key, "/f"]).output()?.status
        } else {
            std::fs::write(&file, serde_json::to_vec_pretty(&manifest(family, exe))?)?;
            std::process::Command::new("reg")
                .args(["add", &key, "/ve", "/t", "REG_SZ", "/d", &file.to_string_lossy(), "/f"])
                .output()?
                .status
        };
        if status.success() {
            done.push(if remove { format!("{name}: removed") } else { format!("{name}: {}", file.display()) });
        }
    }
    for (name, key, update_url) in store_installs(crate::host::CHROME_STORE_ID, crate::host::EDGE_STORE_ID) {
        let key = format!(r"HKCU\{key}");
        let args: Vec<&str> = if remove {
            vec!["delete", &key, "/f"]
        } else {
            vec!["add", &key, "/v", "update_url", "/t", "REG_SZ", "/d", update_url, "/f"]
        };
        if std::process::Command::new("reg").args(&args).output()?.status.success() {
            done.push(if remove { format!("{name}: store extension removed") } else { format!("{name}: store extension requested") });
        }
    }
    if remove {
        let _ = std::fs::remove_dir_all(&dir);
    }
    Ok(done)
}

pub fn setup(remove: bool) -> Result<Vec<String>> {
    let exe = host_exe()?;
    #[cfg(windows)]
    return setup_windows(&exe, remove);
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let home = dirs::home_dir().ok_or_else(|| anyhow::anyhow!("no home folder"))?;
        return setup_linux(&home, &exe, remove);
    }
    #[allow(unreachable_code)]
    {
        let _ = (exe, remove);
        bail!("browser setup is only available on Linux and Windows")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifests_name_the_extension() {
        let f = manifest(Family::Firefox, Path::new("/usr/bin/downloadfast"));
        assert_eq!(f["name"], HOST_NAME);
        assert_eq!(f["path"], "/usr/bin/downloadfast");
        assert_eq!(f["type"], "stdio");
        assert_eq!(f["allowed_extensions"][0], FIREFOX_ID);
        let c = manifest(Family::Chromium, Path::new("/usr/bin/downloadfast"));
        assert_eq!(c["allowed_origins"][0], format!("chrome-extension://{CHROME_ID}/"));
        // The published Chrome Web Store and Edge Add-ons extensions may talk to the program too.
        assert_eq!(c["allowed_origins"][1], "chrome-extension://kimnhmehlpgdocpbdjpplgphbicfmbfo/");
        assert_eq!(c["allowed_origins"][2], "chrome-extension://iaonjdfdcghggijldhoilheddddbannh/");
        assert!(c.get("allowed_extensions").is_none());
    }

    #[test]
    fn packaged_manifests_match() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packaging/native");
        let exe = Path::new("/usr/bin/downloadfast");
        for (file, family) in [("firefox.json", Family::Firefox), ("chromium.json", Family::Chromium)] {
            let v: Value = serde_json::from_slice(&std::fs::read(dir.join(file)).unwrap()).unwrap();
            assert_eq!(v, manifest(family, exe), "{file} is out of date");
        }
    }

    #[test]
    fn linux_setup_writes_and_removes() {
        let home = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(home.path().join(".config/chromium")).unwrap();
        let exe = Path::new("/opt/DownloadFast.AppImage");
        let lines = setup_linux(home.path(), exe, false).unwrap();
        assert_eq!(lines.len(), 3, "{lines:?}"); // Firefox, Chrome, Chromium (present); not Brave/Edge/Vivaldi
        let ff = home.path().join(".mozilla/native-messaging-hosts").join(format!("{HOST_NAME}.json"));
        let v: Value = serde_json::from_slice(&std::fs::read(&ff).unwrap()).unwrap();
        assert_eq!(v["path"], "/opt/DownloadFast.AppImage");
        assert!(!home.path().join(".config/vivaldi").exists());

        let lines = setup_linux(home.path(), exe, true).unwrap();
        assert_eq!(lines.len(), 3);
        assert!(!ff.exists());
    }
    #[test]
    fn store_installs_only_once_published() {
        assert!(store_installs("", "").is_empty());
        let v = store_installs("abcdefghijklmnopabcdefghijklmnop", "ponmlkjihgfedcbaponmlkjihgfedcba");
        assert_eq!(v.len(), 3);
        assert_eq!(v[0].1, r"Software\Google\Chrome\Extensions\abcdefghijklmnopabcdefghijklmnop");
        assert_eq!(v[0].2, "https://clients2.google.com/service/update2/crx");
        assert_eq!(v[2].0, "Edge");
        assert_eq!(v[2].2, "https://edge.microsoft.com/extensionwebstorebase/v1/crx");
        assert_eq!(store_installs("", "ponmlkjihgfedcbaponmlkjihgfedcba").len(), 1);
    }
}
