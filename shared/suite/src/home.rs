//! The start screen: what every app opens on.

use egui::{Color32, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

use crate::apps::APPS;
use crate::bar::{Ink, app_tile, elided, font, lighten, on_accent, side_text};
use crate::icons::{Icon, paint};
use crate::recents::{Recent, ago, now};
use crate::{Action, Lang, Suite, View, link};

const MAX_WIDTH: f32 = 1060.0;
const CARD: Vec2 = vec2(156.0, 148.0);
const GAP: f32 = 12.0;
const ROW_H: f32 = 58.0;

impl Suite {
    /// The start screen over the rest of the window, when it is up. Call after the app has drawn
    /// itself; `rect` is what the bar left.
    pub fn home(&mut self, ui: &mut Ui, rect: Rect, view: &View<'_>) -> Option<Action> {
        if !self.home_open() {
            return None;
        }
        if self.installed.is_empty() {
            self.installed = APPS.iter().filter(|a| link::installed(a)).map(|a| a.id).collect();
            self.installed.push(self.app.id);
        }
        let ink = Ink::of(ui, self.app.color);
        // An area of its own: everything under it stops reacting to the pointer.
        egui::Area::new(egui::Id::new("warsha-suite-home"))
            .order(egui::Order::Background)
            .movable(false)
            .constrain(false)
            .fade_in(false)
            .fixed_pos(rect.min)
            .show(ui.ctx(), |ui| {
                ui.set_clip_rect(rect);
                ui.painter().rect_filled(rect, 0.0, ink.page);
                ui.interact(rect, ui.id().with("back"), Sense::click_and_drag());
                let mut page = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)));
                self.page(&mut page, rect, view, &ink)
            })
            .inner
    }

    fn page(&mut self, ui: &mut Ui, rect: Rect, view: &View<'_>, ink: &Ink) -> Option<Action> {
        let ar = view.lang == Lang::Ar;
        let mut action = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let w = (rect.width() - 56.0).clamp(240.0, MAX_WIDTH);
            let left = rect.left() + (rect.width() - w) / 2.0;
            let mut y = ui.cursor().top();
            let top = y;
            let span = |y: f32, h: f32| Rect::from_min_size(pos2(left, y), vec2(w, h));

            // A band in the app's colour behind the title.
            let band = Rect::from_min_size(pos2(rect.left(), y), vec2(rect.width(), 132.0));
            banner(ui, band, self.app.color, ink);
            y += 28.0;
            let head = span(y, 76.0);
            let icon_x = if ar { head.right() - 76.0 } else { head.left() };
            if let Some(t) = self.app.texture(ui.ctx()) {
                let r = Rect::from_min_size(pos2(icon_x, head.top()), Vec2::splat(76.0));
                ui.painter().image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            let words = Rect::from_x_y_ranges(if ar { head.left()..=icon_x - 16.0 } else { icon_x + 92.0..=head.right() }, head.y_range());
            side_text(ui, Rect::from_min_size(words.min + vec2(0.0, 8.0), vec2(words.width(), 34.0)), self.app.name(ar), font(28.0), ink.text, ar);
            side_text(ui, Rect::from_min_size(words.min + vec2(0.0, 42.0), vec2(words.width(), 24.0)), self.app.what(ar), font(14.5), ink.dim, ar);
            // Back to the work that is open.
            if let Some(title) = view.title.as_deref().filter(|_| view.has_work) {
                let text = if ar { format!("ارجع إلى «{title}»") } else { format!("Back to “{title}”") };
                let g = elided(ui, &text, font(13.5), on_accent(ink.accent), 260.0);
                let size = vec2(g.size().x + 52.0, 38.0);
                let r = Rect::from_min_size(pos2(if ar { head.left() } else { head.right() - size.x }, head.center().y - 19.0), size);
                let resp = ui.interact(r, ui.id().with("continue"), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &text));
                let fill = if resp.hovered() { lighten(ink.accent, 0.12) } else { ink.accent };
                ui.painter().rect_filled(r, 10.0, fill);
                let ink_on = on_accent(fill);
                let (gx, ix) = if ar { (r.right() - 14.0 - g.size().x, r.left() + 20.0) } else { (r.left() + 14.0, r.right() - 20.0) };
                ui.painter().galley_with_override_text_color(pos2(gx, r.center().y - g.size().y / 2.0), g, ink_on);
                paint(ui.painter(), Rect::from_center_size(pos2(ix, r.center().y), Vec2::splat(16.0)), if ar { Icon::Back } else { Icon::Send }, 15.0, ink_on);
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.close_home();
                }
            }
            y = band.bottom() + 20.0;

            // Start something.
            side_text(ui, span(y, 26.0), if ar { "ابدأ" } else { "Start" }, font(17.0), ink.text, ar);
            y += 34.0;
            let per_row = (((w + GAP) / (CARD.x + GAP)).floor() as usize).max(1);
            let count = view.templates.len() + 2;
            // Cards share the row's width evenly.
            let cw = ((w + GAP) / per_row as f32 - GAP).min(CARD.x + 34.0);
            for i in 0..count {
                let (col, row) = (i % per_row, i / per_row);
                let x = if ar { left + w - cw - col as f32 * (cw + GAP) } else { left + col as f32 * (cw + GAP) };
                let r = Rect::from_min_size(pos2(x, y + row as f32 * (CARD.y + GAP)), vec2(cw, CARD.y));
                match i {
                    0 => {
                        let w = view.words.new;
                        let note = match (view.words.new.1 == "New", ar) {
                            (true, true) => "ابدأ من الصفر",
                            (true, false) => "From scratch",
                            (false, true) => "من جهازك",
                            (false, false) => "From your computer",
                        };
                        if card(ui, ink, r, "new", if ar { w.0 } else { w.1 }, note, ar, Face::Main(Icon::New)).clicked() {
                            action = Some(Action::New(""));
                        }
                    }
                    1 => {
                        let w = view.words.open;
                        let note = if ar { "من جهازك" } else { "From your computer" };
                        if card(ui, ink, r, "open", if ar { w.0 } else { w.1 }, note, ar, Face::Soft(Icon::Open)).clicked() {
                            action = Some(Action::Open);
                        }
                    }
                    _ => {
                        let Some(t) = view.templates.get(i - 2) else { continue };
                        if card(ui, ink, r, t.id, if ar { t.ar } else { t.en }, if ar { t.note_ar } else { t.note_en }, ar, Face::Page(t.ratio)).clicked() {
                            action = Some(Action::New(t.id));
                        }
                    }
                }
            }
            y += count.div_ceil(per_row) as f32 * (CARD.y + GAP) + 16.0;

            // Recent files.
            let r = view.words.recent;
            side_text(ui, span(y, 26.0), if ar { r.0 } else { r.1 }, font(17.0), ink.text, ar);
            y += 34.0;
            if self.recents.list.is_empty() {
                let r = span(y, 84.0);
                ui.painter().rect(r, 12.0, ink.card, Stroke::new(1.0, ink.line), StrokeKind::Inside);
                paint(ui.painter(), Rect::from_center_size(r.center() - vec2(0.0, 14.0), Vec2::splat(20.0)), Icon::Clock, 20.0, ink.dim);
                let text = if ar { "لا توجد مشاريع بعد. ما تفتحه أو تحفظه يظهر هنا." } else { "Nothing here yet. What you open or save shows up here." };
                ui.painter().text(r.center() + vec2(0.0, 16.0), egui::Align2::CENTER_CENTER, text, font(13.5), ink.dim);
                y += 84.0;
            } else {
                let cols = if w >= 720.0 { 2 } else { 1 };
                let rw = (w - GAP * (cols as f32 - 1.0)) / cols as f32;
                let t = now();
                let mut forget = None;
                let shown = self.recents.list.len().min(12);
                for (i, f) in self.recents.list.iter().take(shown).enumerate() {
                    let (col, row) = (i % cols, i / cols);
                    let x = if ar { left + w - rw - col as f32 * (rw + GAP) } else { left + col as f32 * (rw + GAP) };
                    let r = Rect::from_min_size(pos2(x, y + row as f32 * (ROW_H + 8.0)), vec2(rw, ROW_H));
                    match recent(ui, ink, r, f, t, ar) {
                        Some(true) => action = Some(Action::OpenPath(f.path.clone())),
                        Some(false) => forget = Some(f.path.clone()),
                        None => {}
                    }
                }
                if let Some(p) = forget {
                    self.recents.forget(&p);
                }
                y += shown.div_ceil(cols) as f32 * (ROW_H + 8.0);
            }
            y += 18.0;

            // The other apps.
            side_text(ui, span(y, 26.0), if ar { "تطبيقات ورشة" } else { "Warsha apps" }, font(17.0), ink.text, ar);
            y += 32.0;
            let tile = vec2(82.0, 82.0);
            let per = ((w / (tile.x + 6.0)).floor() as usize).max(1);
            let others: Vec<&'static crate::App> = APPS.iter().filter(|a| a.id != self.app.id).collect();
            let mut go = None;
            for (i, a) in others.iter().enumerate() {
                let (col, row) = (i % per, i / per);
                let x = if ar { left + w - tile.x - col as f32 * (tile.x + 6.0) } else { left + col as f32 * (tile.x + 6.0) };
                let r = Rect::from_min_size(pos2(x, y + row as f32 * (tile.y + 6.0)), tile);
                if app_tile(ui, ink, r, a, ar, self.installed.contains(&a.id), false).clicked() {
                    go = Some(*a);
                }
            }
            y += others.len().div_ceil(per) as f32 * (tile.y + 6.0) + 24.0;
            if let Some(a) = go {
                self.go(a, ar, ui.ctx());
            }
            ui.allocate_rect(Rect::from_min_max(pos2(rect.left(), top), pos2(rect.right(), y)), Sense::hover());
        });
        if action.is_some() {
            self.close_home();
        }
        action
    }
}

/// The app's colour fading into the page.
fn banner(ui: &Ui, r: Rect, color: Color32, ink: &Ink) {
    let strong = mix(ink.page, color, if ink.dark { 0.42 } else { 0.24 });
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(r.left_top(), strong);
    mesh.colored_vertex(r.right_top(), mix(ink.page, color, if ink.dark { 0.20 } else { 0.10 }));
    mesh.colored_vertex(r.right_bottom(), ink.page);
    mesh.colored_vertex(r.left_bottom(), ink.page);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ui.painter().add(egui::Shape::mesh(mesh));
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

enum Face {
    /// The first card, in the app's colour.
    Main(Icon),
    Soft(Icon),
    /// A little page with these proportions.
    Page(f32),
}

#[allow(clippy::too_many_arguments)]
fn card(ui: &mut Ui, ink: &Ink, r: Rect, id: &str, title: &str, note: &str, ar: bool, face: Face) -> Response {
    let resp = ui.interact(r, ui.id().with(("card", id)), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, title));
    let hot = resp.hovered() || resp.has_focus();
    let lift = ui.ctx().animate_bool_with_time(resp.id, hot, 0.12);
    let r = r.translate(vec2(0.0, -2.0 * lift));
    if lift > 0.0 {
        ui.painter().rect_filled(r.translate(vec2(0.0, 4.0 * lift)).expand(1.0), 14.0, Color32::from_black_alpha((26.0 * lift) as u8));
    }
    let p = ui.painter();
    let edge = if hot { ink.accent } else { ink.line };
    p.rect(r, 14.0, ink.card, Stroke::new(if hot { 1.5 } else { 1.0 }, edge), StrokeKind::Inside);
    let art = Rect::from_min_max(r.min + vec2(8.0, 8.0), pos2(r.right() - 8.0, r.bottom() - 54.0));
    match face {
        Face::Main(i) => {
            p.rect_filled(art, 9.0, ink.accent);
            paint(p, art, i, 30.0, on_accent(ink.accent));
        }
        Face::Soft(i) => {
            p.rect_filled(art, 9.0, mix(ink.card, ink.accent, if ink.dark { 0.24 } else { 0.12 }));
            paint(p, art, i, 30.0, ink.accent);
        }
        Face::Page(ratio) => {
            p.rect_filled(art, 9.0, ink.page);
            let room = art.size() - vec2(20.0, 16.0);
            let h = room.y.min(room.x / ratio.max(0.05));
            let page = Rect::from_center_size(art.center(), vec2(h * ratio, h));
            p.rect(page, 3.0, if ink.dark { mix(ink.card, Color32::WHITE, 0.10) } else { Color32::WHITE }, Stroke::new(1.2, mix(ink.line, ink.accent, 0.55)), StrokeKind::Inside);
            // Two lines, as on a page.
            let bar = mix(ink.card, ink.accent, 0.45);
            let lw = page.width() * 0.55;
            for (k, f) in [(0.36_f32, 1.0_f32), (0.56, 0.66)] {
                let y = page.top() + page.height() * k;
                p.rect_filled(Rect::from_center_size(pos2(page.center().x, y), vec2(lw * f, (page.height() * 0.07).clamp(1.5, 4.0))), 1.0, bar);
            }
        }
    }
    let text = Rect::from_min_max(pos2(r.left() + 12.0, r.bottom() - 48.0), pos2(r.right() - 12.0, r.bottom() - 6.0));
    side_text(ui, Rect::from_min_size(text.min, vec2(text.width(), 22.0)), title, font(14.0), ink.text, ar);
    side_text(ui, Rect::from_min_size(text.min + vec2(0.0, 21.0), vec2(text.width(), 18.0)), note, font(11.5), ink.dim, ar);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// One recent file: `Some(true)` opens it, `Some(false)` takes it off the list.
fn recent(ui: &mut Ui, ink: &Ink, r: Rect, f: &Recent, t: u64, ar: bool) -> Option<bool> {
    let title = f.title();
    let resp = ui.interact(r, ui.id().with(("recent", &f.path)), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &title));
    let hot = resp.hovered() || resp.has_focus();
    let p = ui.painter();
    p.rect(r, 11.0, if hot { ink.hover } else { ink.card }, Stroke::new(1.0, if hot { ink.accent.gamma_multiply(0.6) } else { ink.line }), StrokeKind::Inside);
    let badge = Rect::from_min_size(pos2(if ar { r.right() - 52.0 } else { r.left() + 10.0 }, r.center().y - 19.0), vec2(42.0, 38.0));
    p.rect_filled(badge, 8.0, mix(ink.card, ink.accent, if ink.dark { 0.28 } else { 0.14 }));
    let ext = f.ext();
    let g = elided(ui, &ext, font(if ext.len() > 4 { 9.0 } else { 11.5 }), ink.accent, badge.width() - 4.0);
    ui.painter().galley(badge.center() - g.size() / 2.0, g, ink.accent);
    // The remove button, there while the pointer is on the row.
    let close = Rect::from_center_size(pos2(if ar { r.left() + 20.0 } else { r.right() - 20.0 }, r.center().y), Vec2::splat(24.0));
    let mut out = None;
    let near = ui.rect_contains_pointer(r);
    let x = ui.interact(close, ui.id().with(("forget", &f.path)), Sense::click());
    if near {
        if x.hovered() {
            ui.painter().circle_filled(close.center(), 12.0, ink.line);
        }
        paint(ui.painter(), close, Icon::Close, 12.0, ink.dim);
    }
    if x.on_hover_text(if ar { "أزله من القائمة (يبقى الملف في مكانه)" } else { "Take it off the list (the file stays)" }).clicked() {
        out = Some(false);
    }
    let words = Rect::from_x_y_ranges(if ar { close.right() + 6.0..=badge.left() - 12.0 } else { badge.right() + 12.0..=close.left() - 6.0 }, r.y_range());
    side_text(ui, Rect::from_min_size(words.min + vec2(0.0, 8.0), vec2(words.width(), 22.0)), &title, font(14.0), ink.text, ar);
    let when = ago(f.at, t, ar);
    let folder = f.folder();
    let sub = if folder.is_empty() { when } else { format!("{when}  ·  {folder}") };
    side_text(ui, Rect::from_min_size(words.min + vec2(0.0, 30.0), vec2(words.width(), 18.0)), &sub, font(11.5), ink.dim, ar);
    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(&f.path).clicked() && out.is_none() {
        out = Some(true);
    }
    out
}
