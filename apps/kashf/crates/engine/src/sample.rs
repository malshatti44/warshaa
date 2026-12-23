//! Sample workbooks built in code (original content), for the start screen, demos, README
//! screenshots and tests.

use std::sync::Arc;

use kashf_model::{Sheet, Workbook};
use serde_json::json;

use crate::{DocState, Session};

pub const SAMPLES: &[(&str, &str)] = &[("budget", "Household Budget"), ("sales", "Quarterly Sales Dashboard"), ("grades", "Gradebook")];

/// The samples again in Arabic (`budget-ar`…): the same workbook, right to left, its words from [`AR`].
const TITLES_AR: &[(&str, &str)] = &[("budget-ar", "ميزانية شهرية"), ("sales-ar", "تقرير المبيعات"), ("grades-ar", "كشف الدرجات")];

/// What each text in the samples says in Arabic.
const AR: &[(&str, &str)] = &[
    ("Monthly Budget — October 2026", "الميزانية الشهرية"),
    ("Category", "البند"),
    ("Budget", "الميزانية"),
    ("Actual", "المصروف"),
    ("Difference", "الفرق"),
    ("% Used", "نسبة الصرف"),
    ("Rent", "الإيجار"),
    ("Groceries", "البقالة"),
    ("Utilities", "الكهرباء والماء"),
    ("Transport", "المواصلات"),
    ("Internet & phone", "الإنترنت والهاتف"),
    ("Insurance", "التأمين"),
    ("Dining out", "المطاعم"),
    ("Entertainment", "الترفيه"),
    ("Savings", "الادخار"),
    ("Art supplies", "أدوات الرسم"),
    ("Total", "المجموع"),
    ("Budget vs Actual", "الميزانية مقابل المصروف"),
    ("Student", "الطالب"),
    ("Essay", "المقال"),
    ("Midterm", "منتصف الفصل"),
    ("Project", "المشروع"),
    ("Final", "النهائي"),
    ("Average", "المعدل"),
    ("Grade", "التقدير"),
    ("Amara Okafor", "أحمد سالم"),
    ("Bruno Silva", "بدر ناصر"),
    ("Chen Wei", "جاسم علي"),
    ("Dana Kowalski", "دانة خالد"),
    ("Elif Yılmaz", "ريم عبدالله"),
    ("Farid Haddad", "فهد يوسف"),
    ("Grace Mensah", "مريم حسن"),
    ("Hiro Tanaka", "نورة سعد"),
    ("Quarterly Sales Dashboard", "لوحة المبيعات الفصلية"),
    ("Fiscal year 2026 · all figures in USD", "أرقام توضيحية: ضع أرقامك مكانها"),
    ("Region", "الفرع"),
    ("Q1", "الربع الأول"),
    ("Q2", "الربع الثاني"),
    ("Q3", "الربع الثالث"),
    ("Q4", "الربع الرابع"),
    ("Growth", "النمو"),
    ("Trend", "الاتجاه"),
    ("North", "الشمال"),
    ("South", "الجنوب"),
    ("East", "الشرق"),
    ("West", "الغرب"),
    ("Central", "الوسط"),
    ("Online", "المتجر الإلكتروني"),
    ("Revenue by Region", "الإيرادات حسب الفرع"),
    ("Share of Annual Total", "الحصة من مجموع السنة"),
    ("Best region", "أفضل فرع"),
    ("Average quarter", "متوسط الربع"),
    ("Online share", "حصة المتجر الإلكتروني"),
    ("Year-over-year", "النمو خلال السنة"),
    ("Q4 vs Q1 growth for each region.", "نمو الربع الرابع مقارنة بالأول لكل فرع."),
];

/// A sample being built, and whether it speaks Arabic.
struct Sample {
    session: Session,
    ar: bool,
}

/// The words of a command's parameters in Arabic: only what a reader sees (values, titles, notes)
/// and the column names that go with it, never styles or ids.
fn arabic(p: &mut serde_json::Value) {
    fn words(v: &mut serde_json::Value) {
        match v {
            serde_json::Value::String(s) => {
                if let Some((_, ar)) = AR.iter().find(|(en, _)| en == s) {
                    *s = (*ar).to_string();
                }
            }
            serde_json::Value::Array(a) => a.iter_mut().for_each(words),
            _ => {}
        }
    }
    if let Some(o) = p.as_object_mut() {
        for key in ["values", "title", "text", "column"] {
            if let Some(v) = o.get_mut(key) {
                words(v);
            }
        }
    }
}

pub fn title(name: &str) -> String {
    SAMPLES.iter().chain(TITLES_AR).find(|(n, _)| *n == name).map(|(_, t)| t.to_string()).unwrap_or_else(|| "Sample".into())
}

/// Builds a sample by replaying commands (so samples also exercise the command layer).
pub fn build(name: &str) -> Option<Workbook> {
    let full = name;
    let ar = name.ends_with("-ar");
    let name = name.trim_end_matches("-ar");
    let mut s = Sample { session: Session::new(), ar };
    let mut wb = Workbook::new();
    if let Some(sh) = wb.sheet_mut(0) {
        sh.name = match name {
            "budget" => if ar { "الميزانية" } else { "Budget" }.into(),
            "sales" => if ar { "المبيعات" } else { "Sales" }.into(),
            "grades" => if ar { "الدرجات" } else { "Grades" }.into(),
            _ => return None,
        };
        sh.right_to_left = ar;
    }
    s.session.add_document(DocState::new(wb, None, title(full)));
    let ok = match name {
        "budget" => budget(&mut s),
        "sales" => sales(&mut s),
        "grades" => grades(&mut s),
        _ => false,
    };
    if !ok {
        return None;
    }
    let mut wb = (*s.session.doc().ok()?.wb).clone();
    wb.active_sheet = 0;
    if let Some(sh) = wb.sheet_mut(0) {
        sh.view_active = kashf_core::CellRef::default();
    }
    Some(wb)
}

fn run(s: &mut Sample, id: &str, mut p: serde_json::Value) -> bool {
    if s.ar {
        arabic(&mut p);
    }
    match s.session.execute(id, p) {
        Ok(_) => true,
        Err(e) => {
            log::warn!("sample: {id} failed: {e}");
            false
        }
    }
}

fn sales(s: &mut Sample) -> bool {
    // Arabic: no currency, so the figures suit any country.
    let money = if s.ar { "#,##0" } else { "\"$\"#,##0" };
    let sheet = if s.ar { "'المبيعات'" } else { "Sales" };
    let best = if s.ar {
        "=INDEX(Sales[الفرع],MATCH(MAX(Sales[المجموع]),Sales[المجموع],0))"
    } else {
        "=INDEX(Sales[Region],MATCH(MAX(Sales[Total]),Sales[Total],0))"
    };
    let rows = json!([
        ["Region", "Q1", "Q2", "Q3", "Q4", "Total", "Growth", "Trend"],
        ["North", 48200, 51340, 56010, 61870],
        ["South", 39150, 37980, 42400, 45120],
        ["East", 55300, 58910, 57230, 63480],
        ["West", 61020, 64400, 70150, 76390],
        ["Central", 28740, 31260, 33980, 36510],
        ["Online", 72410, 81630, 95220, 112840],
    ]);
    let mut ok = run(s, "range.setValues", json!({"range": "B4", "values": rows}));
    ok &= run(s, "range.setValues", json!({"range": "B2", "values": [["Quarterly Sales Dashboard"]]}));
    ok &= run(s, "home.cellStyle", json!({"range": "B2", "name": "Title"}));
    ok &= run(s, "range.setValues", json!({"range": "B3", "values": [["Fiscal year 2026 · all figures in USD"]]}));
    ok &= run(s, "home.cellStyle", json!({"range": "B3", "name": "Explanatory Text"}));
    for r in 5..=10 {
        ok &= run(s, "cell.set", json!({"cell": format!("G{r}"), "input": format!("=SUM(C{r}:F{r})")}));
        ok &= run(s, "cell.set", json!({"cell": format!("H{r}"), "input": format!("=F{r}/C{r}-1")}));
        ok &= run(s, "insert.sparkline", json!({"range": format!("C{r}:F{r}"), "location": format!("I{r}"), "type": "line", "markers": true}));
    }
    ok &= run(s, "insert.table", json!({"range": "B4:I10", "style": "TableStyleMedium2", "name": "Sales"}));
    ok &= run(s, "table.totalRow", json!({"table": "Sales", "on": true}));
    for col in ["Q1", "Q2", "Q3", "Q4", "Total"] {
        ok &= run(s, "table.totalFunction", json!({"table": "Sales", "column": col, "function": "sum"}));
    }
    ok &= run(s, "table.totalFunction", json!({"table": "Sales", "column": "Growth", "function": "average"}));
    ok &= run(s, "table.totalFunction", json!({"table": "Sales", "column": "Trend", "function": "none"}));
    ok &= run(s, "home.numberFormat", json!({"range": "C5:G11", "code": money}));
    ok &= run(s, "home.numberFormat", json!({"range": "H5:H11", "code": "0.0%"}));
    ok &= run(s, "home.conditionalFormat", json!({"range": "G5:G10", "rule": {"type": "dataBar", "color": "#5B9BD5"}}));
    ok &= run(s, "home.conditionalFormat", json!({"range": "H5:H10", "rule": {"type": "iconSet", "set": "3Arrows"}}));
    ok &= run(s, "home.columnWidth", json!({"cols": "A:A", "width": 20}));
    ok &= run(s, "home.columnWidth", json!({"cols": "B:B", "width": 132}));
    ok &= run(s, "home.columnWidth", json!({"cols": "C:G", "width": 84}));
    ok &= run(s, "home.columnWidth", json!({"cols": "H:I", "width": 76}));
    ok &= run(s, "selection.set", json!({"range": "B4:F10"}));
    ok &= run(s, "insert.chart", json!({"type": "column", "title": "Revenue by Region", "at": "K3", "width": 460, "height": 270}));
    ok &= run(s, "selection.set", json!({"range": "B4:B10"}));
    // Pie of totals.
    ok &=
        run(s, "insert.chart", json!({"range": "B4:B10", "type": "pie", "title": "Share of Annual Total", "at": "K19", "width": 460, "height": 260}));
    if let Ok(d) = s.session.doc_mut() {
        let wb = Arc::make_mut(&mut d.wb);
        if let Some(sh) = wb.sheet_mut(0)
            && let Some(c) = sh.charts.last_mut()
        {
            c.series = vec![kashf_model::Series {
                name: Some(format!("{sheet}!$G$4")),
                categories: Some(format!("{sheet}!$B$5:$B$10")),
                values: format!("{sheet}!$G$5:$G$10"),
                bubble_sizes: None,
                color: None,
                secondary: false,
                kind: None,
                smooth: false,
                trendlines: Vec::new(),
            }];
        }
    }
    ok &= run(s, "range.setValues", json!({"range": "B14", "values": [["Best region"], ["Average quarter"], ["Online share"], ["Year-over-year"]]}));
    ok &= run(s, "cell.set", json!({"cell": "C14", "input": best}));
    ok &= run(s, "cell.set", json!({"cell": "C15", "input": "=AVERAGE(C5:F10)"}));
    ok &= run(s, "cell.set", json!({"cell": "C16", "input": "=G10/SUM(G5:G10)"}));
    ok &= run(s, "cell.set", json!({"cell": "C17", "input": "=SUM(F5:F10)/SUM(C5:C10)-1"}));
    ok &= run(s, "home.numberFormat", json!({"range": "C15", "code": money}));
    ok &= run(s, "home.numberFormat", json!({"range": "C16:C17", "code": "0.0%"}));
    ok &= run(s, "home.bold", json!({"range": "B14:B17", "on": true}));
    ok &= run(s, "home.borders", json!({"range": "B14:C17", "preset": "outside"}));
    ok &= run(s, "home.fillColor", json!({"range": "B14:C17", "color": "#F2F7FC"}));
    ok &= run(s, "review.newNote", json!({"cell": "H4", "text": "Q4 vs Q1 growth for each region."}));
    ok &= run(s, "selection.set", json!({"cell": "B2"}));
    ok
}

fn budget(s: &mut Sample) -> bool {
    let rows = json!([
        ["Category", "Budget", "Actual", "Difference", "% Used"],
        ["Rent", 1850, 1850],
        ["Groceries", 620, 684.35],
        ["Utilities", 240, 212.8],
        ["Transport", 180, 203.5],
        ["Internet & phone", 95, 95],
        ["Insurance", 210, 210],
        ["Dining out", 200, 265.9],
        ["Entertainment", 120, 88.25],
        ["Savings", 600, 600],
        ["Art supplies", 150, 172.4],
    ]);
    let mut ok = run(s, "range.setValues", json!({"range": "B2", "values": [["Monthly Budget — October 2026"]]}));
    ok &= run(s, "home.cellStyle", json!({"range": "B2", "name": "Title"}));
    ok &= run(s, "range.setValues", json!({"range": "B4", "values": rows}));
    for r in 5..=14 {
        ok &= run(s, "cell.set", json!({"cell": format!("E{r}"), "input": format!("=C{r}-D{r}")}));
        ok &= run(s, "cell.set", json!({"cell": format!("F{r}"), "input": format!("=D{r}/C{r}")}));
    }
    ok &= run(s, "range.setValues", json!({"range": "B15", "values": [["Total"]]}));
    for c in ["C", "D", "E"] {
        ok &= run(s, "cell.set", json!({"cell": format!("{c}15"), "input": format!("=SUM({c}5:{c}14)")}));
    }
    ok &= run(s, "cell.set", json!({"cell": "F15", "input": "=D15/C15"}));
    ok &= run(s, "home.cellStyle", json!({"range": "B4:F4", "name": "Heading 3"}));
    ok &= run(s, "home.cellStyle", json!({"range": "B15:F15", "name": "Total"}));
    ok &= run(s, "home.numberFormat", if s.ar { json!({"range": "C5:E15", "code": "#,##0.00"}) } else { json!({"range": "C5:E15", "format": "Accounting"}) });
    ok &= run(s, "home.numberFormat", json!({"range": "F5:F15", "code": "0%"}));
    ok &= run(
        s,
        "home.conditionalFormat",
        json!({"range": "E5:E14", "rule": {"type": "cellIs", "operator": "less", "value": 0, "preset": "lightRedFillDarkRedText"}}),
    );
    ok &= run(s, "home.conditionalFormat", json!({"range": "F5:F14", "rule": {"type": "colorScale", "colors": ["#63BE7B", "#FFEB84", "#F8696B"]}}));
    ok &= run(s, "home.columnWidth", json!({"cols": "B:B", "width": 130}));
    ok &= run(s, "home.columnWidth", json!({"cols": "C:E", "width": 90}));
    ok &= run(s, "selection.set", json!({"range": "B4:D14"}));
    ok &= run(s, "insert.chart", json!({"type": "bar", "title": "Budget vs Actual", "at": "H3", "width": 440, "height": 300}));
    ok &= run(s, "view.freezePanes", json!({"cell": "A5"}));
    ok &= run(s, "selection.set", json!({"cell": "B2"}));
    ok
}

fn grades(s: &mut Sample) -> bool {
    let rows = json!([
        ["Student", "Essay", "Midterm", "Project", "Final", "Average", "Grade"],
        ["Amara Okafor", 92, 88, 95, 91],
        ["Bruno Silva", 78, 82, 74, 80],
        ["Chen Wei", 85, 91, 89, 94],
        ["Dana Kowalski", 67, 72, 80, 70],
        ["Elif Yılmaz", 98, 95, 97, 99],
        ["Farid Haddad", 74, 69, 71, 77],
        ["Grace Mensah", 88, 84, 90, 86],
        ["Hiro Tanaka", 59, 64, 70, 62],
    ]);
    let mut ok = run(s, "range.setValues", json!({"range": "A1", "values": rows}));
    let [a, b, c, d, f] = if s.ar { ["ممتاز", "جيد جدًا", "جيد", "مقبول", "ضعيف"] } else { ["A", "B", "C", "D", "F"] };
    for r in 2..=9 {
        ok &= run(s, "cell.set", json!({"cell": format!("F{r}"), "input": format!("=AVERAGE(B{r}:E{r})")}));
        ok &= run(
            s,
            "cell.set",
            json!({"cell": format!("G{r}"), "input": format!("=IFS(F{r}>=90,\"{a}\",F{r}>=80,\"{b}\",F{r}>=70,\"{c}\",F{r}>=60,\"{d}\",TRUE,\"{f}\")")}),
        );
    }
    ok &= run(s, "home.numberFormat", json!({"range": "F2:F9", "code": "0.0"}));
    ok &= run(s, "insert.table", json!({"range": "A1:G9", "style": "TableStyleLight9", "name": "Grades"}));
    ok &= run(s, "home.columnWidth", json!({"cols": "A:A", "width": 120}));
    ok &= run(
        s,
        "home.conditionalFormat",
        json!({"range": "G2:G9", "rule": {"type": "cellIs", "operator": "equal", "value": a, "preset": "greenFillDarkGreenText"}}),
    );
    ok &= run(s, "home.conditionalFormat", json!({"range": "F2:F9", "rule": {"type": "dataBar", "color": "#63BE7B"}}));
    ok
}

/// A blank sheet (for callers that need one without a session).
pub fn blank_sheet(name: &str) -> Sheet {
    Sheet::new(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arabic_samples_build_in_arabic() {
        for (name, title_ar) in TITLES_AR {
            assert_eq!(title(name), *title_ar);
            let wb = build(name).unwrap_or_else(|| panic!("{name} doesn't build"));
            assert!(wb.sheet(0).is_some_and(|s| s.right_to_left), "{name} reads right to left");
        }
        assert!(SAMPLES.iter().all(|(n, _)| build(n).is_some()));
    }
}
