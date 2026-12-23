//! The files each app opened or saved lately, newest first (`recents/<app>.json`).

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

const MAX: usize = 24;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Recent {
    pub path: String,
    /// Unix seconds.
    pub at: u64,
}

impl Recent {
    pub fn title(&self) -> String {
        let p = std::path::Path::new(&self.path);
        p.file_stem().or_else(|| p.file_name()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| self.path.clone())
    }

    pub fn ext(&self) -> String {
        std::path::Path::new(&self.path).extension().map(|e| e.to_string_lossy().to_uppercase()).unwrap_or_default()
    }

    pub fn folder(&self) -> String {
        std::path::Path::new(&self.path).parent().and_then(|p| p.file_name()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
    }
}

#[derive(Debug, Default)]
pub struct Recents {
    file: PathBuf,
    pub list: Vec<Recent>,
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

impl Recents {
    pub fn load(app: &str) -> Self {
        let mut r = Self { file: crate::paths::suite_dir().join("recents").join(format!("{app}.json")), list: Vec::new() };
        r.reload();
        r
    }

    /// Read the list again (another window may have added to it), without the files that are gone.
    pub fn reload(&mut self) {
        let read: Option<Vec<Recent>> = std::fs::read(&self.file).ok().and_then(|b| serde_json::from_slice(&b).ok());
        self.list = read.unwrap_or_default();
        self.list.retain(|r| std::path::Path::new(&r.path).exists());
    }

    /// Put `path` first.
    pub fn note(&mut self, path: &str) {
        self.reload();
        self.list.retain(|r| r.path != path);
        self.list.insert(0, Recent { path: path.to_string(), at: now() });
        self.list.truncate(MAX);
        self.save();
    }

    /// Add what the app itself remembered before the suite kept a list, oldest call last.
    pub fn seed(&mut self, paths: &[String]) {
        if !self.list.is_empty() {
            return;
        }
        for p in paths.iter().filter(|p| std::path::Path::new(p.as_str()).exists()).take(MAX) {
            let at = std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
            self.list.push(Recent { path: p.clone(), at });
        }
        if !self.list.is_empty() {
            self.save();
        }
    }

    /// Take `path` off the list; the file itself stays.
    pub fn forget(&mut self, path: &str) {
        self.list.retain(|r| r.path != path);
        self.save();
    }

    fn save(&self) {
        let Ok(bytes) = serde_json::to_vec_pretty(&self.list) else { return };
        if let Err(e) = crate::paths::write_whole(&self.file, &bytes) {
            log::warn!("recent files: {e}");
        }
    }
}

/// "قبل 5 دقائق" / "5 minutes ago".
pub fn ago(at: u64, now: u64, arabic: bool) -> String {
    let s = now.saturating_sub(at);
    let (n, unit) = match s {
        0..=59 => return if arabic { "الآن".into() } else { "just now".into() },
        60..=3599 => (s / 60, 0),
        3600..=86_399 => (s / 3600, 1),
        86_400..=2_591_999 => (s / 86_400, 2),
        2_592_000..=31_535_999 => (s / 2_592_000, 3),
        _ => (s / 31_536_000, 4),
    };
    if arabic {
        const FORMS: [[&str; 4]; 5] = [
            ["دقيقة", "دقيقتين", "دقائق", "دقيقة"],
            ["ساعة", "ساعتين", "ساعات", "ساعة"],
            ["يوم", "يومين", "أيام", "يومًا"],
            ["شهر", "شهرين", "أشهر", "شهرًا"],
            ["سنة", "سنتين", "سنوات", "سنة"],
        ];
        let [one, two, few, many] = FORMS[unit];
        match n {
            1 => format!("قبل {one}"),
            2 => format!("قبل {two}"),
            3..=10 => format!("قبل {n} {few}"),
            _ => format!("قبل {n} {many}"),
        }
    } else {
        let u = ["minute", "hour", "day", "month", "year"][unit];
        format!("{n} {u}{} ago", if n == 1 { "" } else { "s" })
    }
}

#[cfg(test)]
mod tests {
    use super::ago;

    #[test]
    fn arabic_counts() {
        assert_eq!(ago(0, 60, true), "قبل دقيقة");
        assert_eq!(ago(0, 7200, true), "قبل ساعتين");
        assert_eq!(ago(0, 5 * 86_400, true), "قبل 5 أيام");
        assert_eq!(ago(0, 12 * 86_400, true), "قبل 12 يومًا");
        assert_eq!(ago(0, 3600, false), "1 hour ago");
    }
}
