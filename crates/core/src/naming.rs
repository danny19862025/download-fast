use percent_encoding::percent_decode_str;
use std::fs::OpenOptions;
use std::io;
use std::path::{Path, PathBuf};

const MULTI_EXT: &[&str] = &[".tar.gz", ".tar.xz", ".tar.bz2", ".tar.zst", ".tar.lz"];

/// Choose a file name from the Content-Disposition header or the URL path.
pub fn filename_from(url: &str, content_disposition: Option<&str>) -> String {
    if let Some(name) = content_disposition.and_then(parse_content_disposition) {
        let s = sanitize(&name);
        if s != "download" {
            return s;
        }
    }
    let from_url = url::Url::parse(url).ok().and_then(|u| {
        u.path_segments()
            .and_then(|mut segs| segs.rfind(|s| !s.is_empty()).map(|s| s.to_string()))
    });
    match from_url {
        Some(seg) => sanitize(&percent_decode_str(&seg).decode_utf8_lossy()),
        None => "download".into(),
    }
}

fn parse_content_disposition(v: &str) -> Option<String> {
    let mut plain = None;
    for part in v.split(';') {
        let part = part.trim();
        let lower = part.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("filename*=").map(|_| &part[10..]) {
            // RFC 5987: charset'lang'percent-encoded
            let rest = rest.trim().trim_matches('"');
            let value = match rest.splitn(3, '\'').collect::<Vec<_>>().as_slice() {
                [_, _, v] => *v,
                _ => rest,
            };
            let decoded = percent_decode_str(value).decode_utf8_lossy().to_string();
            if !decoded.is_empty() {
                return Some(decoded);
            }
        } else if lower.starts_with("filename=") {
            let raw = part[9..].trim();
            let raw = raw.strip_prefix('"').and_then(|r| r.strip_suffix('"')).unwrap_or(raw);
            if !raw.is_empty() {
                plain = Some(raw.to_string());
            }
        }
    }
    plain
}

/// Make a name safe to use as a single path component.
pub fn sanitize(name: &str) -> String {
    let mut out: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    out = out.trim().trim_start_matches('.').trim().to_string();
    if out.len() > 200 {
        let mut cut = 200;
        while !out.is_char_boundary(cut) {
            cut -= 1;
        }
        out.truncate(cut);
    }
    if out.is_empty() {
        "download".into()
    } else {
        out
    }
}

fn split_ext(name: &str) -> (&str, &str) {
    let lower = name.to_ascii_lowercase();
    for m in MULTI_EXT {
        if lower.ends_with(m) && name.len() > m.len() {
            let at = name.len() - m.len();
            return (&name[..at], &name[at..]);
        }
    }
    match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    }
}

/// `name` for n == 0, otherwise `stem (n).ext`.
pub fn candidate(name: &str, n: u32) -> String {
    if n == 0 {
        return name.to_string();
    }
    let (stem, ext) = split_ext(name);
    format!("{stem} ({n}){ext}")
}

fn taken(dir: &Path, name: &str) -> bool {
    dir.join(name).exists() || dir.join(format!("{name}.part")).exists()
}

/// First free name in `dir`, counting both finished files and `.part` files.
pub fn unique_path(dir: &Path, name: &str) -> PathBuf {
    for n in 0..100_000 {
        let c = candidate(name, n);
        if !taken(dir, &c) {
            return dir.join(c);
        }
    }
    dir.join(name)
}

/// Reserve a free name by atomically creating its `.part` file. Returns the final name.
pub fn reserve(dir: &Path, name: &str) -> io::Result<String> {
    std::fs::create_dir_all(dir)?;
    for n in 0..100_000 {
        let c = candidate(name, n);
        if dir.join(&c).exists() {
            continue;
        }
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(dir.join(format!("{c}.part")))
        {
            Ok(_) => return Ok(c),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::new(io::ErrorKind::Other, "no free file name"))
}

/// First name whose final file does not exist (used at rename time; our own .part is ignored).
pub fn free_final_name(dir: &Path, name: &str) -> String {
    for n in 0..100_000 {
        let c = candidate(name, n);
        if !dir.join(&c).exists() {
            return c;
        }
    }
    name.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_disposition_utf8() {
        assert_eq!(
            filename_from(
                "http://x/y",
                Some("attachment; filename=\"a.txt\"; filename*=UTF-8''r%C3%A9sum%C3%A9.pdf")
            ),
            "résumé.pdf"
        );
        assert_eq!(
            filename_from("http://x/y", Some("attachment; filename=\"report final.pdf\"")),
            "report final.pdf"
        );
        assert_eq!(filename_from("http://x/dir/My%20File.zip?x=1", None), "My File.zip");
        assert_eq!(filename_from("http://x/", None), "download");
        assert_eq!(filename_from("http://x/a", Some("attachment; filename=\"../../etc/passwd\"")), "_.._etc_passwd");
    }

    #[test]
    fn sanitize_strips_dangerous() {
        assert_eq!(sanitize("..hidden"), "hidden");
        assert_eq!(sanitize("a/b\\c"), "a_b_c");
        assert_eq!(sanitize("   "), "download");
    }

    #[test]
    fn unique_name_on_collision() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.txt"), b"x").unwrap();
        assert_eq!(unique_path(dir.path(), "a.txt"), dir.path().join("a (1).txt"));
        std::fs::write(dir.path().join("src.tar.gz"), b"x").unwrap();
        assert_eq!(unique_path(dir.path(), "src.tar.gz"), dir.path().join("src (1).tar.gz"));
        let r1 = reserve(dir.path(), "b.bin").unwrap();
        let r2 = reserve(dir.path(), "b.bin").unwrap();
        assert_eq!(r1, "b.bin");
        assert_eq!(r2, "b (1).bin");
        assert_eq!(candidate("noext", 2), "noext (2)");
    }
}
