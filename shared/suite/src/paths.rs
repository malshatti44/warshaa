//! Where the suite keeps its own small files, and where a jump puts the work it carries.

use std::path::PathBuf;

fn env(k: &str) -> Option<PathBuf> {
    std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn home() -> Option<PathBuf> {
    env(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
}

/// `suite` in Warsha's data folder: `%LOCALAPPDATA%\Warsha`, `~/Library/Application Support/Warsha`
/// or `$XDG_DATA_HOME/warsha`. `WARSHA_SUITE_DIR` replaces it (tests).
pub fn suite_dir() -> PathBuf {
    if let Some(d) = env("WARSHA_SUITE_DIR") {
        return d;
    }
    let base = if cfg!(windows) {
        env("LOCALAPPDATA").map(|p| p.join("Warsha"))
    } else if cfg!(target_os = "macos") {
        home().map(|h| h.join("Library").join("Application Support").join("Warsha"))
    } else {
        env("XDG_DATA_HOME").or_else(|| home().map(|h| h.join(".local").join("share"))).map(|p| p.join("warsha"))
    };
    base.unwrap_or_else(|| std::env::temp_dir().join("Warsha")).join("suite")
}

/// `Documents/Warsha/Transfers`: files carried from one app to another. They stay, because a video
/// or a layout keeps pointing at the picture it was given.
pub fn transfers_dir() -> PathBuf {
    let documents = home().map(|h| h.join("Documents")).filter(|d| d.is_dir()).or_else(home).unwrap_or_else(std::env::temp_dir);
    documents.join("Warsha").join("Transfers")
}

/// A free file name in [`transfers_dir`] for the document `title`.
pub fn transfer_file(title: &str, ext: &str) -> PathBuf {
    let stem: String = file_stem(title).chars().map(|c| if c.is_control() || "\\/:*?\"<>|".contains(c) { '-' } else { c }).take(60).collect();
    let stem = stem.trim().trim_matches('.').trim();
    let stem = if stem.is_empty() { "Untitled" } else { stem };
    let dir = transfers_dir();
    let _ = std::fs::create_dir_all(&dir);
    let first = dir.join(format!("{stem}.{ext}"));
    if !first.exists() {
        return first;
    }
    (2..10_000).map(|n| dir.join(format!("{stem} {n}.{ext}"))).find(|p| !p.exists()).unwrap_or(first)
}

/// `title` without a file extension (a dot followed by up to nine letters or digits).
pub fn file_stem(title: &str) -> &str {
    match title.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && (1..=9).contains(&ext.len()) && ext.chars().all(|c| c.is_ascii_alphanumeric()) => stem,
        _ => title,
    }
}

/// Write `bytes` so that a reader never sees half a file.
pub fn write_whole(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::file_stem;

    #[test]
    fn stems() {
        assert_eq!(file_stem("تقرير المدرسة.docx"), "تقرير المدرسة");
        assert_eq!(file_stem("v1.2 final"), "v1.2 final");
        assert_eq!(file_stem(".hidden"), ".hidden");
        assert_eq!(file_stem("Book1"), "Book1");
    }
}
