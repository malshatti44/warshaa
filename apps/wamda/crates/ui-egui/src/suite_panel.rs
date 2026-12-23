//! The Warsha suite (ورشة) in Wamda: the bar under the title bar, the start screen, and what
//! their buttons do here (`warsha_suite`).

use serde_json::json;
use warsha_suite::{Action, Export, Lang, Template, View, Words};

use crate::WamdaApp;

const TEMPLATES: &[Template] = &[
    Template::new("wide", "تكوين عريض", "Wide composition", ("1920 × 1080", "1920 × 1080"), 1.7778),
    Template::new("story", "ريلز وتيك توك", "Reels and TikTok", ("1080 × 1920", "1080 × 1920"), 0.5625),
    Template::new("square", "منشور مربع", "Square post", ("1080 × 1080", "1080 × 1080"), 1.0),
    Template::new("gallery", "قوالب جاهزة", "Ready templates", ("عناوين وانتقالات", "Titles and transitions"), 1.4),
];

const EXPORTS: &[Export] = &[
    Export::new("composition.addToRenderQueue", "فيديو جاهز للنشر", "Video ready to post", "mp4"),
    Export::new("comp.saveFrameAs", "صورة من المشهد", "A picture of the frame", "png"),
    Export::new("file.exportLottie", "حركة للويب والتطبيقات", "Animation for web and apps", "json"),
    Export::new("comp.saveFrameAsPsd", "ملف Photoshop بالطبقات", "Layered Photoshop file", "psd"),
];

fn view(app: &WamdaApp) -> View<'static> {
    let s = &app.session;
    let work = s.path.is_some() || s.is_dirty() || s.active_comp().is_some();
    View {
        lang: match crate::i18n::language(app) {
            "ar" => Lang::Ar,
            "en" => Lang::En,
            _ => Lang::Other,
        },
        title: work.then(|| name(app)),
        path: s.path.clone(),
        has_work: work,
        assistant_open: app.assistant.open,
        templates: TEMPLATES,
        exports: EXPORTS,
        words: Words::default(),
    }
}

/// The project's file name, or what it is called before its first save.
fn name(app: &WamdaApp) -> String {
    match app.session.path.as_deref().map(std::path::Path::new).and_then(|p| p.file_stem()) {
        Some(n) => n.to_string_lossy().into_owned(),
        None if crate::i18n::language(app) == "ar" => "مشروع بلا اسم".into(),
        None => "Untitled project".into(),
    }
}

/// The bar at the top of `rect` (this window lays itself out by rectangles); returns the rest.
pub fn bar_in(app: &mut WamdaApp, ui: &mut egui::Ui, rect: egui::Rect) -> egui::Rect {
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
pub fn home(app: &mut WamdaApp, ui: &mut egui::Ui, rect: egui::Rect) {
    let v = view(app);
    if let Some(a) = app.suite.home(ui, rect, &v) {
        act(app, ui.ctx(), a);
    }
}

fn act(app: &mut WamdaApp, ctx: &egui::Context, action: Action) {
    let ar = crate::i18n::language(app) == "ar";
    let done = match action {
        Action::New("gallery") => {
            app.suite.close_home();
            app.ui.start_screen = true;
            invoke(app, ctx, "file.newFromTemplate", json!({}))
        }
        Action::New(id) => {
            let (w, h) = match id {
                "story" => (1080, 1920),
                "square" => (1080, 1080),
                _ => (1920, 1080),
            };
            let name = if ar { "المشهد 1" } else { "Comp 1" };
            let comp = json!({"name": name, "width": w, "height": h, "duration": 10, "fps": 30});
            invoke(app, ctx, "file.newProject", json!({})).and_then(|()| invoke(app, ctx, "comp.new", comp))
        }
        Action::Open => invoke(app, ctx, "file.open", json!({})),
        Action::OpenPath(p) => invoke(app, ctx, "file.open", json!({"path": p})),
        Action::Save => invoke(app, ctx, "file.save", json!({})),
        Action::Export(id) => invoke(app, ctx, id, json!({})),
        Action::Language(arabic) => {
            invoke(app, ctx, "app.settings.set", json!({"general": {"language": if arabic { "ar" } else { "en" }}}))
        }
        Action::Assistant => {
            app.assistant.toggle();
            Ok(())
        }
        Action::Carry { to, file } => {
            let r = invoke(app, ctx, "comp.saveFrameAs", json!({"path": file.to_string_lossy()}));
            app.suite.carried(to, &file, r, ar, ctx);
            Ok(())
        }
        Action::Receive { file, .. } => {
            let project = [".ecproj", ".ecprojx"].iter().any(|e| file.to_ascii_lowercase().ends_with(e));
            if project {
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

fn invoke(app: &mut WamdaApp, ctx: &egui::Context, id: &str, p: serde_json::Value) -> Result<(), String> {
    crate::menus::invoke(app, ctx, id, p).map(|_| ())
}
