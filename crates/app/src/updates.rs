//! "Check for updates" in the About window. Nothing here runs unless the user asks:
//! it reads GitHub's latest stable release, and on Windows it can download the
//! installer, check it against the release's SHA256SUMS.txt and run it.

use std::path::{Path, PathBuf};
use std::time::Duration;

use sha2::{Digest, Sha256};

pub const REPOSITORY: &str = "https://github.com/danny19862025/download-fast";
pub const RELEASES: &str = "https://github.com/danny19862025/download-fast/releases/latest";
const LATEST_API: &str = "https://api.github.com/repos/danny19862025/download-fast/releases/latest";
const DOWNLOAD_PREFIX: &str = "https://github.com/danny19862025/download-fast/releases/download/";
const SUMS_NAME: &str = "SHA256SUMS.txt";
const MAX_INSTALLER_BYTES: u64 = 300 * 1024 * 1024;

pub type Version = [u64; 3];

#[derive(Clone, Debug)]
pub struct Release {
    pub version: Version,
    pub page_url: String,
    pub installer: Option<(String, String)>, // (file name, url)
    pub sums_url: Option<String>,
}

impl Release {
    pub fn can_install(&self) -> bool {
        self.installer.is_some() && self.sums_url.is_some()
    }
}

/// "v1.2.3" or "1.2" → [1, 2, 3] / [1, 2, 0]; None for anything else (such as "1.0.0-rc1").
pub fn parse_version(tag: &str) -> Option<Version> {
    let parts: Vec<&str> = tag.trim().trim_start_matches(['v', 'V']).split('.').collect();
    if !(2..=3).contains(&parts.len()) {
        return None;
    }
    let mut v = [0u64; 3];
    for (i, p) in parts.iter().enumerate() {
        if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        v[i] = p.parse().ok()?;
    }
    Some(v)
}

pub fn current_version() -> Version {
    parse_version(env!("CARGO_PKG_VERSION")).expect("package version")
}

pub fn show(v: Version) -> String {
    format!("{}.{}.{}", v[0], v[1], v[2])
}

/// The installer file name the release must carry for this version.
pub fn installer_name(v: Version) -> String {
    format!("DownloadFast-{}-setup.exe", show(v))
}

/// Read GitHub's "latest release" answer. Drafts, pre-releases and odd tags are refused,
/// and only files from this repository's own releases are accepted.
pub fn parse_latest(json: &str) -> Result<Release, String> {
    let r: serde_json::Value = serde_json::from_str(json).map_err(|_| "GitHub sent an unexpected answer.".to_string())?;
    if r["draft"] == true || r["prerelease"] == true {
        return Err("No stable release is available yet.".into());
    }
    let tag = r["tag_name"].as_str().ok_or("GitHub sent an unexpected answer.")?;
    let version = parse_version(tag).ok_or("The latest release has no version number.")?;
    let page_url = r["html_url"]
        .as_str()
        .filter(|u| u.starts_with(&format!("{REPOSITORY}/")))
        .unwrap_or(RELEASES)
        .to_string();
    let want = installer_name(version);
    let (mut installer, mut sums_url) = (None, None);
    for a in r["assets"].as_array().into_iter().flatten() {
        let (Some(name), Some(url)) = (a["name"].as_str(), a["browser_download_url"].as_str()) else { continue };
        if !url.starts_with(DOWNLOAD_PREFIX) {
            continue;
        }
        if name == want {
            installer = Some((name.to_string(), url.to_string()));
        } else if name == SUMS_NAME {
            sums_url = Some(url.to_string());
        }
    }
    Ok(Release { version, page_url, installer, sums_url })
}

/// A file's hash from a "hash  name" SHA256SUMS listing, in lower case.
pub fn expected_hash(sums: &str, file: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (hash, name) = line.trim().split_once(char::is_whitespace)?;
        (hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) && name.trim().trim_start_matches('*') == file)
            .then(|| hash.to_ascii_lowercase())
    })
}

pub fn summary(latest: &Release, current: Version) -> String {
    if latest.version > current {
        format!("Download Fast {} is available. You have {}.", show(latest.version), show(current))
    } else {
        format!("You're up to date. Installed: {}; latest: {}.", show(current), show(latest.version))
    }
}

/// Installed by the Windows installer (rather than unpacked from the portable zip).
pub fn is_installed_copy() -> bool {
    cfg!(windows)
        && std::env::current_exe()
            .ok()
            .and_then(|e| e.parent().map(|d| d.join("unins000.exe").is_file()))
            .unwrap_or(false)
}

fn client(timeout: Duration) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        // A plain product name: no account, machine or personal details are sent.
        .user_agent(format!("DownloadFast/{}", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(15))
        .timeout(timeout)
        .build()
        .map_err(|e| e.to_string())
}

pub async fn check() -> Result<Release, String> {
    let offline = || "Couldn't reach GitHub. Check your connection and try again, or open Releases.".to_string();
    let resp = client(Duration::from_secs(30))?
        .get(LATEST_API)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|_| offline())?;
    match resp.status().as_u16() {
        200 => {}
        403 | 429 => return Err("GitHub is limiting requests right now. Try again later.".into()),
        404 => return Err("No stable release has been published yet.".into()),
        _ => return Err(offline()),
    }
    if resp.content_length().unwrap_or(0) > 1024 * 1024 {
        return Err("GitHub sent an unexpectedly large answer.".into());
    }
    parse_latest(&resp.text().await.map_err(|_| offline())?)
}

/// Download the release's installer and keep it only if its SHA-256 matches SHA256SUMS.txt.
pub async fn download_verified(release: &Release, dir: &Path, progress: impl Fn(f32)) -> Result<PathBuf, String> {
    let (Some((name, url)), Some(sums_url)) = (&release.installer, &release.sums_url) else {
        return Err("This release has no Windows installer.".into());
    };
    let http = client(Duration::from_secs(30 * 60))?;
    let failed = |e: reqwest::Error| format!("the download failed ({e})");
    let sums = http.get(sums_url).send().await.and_then(|r| r.error_for_status()).map_err(failed)?;
    let sums = sums.text().await.map_err(failed)?;
    let expected = expected_hash(&sums, name).ok_or("the release's checksums don't list the installer")?;

    let mut resp = http.get(url).send().await.and_then(|r| r.error_for_status()).map_err(failed)?;
    let total = resp.content_length().filter(|&n| n > 0);
    if total.unwrap_or(0) > MAX_INSTALLER_BYTES {
        return Err("the installer is unexpectedly large".into());
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let path = dir.join(name);
    let mut file = std::fs::File::create(&path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut read = 0u64;
    while let Some(chunk) = resp.chunk().await.map_err(failed)? {
        read += chunk.len() as u64;
        if read > MAX_INSTALLER_BYTES {
            drop(file);
            let _ = std::fs::remove_file(&path);
            return Err("the installer is unexpectedly large".into());
        }
        hasher.update(&chunk);
        std::io::Write::write_all(&mut file, &chunk).map_err(|e| e.to_string())?;
        if let Some(t) = total {
            progress(read as f32 / t as f32);
        }
    }
    drop(file);
    if format!("{:x}", hasher.finalize()) != expected {
        let _ = std::fs::remove_file(&path);
        return Err("the downloaded installer didn't match its published checksum, so it was deleted".into());
    }
    Ok(path)
}

/// Run the verified installer quietly. It stops this window itself (saving downloads),
/// replaces the files and, with /RELAUNCH, opens Download Fast again.
pub fn run_installer(path: &Path) -> Result<(), String> {
    let all_users = std::env::current_exe()
        .ok()
        .zip(dirs::data_local_dir())
        .map(|(exe, local)| !exe.starts_with(local))
        .unwrap_or(false);
    std::process::Command::new(path)
        .args(["/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/RELAUNCH"])
        .arg(if all_users { "/ALLUSERS" } else { "/CURRENTUSER" })
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("couldn't start the installer ({e})"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release_json(tag: &str, assets: &[(&str, &str)]) -> String {
        let assets: Vec<_> = assets
            .iter()
            .map(|(n, u)| serde_json::json!({ "name": n, "browser_download_url": u }))
            .collect();
        serde_json::json!({ "tag_name": tag, "html_url": format!("{REPOSITORY}/releases/tag/{tag}"), "assets": assets }).to_string()
    }

    #[test]
    fn versions_compare_numerically() {
        assert_eq!(parse_version("v0.10.0"), Some([0, 10, 0]));
        assert_eq!(parse_version("1.2"), Some([1, 2, 0]));
        assert_eq!(parse_version("1.0.0-rc1"), None);
        assert_eq!(parse_version("v1"), None);
        assert!(parse_version("0.10.0").unwrap() > parse_version("0.9.9").unwrap());
    }

    #[test]
    fn reads_latest_release_and_its_files() {
        let d = DOWNLOAD_PREFIX;
        let json = release_json(
            "v0.2.0",
            &[
                ("DownloadFast-0.2.0-setup.exe", &format!("{d}v0.2.0/DownloadFast-0.2.0-setup.exe")),
                ("SHA256SUMS.txt", &format!("{d}v0.2.0/SHA256SUMS.txt")),
                ("DownloadFast-0.2.0-windows-x64-portable.zip", &format!("{d}v0.2.0/x.zip")),
            ],
        );
        let r = parse_latest(&json).unwrap();
        assert_eq!(r.version, [0, 2, 0]);
        assert!(r.can_install());
        assert!(summary(&r, [0, 1, 1]).contains("0.2.0 is available"));
        assert!(summary(&r, [0, 2, 0]).contains("up to date"));
        assert!(summary(&r, [0, 3, 0]).contains("up to date"));
    }

    #[test]
    fn refuses_files_from_elsewhere_and_prereleases() {
        let json = release_json(
            "v0.2.0",
            &[
                ("DownloadFast-0.2.0-setup.exe", "https://example.com/DownloadFast-0.2.0-setup.exe"),
                ("SHA256SUMS.txt", "https://example.com/SHA256SUMS.txt"),
            ],
        );
        assert!(!parse_latest(&json).unwrap().can_install());
        assert!(parse_latest(r#"{"tag_name":"v1.0.0","prerelease":true}"#).is_err());
        assert!(parse_latest(r#"{"message":"API rate limit exceeded"}"#).is_err());
    }

    #[test]
    fn finds_hashes_in_a_sums_listing() {
        let h = "a".repeat(64);
        let sums = format!("{h}  DownloadFast-0.2.0-setup.exe\n{}  *other.zip\n", "B".repeat(64));
        assert_eq!(expected_hash(&sums, "DownloadFast-0.2.0-setup.exe"), Some(h));
        assert_eq!(expected_hash(&sums, "other.zip"), Some("b".repeat(64)));
        assert_eq!(expected_hash(&sums, "missing.exe"), None);
        assert_eq!(expected_hash("short  DownloadFast-0.2.0-setup.exe", "DownloadFast-0.2.0-setup.exe"), None);
    }

    /// Talks to GitHub: `cargo test -p downloadfast updates -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn downloads_and_verifies_the_published_installer() {
        let r = check().await.unwrap();
        assert!(r.can_install(), "latest release lacks the installer or SHA256SUMS.txt");
        let dir = tempfile::tempdir().unwrap();
        let path = download_verified(&r, dir.path(), |_| {}).await.unwrap();
        assert!(path.metadata().unwrap().len() > 1_000_000);
    }
}
