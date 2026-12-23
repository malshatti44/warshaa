//! The Warsha suite (ورشة) in Satr: the bar under the title bar, the start screen, and what
//! their buttons do here (`warsha_suite`).

use serde_json::json;
use warsha_suite::{Action, Export, Lang, Template, View, Words};

use crate::WordApp;

const TEMPLATES: &[Template] = &[
    Template::new("letter", "خطاب رسمي", "Formal letter", ("جاهز للتعبئة", "Ready to fill in"), 0.707),
    Template::new("resume", "سيرة ذاتية", "Résumé", ("صفحة واحدة مرتبة", "One tidy page"), 0.707),
    Template::new("report", "تقرير", "Report", ("عناوين وأقسام", "Headings and sections"), 0.707),
];

const EXPORTS: &[Export] = &[
    Export::new("docx", "ملف Word", "Word document", "docx"),
    Export::new("pdf", "ملف PDF للطباعة والإرسال", "PDF to print or send", "pdf"),
    Export::new("odt", "مستند OpenDocument", "OpenDocument text", "odt"),
    Export::new("rtf", "نص منسّق", "Rich text", "rtf"),
    Export::new("html", "صفحة ويب", "Web page", "html"),
    Export::new("png", "صورة الصفحة", "Page picture", "png"),
    Export::new("txt", "نص بلا تنسيق", "Plain text", "txt"),
];

fn arabic() -> bool {
    crate::i18n::current().code() == "ar"
}

fn view(app: &WordApp) -> View<'static> {
    let path = app.session.path.as_ref().map(|p| p.to_string_lossy().into_owned());
    View {
        lang: match crate::i18n::Lang::from_pref(&app.ui.language).code() {
            "ar" => Lang::Ar,
            "en" => Lang::En,
            _ => Lang::Other,
        },
        title: Some(app.title_stem()),
        has_work: path.is_some() || app.session.dirty,
        path,
        assistant_open: app.assistant.open,
        templates: TEMPLATES,
        exports: EXPORTS,
        words: Words { recent: ("المستندات الأخيرة", "Recent documents"), ..Words::default() },
    }
}

/// The bar, under the title bar; returns what is left of the window for the start screen.
pub fn bar(app: &mut WordApp, ui: &mut egui::Ui) -> egui::Rect {
    let v = view(app);
    if let Some(a) = app.suite.bar(ui, &v) {
        act(app, ui.ctx(), a);
    }
    ui.available_rect_before_wrap()
}

/// The start screen over `rect`, when it is up.
pub fn home(app: &mut WordApp, ui: &mut egui::Ui, rect: egui::Rect) {
    let v = view(app);
    if let Some(a) = app.suite.home(ui, rect, &v) {
        act(app, ui.ctx(), a);
    }
}

fn act(app: &mut WordApp, ctx: &egui::Context, action: Action) {
    let done = match action {
        Action::New("") => app.run("file.new", if arabic() { json!({"rtl": true}) } else { json!({}) }).map(|_| ()),
        Action::New(template) => {
            let template = if arabic() { format!("{template}-ar") } else { template.to_string() };
            app.run("file.new", json!({"template": template})).map(|_| ())
        }
        Action::Open => {
            app.open_dialog();
            Ok(())
        }
        Action::OpenPath(p) => app.run("file.open", json!({"path": p})).map(|_| ()),
        Action::Save if app.session.path.is_none() => {
            app.save_as_dialog();
            Ok(())
        }
        Action::Save => app.run("file.save", json!({})).map(|_| ()),
        Action::Export(ext) => {
            app.export_dialog(ext);
            Ok(())
        }
        Action::Language(ar) => app.run("ui.language", json!({"value": if ar { "ar" } else { "en" }})).map(|_| ()),
        Action::Assistant => {
            app.assistant.toggle();
            Ok(())
        }
        Action::Carry { to, file } => {
            let r = app.run("file.saveAs", json!({"path": file.to_string_lossy()})).map(|_| ());
            app.suite.carried(to, &file, r, arabic(), ctx);
            Ok(())
        }
        Action::Receive { file, .. } => receive(app, &file),
    };
    if let Err(e) = done {
        app.status(e);
    }
    ctx.request_repaint();
}

/// Pictures go into the open document; documents open.
fn receive(app: &mut WordApp, file: &str) -> Result<(), String> {
    let picture = [".png", ".jpg", ".jpeg", ".webp", ".gif", ".bmp"].iter().any(|e| file.to_ascii_lowercase().ends_with(e));
    app.run(if picture { "insert.picture" } else { "file.open" }, json!({"path": file})).map(|_| ())
}
