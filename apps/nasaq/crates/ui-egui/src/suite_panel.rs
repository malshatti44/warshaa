//! The Warsha suite (ورشة) in Nasaq: the bar under the title bar, the start screen, and what
//! their buttons do here (`warsha_suite`).

use serde_json::json;
use warsha_suite::{Action, Export, Lang, Template, View, Words};

use crate::DesignApp;

const TEMPLATES: &[Template] = &[
    Template::new("A4", "صفحة A4", "A4 page", ("مجلة أو كتيّب", "Magazine or booklet"), 0.707),
    Template::new("A5", "كتاب A5", "A5 book", ("كتاب أو دفتر", "Book or notebook"), 0.707),
    Template::new("Business Card", "بطاقة عمل", "Business card", ("للطباعة", "For print"), 1.75),
    Template::new("Postcard", "بطاقة بريدية", "Postcard", ("للطباعة", "For print"), 1.5),
    Template::new("Mobile 1080 × 1920", "قصة للجوال", "Phone story", ("1080 × 1920", "1080 × 1920"), 0.5625),
];

const EXPORTS: &[Export] = &[
    Export::new("pdf", "ملف PDF للطباعة", "PDF for print", "pdf"),
    Export::new("idml", "ملف InDesign", "InDesign markup", "idml"),
    Export::new("png", "صورة الصفحة", "Page picture", "png"),
    Export::new("epub", "كتاب إلكتروني", "E-book", "epub"),
    Export::new("html", "صفحة ويب", "Web page", "html"),
    Export::new("txt", "النص فقط", "Text only", "txt"),
];

fn view(app: &DesignApp) -> View<'static> {
    let doc = app.session.active();
    View {
        lang: match app.ui.language.as_str() {
            "ar" => Lang::Ar,
            "" | "en" => Lang::En,
            _ => Lang::Other,
        },
        title: doc.map(|d| d.title()),
        path: doc.and_then(|d| d.path.clone()),
        has_work: doc.is_some(),
        assistant_open: app.assistant.open,
        templates: TEMPLATES,
        exports: EXPORTS,
        words: Words { recent: ("المستندات الأخيرة", "Recent documents"), ..Words::default() },
    }
}

/// The bar, under the title bar; returns what is left of the window for the start screen.
pub fn bar(app: &mut DesignApp, ui: &mut egui::Ui) -> egui::Rect {
    let v = view(app);
    if let Some(a) = app.suite.bar(ui, &v) {
        act(app, ui.ctx(), a);
    }
    ui.available_rect_before_wrap()
}

/// The start screen over `rect`, when it is up.
pub fn home(app: &mut DesignApp, ui: &mut egui::Ui, rect: egui::Rect) {
    let v = view(app);
    if let Some(a) = app.suite.home(ui, rect, &v) {
        act(app, ui.ctx(), a);
    }
}

fn act(app: &mut DesignApp, ctx: &egui::Context, action: Action) {
    let ar = app.ui.language == "ar";
    // `run` and `open_file` put an error on the status line themselves.
    let _ = match action {
        Action::New("") => app.run("app.newDocumentDialog", json!({})),
        Action::New(preset) => app.run("file.new", json!({"preset": preset})),
        Action::Open => app.run("app.openDialog", json!({})),
        Action::OpenPath(p) => app.open_file("file.open", json!({"path": p})),
        Action::Save => app.run("app.save", json!({})),
        Action::Export(ext) => app.run(
            match ext {
                "idml" => "app.exportIdml",
                "png" => "app.exportPng",
                "epub" => "app.exportEpub",
                "html" => "app.exportHtml",
                "txt" => "app.exportText",
                _ => "app.exportPdf",
            },
            json!({}),
        ),
        Action::Language(arabic) => app.run("app.language", json!({"lang": if arabic { "ar" } else { "" }})),
        Action::Assistant => {
            app.assistant.toggle();
            Ok(json!(null))
        }
        Action::Carry { to, file } => {
            let r = app.run("file.exportPdf", json!({"path": file.to_string_lossy()})).map(|_| ());
            app.suite.carried(to, &file, r, ar, ctx);
            Ok(json!(null))
        }
        Action::Receive { file, .. } => receive(app, &file),
    };
    ctx.request_repaint();
}

/// Documents open; pictures, text and tables are placed on the page (of a new document when none
/// is open).
fn receive(app: &mut DesignApp, file: &str) -> Result<serde_json::Value, String> {
    if app.session.active().is_none() && !crate::opens_as_document(file) {
        app.run("file.new", json!({"preset": "A4"}))?;
    }
    app.open_dropped(file)
}
