//! Jumping from one Warsha app to another, with the work when there is some to carry.
//!
//! Each running app keeps a small file fresh in `link/<app>/` and looks there for requests, so a
//! jump brings the open window forward instead of starting the program again. An app that isn't
//! running is started, and finds the request when it is ready. Only paths travel; the files are
//! the user's own.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::apps::App;
use crate::paths::{suite_dir, write_whole};

/// What another app asked this one for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Request {
    /// The app the user came from.
    pub from: String,
    /// The work it brings, if any.
    #[serde(default)]
    pub file: Option<String>,
    /// Unix seconds.
    pub at: u64,
}

/// A window whose file is older than this is gone.
const ALIVE: Duration = Duration::from_secs(8);
const BEAT: Duration = Duration::from_secs(2);
const LOOK: Duration = Duration::from_millis(250);
/// A request older than this was for a window that never came; it isn't acted on later.
const STALE_SECS: u64 = 120;

fn dir(app: &str) -> PathBuf {
    suite_dir().join("link").join(app)
}

/// Is a window of `app` open?
pub fn running(app: &str) -> bool {
    let Ok(entries) = std::fs::read_dir(dir(app)) else { return false };
    entries.flatten().any(|e| {
        e.file_name().to_string_lossy().starts_with("alive-")
            && e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age < ALIVE)
    })
}

/// The mailbox of this window: taken by a thread that lives as long as the app.
pub struct Mailbox {
    rx: Receiver<Request>,
    alive: PathBuf,
}

impl Mailbox {
    pub fn open(app: &str, ctx: egui::Context) -> Self {
        let (tx, rx) = channel();
        let dir = dir(app);
        let alive = dir.join(format!("alive-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(&alive, b"");
        let beat = alive.clone();
        let spawned = std::thread::Builder::new().name("warsha-link".into()).spawn(move || watch(&dir, &beat, &tx, &ctx));
        if let Err(e) = spawned {
            log::warn!("app link: {e}");
        }
        Self { rx, alive }
    }

    pub fn next(&self) -> Option<Request> {
        self.rx.try_recv().ok()
    }
}

impl Drop for Mailbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.alive);
    }
}

fn watch(dir: &Path, alive: &Path, tx: &Sender<Request>, ctx: &egui::Context) {
    let mut since_beat = Duration::ZERO;
    loop {
        for r in take(dir) {
            if tx.send(r).is_err() {
                return;
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            ctx.request_repaint();
        }
        std::thread::sleep(LOOK);
        since_beat += LOOK;
        if since_beat >= BEAT {
            since_beat = Duration::ZERO;
            // The window closed and took its file with it.
            if !alive.exists() || std::fs::write(alive, b"").is_err() {
                return;
            }
        }
    }
}

/// The requests waiting in `dir`, oldest first. Renaming a request before reading it settles which
/// window gets it when two of the same app are open.
fn take(dir: &Path) -> Vec<Request> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut files: Vec<PathBuf> =
        entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
    files.sort();
    let now = crate::recents::now();
    files
        .into_iter()
        .filter_map(|f| {
            let mine = f.with_extension(format!("taken{}", std::process::id()));
            std::fs::rename(&f, &mine).ok()?;
            let bytes = std::fs::read(&mine);
            let _ = std::fs::remove_file(&mine);
            serde_json::from_slice::<Request>(&bytes.ok()?).ok()
        })
        .filter(|r| now.saturating_sub(r.at) < STALE_SECS)
        .collect()
}

/// Is a request waiting for `app`? (At start-up: the start screen stays closed for it.)
pub fn waiting(app: &str) -> bool {
    std::fs::read_dir(dir(app)).is_ok_and(|e| e.flatten().any(|e| e.path().extension().is_some_and(|x| x == "json")))
}

/// Why a jump didn't happen.
#[derive(Debug, PartialEq, Eq)]
pub enum JumpError {
    NotInstalled,
    Failed(String),
}

/// Bring `to` forward, starting it when it isn't open, with `file` when there is one.
pub fn jump(from: &str, to: &App, file: Option<&Path>) -> Result<(), JumpError> {
    let open = running(to.id);
    let exe = if open { None } else { Some(find(to).ok_or(JumpError::NotInstalled)?) };
    let request = Request { from: from.into(), file: file.map(|f| f.to_string_lossy().into_owned()), at: crate::recents::now() };
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let path = dir(to.id).join(format!("{stamp:020}-{}.json", std::process::id()));
    let bytes = serde_json::to_vec(&request).map_err(|e| JumpError::Failed(e.to_string()))?;
    write_whole(&path, &bytes).map_err(|e| JumpError::Failed(e.to_string()))?;
    let_it_come_forward();
    let Some(exe) = exe else { return Ok(()) };
    start(&exe).map_err(|e| {
        let _ = std::fs::remove_file(&path);
        JumpError::Failed(e.to_string())
    })
}

/// Windows lets a program take the foreground only when the one in front allows it.
#[cfg(windows)]
fn let_it_come_forward() {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn AllowSetForegroundWindow(process: u32) -> i32;
    }
    const ANY: u32 = u32::MAX;
    // SAFETY: a plain call with a documented constant; it touches no memory of ours.
    let _ = unsafe { AllowSetForegroundWindow(ANY) };
}

#[cfg(not(windows))]
fn let_it_come_forward() {}

fn start(exe: &Path) -> std::io::Result<()> {
    start_with(exe, None)
}

fn start_with(exe: &Path, env: Option<(&str, &str)>) -> std::io::Result<()> {
    let mut c = if exe.extension().is_some_and(|e| e == "app") {
        let mut c = std::process::Command::new("open");
        c.arg("-a").arg(exe);
        c
    } else {
        std::process::Command::new(exe)
    };
    // An AppImage's own libraries must not reach the next program.
    for k in ["LD_LIBRARY_PATH", "APPDIR", "APPIMAGE", "ARGV0"] {
        if std::env::var_os("APPIMAGE").is_some() {
            c.env_remove(k);
        }
    }
    if let Some((k, v)) = env {
        c.env(k, v);
    }
    c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    c.spawn().map(|_| ())
}

/// Is `app` on this computer?
pub fn installed(app: &App) -> bool {
    find(app).is_some()
}

/// The program of `app`: next to this one (Warsha's installers put the apps side by side), then
/// where they are installed by default.
pub fn find(app: &App) -> Option<PathBuf> {
    let me = std::env::current_exe().ok()?;
    candidates(app, &me).into_iter().find(|p| p.exists()).or_else(|| appimage(app))
}

/// The hub that installs the apps.
pub fn hub() -> Option<PathBuf> {
    find(&App { id: "warsha", en: "Warsha", ..crate::apps::APPS[0] })
}

/// Open the hub on its page for linking the apps to Claude, ChatGPT and Gemini.
pub fn open_hub_ai() -> bool {
    hub().is_some_and(|p| start_with(&p, Some(("WARSHA_OPEN", "ai"))).is_ok())
}

/// Open the hub, for an app that isn't installed yet.
pub fn open_hub() -> bool {
    hub().is_some_and(|p| start(&p).is_ok())
}

fn candidates(app: &App, me: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let file = format!("{}{}", app.id, std::env::consts::EXE_SUFFIX);
    let here = me.parent();
    if cfg!(target_os = "macos") {
        let bundle = format!("{}.app", app.en);
        // …/Satr.app/Contents/MacOS/satr
        if let Some(apps) = me.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).and_then(Path::parent) {
            out.push(apps.join(&bundle));
        }
        out.push(Path::new("/Applications").join(&bundle));
        if let Some(h) = std::env::var_os("HOME") {
            out.push(Path::new(&h).join("Applications").join(&bundle));
        }
    }
    if let Some(here) = here {
        out.push(here.join(&file));
        if let Some(suite) = here.parent() {
            out.push(suite.join(app.en).join(&file));
            out.push(suite.join(app.id).join(&file));
        }
    }
    if cfg!(windows) {
        for var in ["ProgramW6432", "ProgramFiles", "ProgramFiles(x86)"] {
            if let Some(p) = std::env::var_os(var) {
                out.push(Path::new(&p).join("Warsha").join(app.en).join(&file));
            }
        }
        if let Some(p) = std::env::var_os("LOCALAPPDATA") {
            let p = Path::new(&p);
            out.push(p.join("Programs").join("Warsha").join(app.en).join(&file));
            out.push(p.join("Warsha").join("apps").join(&file));
            out.push(p.join("Warsha").join("apps").join(app.id).join(&file));
        }
    } else {
        for d in ["/usr/bin", "/usr/local/bin"] {
            out.push(Path::new(d).join(&file));
        }
        if let Some(h) = std::env::var_os("HOME") {
            out.push(Path::new(&h).join(".local/bin").join(&file));
        }
    }
    out.retain(|p| p != me);
    out
}

/// `satr-2.3.0-linux-x86_64.AppImage` in the usual folders, the last by name.
fn appimage(app: &App) -> Option<PathBuf> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let beside = std::env::var_os("APPIMAGE").map(PathBuf::from).and_then(|p| p.parent().map(Path::to_path_buf));
    let prefix = format!("{}-", app.id);
    beside.into_iter().chain([home.join("Applications"), home.join("AppImages")]).find_map(|d| {
        let mut found: Vec<PathBuf> = std::fs::read_dir(d)
            .ok()?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&prefix)) && p.extension().is_some_and(|e| e == "AppImage"))
            .collect();
        found.sort();
        found.pop()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_reaches_the_window_once() {
        let d = std::env::temp_dir().join(format!("warsha-link-test-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let r = Request { from: "reesha".into(), file: Some("/tmp/a.png".into()), at: crate::recents::now() };
        write_whole(&d.join("1.json"), &serde_json::to_vec(&r).unwrap()).unwrap();
        let old = Request { at: 5, ..r.clone() };
        write_whole(&d.join("2.json"), &serde_json::to_vec(&old).unwrap()).unwrap();
        assert_eq!(take(&d), vec![r]);
        assert!(take(&d).is_empty());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn the_apps_are_looked_for_side_by_side() {
        let me = Path::new("/opt/Warsha/Satr/satr");
        let c = candidates(crate::apps::app("kashf"), me);
        assert!(c.contains(&PathBuf::from("/opt/Warsha/Kashf").join(format!("kashf{}", std::env::consts::EXE_SUFFIX))));
        assert!(!candidates(crate::apps::app("satr"), me).contains(&me.to_path_buf()));
    }
}
