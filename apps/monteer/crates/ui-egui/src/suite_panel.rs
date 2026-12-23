//! The Warsha suite (ورشة) in Monteer: the bar under the title bar, the start screen, and what
//! their buttons do here (`warsha_suite`).

use serde_json::json;
use warsha_suite::{Action, Export, Lang, Template, View, Words};

use crate::MonteerApp;
use crate::i18n::Language;

const TEMPLATES: &[Template] = &[
    Template::new("wide", "فيديو عريض", "Wide video", ("1920 × 1080 · يوتيوب", "1920 × 1080 · YouTube"), 1.7778),
    Template::new("story", "ريلز وتيك توك", "Reels and TikTok", ("1080 × 1920", "1080 × 1920"), 0.5625),
    Template::new("square", "منشور مربع", "Square post", ("1080 × 1080", "1080 × 1080"), 1.0),
    Template::new("uhd", "فيديو 4K", "4K video", ("3840 × 2160", "3840 × 2160"), 1.7778),
];

const EXPORTS: &[Export] = &[
    Export::new("video", "فيديو جاهز للنشر", "Video ready to post", "mp4"),
    Export::new("frame", "صورة من الفيديو", "A picture from the video", "png"),
    Export::new("file.exportFcpxml", "مشروع Final Cut وDaVinci", "Final Cut and DaVinci project", "fcpxml"),
    Export::new("file.exportEdl", "قائمة مونتاج", "Edit decision list", "edl"),
];

fn view(app: &MonteerApp) -> View<'static> {
    let s = &app.session;
    let work = s.path.is_some() || s.is_dirty() || !s.project.items.is_empty();
    View {
        lang: match app.ui.language {
            Language::Ar => Lang::Ar,
            Language::En => Lang::En,
            _ => Lang::Other,
        },
        // A fresh window holds an empty untitled project: nothing to go back to.
        title: work.then(|| s.project.name.clone()),
        path: s.path.as_ref().map(|p| p.to_string()),
        has_work: work,
        assistant_open: app.assistant.open,
        templates: TEMPLATES,
        exports: EXPORTS,
        words: Words::default(),
    }
}

/// The bar at the top of `rect` (this window lays itself out by rectangles); returns the rest.
pub fn bar_in(app: &mut MonteerApp, ui: &mut egui::Ui, rect: egui::Rect) -> egui::Rect {
    if !app.suite.enabled() {
        return rect;
    }
    let v = view(app);
    let (rest, action) = app.suite.bar_in(ui, rect, &v);
    if let Some(a) = action {
        act(app, ui.ctx(), a);
    }
    rest
}

/// The start screen over `rect`, when it is up.
pub fn home(app: &mut MonteerApp, ui: &mut egui::Ui, rect: egui::Rect) {
    let v = view(app);
    if let Some(a) = app.suite.home(ui, rect, &v) {
        act(app, ui.ctx(), a);
    }
}

fn act(app: &mut MonteerApp, ctx: &egui::Context, action: Action) {
    let ar = app.ui.language == Language::Ar;
    let done = match action {
        Action::New(id) => {
            let (w, h) = match id {
                "story" => (1080, 1920),
                "square" => (1080, 1080),
                "uhd" => (3840, 2160),
                _ => (1920, 1080),
            };
            let name = if ar { "مشروع جديد" } else { "New project" };
            invoke(app, ctx, "file.newProject", json!({"name": name})).and_then(|()| {
                app.ui.mode = crate::state::Mode::Edit;
                let name = if ar { "المونتاج 1" } else { "Sequence 1" };
                invoke(app, ctx, "file.newSequence", json!({"name": name, "width": w, "height": h}))
            })
        }
        Action::Open => invoke(app, ctx, "file.open", json!({})),
        Action::OpenPath(p) => invoke(app, ctx, "file.open", json!({"path": p})),
        Action::Save => invoke(app, ctx, "file.save", json!({})),
        Action::Export("video") => {
            app.suite.close_home();
            app.ui.mode = crate::state::Mode::Export;
            Ok(())
        }
        Action::Export("frame") => invoke(app, ctx, "file.exportFrame", json!({})),
        Action::Export(id) => invoke(app, ctx, id, json!({})),
        Action::Language(arabic) => invoke(app, ctx, if arabic { "app.language.arabic" } else { "app.language.english" }, json!({})),
        Action::Assistant => {
            app.assistant.toggle();
            Ok(())
        }
        Action::Carry { to, file } => {
            let r = invoke(app, ctx, "file.exportFrame", json!({"path": file.to_string_lossy(), "format": "png", "target": "program"}));
            app.suite.carried(to, &file, r, ar, ctx);
            Ok(())
        }
        // A picture or a sound from another app joins the project's media.
        Action::Receive { file, .. } => {
            app.ui.mode = crate::state::Mode::Edit;
            if file.to_ascii_lowercase().ends_with(".fcproj") {
                invoke(app, ctx, "file.open", json!({"path": file}))
            } else {
                invoke(app, ctx, "file.import", json!({"paths": [file]}))
            }
        }
    };
    if let Err(e) = done {
        app.suite.notice(e, ctx);
    }
    ctx.request_repaint();
}

fn invoke(app: &mut MonteerApp, ctx: &egui::Context, id: &str, p: serde_json::Value) -> Result<(), String> {
    crate::menus::invoke(app, ctx, id, p).map(|_| ())
}
