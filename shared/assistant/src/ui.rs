//! The chat panel.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};

use egui::{Align, Frame, Layout, Margin, RichText, ScrollArea, Stroke, TextEdit};

use crate::agent::{Bridge, Engine, Event};
use crate::config::Settings;
use crate::llm::{Endpoint, Provider};
use crate::local::{self, Progress};
use crate::{AppSpec, Translate};

/// The green of "connected", readable on the light and the dark panel.
const GOOD: egui::Color32 = egui::Color32::from_rgb(0x2E, 0xA0, 0x5F);

enum Entry {
    User(String),
    Step { label: String, ok: bool, detail: String },
    Answer(String),
    Error(String),
}

#[derive(PartialEq)]
enum View {
    Chat,
    Settings,
}

/// The ways to give the assistant a model.
#[derive(Clone, Copy, PartialEq)]
enum Way {
    Key,
    Local,
    Link,
}

struct Download {
    progress: Arc<Mutex<Progress>>,
    cancel: Arc<AtomicBool>,
    result: Receiver<Result<(), String>>,
}

pub struct Assistant {
    /// Is the panel shown?
    pub open: bool,
    app: AppSpec,
    translate: Translate,
    settings: Settings,
    engine: Option<Engine>,
    entries: Vec<Entry>,
    input: String,
    /// A request typed before the app's channel was ready, with the app's state line then; sent
    /// once the engine has connected.
    pending: Option<(String, String)>,
    busy: bool,
    status: String,
    view: View,
    download: Option<Download>,
    download_error: Option<String>,
    key_input: String,
    /// The way to connect that is open in the setup cards.
    way: Way,
    /// A pasted key being tried: the service, the key, and the answer with its models.
    trying: Option<(Provider, String, Receiver<Result<Vec<String>, String>>)>,
    try_error: Option<String>,
    models: Option<Result<Vec<String>, String>>,
    models_rx: Option<Receiver<Result<Vec<String>, String>>>,
    arabic: bool,
    /// The panel goes on the right (left in a right-to-left interface).
    rtl: bool,
    focus_input: bool,
    /// A question waiting for the user's yes or no.
    question: Option<String>,
    /// Files the assistant wrote, oldest first, until the app takes them ([`Self::take_saved`]).
    saved: Vec<String>,
}

impl Assistant {
    pub fn new(app: AppSpec, translate: Translate) -> Self {
        Self {
            open: false,
            app,
            translate,
            settings: Settings::load(),
            engine: None,
            entries: Vec::new(),
            input: String::new(),
            pending: None,
            busy: false,
            status: String::new(),
            view: View::Chat,
            download: None,
            download_error: None,
            key_input: String::new(),
            way: Way::Key,
            trying: None,
            try_error: None,
            models: None,
            models_rx: None,
            arabic: true,
            rtl: true,
            focus_input: false,
            question: None,
            saved: Vec::new(),
        }
    }

    pub fn toggle(&mut self) {
        self.open = !self.open;
        self.focus_input = self.open;
    }

    /// The interface language and direction (call when they change, or every frame).
    pub fn set_language(&mut self, arabic: bool, rtl: bool) {
        self.arabic = arabic;
        self.rtl = rtl;
    }

    /// A row filled from the side opposite to where reading starts.
    fn far_side(&self) -> Layout {
        if self.arabic { Layout::left_to_right(Align::Center) } else { Layout::right_to_left(Align::Center) }
    }

    fn t<'a>(&self, ar: &'a str, en: &'a str) -> &'a str {
        if self.arabic { ar } else { en }
    }

    /// The next file the assistant wrote, for an app that opens results in its window (the
    /// assistant worked on files, not on the window).
    pub fn take_saved(&mut self) -> Option<String> {
        (!self.saved.is_empty()).then(|| self.saved.remove(0))
    }

    /// Start talking to the app through `bridge` (after `show` returned true).
    pub fn connect(&mut self, bridge: Bridge, ctx: &egui::Context) {
        self.engine = Some(Engine::start(self.app, bridge, self.arabic, self.translate.clone(), ctx.clone()));
        if let Some((text, state)) = self.pending.take() {
            self.send(text, state);
        }
    }

    /// Is the engine connected to the app?
    pub fn connected(&self) -> bool {
        self.engine.is_some()
    }

    fn endpoint(&self) -> Endpoint {
        let p = self.settings.provider;
        let model = if p == Provider::Local { self.settings.local_model(self.app.id).id.to_string() } else { self.settings.model(p) };
        Endpoint { provider: p, local_base: String::new(), key: self.settings.key(p), model, think: self.settings.think }
    }

    fn send(&mut self, text: String, state: String) {
        let ep = self.endpoint();
        if let Some(e) = &self.engine {
            self.entries.push(Entry::User(text.clone()));
            self.busy = true;
            self.status = self.t("يفكّر…", "Thinking…").into();
            e.ask(text, state, ep);
        }
    }

    fn ready(&self) -> bool {
        match self.settings.provider {
            Provider::Local => self.settings.local_model(self.app.id).installed(),
            p => self.settings.has_key(p),
        }
    }

    fn poll(&mut self) {
        let Some(e) = &self.engine else { return };
        while let Ok(ev) = e.events.try_recv() {
            match ev {
                Event::Status(s) => self.status = s,
                Event::Confirm(q) => self.question = Some(q),
                Event::Step { label, ok, detail } => self.entries.push(Entry::Step { label, ok, detail }),
                Event::Answer(a) => {
                    if !a.is_empty() {
                        self.entries.push(Entry::Answer(a));
                    }
                }
                Event::Error(err) => self.entries.push(Entry::Error(err)),
                Event::Saved(file) => {
                    if self.saved.len() >= 16 {
                        self.saved.remove(0);
                    }
                    self.saved.push(file);
                }
                Event::Idle => {
                    self.busy = false;
                    self.status.clear();
                    self.question = None;
                }
            }
        }
        if let Some(d) = &self.download {
            if let Ok(r) = d.result.try_recv() {
                self.download = None;
                self.download_error = r.err().filter(|e| e != "cancelled");
            }
        }
        if let Some((p, key, rx)) = &self.trying
            && let Ok(answer) = rx.try_recv()
        {
            let (p, key) = (*p, key.clone());
            self.trying = None;
            match answer {
                Ok(list) => {
                    self.settings.provider = p;
                    self.settings.set_key(p, &key);
                    if !list.contains(&self.settings.model(p))
                        && let Some(first) = pick_default(p, &list)
                    {
                        self.settings.set_model(p, &first);
                    }
                    self.settings.save();
                    self.key_input.clear();
                    self.models = Some(Ok(list));
                    self.view = View::Chat;
                    self.focus_input = true;
                }
                Err(e) => self.try_error = Some(self.explain(&e)),
            }
        }
        if let Some(rx) = &self.models_rx {
            if let Ok(r) = rx.try_recv() {
                if let Ok(list) = &r {
                    let p = self.settings.provider;
                    let current = self.settings.model(p);
                    if !list.contains(&current) {
                        if let Some(first) = pick_default(p, list) {
                            self.settings.set_model(p, &first);
                            self.settings.save();
                        }
                    }
                }
                self.models = Some(r);
                self.models_rx = None;
            }
        }
    }

    /// Draw the panel when it is open. `state` is one line about the app now (the open document).
    /// Returns true when the assistant needs the app's control channel: call [`Self::connect`].
    pub fn show(&mut self, ui: &mut egui::Ui, state: &str) -> bool {
        self.poll();
        if !self.open {
            return false;
        }
        let panel = if self.rtl { egui::Panel::left("warsha-assistant") } else { egui::Panel::right("warsha-assistant") };
        let fill = ui.visuals().panel_fill;
        let mut need = false;
        let r = panel
            .resizable(true)
            .default_size(self.settings.width)
            .size_range(300.0..=720.0)
            .frame(Frame::NONE.fill(fill).inner_margin(Margin::symmetric(10, 8)))
            .show(ui, |ui| {
                // Arabic reads from the right: every row and paragraph starts there.
                let from = if self.arabic { Align::Max } else { Align::Min };
                ui.with_layout(Layout::top_down(from), |ui| {
                    self.header(ui);
                    ui.separator();
                    match self.view {
                        View::Settings => self.settings_view(ui),
                        View::Chat => need = self.chat_view(ui, state),
                    }
                });
            });
        let w = r.response.rect.width();
        if (w - self.settings.width).abs() > 4.0 && !ui.ctx().input(|i| i.pointer.any_down()) {
            self.settings.width = w;
            self.settings.save();
        }
        if self.busy || self.download.is_some() || self.models_rx.is_some() || self.trying.is_some() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(150));
        }
        need
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        // The model's name goes under the title: beside it, the buttons overlap it in a narrow panel.
        ui.horizontal(|ui| {
            ui.label(RichText::new(self.t("مساعد ورشة", "Warsha Assistant")).strong().size(15.0));
            ui.with_layout(self.far_side(), |ui| {
                if ui.button("×").on_hover_text(self.t("إغلاق", "Close")).clicked() {
                    self.open = false;
                }
                let (label, tip) = if self.view == View::Chat { (self.t("الإعدادات", "Settings"), "") } else { (self.t("المحادثة", "Chat"), "") };
                let _ = tip;
                if ui.button(label).clicked() {
                    self.view = if self.view == View::Chat { View::Settings } else { View::Chat };
                }
                if self.view == View::Chat && !self.entries.is_empty() && ui.add_enabled(!self.busy, egui::Button::new(self.t("محادثة جديدة", "New chat"))).clicked() {
                    self.entries.clear();
                    if let Some(e) = &self.engine {
                        e.reset();
                    }
                }
            });
        });
        let p = self.settings.provider;
        let using = match p {
            _ if !self.ready() => self.t("غير متصل بعد", "Not connected yet").to_string(),
            Provider::Local => {
                let m = self.settings.local_model(self.app.id);
                format!("{} · {}", self.t(m.name_ar, m.name_en), self.t("مجاني على جهازك", "free, on this computer"))
            }
            p => crate::llm::friendly(&self.settings.model(p)),
        };
        ui.horizontal(|ui| {
            let (dot, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
            let color = if self.ready() { GOOD } else { ui.visuals().weak_text_color() };
            ui.painter().circle_filled(dot.center(), 3.5, color);
            ui.label(RichText::new(using).small().weak());
        });
    }

    fn chat_view(&mut self, ui: &mut egui::Ui, state: &str) -> bool {
        if !self.ready() {
            self.setup_card(ui);
            return false;
        }
        let mut need = false;
        let input_h = 86.0;
        let list_h = (ui.available_height() - input_h).max(80.0);
        ScrollArea::vertical().auto_shrink([false, false]).stick_to_bottom(true).max_height(list_h).show(ui, |ui| {
            ui.set_width(ui.available_width());
            if self.entries.is_empty() {
                self.welcome(ui);
            }
            for e in &self.entries {
                entry_ui(ui, e, self.arabic);
            }
            if let Some(q) = self.question.clone() {
                ui.add_space(6.0);
                Frame::NONE
                    .stroke(Stroke::new(1.0, ui.visuals().warn_fg_color))
                    .corner_radius(8.0)
                    .inner_margin(Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(q);
                        ui.horizontal(|ui| {
                            let keep = self.t("لا، احفظ نسخة جديدة", "No, save a new copy");
                            let replace = self.t("نعم، استبدل الأصل", "Yes, replace the original");
                            if ui.button(keep).clicked() {
                                self.question = None;
                                if let Some(e) = &self.engine {
                                    e.answer(false);
                                }
                            }
                            if ui.button(replace).clicked() {
                                self.question = None;
                                if let Some(e) = &self.engine {
                                    e.answer(true);
                                }
                            }
                        });
                    });
            } else if self.busy {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new(&self.status).weak());
                });
            }
        });
        ui.separator();
        let example = examples(self.app.id, self.arabic)[1];
        let hint = if self.arabic { format!("اطلب أي شيء… مثل: {example}") } else { format!("Ask anything… e.g. {example}") };
        let edit = TextEdit::multiline(&mut self.input)
            .hint_text(hint)
            .desired_rows(2)
            .desired_width(f32::INFINITY)
            .horizontal_align(if self.arabic { Align::Max } else { Align::Min })
            .return_key(Some(egui::KeyboardShortcut::new(egui::Modifiers::SHIFT, egui::Key::Enter)));
        let resp = ui.add(edit);
        if self.focus_input {
            resp.request_focus();
            self.focus_input = false;
        }
        let enter = resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.shift);
        ui.horizontal(|ui| {
            if self.busy {
                if ui.button(self.t("إيقاف", "Stop")).clicked() {
                    if let Some(e) = &self.engine {
                        e.stop();
                    }
                }
            } else {
                let send = ui.add_enabled(!self.input.trim().is_empty(), egui::Button::new(self.t("إرسال", "Send"))).clicked() || enter;
                if send && !self.input.trim().is_empty() {
                    let text = std::mem::take(&mut self.input).trim().to_string();
                    if self.engine.is_some() {
                        self.send(text, state.to_string());
                    } else {
                        self.pending = Some((text, state.to_string()));
                        self.busy = true;
                        self.status = self.t("الاتصال بالتطبيق…", "Connecting to the app…").into();
                        need = true;
                    }
                    resp.request_focus();
                }
            }
            ui.with_layout(self.far_side(), |ui| {
                ui.label(RichText::new(self.t("Enter للإرسال · Shift+Enter لسطر جديد", "Enter to send · Shift+Enter new line")).small().weak());
            });
        });
        need
    }

    fn welcome(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        ui.label(RichText::new(self.t(
            &format!("أهلاً! أنا مساعدك داخل {}. اطلب مني ما تريد وأنا أنفّذه في التطبيق مباشرة.", self.app.name_ar),
            &format!("Hi! I'm your assistant in {}. Ask for anything and I'll do it in the app.", self.app.name_en),
        )));
        ui.add_space(6.0);
        ui.label(RichText::new(self.t("أمثلة (اضغط مثالاً لتجربته):", "Examples (click one to try it):")).small().weak());
        for ex in examples(self.app.id, self.arabic) {
            let r = ui.add(egui::Label::new(RichText::new(format!("• {ex}")).weak()).sense(egui::Sense::click()));
            if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.input = ex.to_string();
                self.focus_input = true;
            }
        }
    }

    /// What went wrong with a pasted key, in words that say what to do.
    fn explain(&self, e: &str) -> String {
        let low = e.to_lowercase();
        if low.starts_with("network") {
            self.t("تعذّر الاتصال بالخدمة. تحقق من الإنترنت ثم أعد المحاولة.", "Couldn't reach the service. Check the internet connection and try again.").into()
        } else if ["invalid", "incorrect", "api key", "api_key", "unauthorized", "refused", "credential"].iter().any(|w| low.contains(w)) {
            self.t("المفتاح غير صحيح أو ملغى. انسخه كاملًا من صفحة المفاتيح والصقه من جديد.", "The key is wrong or was revoked. Copy the whole key from the keys page and paste it again.").into()
        } else {
            e.to_string()
        }
    }

    /// Nothing connected yet: the ways to connect.
    fn setup_card(&mut self, ui: &mut egui::Ui) {
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(6.0);
            ui.label(RichText::new(self.t("وصّل المساعد في دقيقة", "Connect the assistant in a minute")).strong().size(16.0));
            ui.label(self.t(
                "بعد التوصيل اكتب طلبك بكلامك، والمساعد يرى المستند وينفّذ التعديل فيه مباشرة.",
                "Once connected, ask in your own words: the assistant sees your document and makes the change in it.",
            ));
            ui.add_space(8.0);
            self.ways(ui);
        });
    }

    /// The three ways, one open at a time.
    fn ways(&mut self, ui: &mut egui::Ui) {
        let titles = [
            (Way::Key, self.t("Claude أو ChatGPT أو Gemini", "Claude, ChatGPT or Gemini"), self.t("بمفتاح من حسابك · الأدق في الطلبات الصعبة", "With a key from your account · best on hard requests")),
            (Way::Local, self.t("نموذج مجاني على جهازك", "A free model on this computer"), self.t("تنزيل مرة واحدة · يعمل دون إنترنت", "One download · works offline")),
            (Way::Link, self.t("من برنامج Claude أو ChatGPT نفسه", "From the Claude or ChatGPT app itself"), self.t("باشتراكك الحالي، دون مفتاح", "With your current plan, no key")),
        ];
        for (way, title, about) in titles {
            let open = self.way == way;
            let v = ui.visuals();
            let stroke = if open { Stroke::new(1.5, v.selection.bg_fill) } else { v.widgets.noninteractive.bg_stroke };
            let frame = Frame::NONE.stroke(stroke).fill(v.faint_bg_color).corner_radius(10.0).inner_margin(Margin::symmetric(12, 10));
            frame.show(ui, |ui| {
                ui.set_width(ui.available_width());
                let head = ui
                    .scope(|ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.add(egui::Label::new(RichText::new(title).strong()).selectable(false));
                        ui.add(egui::Label::new(RichText::new(about).small().weak()).selectable(false));
                    })
                    .response
                    .interact(egui::Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                head.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, open, title));
                if head.clicked() {
                    self.way = way;
                }
                if open {
                    ui.add_space(8.0);
                    match way {
                        Way::Key => self.key_way(ui),
                        Way::Local => self.local_way(ui),
                        Way::Link => self.link_way(ui),
                    }
                }
            });
            ui.add_space(6.0);
        }
    }

    fn key_way(&mut self, ui: &mut egui::Ui) {
        step(ui, 1, self.t("افتح صفحة المفاتيح، وسجّل دخولك، وأنشئ مفتاحًا جديدًا:", "Open the keys page, sign in and create a new key:"), self.arabic);
        ui.horizontal_wrapped(|ui| {
            for (p, name) in [(Provider::Claude, "Claude"), (Provider::OpenAi, "ChatGPT"), (Provider::Gemini, "Gemini")] {
                if ui.button(name).on_hover_text(p.key_page()).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(p.key_page()));
                }
            }
        });
        ui.add_space(6.0);
        step(ui, 2, self.t("انسخ المفتاح والصقه هنا:", "Copy the key and paste it here:"), self.arabic);
        let hint = self.t("المفتاح", "The key");
        let from = if self.arabic { Align::Max } else { Align::Min };
        let field = ui.add(TextEdit::singleline(&mut self.key_input).password(true).desired_width(f32::INFINITY).horizontal_align(from).hint_text(hint));
        if field.changed() {
            self.try_error = None;
        }
        let key = self.key_input.trim().to_string();
        let found = Provider::of_key(&key);
        match found {
            Some(p) => {
                ui.label(RichText::new(format!("{} {}", self.t("✓ مفتاح", "✓ A key for"), p.name(self.arabic))).small().color(GOOD));
            }
            None if key.len() > 8 => {
                ui.label(RichText::new(self.t("هذا لا يشبه مفتاح Claude أو ChatGPT أو Gemini.", "This doesn't look like a Claude, ChatGPT or Gemini key.")).small().color(ui.visuals().warn_fg_color));
            }
            None => {}
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if self.trying.is_some() {
                ui.spinner();
                ui.label(self.t("أتحقق من المفتاح…", "Checking the key…"));
            } else {
                let go = ui.add_enabled(found.is_some(), egui::Button::new(RichText::new(self.t("توصيل", "Connect")).strong()));
                let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if (go.clicked() || enter)
                    && let Some(p) = found
                {
                    self.try_key(p, key, ui.ctx());
                }
                if ui.button(self.t("لصق", "Paste")).clicked() {
                    field.request_focus();
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                }
            }
        });
        if let Some(e) = &self.try_error {
            ui.colored_label(ui.visuals().error_fg_color, e);
        }
        ui.add_space(4.0);
        ui.label(RichText::new(self.t(
            "المفتاح له رصيد مستقل عن الاشتراك الشهري، وتدفع حسب الاستخدام. يُحفظ على جهازك فقط، ويُرسل طلبك وصورة العمل إلى الخدمة التي اخترتها.",
            "A key has its own credit, separate from a monthly plan, and is billed by use. It is kept on this computer only; your request and a picture of the work go to the service you chose.",
        )).small().weak());
    }

    fn try_key(&mut self, p: Provider, key: String, ctx: &egui::Context) {
        let (tx, rx) = channel();
        let (ctx, k) = (ctx.clone(), key.clone());
        std::thread::spawn(move || {
            let _ = tx.send(crate::llm::list_models(p, &k));
            ctx.request_repaint();
        });
        self.try_error = None;
        self.trying = Some((p, key, rx));
    }

    fn local_way(&mut self, ui: &mut egui::Ui) {
        let chosen = self.settings.local_model(self.app.id);
        let suits = local::suggested(self.app.id);
        for m in &local::MODELS {
            let mut line = format!("{} · {}", self.t(m.name_ar, m.name_en), gb(m.size(), self.arabic));
            if m.id == suits.id {
                line = format!("{line} · {} {}", self.t("المقترح لتطبيق", "suggested for"), self.t(self.app.name_ar, self.app.name_en));
            }
            let picked = ui.add_enabled_ui(self.download.is_none(), |ui| ui.radio(chosen.id == m.id, line)).inner;
            if picked.clicked() {
                self.settings.local.insert(self.app.id.to_string(), m.id.to_string());
                self.settings.save();
            }
            let about = if self.arabic {
                let memory = digits(&m.memory.to_string());
                match m.id {
                    "light" => format!("للأجهزة الضعيفة والطلبات القصيرة. ذاكرة {memory} غيغا."),
                    "balanced" => format!("للتعديلات اليومية ورؤية الصور. ذاكرة {memory} غيغا، ويفضّل كرت شاشة."),
                    _ => format!("للمعادلات والمستندات الطويلة والطلبات المركّبة. ذاكرة {memory} غيغا، ويفضّل كرت شاشة."),
                }
            } else {
                match m.id {
                    "light" => format!("For modest computers and short requests. {} GB of memory.", m.memory),
                    "balanced" => format!("For everyday edits and seeing pictures. {} GB of memory, better with a graphics card.", m.memory),
                    _ => format!("For formulas, long documents and requests with many steps. {} GB of memory, better with a graphics card.", m.memory),
                }
            };
            ui.label(RichText::new(about).small().weak());
            ui.add_space(2.0);
        }
        ui.add_space(4.0);
        if let Some(d) = &self.download {
            let p = d.progress.lock().map(|p| p.clone()).unwrap_or_default();
            let frac = if p.total > 0 { p.done as f32 / p.total as f32 } else { 0.0 };
            ui.add(egui::ProgressBar::new(frac).show_percentage());
            ui.label(RichText::new(format!("{} / {}", gb(p.done, self.arabic), gb(p.total.max(1), self.arabic))).small().weak());
            if ui.button(self.t("إيقاف مؤقت", "Pause")).clicked() {
                d.cancel.store(true, Ordering::Relaxed);
            }
        } else if chosen.installed() {
            if self.settings.provider == Provider::Local {
                ui.label(RichText::new(self.t("✓ جاهز ومستخدم الآن", "✓ Ready and in use")).color(GOOD));
            } else if ui.button(RichText::new(self.t("استخدم هذا النموذج", "Use this model")).strong()).clicked() {
                self.use_local();
            }
        } else {
            let label = format!("{} ({})", self.t("تنزيل النموذج", "Download the model"), gb(chosen.size(), self.arabic));
            if ui.button(RichText::new(label).strong()).clicked() {
                self.start_download(chosen, ui.ctx());
            }
        }
        if let Some(e) = &self.download_error {
            ui.colored_label(ui.visuals().error_fg_color, format!("{}: {e}", self.t("تعذّر التنزيل", "Download failed")));
        }
        ui.add_space(4.0);
        ui.label(RichText::new(self.t(
            "لا يخرج شيء من جهازك، ويُنزَّل مرة واحدة لكل تطبيقات ورشة. مبني على Qwen3.5 المفتوح المصدر (Apache-2.0) ومحرك llama.cpp (MIT).",
            "Nothing leaves your computer, and one download serves every Warsha app. Built on the open-source Qwen3.5 (Apache-2.0) and llama.cpp (MIT).",
        )).small().weak());
    }

    fn use_local(&mut self) {
        self.settings.provider = Provider::Local;
        self.settings.save();
        self.models = None;
        self.view = View::Chat;
        self.focus_input = true;
    }

    fn link_way(&mut self, ui: &mut egui::Ui) {
        let lines = [
            self.t("افتح «ورشة» واضغط «الذكاء الاصطناعي».", "Open Warsha and press AI."),
            self.t("اضغط «ربط» بجانب برنامجك: Claude أو ChatGPT أو Gemini.", "Press Link beside your app: Claude, ChatGPT or Gemini."),
            self.t("اطلب من البرنامج نفسه، وهو يفتح التطبيق وينفّذ أمامك.", "Ask in that app: it opens this one and does the work in front of you."),
        ];
        for (i, l) in (1u8..).zip(lines) {
            step(ui, i, l, self.arabic);
        }
        ui.add_space(4.0);
        let hub = warsha_suite::link::hub().is_some();
        if ui.add_enabled(hub, egui::Button::new(RichText::new(self.t("فتح ورشة للربط", "Open Warsha to link")).strong())).clicked() {
            warsha_suite::link::open_hub_ai();
        }
        if !hub {
            ui.label(RichText::new(self.t("برنامج «ورشة» الذي يثبّت التطبيقات غير موجود على هذا الجهاز.", "The Warsha app that installs the others isn't on this computer.")).small().weak());
        } else if !cfg!(windows) {
            ui.label(RichText::new(self.t("الربط متاح حاليًا على ويندوز.", "Linking is available on Windows for now.")).small().weak());
        }
    }

    fn start_download(&mut self, model: &'static local::Model, ctx: &egui::Context) {
        let progress = Arc::new(Mutex::new(Progress::default()));
        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, result) = channel();
        let (p, c, ctx) = (Arc::clone(&progress), Arc::clone(&cancel), ctx.clone());
        std::thread::spawn(move || {
            let r = local::install(model, &p, &c);
            let _ = tx.send(r);
            ctx.request_repaint();
        });
        self.download_error = None;
        self.download = Some(Download { progress, cancel, result });
    }

    fn settings_view(&mut self, ui: &mut egui::Ui) {
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let p = self.settings.provider;
            // What is connected, and switching between those.
            let connected: Vec<Provider> =
                Provider::ALL.into_iter().filter(|p| if *p == Provider::Local { local::installed() } else { self.settings.has_key(*p) }).collect();
            if !connected.is_empty() {
                ui.label(RichText::new(self.t("المتصل", "Connected")).strong());
                for c in connected {
                    ui.horizontal(|ui| {
                        if ui.radio(p == c, c.name(self.arabic)).clicked() && p != c {
                            self.settings.provider = c;
                            self.settings.save();
                            self.models = None;
                        }
                        if c != Provider::Local && ui.small_button(self.t("فصل", "Disconnect")).clicked() {
                            self.settings.set_key(c, "");
                            self.settings.save();
                            self.models = None;
                        }
                    });
                }
                ui.add_space(8.0);
            }
            let p = self.settings.provider;
            if p != Provider::Local && self.settings.has_key(p) {
                self.model_choice(ui, p);
            }
            let think = self.t("تفكير أعمق (أبطأ، وأدق في الطلبات الطويلة)", "Think deeper (slower, better on long requests)");
            if ui.checkbox(&mut self.settings.think, think).changed() {
                self.settings.save();
            }
            ui.add_space(12.0);
            ui.label(RichText::new(self.t("إضافة أو تغيير", "Add or change")).strong());
            ui.add_space(4.0);
            self.ways(ui);
            if local::installed() && self.download.is_none() {
                ui.label(RichText::new(format!("{} {}", self.t("مساحة النماذج على جهازك:", "Models on this computer:"), gb(local::disk_size(), self.arabic))).small().weak());
                if ui.button(self.t("حذف النماذج من الجهاز", "Delete the models from this computer")).clicked() {
                    let _ = local::uninstall();
                }
            }
        });
    }

    fn model_choice(&mut self, ui: &mut egui::Ui, p: Provider) {
        if self.models.is_none() && self.models_rx.is_none() {
            self.fetch_models(ui.ctx());
        }
        let current = self.settings.model(p);
        let list = self.models.as_ref().and_then(|m| m.as_ref().ok()).cloned().unwrap_or_default();
        ui.horizontal(|ui| {
            ui.label(self.t("النموذج:", "Model:"));
            egui::ComboBox::from_id_salt("warsha-assistant-model").selected_text(crate::llm::friendly(&current)).show_ui(ui, |ui| {
                for m in &list {
                    if ui.selectable_label(*m == current, crate::llm::friendly(m)).on_hover_text(m).clicked() {
                        self.settings.set_model(p, m);
                        self.settings.save();
                    }
                }
            });
            if self.models_rx.is_some() {
                ui.spinner();
            }
        });
        if let Some(Err(e)) = &self.models {
            let e = self.explain(e);
            ui.colored_label(ui.visuals().error_fg_color, e);
        }
        ui.add_space(4.0);
    }

    fn fetch_models(&mut self, ctx: &egui::Context) {
        let p = self.settings.provider;
        let key = self.settings.key(p);
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(crate::llm::list_models(p, &key));
            ctx.request_repaint();
        });
        self.models_rx = Some(rx);
    }
}

fn entry_ui(ui: &mut egui::Ui, e: &Entry, arabic: bool) {
    let v = ui.visuals().clone();
    match e {
        Entry::User(t) => {
            ui.add_space(6.0);
            Frame::NONE
                .fill(v.selection.bg_fill.gamma_multiply(0.35))
                .corner_radius(8.0)
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(t);
                });
        }
        Entry::Step { label, ok, detail } => {
            let (mark, color) = if *ok { ("✓", v.weak_text_color()) } else { ("✗", v.error_fg_color) };
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(mark).color(color).small());
                ui.label(RichText::new(label).color(color).small());
                if !detail.is_empty() {
                    ui.label(RichText::new(detail).color(v.weak_text_color()).small());
                }
            });
        }
        Entry::Answer(t) => {
            ui.add_space(4.0);
            Frame::NONE
                .fill(v.faint_bg_color)
                .stroke(Stroke::new(1.0, v.widgets.noninteractive.bg_stroke.color))
                .corner_radius(8.0)
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(egui::Label::new(t.as_str()).selectable(true));
                });
        }
        Entry::Error(t) => {
            ui.add_space(4.0);
            // The helper that carries out the work ships beside the app; without it nothing can run.
            let text = if t.starts_with("cannot start") && !t.starts_with("cannot start the model") {
                if arabic { "جزء من التطبيق ناقص. أعد تثبيته من برنامج ورشة ثم جرّب مرة ثانية." } else { "Part of this app is missing. Install it again from Warsha, then try once more." }.to_string()
            } else {
                format!("{} {t}", if arabic { "تعذّر ذلك:" } else { "Couldn't do that:" })
            };
            ui.colored_label(v.error_fg_color, text);
        }
    }
}

/// Requests that work well in each app, for the welcome card.
fn examples(app: &str, arabic: bool) -> [&'static str; 4] {
    match (app, arabic) {
        ("retoush", true) => ["الصورة باهتة شوي، خلها أوضح وألوانها أحلى", "زد التباين شوي", "حوّلها أبيض وأسود", "قصها مربع للانستقرام واحفظها"],
        ("retoush", false) => ["The photo is dull: make it clearer and the colours nicer", "Add a little contrast", "Make it black and white", "Crop it square for Instagram and save it"],
        ("reesha", true) => ["ارسم دائرة حمراء في وسط الصفحة", "أضف عنواناً كبيراً أعلى الصفحة", "وسّط كل الأشكال أفقياً", "جمّع الأشكال المحددة"],
        ("reesha", false) => ["Draw a red circle in the middle of the page", "Add a big title at the top", "Centre all the shapes horizontally", "Group the selected shapes"],
        ("satr", true) => ["اكتب خطاباً رسمياً لمدير المدرسة أطلب فيه إجازة", "خلّ السطر الأول عنواناً رئيسياً", "استبدل كلمة الخميس بالجمعة في كل المستند", "احفظ المستند PDF"],
        ("satr", false) => ["Write a formal letter to the head teacher asking for a day off", "Make the first line a main heading", "Replace Thursday with Friday everywhere", "Save the document as PDF"],
        ("minbar", true) => ["سوّ عرضاً تقديمياً عن أهمية الماء من ٥ شرائح", "أضف انتقال تلاشي لكل الشرائح", "اكتب ملاحظات المتحدث للشريحة الأولى", "صدّر العرض PDF"],
        ("minbar", false) => ["Make a 5-slide presentation on why water matters", "Add a fade transition to every slide", "Write speaker notes for the first slide", "Export the presentation as PDF"],
        ("kashf", true) => ["سوّ جدولاً فيه أسماء ٤ طلاب ودرجاتهم", "احسب المجموع تحت العمود", "سوّ رسماً بيانياً بالأعمدة للدرجات", "ثبّت صف العناوين"],
        ("kashf", false) => ["Make a table of 4 students and their marks", "Total the column below it", "Make a column chart of the marks", "Freeze the header row"],
        ("watheeq", true) => ["لخّص لي محتوى الملف", "احذف الصفحة الأخيرة", "استخرج الصفحتين ٢ و٣ في ملف منفصل", "في أي صفحة تُذكر كلمة الميزانية؟"],
        ("watheeq", false) => ["Summarise the file for me", "Delete the last page", "Extract pages 2 and 3 into a new file", "Which page mentions the budget?"],
        ("nasaq", true) => ["أضف عنواناً أعلى الصفحة", "خلّ الصفحة بثلاثة أعمدة", "اكتب فقرة قصيرة تحت العنوان", "صدّر الصفحة صورة PNG"],
        ("nasaq", false) => ["Add a title at the top of the page", "Make the page three columns", "Write a short paragraph under the title", "Export the page as a PNG"],
        ("monteer", true) => ["حط المقطع على الخط الزمني", "أضف انتقال تلاشي في بداية المقطع", "خلّ السلسلة عمودية للجوال", "قص المقطع عند الثانية ٥"],
        ("monteer", false) => ["Put the clip on the timeline", "Add a fade at the start of the clip", "Make the sequence vertical for phones", "Cut the clip at 5 seconds"],
        ("wamda", true) => ["أضف نص «مرحبا» في التكوين", "خلّ الطبقة تظهر تدريجياً في أول ثانية", "أضف ضبابية على الطبقة", "أضف خلفية سوداء"],
        ("wamda", false) => ["Add the text \"Hello\" to the composition", "Fade the layer in over the first second", "Blur the layer", "Add a black background"],
        ("sada", true) => ["أضف مسار صوت ستيريو جديد", "أضف صدى (ريفيرب) على المسار", "أضف فيد إن وفيد آوت للمقطع", "صدّر المكس ملف wav"],
        ("sada", false) => ["Add a new stereo audio track", "Put reverb on the track", "Fade the clip in and out", "Bounce the mix to a wav file"],
        ("tayf", true) => ["الصورة غامقة، فتّحها شوي", "خلّ ألوانها أدفى", "قصها مربعاً", "قيّمها خمس نجوم"],
        ("tayf", false) => ["The photo is dark: brighten it a little", "Make the colours warmer", "Crop it square", "Rate it five stars"],
        ("mukhattat", true) => ["ارسم غرفة ٥ × ٤ متر", "سوّ الجدار الداخلي بسماكة ٢٠ سم", "أضف بُعداً لطول الغرفة", "احفظ المخطط DXF"],
        ("mukhattat", false) => ["Draw a 5 × 4 m room", "Make the inner wall 20 cm thick", "Add a dimension for the room's length", "Save the drawing as DXF"],
        (_, true) => ["ماذا تستطيع أن تفعل هنا؟", "اعرض لي المستند الحالي", "تراجع عن آخر خطوة", "احفظ العمل"],
        (_, false) => ["What can you do here?", "Show me the current document", "Undo the last step", "Save the work"],
    }
}

/// A numbered line of instructions.
fn step(ui: &mut egui::Ui, n: u8, text: &str, arabic: bool) {
    let n = if arabic { digits(&n.to_string()) } else { n.to_string() };
    ui.horizontal_top(|ui| {
        ui.label(RichText::new(n).strong());
        ui.label(text);
    });
}

/// `s` with Arabic-Indic digits.
fn digits(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '0'..='9' => char::from_u32(0x0660 + c as u32 - '0' as u32).unwrap_or(c),
            '.' => '٫',
            c => c,
        })
        .collect()
}

/// `2.7 GB`, in Arabic-Indic digits in the Arabic interface.
fn gb(bytes: u64, arabic: bool) -> String {
    let s = format!("{:.1}", bytes as f64 / 1e9);
    if arabic { format!("{} غيغابايت", digits(&s)) } else { format!("{s} GB") }
}

/// A sensible model from a provider's list when the saved one isn't offered.
fn pick_default(p: Provider, list: &[String]) -> Option<String> {
    let prefs: &[&str] = match p {
        Provider::Claude => &["claude-opus-5-6", "claude-opus", "claude-sonnet", "claude"],
        Provider::OpenAi => &["gpt-5-mini", "gpt-5", "gpt-4.1-mini", "gpt-4o-mini", "gpt"],
        Provider::Gemini => &["gemini-2.5-flash", "flash", "gemini"],
        Provider::Local => &[],
    };
    for pre in prefs {
        let mut hits: Vec<&String> = list.iter().filter(|m| m.contains(pre) && !m.contains("preview") && !m.contains("tts") && !m.contains("image")).collect();
        hits.sort();
        if let Some(h) = hits.last() {
            return Some((*h).clone());
        }
    }
    list.first().cloned()
}
