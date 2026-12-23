//! The Warsha suite (ورشة) in Sada: the bar under the title bar, the start screen, and what
//! their buttons do here (`warsha_suite`).

use serde_json::json;
use warsha_suite::{Action, Export, Lang, Template, View, Words};

use crate::SoundApp;

const TEMPLATES: &[Template] = &[
    Template::new("48000", "مشروع فيديو", "For video", ("48 kHz", "48 kHz"), 1.6),
    Template::new("44100", "مشروع موسيقى", "For music", ("44.1 kHz", "44.1 kHz"), 1.6),
];

const EXPORTS: &[Export] = &[
    Export::new("m4a", "صوت M4A للجوال والمشاركة", "M4A for phones and sharing", "m4a"),
    Export::new("wav", "صوت WAV بجودة كاملة", "WAV, full quality", "wav"),
    Export::new("flac", "صوت FLAC مضغوط بلا فقد", "FLAC, lossless", "flac"),
];

fn view(app: &SoundApp) -> View<'static> {
    let s = app.engine.session();
    View {
        lang: if crate::i18n::is_arabic() { Lang::Ar } else { Lang::En },
        title: Some(s.name.clone()),
        path: app.engine.path.clone(),
        has_work: app.engine.path.is_some() || !s.tracks.is_empty(),
        assistant_open: app.assistant.open,
        templates: TEMPLATES,
        exports: EXPORTS,
        words: Words::default(),
    }
}

/// The bar, under the title bar; returns what is left of the window for the start screen.
pub fn bar(app: &mut SoundApp, ui: &mut egui::Ui) -> egui::Rect {
    let v = view(app);
    if let Some(a) = app.suite.bar(ui, &v) {
        act(app, ui.ctx(), a);
    }
    ui.available_rect_before_wrap()
}

/// The start screen over `rect`, when it is up.
pub fn home(app: &mut SoundApp, ui: &mut egui::Ui, rect: egui::Rect) {
    let v = view(app);
    if let Some(a) = app.suite.home(ui, rect, &v) {
        act(app, ui.ctx(), a);
    }
}

fn act(app: &mut SoundApp, ctx: &egui::Context, action: Action) {
    let ar = crate::i18n::is_arabic();
    // `run` puts an error on the status line itself.
    let _ = match action {
        Action::New(rate) => {
            let rate: u32 = rate.parse().unwrap_or(48_000);
            let name = if ar { "بدون عنوان" } else { "Untitled" };
            crate::dialogs::run_or_ask(app, "session.new", json!({"name": name, "sample_rate": rate}))
        }
        Action::Open => match app.services.pick_open.as_ref().and_then(|pick| pick("", &[])) {
            Some(p) => open(app, &p),
            None => Ok(json!(null)),
        },
        Action::OpenPath(p) | Action::Receive { file: p, .. } => open(app, &p),
        Action::Save if app.engine.path.is_some() => app.run("session.save", json!({})),
        Action::Save => {
            let name = format!("{}.sada", app.engine.session().name);
            match app.services.pick_save.as_ref().and_then(|pick| pick("session.save_as", &name)) {
                // The picker asked before replacing a file.
                Some(p) => app.run("session.save_as", json!({"path": p, "replace": true})),
                None => Ok(json!(null)),
            }
        }
        Action::Export(ext) => {
            let name = format!("{}.{ext}", app.engine.session().name);
            match app.services.pick_save.as_ref().and_then(|pick| pick("file.bounce_mix", &name)) {
                Some(p) => {
                    let mut q = json!({"path": p, "format": ext});
                    if ext == "m4a" {
                        q["fold_down"] = json!("stereo");
                    }
                    app.run("file.bounce_mix", q)
                }
                None => Ok(json!(null)),
            }
        }
        Action::Language(arabic) => {
            crate::i18n::set_arabic(arabic);
            Ok(json!(null))
        }
        Action::Assistant => {
            app.assistant.toggle();
            Ok(json!(null))
        }
        Action::Carry { to, file } => {
            let r = app.run("file.bounce_mix", json!({"path": file.to_string_lossy(), "format": "wav"})).map(|_| ());
            app.suite.carried(to, &file, r, ar, ctx);
            Ok(json!(null))
        }
    };
    ctx.request_repaint();
}

/// Sessions open (asking about unsaved changes first); sound and MIDI files are imported.
pub fn open(app: &mut SoundApp, p: &str) -> Result<serde_json::Value, String> {
    let lower = p.to_ascii_lowercase();
    // ".scraft": sessions from Warsha 2.1 and earlier.
    if lower.ends_with(".sada") || lower.ends_with(".scraft") {
        crate::dialogs::run_or_ask(app, "session.open", json!({"path": p}))
    } else if lower.ends_with(".mid") || lower.ends_with(".midi") || lower.ends_with(".smf") {
        app.run("file.import_midi", json!({"path": p}))
    } else {
        let at = app.engine.session().edit.selection.start;
        app.run("file.import_audio", json!({"path": p, "at": at}))
    }
}
