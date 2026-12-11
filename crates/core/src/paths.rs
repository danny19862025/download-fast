use std::path::PathBuf;

/// Where Download Fast keeps its database and control file.
/// `DOWNLOADFAST_HOME` overrides the default (`~/.local/share/downloadfast` on Linux).
pub fn data_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("DOWNLOADFAST_HOME") {
        return PathBuf::from(p);
    }
    dirs::data_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join(".local").join("share")))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("downloadfast")
}

pub fn db_path() -> PathBuf {
    data_dir().join("downloadfast.db")
}

pub fn ipc_file() -> PathBuf {
    data_dir().join("ipc.json")
}

pub fn default_download_dir() -> PathBuf {
    dirs::download_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join("Downloads")))
        .unwrap_or_else(|| PathBuf::from("."))
}
