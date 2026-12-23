//! The Warsha suite (ورشة) in Minbar: the bar under the title bar, the start screen, and what
//! their buttons do here (`warsha_suite`).

use serde_json::json;
use warsha_suite::{Action, Export, Lang, Template, View, Words};

use crate::SlideApp;

const TEMPLATES: &[Template] = &[
    Template::new("wide", "عرض شاشة عريضة", "Widescreen", ("16:9", "16:9"), 1.7778),
    Template::new("classic", "عرض تقليدي", "Standard", ("4:3", "4:3"), 1.3333),
    Template::new("story", "قصة للجوال", "Phone story", ("9:16", "9:16"), 0.5625),
    Template::new("square", "منشور مربع", "Square post", ("1:1", "1:1"), 1.0),
];

const EXPORTS: &[Export] = &[
    Export::new("pptx", "عرض PowerPoint", "PowerPoint presentation", "pptx"),
    Export::new("pdf", "ملف PDF للطباعة والإرسال", "PDF to print or send", "pdf"),
    Export::new("png", "صور لكل الشرائح", "A picture of every slide", "png"),
];

fn view(app: &SlideApp) -> View<'static> {
    let doc = app.session.active();
    View {
        lang: if crate::i18n::is_arabic() { Lang::Ar } else { Lang::En },
        title: doc.map(|d| d.title()),
        path: doc.and_then(|d| d.path.clone()),
        has_work: doc.is_some(),
        assistant_open: app.assistant.open,
        templates: TEMPLATES,
        exports: EXPORTS,
        words: Words { recent: ("العروض الأخيرة", "Recent presentations"), ..Words::default() },
    }
}

/// The bar, under the title bar; returns what is left of the window for the start screen.
pub fn bar(app: &mut SlideApp, ui: &mut egui::Ui) -> egui::Rect {
    let v = view(app);
    if let Some(a) = app.suite.bar(ui, &v) {
        act(app, ui.ctx(), a);
    }
    ui.available_rect_before_wrap()
}

/// The start screen over `rect`, when it is up.
pub fn home(app: &mut SlideApp, ui: &mut egui::Ui, rect: egui::Rect) {
    let v = view(app);
    if let Some(a) = app.suite.home(ui, rect, &v) {
        act(app, ui.ctx(), a);
    }
}

fn act(app: &mut SlideApp, ctx: &egui::Context, action: Action) {
    let ar = crate::i18n::is_arabic();
    let done = match action {
        Action::New(id) => {
            // Points: 13⅓ × 7½ in, 10 × 7½ in, and phone and square pages of the same height class.
            let size = match id {
                "classic" => [720.0, 540.0],
                "story" => [540.0, 960.0],
                "square" => [720.0, 720.0],
                _ => [960.0, 540.0],
            };
            app.run("file.new", json!({"size": size})).map(|_| ())
        }
        Action::Open => app.run("app.openDialog", json!({})).map(|_| ()),
        Action::OpenPath(p) => app.open_path(&p),
        Action::Save => {
            app.save();
            Ok(())
        }
        Action::Export(ext) => {
            let title = app.session.active().map(|d| d.title()).unwrap_or_else(|| "Presentation".into());
            let name = format!("{}.{ext}", warsha_suite::paths::file_stem(&title));
            match app.services.pick_save.as_mut().and_then(|pick| pick(&name)) {
                Some(path) => export(app, &path, ext).map(|()| app.set_status(format!("Saved {path}"))),
                None => Ok(()),
            }
        }
        Action::Language(arabic) => {
            crate::i18n::set_arabic(arabic);
            Ok(())
        }
        Action::Assistant => {
            app.assistant.toggle();
            Ok(())
        }
        Action::Carry { to, file } => {
            let ext = file.extension().and_then(|e| e.to_str()).unwrap_or("pdf").to_string();
            let r = export(app, &file.to_string_lossy(), &ext);
            app.suite.carried(to, &file, r, ar, ctx);
            Ok(())
        }
        Action::Receive { file, .. } => receive(app, &file),
    };
    if let Err(e) = done {
        app.set_status(e);
    }
    ctx.request_repaint();
}

fn export(app: &mut SlideApp, path: &str, ext: &str) -> Result<(), String> {
    app.run("file.export", json!({"path": path, "format": ext, "all": true})).map(|_| ())
}

/// Pictures go on the current slide (of a new presentation when none is open); decks open.
fn receive(app: &mut SlideApp, file: &str) -> Result<(), String> {
    let picture = [".png", ".jpg", ".jpeg", ".webp", ".gif", ".bmp", ".svg"].iter().any(|e| file.to_ascii_lowercase().ends_with(e));
    if !picture {
        return app.open_path(file);
    }
    if app.session.active().is_none() {
        app.run("file.new", json!({}))?;
    }
    app.run("insert.picture", json!({"path": file})).map(|_| ())
}
