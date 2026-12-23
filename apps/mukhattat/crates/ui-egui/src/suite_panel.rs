//! The Warsha suite (ورشة) in Mukhattat: the bar under the title bar, the start screen, and what
//! their buttons do here (`warsha_suite`).

use serde_json::json;
use warsha_suite::{Action, Export, Lang, Template, View, Words};

use crate::CadApp;

const TEMPLATES: &[Template] = &[
    Template::new("metric", "رسم متري", "Metric drawing", ("بالمليمتر", "Millimetres"), 1.414),
    Template::new("imperial", "رسم بالبوصة", "Imperial drawing", ("بالبوصة", "Inches"), 1.414),
];

const EXPORTS: &[Export] = &[
    Export::new("dxf", "رسم DXF", "DXF drawing", "dxf"),
    Export::new("dwg", "رسم AutoCAD", "AutoCAD drawing", "dwg"),
    Export::new("pdf", "ملف PDF للطباعة", "PDF to print", "pdf"),
    Export::new("svg", "رسم متجهي", "Vector drawing", "svg"),
    Export::new("png", "صورة", "Picture", "png"),
];

fn view(app: &CadApp) -> View<'static> {
    let doc = app.session.state().ok();
    View {
        lang: match app.language() {
            "ar" => Lang::Ar,
            "en" => Lang::En,
            _ => Lang::Other,
        },
        title: doc.map(|d| d.title.clone()),
        path: doc.and_then(|d| d.path.clone()),
        has_work: doc.is_some_and(|d| d.path.is_some() || d.is_dirty()),
        assistant_open: app.assistant.open,
        templates: TEMPLATES,
        exports: EXPORTS,
        words: Words { recent: ("الرسومات الأخيرة", "Recent drawings"), ..Words::default() },
    }
}

/// The bar, under the title bar; returns what is left of the window for the start screen.
pub fn bar(app: &mut CadApp, ui: &mut egui::Ui) -> egui::Rect {
    let v = view(app);
    if let Some(a) = app.suite.bar(ui, &v) {
        act(app, ui.ctx(), a);
    }
    ui.available_rect_before_wrap()
}

/// The start screen over `rect`, when it is up.
pub fn home(app: &mut CadApp, ui: &mut egui::Ui, rect: egui::Rect) {
    let v = view(app);
    if let Some(a) = app.suite.home(ui, rect, &v) {
        act(app, ui.ctx(), a);
    }
}

fn act(app: &mut CadApp, ctx: &egui::Context, action: Action) {
    let ar = app.language() == "ar";
    // `run` echoes an error on the command line itself; it goes to the status bar too.
    let done = match action {
        Action::New(id) => {
            app.ui.start_tab = false;
            app.run("new", json!({"metric": id != "imperial"})).map(|_| ())
        }
        Action::Open => {
            app.start("ui.open");
            Ok(())
        }
        Action::OpenPath(p) => {
            app.open_path(&p);
            Ok(())
        }
        Action::Save => {
            app.start("qsave");
            Ok(())
        }
        Action::Export(ext) => {
            let title = app.session.state().map(|s| s.title.clone()).unwrap_or_default();
            let stem = warsha_suite::paths::file_stem(&title).to_string();
            let name = format!("{}.{ext}", if stem.is_empty() { "Drawing" } else { &stem });
            match app.services.pick_save.as_ref().and_then(|pick| pick(&name)) {
                Some(path) => app.run("export", json!({"path": path, "format": ext})).map(|_| app.set_status(format!("{path} ✓"))),
                None => Ok(()),
            }
        }
        Action::Language(arabic) => app.run("ui.language", json!({"lang": if arabic { "ar" } else { "en" }})).map(|_| ()),
        Action::Assistant => {
            app.assistant.toggle();
            Ok(())
        }
        Action::Carry { to, file } => {
            let r = app.run("export", json!({"path": file.to_string_lossy()})).map(|_| ());
            app.suite.carried(to, &file, r, ar, ctx);
            Ok(())
        }
        Action::Receive { file, .. } => {
            app.open_path(&file);
            Ok(())
        }
    };
    if let Err(e) = done {
        app.set_status(e);
    }
    ctx.request_repaint();
}
