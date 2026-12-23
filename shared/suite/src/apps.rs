//! The twelve apps: names, colours, icons, and what each hands to the others.

use egui::Color32;

/// One of Warsha's apps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct App {
    pub id: &'static str,
    pub ar: &'static str,
    /// The Latin name: also its folder on Windows and its bundle on macOS.
    pub en: &'static str,
    pub what_ar: &'static str,
    pub what_en: &'static str,
    pub color: Color32,
    pub(crate) icon: &'static [u8],
}

macro_rules! app {
    ($id:literal, $ar:literal, $en:literal, $war:literal, $wen:literal, $r:literal $g:literal $b:literal) => {
        App {
            id: $id,
            ar: $ar,
            en: $en,
            what_ar: $war,
            what_en: $wen,
            color: Color32::from_rgb($r, $g, $b),
            icon: include_bytes!(concat!("../assets/", $id, ".png")),
        }
    };
}

/// In the order the switcher shows them: pictures, video and sound, documents, engineering.
pub static APPS: [App; 12] = [
    app!("retoush", "ريتوش", "Retoush", "تحرير الصور", "Photo editing", 0x1E 0x6B 0xF0),
    app!("reesha", "ريشة", "Reesha", "الرسم والشعارات", "Drawing and logos", 0xFC 0x62 0x00),
    app!("tayf", "طيف", "Tayf", "مكتبة الصور", "Photo library", 0x01 0xAA 0x9A),
    app!("monteer", "مونتير", "Monteer", "مونتاج الفيديو", "Video editing", 0x64 0x03 0xCC),
    app!("wamda", "ومضة", "Wamda", "الموشن والمؤثرات", "Motion and effects", 0xF3 0x0B 0x79),
    app!("sada", "صدى", "Sada", "تحرير الصوت", "Audio editing", 0x86 0x15 0xF0),
    app!("satr", "سطر", "Satr", "كتابة المستندات", "Documents", 0x1D 0x5F 0xE0),
    app!("kashf", "كشف", "Kashf", "الجداول والحسابات", "Spreadsheets", 0x12 0xB3 0x52),
    app!("minbar", "منبر", "Minbar", "العروض التقديمية", "Presentations", 0xFC 0x97 0x01),
    app!("nasaq", "نسق", "Nasaq", "تنسيق المجلات والكتب", "Page layout", 0xF2 0x3A 0x4B),
    app!("watheeq", "وثيق", "Watheeq", "ملفات PDF", "PDF files", 0xE3 0x1B 0x23),
    app!("mukhattat", "مخطط", "Mukhattat", "الرسم الهندسي", "Technical drawing", 0x0A 0x8C 0xFA),
];

/// The app `id`; the first one for an id that isn't in the list.
pub fn app(id: &str) -> &'static App {
    APPS.iter().find(|a| a.id == id).unwrap_or(&APPS[0])
}

impl App {
    pub fn name(&self, arabic: bool) -> &'static str {
        if arabic { self.ar } else { self.en }
    }

    pub fn what(&self, arabic: bool) -> &'static str {
        if arabic { self.what_ar } else { self.what_en }
    }

    /// The icon's texture, decoded once per context.
    pub fn texture(&self, ctx: &egui::Context) -> Option<egui::TextureHandle> {
        let key = egui::Id::new(("warsha-suite-icon", self.id));
        if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(key)) {
            return Some(t);
        }
        let image = decode(self.icon)?;
        let t = ctx.load_texture(format!("warsha-{}", self.id), image, egui::TextureOptions::LINEAR);
        ctx.data_mut(|d| d.insert_temp(key, t.clone()));
        Some(t)
    }
}

fn decode(bytes: &[u8]) -> Option<egui::ColorImage> {
    let mut reader = png::Decoder::new(bytes).read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    (info.color_type == png::ColorType::Rgba && info.bit_depth == png::BitDepth::Eight)
        .then(|| egui::ColorImage::from_rgba_unmultiplied([info.width as usize, info.height as usize], buf.get(..info.buffer_size()).unwrap_or(&buf)))
}

/// The format the work goes from `from` to `to` in, for the pairs where carrying it across makes
/// sense: one the first app writes and the second opens, places or imports.
pub fn handoff(from: &str, to: &str) -> Option<&'static str> {
    Some(match (from, to) {
        // Pictures.
        ("retoush" | "tayf", "reesha" | "monteer" | "wamda" | "satr" | "minbar" | "nasaq" | "watheeq") => "png",
        ("retoush", "tayf") | ("tayf", "retoush") => "png",
        // Vector drawings keep their paths where the other app reads them.
        ("reesha", "nasaq" | "wamda") => "svg",
        ("reesha", "watheeq") => "pdf",
        ("reesha", "mukhattat") | ("mukhattat", "reesha") => "dxf",
        ("reesha", "retoush" | "tayf" | "monteer" | "satr" | "minbar") => "png",
        ("mukhattat", "watheeq") => "pdf",
        // Sound.
        ("sada", "monteer" | "wamda") => "wav",
        // Documents.
        ("satr", "nasaq") => "docx",
        ("satr" | "minbar" | "kashf" | "nasaq", "watheeq") => "pdf",
        ("kashf", "satr" | "nasaq") => "csv",
        ("satr", "kashf") => "csv",
        ("watheeq", "retoush") => "png",
        ("watheeq", "satr") => "docx",
        ("watheeq", "minbar") => "pptx",
        ("watheeq", "kashf") => "xlsx",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_decodes_and_ids_are_unique() {
        for (i, a) in APPS.iter().enumerate() {
            assert!(decode(a.icon).is_some(), "{}", a.id);
            assert!(!APPS[i + 1..].iter().any(|b| b.id == a.id));
            assert_eq!(app(a.id).id, a.id);
        }
    }

    #[test]
    fn work_is_never_handed_to_the_same_app() {
        for a in &APPS {
            assert_eq!(handoff(a.id, a.id), None, "{}", a.id);
        }
    }
}
