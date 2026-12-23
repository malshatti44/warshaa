//! Warsha (ورشة): what the twelve apps share — Mohammad Al Shatti, malshatti.com.
//!
//! - the **suite bar** under every app's title bar: home, new, open, save, export, the assistant,
//!   العربية / English in one press, and the other apps;
//! - the **start screen** every app opens on: start something new (blank or from a size), open a
//!   file, or carry on with a recent one. Nothing old opens by itself;
//! - **jumping** to another app, bringing the work along where the two apps can share it (`link`).
//!
//! In an app (`suite_panel.rs` there): fill a [`View`] each frame, call [`Suite::bar`] under the
//! title bar and [`Suite::home`] over the rest, and do what the [`Action`] says with the app's own
//! commands. Off until [`Suite::enable`], so tests and the browser edition see the plain app.

pub mod apps;
mod bar;
mod home;
mod icons;
pub mod link;
pub mod paths;
pub mod recents;

use std::path::PathBuf;

/// Tiles in one row of the switcher.
pub(crate) const APPS_PER_ROW: usize = 4;

pub use apps::{App, app, handoff};
pub use link::Request;

/// The interface language, as far as the suite is concerned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Ar,
    En,
    /// One of an app's other languages: the bar speaks English and leaves the choice alone.
    Other,
}

/// A new document the start screen offers.
#[derive(Clone, Copy, Debug)]
pub struct Template {
    pub id: &'static str,
    pub ar: &'static str,
    pub en: &'static str,
    /// Under the name: a size, a paper, what it is for.
    pub note_ar: &'static str,
    pub note_en: &'static str,
    /// Width over height of the little page drawn on the card.
    pub ratio: f32,
}

impl Template {
    pub const fn new(id: &'static str, ar: &'static str, en: &'static str, note: (&'static str, &'static str), ratio: f32) -> Self {
        Self { id, ar, en, note_ar: note.0, note_en: note.1, ratio }
    }
}

/// A format the export menu offers.
#[derive(Clone, Copy, Debug)]
pub struct Export {
    pub id: &'static str,
    pub ar: &'static str,
    pub en: &'static str,
    /// The file extension shown beside the name.
    pub ext: &'static str,
}

impl Export {
    pub const fn new(id: &'static str, ar: &'static str, en: &'static str, ext: &'static str) -> Self {
        Self { id, ar, en, ext }
    }
}

/// What the app shows now.
pub struct View<'a> {
    pub lang: Lang,
    /// The open document's name; `None` with nothing open.
    pub title: Option<String>,
    /// Its file, once it has one.
    pub path: Option<String>,
    /// Is there anything in it worth carrying to another app?
    pub has_work: bool,
    pub assistant_open: bool,
    pub templates: &'a [Template],
    pub exports: &'a [Export],
    /// "Open" and "New" say what they mean in an app that works in a library (طيف).
    pub words: Words,
}

#[derive(Clone, Copy, Debug)]
pub struct Words {
    pub new: (&'static str, &'static str),
    pub open: (&'static str, &'static str),
    pub recent: (&'static str, &'static str),
}

impl Default for Words {
    fn default() -> Self {
        Self { new: ("جديد", "New"), open: ("فتح", "Open"), recent: ("المشاريع الأخيرة", "Recent projects") }
    }
}

/// What the user asked for; the app does it.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// A new document from the template with this id (`""`: the plain one).
    New(&'static str),
    Open,
    OpenPath(String),
    Save,
    Export(&'static str),
    /// Arabic (`true`) or English.
    Language(bool),
    Assistant,
    /// Write the work to this file; the suite then opens `to` with it ([`Suite::carried`]).
    Carry { to: &'static str, file: PathBuf },
    /// Another app sent this file: open it, place it or import it.
    Receive { from: String, file: String },
}

/// One app's suite bar, start screen and link to the others.
pub struct Suite {
    app: &'static App,
    enabled: bool,
    home: bool,
    recents: recents::Recents,
    /// The document last put in the recent files, to notice the next one.
    noted: Option<String>,
    /// The document that was open when the start screen came up: another one closes it.
    under: Option<(Option<String>, Option<String>)>,
    mailbox: Option<link::Mailbox>,
    /// The language last seen in the app, to tell the other apps when the user changes it.
    lang: Option<Lang>,
    /// A line for the user under the bar (an app that isn't installed, a failed jump), and when it goes.
    notice: Option<(String, f64)>,
    /// Which apps are on this computer, looked up when the switcher opens.
    installed: Vec<&'static str>,
}

impl Suite {
    /// The suite for the app `id`, off until [`Self::enable`].
    pub fn new(id: &str) -> Self {
        Self {
            app: app(id),
            enabled: false,
            home: false,
            recents: recents::Recents::default(),
            noted: None,
            under: None,
            mailbox: None,
            lang: None,
            notice: None,
            installed: Vec::new(),
        }
    }

    /// Turn it on for a window: `home` opens the start screen (nothing was asked to open).
    pub fn enable(&mut self, ctx: &egui::Context, home: bool) {
        self.enabled = true;
        self.recents = recents::Recents::load(self.app.id);
        self.home = home && !link::waiting(self.app.id);
        self.mailbox = Some(link::Mailbox::open(self.app.id, ctx.clone()));
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// The app's own recent files, for the first run with the suite.
    pub fn seed_recents(&mut self, paths: &[String]) {
        self.recents.seed(paths);
    }

    pub fn home_open(&self) -> bool {
        self.enabled && self.home
    }

    pub fn open_home(&mut self) {
        if self.enabled {
            self.home = true;
            self.under = None;
            self.recents.reload();
        }
    }

    pub fn close_home(&mut self) {
        self.home = false;
        self.under = None;
    }

    /// Tell the user something under the bar.
    pub fn notice(&mut self, text: impl Into<String>, ctx: &egui::Context) {
        self.notice = Some((text.into(), ctx.input(|i| i.time) + 7.0));
        ctx.request_repaint();
    }

    /// Before the app reads its keys: with the start screen up, plain keys (tools, Delete, typing)
    /// must not reach the document behind it. Shortcuts with Ctrl or ⌘ still work.
    pub fn filter_input(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        if !self.home_open() || ctx.memory(|m| m.focused().is_some()) {
            return;
        }
        raw.events.retain(|e| match e {
            egui::Event::Key { modifiers, .. } => modifiers.command || modifiers.ctrl,
            egui::Event::Text(_) | egui::Event::Paste(_) | egui::Event::Cut => false,
            _ => true,
        });
    }

    /// The file asked for by [`Action::Carry`] is written (or why it couldn't be): open the app.
    pub fn carried(&mut self, to: &str, file: &std::path::Path, result: Result<(), String>, arabic: bool, ctx: &egui::Context) {
        let target = app(to);
        match result {
            Ok(()) if file.is_file() => self.jump(target, Some(file), arabic, ctx),
            Ok(()) => self.notice(if arabic { "تعذّر حفظ العمل لنقله." } else { "The work couldn't be written to carry it over." }, ctx),
            Err(e) => {
                log::warn!("carry to {to}: {e}");
                let text = if arabic { format!("تعذّر نقل العمل إلى {}: {e}", target.ar) } else { format!("Couldn't carry the work to {}: {e}", target.en) };
                self.notice(text, ctx);
            }
        }
    }

    fn jump(&mut self, to: &'static App, file: Option<&std::path::Path>, arabic: bool, ctx: &egui::Context) {
        let text = match link::jump(self.app.id, to, file) {
            Ok(()) if arabic => format!("يُفتح {}…", to.ar),
            Ok(()) => format!("Opening {}…", to.en),
            Err(link::JumpError::NotInstalled) => {
                let hub = link::open_hub();
                match (arabic, hub) {
                    (true, true) => format!("{} غير مثبّت على جهازك. ثبّته من نافذة ورشة التي فُتحت.", to.ar),
                    (true, false) => format!("{} غير مثبّت على جهازك. نزّله من malshatti.com/apps", to.ar),
                    (false, true) => format!("{} isn't installed. Warsha is open to install it.", to.en),
                    (false, false) => format!("{} isn't installed. Get it from malshatti.com/apps", to.en),
                }
            }
            Err(link::JumpError::Failed(e)) if arabic => format!("تعذّر فتح {}: {e}", to.ar),
            Err(link::JumpError::Failed(e)) => format!("Couldn't open {}: {e}", to.en),
        };
        self.notice(text, ctx);
    }

    /// Once a frame, before drawing: requests from other apps, a language chosen in another app,
    /// recent files, and closing the start screen when a document opens by any other way.
    fn tick(&mut self, view: &View<'_>) -> Option<Action> {
        let now = (view.title.clone(), view.path.clone());
        // With nothing open there is only the start screen to show.
        if view.title.is_none() {
            self.home = true;
        }
        if self.home {
            match &self.under {
                None => self.under = Some(now),
                Some(before) if *before != now && view.title.is_some() => self.close_home(),
                Some(_) => {}
            }
        }
        if view.path != self.noted {
            self.noted = view.path.clone();
            if let Some(p) = &view.path {
                self.recents.note(p);
            }
        }
        if let Some(r) = self.mailbox.as_ref().and_then(link::Mailbox::next)
            && let Some(file) = r.file
        {
            self.close_home();
            return Some(Action::Receive { from: r.from, file });
        }
        self.shared_language(view.lang)
    }

    /// One language for the whole suite: the last one picked in any app. An app follows it when it
    /// starts, and passes on the user's later choices.
    fn shared_language(&mut self, lang: Lang) -> Option<Action> {
        let file = paths::suite_dir().join("language");
        let first = self.lang.is_none();
        if first && lang != Lang::Other {
            let shared = std::fs::read_to_string(&file).ok();
            let want = match shared.as_deref().map(str::trim) {
                Some("ar") => Lang::Ar,
                Some("en") => Lang::En,
                _ => lang,
            };
            self.lang = Some(want);
            return (want != lang).then_some(Action::Language(want == Lang::Ar));
        }
        if self.lang != Some(lang) {
            self.lang = Some(lang);
            let code = match lang {
                Lang::Ar => "ar",
                Lang::En => "en",
                Lang::Other => return None,
            };
            if let Err(e) = paths::write_whole(&file, code.as_bytes()) {
                log::warn!("suite language: {e}");
            }
        }
        None
    }
}
