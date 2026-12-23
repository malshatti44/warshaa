//! The Warsha suite (ورشة) in Reesha: the bar under the title bar, the start screen, and what
//! their buttons do here (`warsha_suite`).

use serde_json::json;
use warsha_suite::{Action, Export, Lang, Template, View, Words};

use crate::ReeshaApp;

const TEMPLATES: &[Template] = &[
    Template::new("post", "منشور إنستغرام", "Instagram post", ("1080 × 1350", "1080 × 1350"), 0.8),
    Template::new("story", "قصة أو ريلز", "Story or reel", ("1080 × 1920", "1080 × 1920"), 0.5625),
    Template::new("wide", "تصميم عريض", "Wide design", ("1920 × 1080", "1920 × 1080"), 1.7778),
    Template::new("a4", "ورقة A4", "A4 page", ("للطباعة", "For print"), 0.707),
];

const EXPORTS: &[Export] = &[
    Export::new("svg", "رسم SVG قابل للتكبير", "Scalable SVG", "svg"),
    Export::new("pdf", "ملف PDF للطباعة والإرسال", "PDF to print or send", "pdf"),
    Export::new("png", "صورة شفافة الخلفية", "Picture, clear background", "png"),
    Export::new("jpg", "صورة للمشاركة", "Picture to share", "jpg"),
    Export::new("eps", "ملف EPS للمطابع", "EPS for print shops", "eps"),
    Export::new("dxf", "رسم هندسي وقص ليزر", "Drafting and laser cutting", "dxf"),
];

fn view(app: &ReeshaApp) -> View<'static> {
    let doc = app.session.active();
    View {
        lang: match app.ui_language().code() {
            "ar" => Lang::Ar,
            "en" => Lang::En,
            _ => Lang::Other,
        },
        title: doc.map(|d| d.doc.title.clone()),
        path: doc.and_then(|d| d.path.clone()),
        has_work: doc.is_some(),
        assistant_open: app.assistant.open,
        templates: TEMPLATES,
        exports: EXPORTS,
        words: Words { recent: ("التصاميم الأخيرة", "Recent designs"), ..Words::default() },
    }
}

/// The bar, under the title bar; returns what is left of the window for the start screen.
pub fn bar(app: &mut ReeshaApp, ui: &mut egui::Ui) -> egui::Rect {
    let v = view(app);
    if let Some(a) = app.suite.bar(ui, &v) {
        act(app, ui.ctx(), a);
    }
    ui.available_rect_before_wrap()
}

/// The start screen over `rect`, when it is up.
pub fn home(app: &mut ReeshaApp, ui: &mut egui::Ui, rect: egui::Rect) {
    let v = view(app);
    if let Some(a) = app.suite.home(ui, rect, &v) {
        act(app, ui.ctx(), a);
    }
}

fn act(app: &mut ReeshaApp, ctx: &egui::Context, action: Action) {
    let ar = app.ui_language().code() == "ar";
    let done = match action {
        // Points: a pixel is a point here, and A4 is 210 × 297 mm.
        Action::New(id) => {
            let (w, h) = match id {
                "post" => (1080.0, 1350.0),
                "story" => (1080.0, 1920.0),
                "wide" => (1920.0, 1080.0),
                _ => (595.28, 841.89),
            };
            app.run("file.new", json!({"width": w, "height": h, "name": if ar { "تصميم جديد" } else { "New design" }})).map(|_| ())
        }
        Action::Open => app.run("file.open", json!({})).map(|_| ()),
        Action::OpenPath(p) => crate::io::open_reporting(app, &p).map(|_| ()),
        Action::Save => app.run("file.save", json!({})).map(|_| ()),
        Action::Export(ext) => {
            // Asks where to save, suggesting the design's name.
            crate::io::target_path(app, None, ext).and_then(|path| app.run("file.exportAs", json!({"path": path, "format": ext}))).map(|_| ())
        }
        Action::Language(arabic) => app.run("prefs.set", json!({"values": {"interfaceLanguage": if arabic { "ar" } else { "en" }}})).map(|_| ()),
        Action::Assistant => {
            app.assistant.toggle();
            Ok(())
        }
        Action::Carry { to, file } => {
            let r = write(app, &file);
            app.suite.carried(to, &file, r, ar, ctx);
            Ok(())
        }
        Action::Receive { file, .. } => receive(app, &file),
    };
    if let Err(e) = done {
        app.status(e);
    }
    ctx.request_repaint();
}

/// The design in the format of `file`'s extension: the first artboard's file. With nothing to
/// write, no file appears and the suite says so.
fn write(app: &ReeshaApp, file: &std::path::Path) -> Result<(), String> {
    use reesha_engine::cmd::fileio;
    let Some(doc) = app.session.active().map(|a| a.doc.clone()) else { return Ok(()) };
    let name = file.to_string_lossy();
    let format = fileio::writable_format(None, Some(&name))?;
    let out = fileio::encode_all(&doc, format.id, &json!({})).map_err(|e| e.to_string())?;
    let Some((_, bytes)) = out.files.first() else { return Ok(()) };
    std::fs::write(file, bytes).map_err(|e| e.to_string())
}

/// Pictures go into the open design; drawings open.
fn receive(app: &mut ReeshaApp, file: &str) -> Result<(), String> {
    let picture = [".png", ".jpg", ".jpeg", ".webp", ".gif", ".bmp", ".tif"].iter().any(|e| file.to_ascii_lowercase().ends_with(e));
    if picture && app.session.active().is_some() {
        app.run("file.place", json!({"path": file})).map(|_| ())
    } else {
        crate::io::open_reporting(app, file).map(|_| ())
    }
}
