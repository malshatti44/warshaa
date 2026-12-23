//! The Warsha suite (ورشة) in Watheeq: the bar under the title bar, the start screen, and what
//! their buttons do here (`warsha_suite`).

use watheeq_engine::compare::OfficeFormat;
use warsha_suite::{Action, Export, Lang, Template, View, Words};

use crate::WatheeqApp;

const TEMPLATES: &[Template] = &[
    Template::new("blank", "صفحة فارغة", "Blank page", ("A4", "A4"), 0.707),
    Template::new("images", "PDF من صور", "PDF from pictures", ("كل صورة صفحة", "A page for each"), 0.8),
    Template::new("combine", "دمج ملفات", "Combine files", ("عدة ملفات في PDF واحد", "Several into one PDF"), 0.8),
];

const EXPORTS: &[Export] = &[
    Export::new("docx", "ملف Word قابل للتعديل", "Editable Word document", "docx"),
    Export::new("pptx", "عرض PowerPoint", "PowerPoint presentation", "pptx"),
    Export::new("image", "صور للصفحات", "Pictures of the pages", "png"),
    Export::new("text", "نص بلا تنسيق", "Plain text", "txt"),
    Export::new("html", "صفحة ويب", "Web page", "html"),
    Export::new("reduce", "نسخة أصغر حجمًا", "A smaller PDF", "pdf"),
];

fn arabic(app: &WatheeqApp) -> bool {
    crate::i18n::Lang::from_pref(&app.language).code() == "ar"
}

fn view(app: &WatheeqApp) -> View<'static> {
    let doc = app.active_ids().and_then(|(_, id)| app.session.get(id));
    View {
        lang: match crate::i18n::Lang::from_pref(&app.language).code() {
            "ar" => Lang::Ar,
            "en" => Lang::En,
            _ => Lang::Other,
        },
        title: doc.map(|d| d.display_name()),
        path: doc.and_then(|d| d.path.clone()),
        has_work: doc.is_some(),
        assistant_open: app.assistant.open,
        templates: TEMPLATES,
        exports: EXPORTS,
        words: Words { recent: ("الملفات الأخيرة", "Recent files"), ..Words::default() },
    }
}

/// The bar, under the title bar; returns what is left of the window for the start screen.
pub fn bar(app: &mut WatheeqApp, ui: &mut egui::Ui) -> egui::Rect {
    let v = view(app);
    if let Some(a) = app.suite.bar(ui, &v) {
        act(app, ui.ctx(), a);
    }
    ui.available_rect_before_wrap()
}

/// The start screen over `rect`, when it is up. The Combine page is a tab without a document: it
/// shows by itself.
pub fn home(app: &mut WatheeqApp, ui: &mut egui::Ui, rect: egui::Rect) {
    if app.combine_showing() {
        app.suite.close_home();
        return;
    }
    let v = view(app);
    if let Some(a) = app.suite.home(ui, rect, &v) {
        act(app, ui.ctx(), a);
    }
}

fn act(app: &mut WatheeqApp, ctx: &egui::Context, action: Action) {
    match action {
        Action::New("images") => app.create_from_images_dialog(),
        Action::New("combine") => app.open_combine_tab(),
        Action::New(_) => app.create_blank(),
        Action::Open => app.open_dialog(),
        Action::OpenPath(p) => app.open_path(&p),
        Action::Save => {
            app.execute("file.save");
        }
        Action::Export(id) => {
            app.execute(match id {
                "docx" => "export.docx",
                "pptx" => "export.pptx",
                "image" => "export.image",
                "text" => "export.text",
                "html" => "export.html",
                _ => "optimize.reduce",
            });
        }
        Action::Language(ar) => app.language = if ar { "ar" } else { "en" }.into(),
        Action::Assistant => app.assistant.toggle(),
        Action::Carry { to, file } => {
            let r = write(app, &file);
            let ar = arabic(app);
            app.suite.carried(to, &file, r, ar, ctx);
        }
        Action::Receive { file, .. } => app.open_path(&file),
    }
    ctx.request_repaint();
}

/// The document as the kind of file `file` is: a Word or PowerPoint file, or the page in view as a
/// picture.
fn write(app: &mut WatheeqApp, file: &std::path::Path) -> Result<(), String> {
    let (index, id) = app.active_ids().ok_or("no document is open")?;
    let page = app.views.get(index).map_or(0, |v| v.target_pages().first().copied().unwrap_or(0));
    let doc = app.session.get(id).ok_or("no document is open")?;
    let bytes = match file.extension().and_then(|e| e.to_str()) {
        Some("docx") => doc.export_office(OfficeFormat::Docx),
        Some("pptx") => doc.export_office(OfficeFormat::Pptx),
        _ => watheeq_engine::export::Exporter::new(doc).png(page, 200.0)?,
    };
    std::fs::write(file, bytes).map_err(|e| e.to_string())
}
