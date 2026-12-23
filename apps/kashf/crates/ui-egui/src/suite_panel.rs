//! The Warsha suite (ورشة) in Kashf: the bar under the title bar, the start screen, and what
//! their buttons do here (`warsha_suite`).

use serde_json::json;
use warsha_suite::{Action, Export, Lang, Template, View, Words};

use crate::SheetApp;
use crate::i18n::Language;

const TEMPLATES: &[Template] = &[
    Template::new("budget", "ميزانية شهرية", "Monthly budget", ("دخل ومصروف", "Income and spending"), 0.8),
    Template::new("grades", "كشف درجات", "Gradebook", ("طلاب ومعدلات", "Students and averages"), 0.8),
    Template::new("sales", "تقرير مبيعات", "Sales report", ("جدول ورسم بياني", "Table and chart"), 1.4),
];

const EXPORTS: &[Export] = &[
    Export::new("xlsx", "ملف Excel", "Excel workbook", "xlsx"),
    Export::new("pdf", "ملف PDF للطباعة والإرسال", "PDF to print or send", "pdf"),
    Export::new("csv", "بيانات CSV", "CSV data", "csv"),
    Export::new("html", "صفحة ويب", "Web page", "html"),
];

fn view(app: &SheetApp) -> View<'static> {
    kashf_engine::model::set_arabic(app.ui.language == Language::Ar);
    let doc = app.session.active();
    View {
        lang: match app.ui.language {
            Language::Ar => Lang::Ar,
            Language::En => Lang::En,
            _ => Lang::Other,
        },
        title: doc.map(|d| d.display_title()),
        path: doc.and_then(|d| d.path.clone()),
        has_work: doc.is_some_and(|d| d.path.is_some() || d.is_dirty()),
        assistant_open: app.assistant.open,
        templates: TEMPLATES,
        exports: EXPORTS,
        words: Words { recent: ("الملفات الأخيرة", "Recent workbooks"), ..Words::default() },
    }
}

/// The bar, under the title bar; returns what is left of the window for the start screen.
pub fn bar(app: &mut SheetApp, ui: &mut egui::Ui) -> egui::Rect {
    let v = view(app);
    if let Some(a) = app.suite.bar(ui, &v) {
        act(app, ui.ctx(), a);
    }
    ui.available_rect_before_wrap()
}

/// The start screen over `rect`, when it is up.
pub fn home(app: &mut SheetApp, ui: &mut egui::Ui, rect: egui::Rect) {
    let v = view(app);
    if let Some(a) = app.suite.home(ui, rect, &v) {
        act(app, ui.ctx(), a);
    }
}

fn act(app: &mut SheetApp, ctx: &egui::Context, action: Action) {
    let ar = app.ui.language == Language::Ar;
    match action {
        Action::New("") => app.run_or_alert("file.new", json!({})),
        Action::New(sample) => app.run_or_alert("file.new", json!({"sample": if ar { format!("{sample}-ar") } else { sample.to_string() }})),
        Action::Open => app.open_dialog("open", json!({})),
        Action::OpenPath(p) => app.open_path(&p),
        Action::Save => {
            if app.commit_edit(0, 0, false, false) {
                app.run_or_alert("file.save", json!({}));
            }
        }
        Action::Export(ext) => {
            if !app.commit_edit(0, 0, false, false) {
                return;
            }
            let title = app.session.active().map(|d| d.display_title()).unwrap_or_else(|| "Book1".into());
            let name = format!("{}.{ext}", warsha_suite::paths::file_stem(&title));
            if let Some(path) = app.services.pick_save.as_ref().and_then(|pick| pick(&name)) {
                app.run_or_alert(export_command(ext), json!({"path": path}));
            }
        }
        Action::Language(arabic) => app.ui.language = if arabic { Language::Ar } else { Language::En },
        Action::Assistant => app.assistant.toggle(),
        Action::Carry { to, file } => {
            let ext = file.extension().and_then(|e| e.to_str()).unwrap_or("xlsx").to_string();
            let done = if app.commit_edit(0, 0, false, false) {
                app.run(export_command(&ext), json!({"path": file.to_string_lossy()})).map(|_| ())
            } else {
                Err("the cell being edited isn't finished".into())
            };
            app.suite.carried(to, &file, done, ar, ctx);
        }
        Action::Receive { file, .. } => app.open_path(&file),
    }
    ctx.request_repaint();
}

fn export_command(ext: &str) -> &'static str {
    match ext {
        "pdf" => "file.exportPdf",
        "csv" => "file.exportCsv",
        "html" => "file.exportHtml",
        _ => "file.saveAs",
    }
}
