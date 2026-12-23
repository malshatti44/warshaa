//! The Warsha suite (ورشة) in Tayf: the bar under the title bar, the start screen, and what
//! their buttons do here (`warsha_suite`).

use serde_json::json;
use warsha_suite::{Action, Export, Lang, Template, View, Words};

use crate::TayfApp;
use crate::i18n::Locale;

const TEMPLATES: &[Template] = &[Template::new("library", "مكتبة جديدة", "New library", ("مكان مستقل لصورك", "A separate place for photos"), 1.4)];

const EXPORTS: &[Export] = &[
    Export::new("jpeg", "صور JPEG للمشاركة", "JPEG photos to share", "jpg"),
    Export::new("png", "صور PNG", "PNG pictures", "png"),
    Export::new("tiff", "صور TIFF للطباعة", "TIFF for print", "tif"),
    Export::new("webp", "صور خفيفة للويب", "Light pictures for the web", "webp"),
    Export::new("dialog", "خيارات التصدير كلها…", "Every export option…", ""),
];

fn view(app: &TayfApp) -> View<'static> {
    let library = app.session.library.as_ref().filter(|l| l.on_disk);
    View {
        lang: match app.ui.language {
            Locale::Ar => Lang::Ar,
            Locale::En => Lang::En,
            _ => Lang::Other,
        },
        // A library is always open: what the bar names is the library.
        title: Some(library.and_then(|_| crate::panels::settings::open_library_name(app)).unwrap_or_else(|| "Tayf".into())),
        path: library.map(|l| l.dir.to_string_lossy().into_owned()),
        has_work: true,
        assistant_open: app.assistant.open,
        templates: TEMPLATES,
        exports: EXPORTS,
        words: Words { new: ("إضافة صور", "Add photos"), open: ("فتح مكتبة", "Open library"), recent: ("المكتبات الأخيرة", "Recent libraries") },
    }
}

/// The bar, under the title bar; returns what is left of the window for the start screen.
pub fn bar(app: &mut TayfApp, ui: &mut egui::Ui) -> egui::Rect {
    let v = view(app);
    if let Some(a) = app.suite.bar(ui, &v) {
        act(app, ui.ctx(), a);
    }
    ui.available_rect_before_wrap()
}

/// The start screen over `rect`, when it is up.
pub fn home(app: &mut TayfApp, ui: &mut egui::Ui, rect: egui::Rect) {
    let v = view(app);
    if let Some(a) = app.suite.home(ui, rect, &v) {
        act(app, ui.ctx(), a);
    }
}

fn act(app: &mut TayfApp, ctx: &egui::Context, action: Action) {
    let ar = app.ui.language == Locale::Ar;
    let done = match action {
        Action::New("library") => app.run("app.newLibrary", json!({})).map(|_| ()),
        Action::New(_) => {
            app.suite.close_home();
            app.run("file.addPhotos", json!({})).map(|_| ())
        }
        Action::Open => app.run("app.openLibrary", json!({})).map(|_| ()),
        Action::OpenPath(p) => {
            app.suite.close_home();
            app.run("app.openLibrary", json!({"path": p})).map(|_| ())
        }
        // Edits save themselves; Save says so instead of doing nothing.
        Action::Save => {
            app.suite.notice(if ar { "تعديلاتك محفوظة تلقائيًا في المكتبة." } else { "Your edits are saved in the library as you work." }, ctx);
            Ok(())
        }
        Action::Export("dialog") => app.run("dialog.export", json!({})).map(|_| ()),
        Action::Export(format) => app.run("dialog.export", json!({"format": format})).map(|_| ()),
        Action::Language(arabic) => app.run(if arabic { "app.language.arabic" } else { "app.language.english" }, json!({})).map(|_| ()),
        Action::Assistant => {
            app.assistant.toggle();
            Ok(())
        }
        Action::Carry { to, file } => {
            let r = app.run("app.export", json!({"path": file.to_string_lossy(), "format": "png"})).map(|_| ());
            app.suite.carried(to, &file, r, ar, ctx);
            Ok(())
        }
        Action::Receive { file, .. } => app.run("file.addPhotos", json!({"paths": [file]})).map(|_| ()),
    };
    if let Err(e) = done {
        app.suite.notice(e, ctx);
    }
    ctx.request_repaint();
}
