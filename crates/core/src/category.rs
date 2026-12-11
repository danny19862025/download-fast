use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Video,
    Music,
    Archives,
    Documents,
    Programs,
    Images,
    Other,
}

const VIDEO: &[&str] = &[
    "mp4", "mkv", "webm", "avi", "mov", "wmv", "flv", "m4v", "mpg", "mpeg", "ts", "3gp", "ogv",
];
const MUSIC: &[&str] = &[
    "mp3", "flac", "ogg", "oga", "opus", "wav", "m4a", "aac", "wma", "aiff", "alac",
];
const ARCHIVES: &[&str] = &[
    "zip", "rar", "7z", "tar", "gz", "tgz", "bz2", "tbz2", "xz", "txz", "zst", "lz", "lzma", "cab",
];
const DOCUMENTS: &[&str] = &[
    "pdf", "doc", "docx", "odt", "rtf", "txt", "md", "epub", "mobi", "xls", "xlsx", "ods", "ppt",
    "pptx", "odp", "csv",
];
const PROGRAMS: &[&str] = &[
    "deb", "rpm", "appimage", "flatpak", "flatpakref", "snap", "exe", "msi", "dmg", "pkg", "apk",
    "iso", "img", "run", "bin", "sh", "jar",
];
const IMAGES: &[&str] = &[
    "jpg", "jpeg", "png", "gif", "webp", "svg", "bmp", "tif", "tiff", "heic", "avif", "ico",
];

impl Category {
    pub const ALL: [Category; 7] = [
        Category::Video,
        Category::Music,
        Category::Archives,
        Category::Documents,
        Category::Programs,
        Category::Images,
        Category::Other,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            Category::Video => "video",
            Category::Music => "music",
            Category::Archives => "archives",
            Category::Documents => "documents",
            Category::Programs => "programs",
            Category::Images => "images",
            Category::Other => "other",
        }
    }

    /// Folder name under the base download directory.
    pub fn folder(&self) -> &'static str {
        match self {
            Category::Video => "Video",
            Category::Music => "Music",
            Category::Archives => "Archives",
            Category::Documents => "Documents",
            Category::Programs => "Programs",
            Category::Images => "Images",
            Category::Other => "Other",
        }
    }

    pub fn parse(s: &str) -> Category {
        Category::ALL
            .into_iter()
            .find(|c| c.as_str() == s)
            .unwrap_or(Category::Other)
    }
}

/// Pick a category from the file name, falling back to the MIME type.
pub fn category_for(name: &str, mime: Option<&str>) -> Category {
    if let Some((_, ext)) = name.rsplit_once('.') {
        let ext = ext.to_ascii_lowercase();
        let e = ext.as_str();
        let table: [(&[&str], Category); 6] = [
            (VIDEO, Category::Video),
            (MUSIC, Category::Music),
            (ARCHIVES, Category::Archives),
            (DOCUMENTS, Category::Documents),
            (PROGRAMS, Category::Programs),
            (IMAGES, Category::Images),
        ];
        for (list, cat) in table {
            if list.contains(&e) {
                return cat;
            }
        }
    }
    let mime = mime.unwrap_or("").to_ascii_lowercase();
    let mime = mime.split(';').next().unwrap_or("").trim();
    if mime.starts_with("video/") {
        Category::Video
    } else if mime.starts_with("audio/") {
        Category::Music
    } else if mime.starts_with("image/") {
        Category::Images
    } else if mime == "application/pdf" || mime.starts_with("text/") {
        Category::Documents
    } else if matches!(
        mime,
        "application/zip"
            | "application/x-tar"
            | "application/gzip"
            | "application/x-7z-compressed"
            | "application/x-xz"
            | "application/zstd"
            | "application/vnd.rar"
    ) {
        Category::Archives
    } else {
        Category::Other
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mkv_is_video() {
        assert_eq!(category_for("Film.MKV", None), Category::Video);
        assert_eq!(category_for("song.flac", None), Category::Music);
        assert_eq!(category_for("linux.iso", None), Category::Programs);
        assert_eq!(category_for("src.tar.gz", None), Category::Archives);
        assert_eq!(category_for("noext", Some("video/mp4")), Category::Video);
        assert_eq!(category_for("noext", None), Category::Other);
    }

    #[test]
    fn parse_roundtrip() {
        for c in Category::ALL {
            assert_eq!(Category::parse(c.as_str()), c);
        }
    }
}
