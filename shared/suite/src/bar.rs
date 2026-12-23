//! The suite bar: the same row under every app's title bar.

use egui::{Color32, CornerRadius, FontId, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

use crate::icons::{Icon, paint};
use crate::{APPS_PER_ROW, Action, Lang, Suite, View, apps::APPS, handoff, link, paths};

pub const HEIGHT: f32 = 38.0;
const BUTTON_H: f32 = 28.0;
/// Below this width the buttons drop their labels.
const LABELS_FROM: f32 = 820.0;

/// The colours the suite draws with, from the app's own light or dark theme.
#[derive(Clone, Copy)]
pub(crate) struct Ink {
    pub text: Color32,
    pub dim: Color32,
    pub bar: Color32,
    pub line: Color32,
    pub card: Color32,
    pub hover: Color32,
    pub page: Color32,
    pub accent: Color32,
    pub dark: bool,
}

impl Ink {
    pub fn of(ui: &Ui, accent: Color32) -> Self {
        let dark = ui.visuals().dark_mode;
        let c = Color32::from_rgb;
        // The same neutrals in all twelve apps, so a jump from one to the next feels like one program.
        if dark {
            Self {
                text: c(0xF1, 0xF3, 0xF7),
                dim: c(0xA3, 0xAA, 0xB8),
                bar: c(0x23, 0x26, 0x2E),
                line: c(0x37, 0x3C, 0x48),
                card: c(0x2A, 0x2E, 0x38),
                hover: c(0x35, 0x3A, 0x47),
                page: c(0x1B, 0x1D, 0x24),
                accent: lighten(accent, 0.28),
                dark,
            }
        } else {
            Self {
                text: c(0x1B, 0x1D, 0x24),
                dim: c(0x61, 0x68, 0x78),
                bar: c(0xFB, 0xFC, 0xFE),
                line: c(0xDE, 0xE2, 0xEA),
                card: c(0xFF, 0xFF, 0xFF),
                hover: c(0xEC, 0xF0, 0xF7),
                page: c(0xF4, 0xF6, 0xFA),
                accent,
                dark,
            }
        }
    }
}

pub(crate) fn lighten(c: Color32, by: f32) -> Color32 {
    let f = |v: u8| (f32::from(v) + (255.0 - f32::from(v)) * by).round() as u8;
    Color32::from_rgb(f(c.r()), f(c.g()), f(c.b()))
}

pub(crate) fn font(size: f32) -> FontId {
    FontId::proportional(size)
}

impl Suite {
    /// The bar as a top panel, for an app laid out with panels. Call right after its title bar.
    pub fn bar(&mut self, ui: &mut Ui, view: &View<'_>) -> Option<Action> {
        if !self.enabled {
            return None;
        }
        let ticked = self.tick(view);
        let ink = Ink::of(ui, self.app.color);
        let drawn = egui::Panel::top("warsha-suite-bar")
            .exact_size(HEIGHT)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::NONE.fill(ink.bar))
            .show(ui, |ui| self.row(ui, view, &ink))
            .inner;
        ticked.or(drawn)
    }

    /// The bar at the top of `body`, for an app laid out by rectangles; returns what is left.
    pub fn bar_in(&mut self, ui: &mut Ui, body: Rect, view: &View<'_>) -> (Rect, Option<Action>) {
        if !self.enabled {
            return (body, None);
        }
        let ticked = self.tick(view);
        let ink = Ink::of(ui, self.app.color);
        let (bar, rest) = body.split_top_bottom_at_y(body.top() + HEIGHT);
        ui.painter().rect_filled(bar, 0.0, ink.bar);
        let mut child = ui.new_child(egui::UiBuilder::new().id_salt("warsha-suite-bar").max_rect(bar));
        let drawn = self.row(&mut child, view, &ink);
        (rest, ticked.or(drawn))
    }

    fn row(&mut self, ui: &mut Ui, view: &View<'_>, ink: &Ink) -> Option<Action> {
        let full = ui.max_rect();
        ui.painter().hline(full.x_range(), full.bottom() - 0.5, Stroke::new(1.0, ink.line));
        let ar = view.lang == Lang::Ar;
        let labels = full.width() >= LABELS_FROM;
        let mut action = None;
        let inner = full.shrink2(vec2(10.0, 0.0));
        let (near, far) = if ar {
            (egui::Layout::right_to_left(egui::Align::Center), egui::Layout::left_to_right(egui::Align::Center))
        } else {
            (egui::Layout::left_to_right(egui::Align::Center), egui::Layout::right_to_left(egui::Align::Center))
        };
        let t = |a: &'static str, e: &'static str| if ar { a } else { e };
        let word = |w: (&'static str, &'static str)| if ar { w.0 } else { w.1 };

        // Home, New, Open, Save, Export.
        let mut start = ui.new_child(egui::UiBuilder::new().id_salt("near").max_rect(inner).layout(near));
        start.spacing_mut().item_spacing = vec2(4.0, 0.0);
        let on_home = self.home;
        if button(&mut start, ink, Some(Icon::Home), if labels { t("الرئيسية", "Home") } else { "" }, Look::toggle(on_home), t("شاشة البداية والمشاريع الأخيرة", "Start screen and recent projects")).clicked() {
            if on_home && view.title.is_some() { self.close_home() } else { self.open_home() }
        }
        divider(&mut start, ink);
        if button(&mut start, ink, Some(Icon::New), if labels { word(view.words.new) } else { "" }, Look::Plain, word(view.words.new)).clicked() {
            action = Some(Action::New(""));
        }
        if button(&mut start, ink, Some(Icon::Open), if labels { word(view.words.open) } else { "" }, Look::Plain, word(view.words.open)).clicked() {
            action = Some(Action::Open);
        }
        let open_doc = view.title.is_some() && !on_home;
        let save = button(&mut start, ink, Some(Icon::Save), if labels { t("حفظ", "Save") } else { "" }, Look::enabled(open_doc), t("حفظ العمل", "Save your work"));
        if save.clicked() && open_doc {
            action = Some(Action::Save);
        }
        if !view.exports.is_empty() {
            let label = if labels { t("حفظ بصيغة أخرى", "Export") } else { "" };
            let b = button(&mut start, ink, Some(Icon::Export), label, Look::enabled(open_doc), t("احفظ نسخة بصيغة شائعة تفتح في أي برنامج", "Save a copy in a common format any program opens"));
            if open_doc {
                egui::Popup::menu(&b).width(250.0).show(|ui| {
                    for e in view.exports {
                        if format_row(ui, ink, if ar { e.ar } else { e.en }, e.ext, ar).clicked() {
                            action = Some(Action::Export(e.id));
                            ui.close();
                        }
                    }
                });
            }
        }
        let start_end = start.min_rect();

        // The apps, the language, the assistant.
        let mut end = ui.new_child(egui::UiBuilder::new().id_salt("far").max_rect(inner).layout(far));
        end.spacing_mut().item_spacing = vec2(6.0, 0.0);
        let apps = button(&mut end, ink, Some(Icon::Apps), if labels { t("التطبيقات", "Apps") } else { "" }, Look::Plain, t("انتقل إلى تطبيق آخر من ورشة", "Go to another Warsha app"));
        if let Some(a) = self.switcher(&apps, view, ink, ar) {
            action = Some(a);
        }
        if let Some(arabic) = language_switch(&mut end, ink, view.lang) {
            action = Some(Action::Language(arabic));
        }
        if button(&mut end, ink, Some(Icon::Assistant), if labels { t("المساعد", "Assistant") } else { "" }, Look::Accent(view.assistant_open), t("مساعد ورشة: اطلب، وهو ينفّذ داخل التطبيق", "Warsha Assistant: ask, and it does it in the app")).clicked() {
            if on_home && view.title.is_some() {
                self.close_home();
            }
            action = Some(Action::Assistant);
        }
        let end_start = end.min_rect();

        // A notice in the middle, when there is one.
        let now = ui.input(|i| i.time);
        if let Some((text, until)) = self.notice.clone() {
            if now >= until {
                self.notice = None;
            } else {
                let (l, r) = if ar { (end_start.right(), start_end.left()) } else { (start_end.right(), end_start.left()) };
                let mid = Rect::from_x_y_ranges(l + 10.0..=(r - 10.0).max(l + 10.0), full.y_range());
                let g = elided(ui, &text, font(12.5), ink.text, mid.width() - 20.0);
                if mid.width() > 60.0 {
                    let pill = Rect::from_center_size(mid.center(), g.size() + vec2(20.0, 8.0));
                    ui.painter().rect(pill, 12.0, ink.accent.gamma_multiply(if ink.dark { 0.25 } else { 0.12 }), Stroke::new(1.0, ink.accent.gamma_multiply(0.5)), StrokeKind::Inside);
                    ui.painter().galley(pill.center() - g.size() / 2.0, g, ink.text);
                }
                ui.interact(mid, ui.id().with("notice"), Sense::hover()).on_hover_text(text);
                ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64((until - now).clamp(0.05, 7.0)));
            }
        }
        action
    }

    /// The other apps: first those the open work can go to, then all of them.
    fn switcher(&mut self, anchor: &Response, view: &View<'_>, ink: &Ink, ar: bool) -> Option<Action> {
        if anchor.clicked() {
            self.installed = APPS.iter().filter(|a| link::installed(a) || link::running(a.id)).map(|a| a.id).collect();
        }
        let me = self.app;
        let mut picked: Option<(&'static crate::App, bool)> = None;
        egui::Popup::menu(anchor).width(388.0).show(|ui| {
            ui.set_width(388.0);
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            let related: Vec<_> = APPS.iter().filter(|a| handoff(me.id, a.id).is_some()).collect();
            if view.has_work && !self.home && !related.is_empty() {
                heading(ui, ink, if ar { "انقل عملك الحالي إلى" } else { "Take this work to" }, ar);
                grid(ui, ink, &related, &self.installed, ar, true, &mut picked);
                ui.add_space(4.0);
            }
            heading(ui, ink, if ar { "انتقل إلى تطبيق" } else { "Go to an app" }, ar);
            let others: Vec<_> = APPS.iter().filter(|a| a.id != me.id).collect();
            grid(ui, ink, &others, &self.installed, ar, false, &mut picked);
        });
        let (to, carry) = picked?;
        if carry && let Some(ext) = handoff(me.id, to.id) {
            let title = view.title.clone().unwrap_or_default();
            return Some(Action::Carry { to: to.id, file: paths::transfer_file(&title, ext) });
        }
        self.jump(to, None, ar, &anchor.ctx);
        None
    }

    /// Jump to `to` from the start screen's row of apps.
    pub(crate) fn go(&mut self, to: &'static crate::App, ar: bool, ctx: &egui::Context) {
        self.jump(to, None, ar, ctx);
    }
}

fn heading(ui: &mut Ui, ink: &Ink, text: &str, ar: bool) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
    side_text(ui, r, text, font(12.0), ink.dim, ar);
}

/// Text at the reading side of `r`, shortened to fit.
pub(crate) fn side_text(ui: &Ui, r: Rect, text: &str, f: FontId, color: Color32, ar: bool) {
    let g = elided(ui, text, f, color, r.width());
    let x = if ar { r.right() - g.size().x } else { r.left() };
    ui.painter().galley(pos2(x, r.center().y - g.size().y / 2.0), g, color);
}

pub(crate) fn elided(ui: &Ui, text: &str, f: FontId, color: Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), f, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(8.0));
    ui.painter().layout_job(job)
}

fn grid(ui: &mut Ui, ink: &Ink, list: &[&'static crate::App], installed: &[&str], ar: bool, carry: bool, picked: &mut Option<(&'static crate::App, bool)>) {
    let gap = 6.0;
    let w = (ui.available_width() - gap * (APPS_PER_ROW as f32 - 1.0)) / APPS_PER_ROW as f32;
    let h = 82.0;
    let rows = list.len().div_ceil(APPS_PER_ROW);
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), rows as f32 * (h + gap) - gap), Sense::hover());
    for (i, a) in list.iter().enumerate() {
        let (col, row) = (i % APPS_PER_ROW, i / APPS_PER_ROW);
        let x = if ar { area.right() - w - col as f32 * (w + gap) } else { area.left() + col as f32 * (w + gap) };
        let r = Rect::from_min_size(pos2(x, area.top() + row as f32 * (h + gap)), vec2(w, h));
        let here = installed.contains(&a.id);
        if app_tile(ui, ink, r, a, ar, here, carry).clicked() {
            *picked = Some((a, carry));
            ui.close();
        }
    }
}

/// An app's icon and name; dimmed when it isn't installed.
pub(crate) fn app_tile(ui: &mut Ui, ink: &Ink, r: Rect, a: &'static crate::App, ar: bool, installed: bool, carry: bool) -> Response {
    let resp = ui.interact(r, ui.id().with(("app", a.id, carry)), Sense::click());
    let name = a.name(ar);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name));
    if resp.hovered() || resp.has_focus() {
        ui.painter().rect_filled(r, 10.0, ink.hover);
    }
    let icon = Rect::from_center_size(pos2(r.center().x, r.top() + 30.0), Vec2::splat(42.0));
    if let Some(t) = a.texture(ui.ctx()) {
        let tint = if installed { Color32::WHITE } else { Color32::from_white_alpha(110) };
        ui.painter().image(t.id(), icon, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
    }
    let color = if installed { ink.text } else { ink.dim };
    // Laid out here: the painter's own text goes through the apps' Arabic names in any language.
    let g = elided(ui, name, font(12.5), color, r.width());
    ui.painter().galley(pos2(r.center().x - g.size().x / 2.0, r.bottom() - 15.0 - g.size().y / 2.0), g, color);
    let tip = match (ar, installed) {
        (true, true) => a.what_ar.to_string(),
        (true, false) => format!("{} (غير مثبّت)", a.what_ar),
        (false, true) => a.what_en.to_string(),
        (false, false) => format!("{} (not installed)", a.what_en),
    };
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip)
}

fn format_row(ui: &mut Ui, ink: &Ink, name: &str, ext: &str, ar: bool) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{name} {ext}")));
    if resp.hovered() || resp.has_focus() {
        ui.painter().rect_filled(r, 7.0, ink.hover);
    }
    let badge = ext.to_uppercase();
    let g = ui.painter().layout_no_wrap(badge, font(10.5), ink.accent);
    let bw = (g.size().x + 12.0).max(40.0);
    let bx = if ar { r.left() + 6.0 } else { r.right() - 6.0 - bw };
    let b = Rect::from_min_size(pos2(bx, r.center().y - 9.0), vec2(bw, 18.0));
    ui.painter().rect_filled(b, 5.0, ink.accent.gamma_multiply(if ink.dark { 0.22 } else { 0.12 }));
    ui.painter().galley(b.center() - g.size() / 2.0, g, ink.accent);
    let text = Rect::from_x_y_ranges(if ar { b.right() + 8.0..=r.right() - 8.0 } else { r.left() + 8.0..=b.left() - 8.0 }, r.y_range());
    side_text(ui, text, name, font(13.0), ink.text, ar);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[derive(Clone, Copy)]
enum Look {
    Plain,
    On,
    Off,
    Accent(bool),
}

impl Look {
    fn toggle(on: bool) -> Self {
        if on { Self::On } else { Self::Plain }
    }

    fn enabled(on: bool) -> Self {
        if on { Self::Plain } else { Self::Off }
    }
}

fn divider(ui: &mut Ui, ink: &Ink) {
    let (r, _) = ui.allocate_exact_size(vec2(9.0, BUTTON_H), Sense::hover());
    ui.painter().vline(r.center().x, r.shrink(5.0).y_range(), Stroke::new(1.0, ink.line));
}

fn button(ui: &mut Ui, ink: &Ink, icon: Option<Icon>, label: &str, look: Look, tip: &str) -> Response {
    let arabic = label.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c));
    let color = match look {
        Look::Off => ink.dim.gamma_multiply(0.55),
        Look::On | Look::Accent(_) => ink.accent,
        Look::Plain => ink.text,
    };
    let g = (!label.is_empty()).then(|| ui.painter().layout_no_wrap(label.to_owned(), font(13.0), color));
    let icon_w = if icon.is_some() { 16.0 } else { 0.0 };
    let gap = if icon.is_some() && g.is_some() { 6.0 } else { 0.0 };
    let w = 18.0 + icon_w + gap + g.as_ref().map_or(0.0, |g| g.size().x);
    let sense = if matches!(look, Look::Off) { Sense::hover() } else { Sense::click() };
    let (r, resp) = ui.allocate_exact_size(vec2(w, BUTTON_H), sense);
    let name = if label.is_empty() { tip } else { label };
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, !matches!(look, Look::Off), name));
    let fill = match look {
        Look::On | Look::Accent(true) => ink.accent.gamma_multiply(if ink.dark { 0.26 } else { 0.13 }),
        Look::Accent(false) => ink.accent.gamma_multiply(if ink.dark { 0.14 } else { 0.07 }),
        _ => Color32::TRANSPARENT,
    };
    let hot = resp.hovered() && !matches!(look, Look::Off);
    ui.painter().rect_filled(r, 8.0, fill);
    if hot {
        ui.painter().rect_filled(r, 8.0, if fill == Color32::TRANSPARENT { ink.hover } else { fill });
    }
    if resp.has_focus() {
        ui.painter().rect_stroke(r, 8.0, Stroke::new(1.5, ink.accent), StrokeKind::Inside);
    }
    let inner = r.shrink2(vec2(9.0, 0.0));
    if let Some(i) = icon {
        let c = if arabic { inner.right() - icon_w / 2.0 } else { inner.left() + icon_w / 2.0 };
        paint(ui.painter(), Rect::from_center_size(pos2(c, r.center().y), Vec2::splat(icon_w)), i, 15.0, color);
    }
    if let Some(g) = g {
        let x = if arabic { inner.left() } else { inner.right() - g.size().x };
        ui.painter().galley(pos2(x, r.center().y - g.size().y / 2.0), g, color);
    }
    let resp = if hot { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
    resp.on_hover_text(tip)
}

/// العربية | English: both always in view, the current one filled; one press changes the app.
fn language_switch(ui: &mut Ui, ink: &Ink, lang: Lang) -> Option<bool> {
    let ar_g = ui.painter().layout_no_wrap("العربية".into(), font(12.5), ink.text);
    let en_g = ui.painter().layout_no_wrap("English".into(), font(12.5), ink.text);
    let (aw, ew) = (ar_g.size().x + 20.0, en_g.size().x + 20.0);
    let (r, _) = ui.allocate_exact_size(vec2(aw + ew + 4.0, BUTTON_H), Sense::hover());
    ui.painter().rect(r, 9.0, ink.page, Stroke::new(1.0, ink.line), StrokeKind::Inside);
    let inner = r.shrink(2.0);
    let en_r = Rect::from_min_size(inner.min, vec2(ew, inner.height()));
    let ar_r = Rect::from_min_max(pos2(en_r.right(), inner.top()), inner.max);
    let mut picked = None;
    for (rect, g, arabic, name) in [(ar_r, ar_g, true, "العربية"), (en_r, en_g, false, "English")] {
        let on = lang == if arabic { Lang::Ar } else { Lang::En };
        let resp = ui.interact(rect, ui.id().with(("lang", arabic)), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, on, name));
        if on {
            ui.painter().rect_filled(rect, CornerRadius::same(7), ink.accent);
        } else if resp.hovered() {
            ui.painter().rect_filled(rect, CornerRadius::same(7), ink.hover);
        }
        let color = if on { on_accent(ink.accent) } else { ink.dim };
        ui.painter().galley_with_override_text_color(rect.center() - g.size() / 2.0, g, color);
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(if arabic { "حوّل الواجهة إلى العربية" } else { "Switch the interface to English" }).clicked() && !on {
            picked = Some(arabic);
        }
    }
    picked
}

/// Black or white, whichever reads on `c`.
pub(crate) fn on_accent(c: Color32) -> Color32 {
    let l = 0.299 * f32::from(c.r()) + 0.587 * f32::from(c.g()) + 0.114 * f32::from(c.b());
    if l > 165.0 { Color32::from_rgb(0x14, 0x16, 0x1C) } else { Color32::WHITE }
}
