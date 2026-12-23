//! The Warsha suite (ورشة) in Retoush: the bar under the title bar, the start screen, and what
//! their buttons do here (`warsha_suite`).

use serde_json::json;
use warsha_suite::{Action, Export, Lang, Template, View, Words};

use crate::RetoushApp;

const TEMPLATES: &[Template] = &[
    Template::new("post", "منشور إنستغرام", "Instagram post", ("1080 × 1350", "1080 × 1350"), 0.8),
    Template::new("story", "قصة أو ريلز", "Story or reel", ("1080 × 1920", "1080 × 1920"), 0.5625),
    Template::new("wide", "صورة عريضة", "Wide picture", ("1920 × 1080", "1920 × 1080"), 1.7778),
    Template::new("a4", "ورقة A4", "A4 page", ("للطباعة", "For print"), 0.707),
];

const EXPORTS: &[Export] = &[
    Export::new("jpg", "صورة للمشاركة", "Picture to share", "jpg"),
    Export::new("png", "صورة بجودة كاملة وخلفية شفافة", "Full quality, clear background", "png"),
    Export::new("psd", "ملف Photoshop بالطبقات", "Layered Photoshop file", "psd"),
    Export::new("webp", "صورة خفيفة للويب", "Light picture for the web", "webp"),
    Export::new("tif", "صورة للطباعة", "Picture for print", "tif"),
    Export::new("pdf", "ملف PDF", "PDF", "pdf"),
];

fn code(app: &RetoushApp) -> &'static str {
    crate::i18n::Lang::from_pref(&app.session.prefs().interface.language).code()
}

fn view(app: &RetoushApp) -> View<'static> {
    let doc = app.session.active();
    View {
        lang: match code(app) {
            "ar" => Lang::Ar,
            "en" => Lang::En,
            _ => Lang::Other,
        },
        title: doc.map(|d| d.doc.name.clone()),
        path: doc.and_then(|d| d.path.clone()),
        has_work: doc.is_some(),
        assistant_open: app.assistant.open,
        templates: TEMPLATES,
        exports: EXPORTS,
        words: Words { recent: ("الصور الأخيرة", "Recent pictures"), ..Words::default() },
    }
}

/// The bar, under the title bar; returns what is left of the window for the start screen.
pub fn bar(app: &mut RetoushApp, ui: &mut egui::Ui) -> egui::Rect {
    let v = view(app);
    if let Some(a) = app.suite.bar(ui, &v) {
        act(app, ui.ctx(), a);
    }
    ui.available_rect_before_wrap()
}

/// The start screen over `rect`, when it is up.
pub fn home(app: &mut RetoushApp, ui: &mut egui::Ui, rect: egui::Rect) {
    let v = view(app);
    if let Some(a) = app.suite.home(ui, rect, &v) {
        act(app, ui.ctx(), a);
    }
}

fn act(app: &mut RetoushApp, ctx: &egui::Context, action: Action) {
    let ar = code(app) == "ar";
    let done = match action {
        // The plain one asks for the size first, as New always has.
        Action::New("") => invoke(app, ctx, "file.new", json!({})),
        Action::New(id) => {
            let (w, h, ppi) = match id {
                "post" => (1080, 1350, 72),
                "story" => (1080, 1920, 72),
                "wide" => (1920, 1080, 72),
                _ => (2480, 3508, 300),
            };
            let name = if ar { "صورة جديدة" } else { "New picture" };
            app.run("file.new", json!({"width": w, "height": h, "resolution": ppi, "background": "white", "name": name})).map(|_| ())
        }
        Action::Open => invoke(app, ctx, "file.open", json!({})),
        Action::OpenPath(p) => invoke(app, ctx, "file.open", json!({"path": p})),
        Action::Save => invoke(app, ctx, "file.save", json!({})),
        Action::Export(ext) => export(app, ext),
        Action::Language(arabic) => {
            app.run("prefs.set", json!({"values": {"interface.language": if arabic { "ar" } else { "en" }}})).map(|_| ())
        }
        Action::Assistant => {
            app.assistant.toggle();
            Ok(())
        }
        Action::Carry { to, file } => {
            let r = write(app, &file);
            app.suite.carried(to, &file, r, ar, ctx);
            Ok(())
        }
        Action::Receive { file, .. } => invoke(app, ctx, "file.open", json!({"path": file})),
    };
    if let Err(e) = done {
        app.suite.notice(e, ctx);
    }
    ctx.request_repaint();
}

fn invoke(app: &mut RetoushApp, ctx: &egui::Context, id: &str, p: serde_json::Value) -> Result<(), String> {
    crate::menus::invoke(app, ctx, id, p).map(|_| ())
}

/// A copy in another format, after asking where: the open picture keeps its own file.
fn export(app: &mut RetoushApp, ext: &'static str) -> Result<(), String> {
    let doc = app.session.active().ok_or("no document is open")?.doc.name.clone();
    let name = format!("{}.{ext}", warsha_suite::paths::file_stem(&doc));
    app.pick_save(&name, |app, path| {
        let settings = app.save_settings();
        app.write_document(path, &settings, true).map(|_| serde_json::Value::Null)
    })
    .map(|_| ())
}

fn write(app: &RetoushApp, file: &std::path::Path) -> Result<(), String> {
    let doc = &app.session.active().ok_or("no document is open")?.doc;
    let export = app.services.export.as_ref().ok_or("no exporter configured")?;
    let (bytes, _) = export(doc, &file.to_string_lossy(), &app.save_settings())?;
    std::fs::write(file, bytes).map_err(|e| e.to_string())
}
