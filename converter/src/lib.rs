// SPDX-License-Identifier: MPL-2.0
//! FastReport .NET `.frx` -> Quavent `.qrpt`. Tanınmayan her öğe ve özellik bildirilir; sessizce atlanmaz.
use crate::lang::t;
mod colors;
mod expr;
mod format;
#[path = "../../engine/src/lang.rs"]
mod lang;

use base64::{engine::general_purpose::STANDARD, Engine};
use format::separators;
use regex_lite::Regex;
use roxmltree::{Document, Node as Xml};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};

const PX_PER_MM: f64 = 3.78; // FastReport'un tasarım birimi
const BANDS: &[(&str, &str)] = &[
    ("ReportTitleBand", "reportTitle"), ("PageHeaderBand", "pageHeader"), ("ColumnHeaderBand", "columnHeader"),
    ("DataBand", "data"), ("ColumnFooterBand", "columnFooter"), ("ReportSummaryBand", "reportSummary"), ("PageFooterBand", "pageFooter"),
];

pub use lang::{set_language, Language};

pub struct Issue { pub manual: bool, pub text: String }
pub struct Converted { pub report: String, pub issues: Vec<Issue>, pub objects: usize }

/// Okunan özellikleri izler; okunmadan kalanlar sonunda bildirilir.
struct Node { left: Vec<(String, String)>, name: String }

impl Node {
    fn new(e: Xml) -> Self {
        let name = e.attribute("Name").unwrap_or(e.tag_name().name()).to_string();
        Self { left: e.attributes().map(|a| (a.name().into(), a.value().into())).collect(), name }
    }
    fn take(&mut self, key: &str) -> Option<String> {
        self.left.iter().position(|a| a.0 == key).map(|i| self.left.remove(i).1)
    }
    fn flag(&mut self, key: &str) -> bool { self.take(key).is_some_and(|v| v.eq_ignore_ascii_case("true")) }
    fn ignore(&mut self, keys: &[&str]) { self.left.retain(|a| !keys.contains(&a.0.as_str())); }
    fn ignore_prefix(&mut self, prefix: &str) { self.left.retain(|a| !a.0.starts_with(prefix)); }
}

/// `template` yoksa toplam çevrilemez.
struct Total { template: Option<String>, print_on: Option<String> }

struct Converter<'a> {
    root: Xml<'a, 'a>,
    issues: Vec<Issue>,
    assets: Map<String, Value>,
    fields: HashSet<String>,
    totals: HashMap<String, Total>,
    band: String,
    objects: usize,
    font: Regex,
}

pub fn convert(bytes: &[u8], name: &str) -> Result<Converted, String> {
    if bytes.starts_with(&[0x1F, 0x8B]) { return Err(t!("sıkıştırılmış .frx henüz desteklenmiyor", "compressed .frx files are not supported yet")); }
    let text = std::str::from_utf8(bytes).map_err(|_| t!("dosya UTF-8 değil", "the file is not UTF-8"))?.trim_start_matches('\u{feff}');
    let xml = Document::parse(text).map_err(|_| t!("geçerli bir .frx dosyası değil", "not a valid .frx file"))?;
    let root = xml.root_element();
    if root.tag_name().name() != "Report" { return Err(t!("FastReport .NET rapor dosyası değil", "not a FastReport .NET report file")); }
    let mut c = Converter {
        root, issues: vec![], assets: Map::new(), fields: HashSet::new(), totals: HashMap::new(), band: String::new(), objects: 0,
        font: Regex::new(r"^(.+?), ([\d.]+)pt(?:, style=(.+))?$").unwrap(),
    };
    let report = c.run(name);
    let report = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())? + "\n";
    Ok(Converted { report, issues: c.issues, objects: c.objects })
}

fn elements<'a>(e: Xml<'a, 'a>) -> impl Iterator<Item = Xml<'a, 'a>> { e.children().filter(|c| c.is_element()) }
fn child<'a>(e: Xml<'a, 'a>, tag: &str) -> Option<Xml<'a, 'a>> { elements(e).find(|c| c.has_tag_name(tag)) }
fn round(v: f64, digits: i32) -> f64 { let k = 10f64.powi(digits); (v * k).round_ties_even() / k }
fn mm(px: f64) -> f64 { round(px / PX_PER_MM, 2) }
/// Adında özel karakter olan alan ifadede köşeli parantezle yazılır.
fn field_name(f: &str) -> String {
    let plain = f.starts_with(|c: char| c.is_alphabetic() || c == '_') && f.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.');
    if plain { f.into() } else { format!("[{f}]") }
}
/// En dıştaki `[...]` bölümleri, parantezler dahil; içlerinde başka köşeli parantez olabilir.
fn brackets(text: &str) -> Vec<(usize, usize)> {
    let (mut out, mut open) = (vec![], vec![]);
    for (i, c) in text.char_indices() {
        if c == '[' { open.push(i); }
        if c == ']' {
            let Some(start) = open.pop() else { continue };
            // Kapanmamış bir dış parantez varsa içteki yine de bulunur.
            out.retain(|(a, _)| *a < start);
            if i > start + 1 { out.push((start, i + 1)); }
        }
    }
    out
}
fn escape(s: &str) -> String { s.replace('{', "{{").replace('}', "}}").replace("\r\n", "\n") }

impl<'a> Converter<'a> {
    fn run(&mut self, name: &str) -> Value {
        let mut report = Node::new(self.root);
        report.ignore(&["TextQuality", "ScriptLanguage"]);
        report.ignore_prefix("ReportInfo.");
        self.finish(report);

        let mut data = Map::new();
        let dictionary: Vec<_> = elements(self.root).filter(|e| e.has_tag_name("Dictionary")).flat_map(elements).collect();
        for d in dictionary.iter().filter(|d| !d.has_tag_name("Total")) { self.data(*d, &mut data); }
        for d in dictionary.iter().filter(|d| d.has_tag_name("Total")) { self.total(*d); }

        let mut pages = vec![];
        for e in elements(self.root) {
            match e.tag_name().name() {
                "Dictionary" => {}
                "ReportPage" => pages.push(self.page(e)),
                "ScriptText" => self.manual("Script", t!("rapor kodu (C#/VB) çevrilmedi", "report script (C#/VB) not converted")),
                _ => self.unsupported(e),
            }
        }
        let mut doc = json!({
            "qrpt": "0.1", "name": name, "language": "tr", "data": data,
            // inset: GDI+ metin boşluğu, 1/6 em
            "defaults": { "text": { "font": { "family": "Arial", "size": 10.0 }, "padding": [0, 0.53, 0, 0.53], "inset": 0.1667 } },
            "numbers": separators(",", "."), "pages": pages,
        });
        if !self.assets.is_empty() { doc["assets"] = Value::Object(std::mem::take(&mut self.assets)); } // büyük veri sonda kalsın
        doc
    }

    fn data(&mut self, e: Xml<'a, 'a>, data: &mut Map<String, Value>) {
        let mut n = Node::new(e);
        let tag = e.tag_name().name();
        if tag != "TableDataSource" { return self.manual(&n.name, t!("{tag} desteklenmiyor; bağlantı bilgisi kopyalanmadı", "{tag} is not supported; connection details were not copied")); }
        let alias = n.take("Alias").unwrap_or_else(|| n.name.clone());
        n.ignore(&["Name", "ReferenceName", "DataType", "Enabled", "TableName"]);
        let mut columns = Map::new();
        for c in elements(e) {
            let mut f = Node::new(c);
            if !c.has_tag_name("Column") { self.manual(&f.name, t!("{} desteklenmiyor", "{} is not supported", c.tag_name().name())); continue; }
            f.ignore(&["Name", "PropName"]);
            let name = f.take("Alias").unwrap_or_else(|| f.name.clone());
            let picture = f.take("BindableControl").as_deref() == Some("Picture");
            let kind = match f.take("DataType").as_deref() {
                Some("System.Int16" | "System.Int32" | "System.Int64" | "System.Byte") => "integer",
                Some("System.Decimal" | "System.Double" | "System.Single") => "number",
                Some("System.Boolean") => "boolean",
                Some("System.DateTime") => "datetime",
                Some("System.Byte[]") => if picture { "image" } else { "bytes" },
                None | Some("System.String") => "string",
                Some(t) => { self.manual(&f.name, t!("veri tipi '{t}' tanınmadı, string yazıldı", "unknown data type '{t}', saved as string")); "string" }
            };
            let mut field = json!({ "type": kind });
            if name != f.name { field["source"] = f.name.clone().into(); }
            self.fields.insert(format!("{alias}.{name}"));
            columns.insert(name, field);
            self.finish(f);
        }
        data.insert(alias, json!({ "fields": columns }));
        self.finish(n);
    }

    fn total(&mut self, e: Xml<'a, 'a>) {
        let mut n = Node::new(e);
        n.ignore(&["Name"]);
        let kind = n.take("TotalType").unwrap_or_else(|| "Sum".into());
        let expression = n.take("Expression").unwrap_or_default();
        let evaluator = n.take("Evaluator");
        let condition = n.take("EvaluateCondition").filter(|c| !c.is_empty());
        let source = self.root.descendants().find(|b| b.has_tag_name("DataBand") && b.attribute("Name") == evaluator.as_deref()).and_then(|b| b.attribute("DataSource"));
        let template = source.and_then(|source| {
            // Toplam yalnızca sayılan bandın kendi alanlarını kullanabilir.
            let own = |text: &str| expr::translate(text, None, &|f| (self.fields.contains(f) && f.split('.').next() == Some(source)).then(|| field_name(f)));
            let test = match &condition { Some(c) => Some(own(c)?), None => None };
            match (kind.as_str(), test) {
                ("Count", None) => Some(format!("count({source})")),
                ("Count", Some(c)) => Some(format!("count(if({c}, 1, null))")),
                ("Sum" | "Avg" | "Min" | "Max", c) => {
                    let value = own(&expression)?;
                    let f = kind.to_lowercase();
                    Some(match c { Some(c) => format!("{f}(if({c}, {value}, null))"), None => format!("{f}({value})") })
                }
                _ => None,
            }
        });
        if template.is_none() { self.manual(&n.name, t!("toplam çevrilmedi: {kind} {expression}", "total not converted: {kind} {expression}")); }
        self.totals.insert(n.name.clone(), Total { template, print_on: n.take("PrintOn") });
        self.finish(n);
    }

    /// Yalnızca `[Kaynak.Alan]` ise alanın adı.
    fn field_only(&self, expression: &str) -> Option<String> {
        let f = expression.strip_prefix('[')?.strip_suffix(']')?;
        self.fields.contains(f).then(|| f.to_string())
    }

    fn page(&mut self, e: Xml<'a, 'a>) -> Value {
        let mut n = Node::new(e);
        n.ignore(&["Name", "Guides"]);
        if !n.flag("Watermark.Enabled") { n.ignore_prefix("Watermark."); }
        let mut size = |key, usual| self.number(&mut n, key).unwrap_or(usual);
        let (w, h) = (size("PaperWidth", 210.0), size("PaperHeight", 297.0));
        let (left, top) = (size("LeftMargin", 10.0), size("TopMargin", 10.0));
        let (right, bottom) = (size("RightMargin", 10.0), size("BottomMargin", 10.0));
        n.ignore(&["Landscape", "RawPaperSize"]); // kâğıt ölçüsü zaten yönü içerir
        let printable = w - left - right;
        let mut bands = vec![];
        for b in elements(e) {
            let tag = b.tag_name().name();
            if tag == "GroupHeaderBand" { bands.extend(self.groups(b, printable)); }
            else if let Some((_, kind)) = BANDS.iter().find(|x| x.0 == tag) { bands.push(self.band(b, kind, printable, None)); }
            else { self.unsupported(b); }
        }
        let page = json!({ "name": n.name, "size": [w, h], "margins": [top, right, bottom, left], "bands": bands });
        self.finish(n);
        page
    }

    /// İç içe grup başlıklarını veri bandının "groups" listesine çevirir (dıştan içe).
    fn groups(&mut self, e: Xml<'a, 'a>, printable: f64) -> Option<Value> {
        let mut groups = vec![];
        let mut header = e;
        loop {
            let name = header.attribute("Name").unwrap_or("GroupHeaderBand");
            let condition = header.attribute("Condition").unwrap_or("");
            match self.field_only(condition) {
                None => self.manual(name, t!("grup koşulu çevrilmedi, grup atlandı: {condition}", "group condition not converted, group skipped: {condition}")),
                Some(by) => {
                    let mut g = Map::new();
                    g.insert("by".into(), by.into());
                    if let Some(order) = header.attribute("SortOrder").filter(|o| *o != "Ascending") { g.insert("order".into(), order.to_lowercase().into()); }
                    for (key, to) in [("StartNewPage", "newPage"), ("RepeatOnEveryPage", "repeatHeader"), ("KeepWithData", "keepWithData")] {
                        if header.attribute(key) == Some("true") { g.insert(to.into(), true.into()); }
                    }
                    g.insert("header".into(), self.band(header, "groupHeader", printable, None));
                    if let Some(f) = child(header, "GroupFooterBand") { g.insert("footer".into(), self.band(f, "groupFooter", printable, None)); }
                    groups.push(Value::Object(g));
                }
            }
            if let Some(inner) = child(header, "GroupHeaderBand") { header = inner; continue; }
            let Some(data) = child(header, "DataBand") else { self.manual(name, t!("grubun veri bandı yok, grup atlandı", "the group has no data band, group skipped")); return None };
            return Some(self.band(data, "data", printable, (!groups.is_empty()).then_some(groups)));
        }
    }

    fn band(&mut self, e: Xml<'a, 'a>, kind: &str, printable: f64, groups: Option<Vec<Value>>) -> Value {
        self.objects += 1;
        self.band = e.attribute("Name").unwrap_or("").into();
        let mut n = Node::new(e);
        n.ignore(&["Name", "Top", "Guides"]); // Top yalnızca tasarımcıdaki konumdur
        let mut band = Map::new();
        band.insert("type".into(), kind.into());
        band.insert("name".into(), n.name.clone().into());
        band.insert("height".into(), mm(self.number(&mut n, "Height").unwrap_or(0.0)).into());
        self.grow(&mut n, &mut band);
        let columns = self.number(&mut n, "Columns.Count").unwrap_or(1.0).max(1.0);
        if columns > 1.0 { band.insert("columns".into(), (columns as u32).into()); }
        let width = mm(self.number(&mut n, "Width").unwrap_or(printable * PX_PER_MM));
        if (width - printable / columns).abs() > 0.05 { self.manual(&n.name, t!("bant genişliği {width} mm, sayfaya göre beklenenden farklı", "band width is {width} mm, which does not match the page")); }
        if kind == "groupHeader" { n.ignore(&["Condition", "SortOrder", "StartNewPage", "RepeatOnEveryPage", "KeepWithData"]); }
        if kind == "data" {
            match n.take("DataSource") {
                Some(s) => { band.insert("source".into(), s.into()); }
                None => self.info(&n.name, &t!("veri kaynağı yok; bir kez basılacak", "no data source; it will print once")),
            }
        }
        self.visible(&mut n, &mut band);
        self.fill(&mut n, &mut band);
        self.border(&mut n, &mut band, false);
        let mut list = vec![];
        for c in elements(e) {
            match c.tag_name().name() {
                "Sort" => { let s = self.sort(c, &n.name); band.insert("sort".into(), s); }
                "TextObject" => list.push(self.text(c)),
                "PictureObject" => list.push(self.picture(c)),
                "ShapeObject" => list.push(self.shape(c)),
                "BarcodeObject" => list.push(self.barcode(c)),
                "TableObject" => list.push(self.table(c)),
                "MatrixObject" => {
                    let unsupported = kind == "data" && band.contains_key("source") || !matches!(kind, "data" | "groupHeader" | "groupFooter" | "reportTitle" | "reportSummary");
                    if unsupported { self.manual(c.attribute("Name").unwrap_or("MatrixObject"), t!("matris bu bantta basılamaz; kaynağı olmayan bir veri bandına taşı", "a matrix cannot be printed in this band; move it to a data band without a source")); }
                    list.extend(self.matrix(c));
                }
                "GroupHeaderBand" | "GroupFooterBand" | "DataBand" if kind == "groupHeader" => {} // groups() okur
                _ => self.unsupported(c),
            }
        }
        if let Some(g) = groups { band.insert("groups".into(), g.into()); }
        band.insert("elements".into(), list.into());
        self.finish(n);
        Value::Object(band)
    }

    fn sort(&mut self, e: Xml<'a, 'a>, name: &str) -> Value {
        let mut list = vec![];
        for s in elements(e) {
            let mut n = Node::new(s);
            let (expression, descending) = (n.take("Expression").unwrap_or_default(), n.flag("Descending"));
            match self.field_only(&expression) {
                Some(by) => list.push(json!({ "by": by, "descending": descending })),
                None => self.manual(name, t!("sıralama ifadesi çevrilmedi: {expression}", "sort expression not converted: {expression}")),
            }
            self.finish(n);
        }
        list.into()
    }

    fn start(&mut self, e: Xml<'a, 'a>, kind: &str) -> (Node, Map<String, Value>) {
        self.objects += 1;
        let mut n = Node::new(e);
        n.ignore(&["Name"]);
        for c in elements(e).filter(|c| !(kind == "text" && c.has_tag_name("Highlight") || matches!(kind, "table" | "matrix"))) { self.manual(&n.name, t!("iç öğe {} çevrilmedi", "inner element {} not converted", c.tag_name().name())); }
        let rect = ["Left", "Top", "Width", "Height"].map(|k| mm(self.number(&mut n, k).unwrap_or(0.0)));
        if rect[0] < 0.0 || rect[1] < 0.0 { self.info(&n.name, &t!("bandın dışına taşıyor (negatif konum); aynen korundu", "extends outside its band (negative position); kept as it is")); }
        let mut o = Map::new();
        o.insert("type".into(), kind.into());
        o.insert("name".into(), n.name.clone().into());
        o.insert("box".into(), json!(rect));
        self.visible(&mut n, &mut o);
        (n, o)
    }

    fn grow(&mut self, n: &mut Node, o: &mut Map<String, Value>) {
        for (key, to) in [("CanGrow", "canGrow"), ("CanShrink", "canShrink")] { if n.flag(key) { o.insert(to.into(), true.into()); } }
    }

    fn text(&mut self, e: Xml<'a, 'a>) -> Value {
        let (mut n, mut o) = self.start(e, "text");
        let t = n.take("Text").unwrap_or_default();
        o.insert("text".into(), self.template(&t, &n.name).into());
        self.format(&mut n, &mut o);
        self.fill(&mut n, &mut o);
        let conditions = self.conditions(e, &n.name, &t);
        if !conditions.is_empty() { o.insert("conditions".into(), conditions.into()); }
        if let Some(f) = n.take("Font") {
            let font = self.font(&f, &n.name);
            if font != json!({ "family": "Arial", "size": 10.0 }) { o.insert("font".into(), font); }
        }
        if let Some(c) = n.take("TextFill.Color") { let c = self.color(&c, &n.name); o.insert("color".into(), c.into()); }
        if let Some(a) = n.take("HorzAlign") { o.insert("align".into(), a.to_lowercase().into()); }
        if let Some(a) = n.take("VertAlign") { o.insert("valign".into(), if a == "Center" { "middle".into() } else { a.to_lowercase().into() }); }
        self.grow(&mut n, &mut o);
        if n.take("WordWrap").as_deref() == Some("false") { o.insert("wrap".into(), false.into()); }
        self.border(&mut n, &mut o, false);
        self.finish(n);
        Value::Object(o)
    }

    fn picture(&mut self, e: Xml<'a, 'a>) -> Value {
        let (mut n, mut o) = self.start(e, "image");
        n.ignore(&["ImageFormat"]); // tür, verinin kendisinden belirlenir
        if let Some(column) = n.take("DataColumn") {
            if !self.fields.contains(&column) { self.manual(&n.name, t!("alan bulunamadı: {column}", "field not found: {column}")); }
            o.insert("field".into(), column.into());
        }
        if let Some(image) = n.take("Image") { if let Some(id) = self.asset(&image, &n.name) { o.insert("asset".into(), id.into()); } }
        let fit = match n.take("SizeMode").as_deref() {
            None | Some("Zoom") => "contain",
            Some("StretchImage") => "fill",
            Some("AutoSize") => "auto",
            Some("Normal") => "none",
            Some("CenterImage") => "center",
            Some(m) => { self.manual(&n.name, t!("SizeMode '{m}' tanınmadı", "unknown SizeMode '{m}'")); "contain" }
        };
        o.insert("fit".into(), fit.into());
        for (key, to) in [("MaxWidth", "maxWidth"), ("MaxHeight", "maxHeight")] {
            if let Some(v) = self.number(&mut n, key).filter(|v| *v > 0.0) { o.insert(to.into(), mm(v).into()); }
        }
        if let Some(a) = n.take("ImageAlign").filter(|a| a != "None") { o.insert("align".into(), a.replace('_', "-").to_lowercase().into()); }
        self.border(&mut n, &mut o, false);
        self.finish(n);
        Value::Object(o)
    }

    fn barcode(&mut self, e: Xml<'a, 'a>) -> Value {
        let (mut n, mut o) = self.start(e, "barcode");
        let kind = match n.take("Barcode").as_deref() {
            Some("QR Code") => "qr",
            Some("Code128") => "code128",
            Some("EAN13") => "ean13",
            Some("EAN8") => "ean8",
            None | Some("Code39") => "code39",
            Some("2/5 Interleaved") => "itf",
            Some(other) => { self.manual(&n.name, t!("barkod türü desteklenmiyor: {other}", "barcode type not supported: {other}")); "qr" }
        };
        o.insert("kind".into(), kind.into());
        let literal = n.take("Text").unwrap_or_else(|| "12345678".into());
        let (column, expression, expressions) = (n.take("DataColumn").unwrap_or_default(), n.take("Expression").unwrap_or_default(), n.flag("AllowExpressions"));
        let text = if !column.is_empty() { self.template(&format!("[{column}]"), &n.name) }
            else if expression.contains('[') { self.template(&expression, &n.name) }
            else if !expression.is_empty() { self.template(&format!("[{expression}]"), &n.name) }
            else if expressions { self.template(&literal, &n.name) }
            else { escape(&literal) };
        o.insert("text".into(), text.into());
        if let Some(ecc) = n.take("Barcode.ErrorCorrection") { o.insert("ecc".into(), ecc.into()); }
        let zoom = self.number(&mut n, "Zoom").unwrap_or(1.0);
        if n.take("AutoSize").as_deref() != Some("false") {
            // FastReport'un birim genişlikleri: çizgi barkodda 1,25, karekodda 4 piksel.
            // Yazıcı noktasına (1/300 inç) oturmayan çizgiler yuvarlanıp yanlış okunabiliyor.
            let px = if kind == "qr" { 4.0 } else { 1.25 };
            let dots = (px * zoom / PX_PER_MM / 25.4 * 300.0).round_ties_even().max(1.0);
            o.insert("module".into(), round(dots * 25.4 / 300.0, 4).into());
        }
        if n.take("ShowText").as_deref() == Some("false") { o.insert("showText".into(), false.into()); }
        // FastReport barkod yazısını belirtilen puntonun 4/3'ü kadar basıyor.
        let font = n.take("Barcode.Font").unwrap_or_else(|| "Arial, 8pt".into());
        let mut font = self.font(&font, &n.name);
        font["size"] = round(font["size"].as_f64().unwrap_or(8.0) * zoom * 4.0 / 3.0, 2).into();
        o.insert("font".into(), font);
        if let Some(c) = n.take("Barcode.Color") { let c = self.color(&c, &n.name); o.insert("color".into(), c.into()); }
        for (key, usual) in [("AutoEncode", "true"), ("Encoding", "UTF8"), ("QuietZone", "true"), ("ShowMarker", "false"), ("Shape", "Rectangle"), ("UseThinModules", "false"), ("Angle", "0"), ("CalcCheckSum", "true")] {
            if let Some(v) = n.take(&format!("Barcode.{key}")).filter(|v| v != usual) { self.manual(&n.name, t!("barkod ayarı çevrilmedi: {key}={v}", "barcode setting not converted: {key}={v}")); }
        }
        self.border(&mut n, &mut o, false);
        self.finish(n);
        Value::Object(o)
    }

    /// Hücrenin görünümü: yazı tipi, renk, zemin, hizalama ve kenarlık.
    fn style(&mut self, n: &mut Node, o: &mut Map<String, Value>) {
        if let Some(f) = n.take("Font") {
            let font = self.font(&f, &n.name);
            if font != json!({ "family": "Arial", "size": 10.0 }) { o.insert("font".into(), font); }
        }
        if let Some(c) = n.take("TextFill.Color") { let c = self.color(&c, &n.name); o.insert("color".into(), c.into()); }
        self.fill(n, o);
        if let Some(a) = n.take("HorzAlign") { o.insert("align".into(), a.to_lowercase().into()); }
        if let Some(a) = n.take("VertAlign") { o.insert("valign".into(), if a == "Center" { "middle".into() } else { a.to_lowercase().into() }); }
        self.border(n, o, false);
    }

    fn table(&mut self, e: Xml<'a, 'a>) -> Value {
        let (mut n, mut o) = self.start(e, "table");
        n.ignore(&["FixedRows", "FixedColumns"]);
        if n.take("Border.Lines").is_some_and(|l| l != "None") { self.manual(&n.name, t!("tablonun dış kenarlığı çevrilmedi; hücre kenarlıklarını kullan", "the outer border of the table was not converted; use cell borders")); }
        n.ignore_prefix("Border.");
        let mut columns = vec![];
        for c in elements(e).filter(|c| c.has_tag_name("TableColumn")) {
            let mut c = Node::new(c);
            c.ignore(&["Name", "MinWidth", "MaxWidth"]);
            if c.flag("AutoSize") { self.info(&n.name, &t!("sütun genişliği sabitlendi: {}", "the column width was fixed: {}", c.name)); }
            columns.push(mm(self.number(&mut c, "Width").unwrap_or(66.15)));
            self.finish(c);
        }
        let mut rows = vec![];
        for r in elements(e).filter(|r| r.has_tag_name("TableRow")) {
            let mut row = Node::new(r);
            row.ignore(&["Name", "MinHeight", "MaxHeight"]);
            let mut cells = vec![];
            for c in elements(r) {
                if !c.has_tag_name("TableCell") { self.unsupported(c); continue; }
                let mut cell = Node::new(c);
                let mut o = Map::new();
                let text = cell.take("Text").unwrap_or_default();
                if !text.is_empty() { o.insert("text".into(), self.template(&text, &cell.name).into()); }
                for (key, to) in [("ColSpan", "colSpan"), ("RowSpan", "rowSpan")] { if let Some(v) = self.number(&mut cell, key).filter(|v| *v > 1.0) { o.insert(to.into(), (v as u32).into()); } }
                self.format(&mut cell, &mut o);
                self.style(&mut cell, &mut o);
                let conditions = self.conditions(c, &cell.name, &text);
                if !conditions.is_empty() { o.insert("conditions".into(), conditions.into()); }
                for inner in elements(c).filter(|i| !i.has_tag_name("Highlight")) { self.manual(&cell.name, t!("iç öğe {} çevrilmedi", "inner element {} not converted", inner.tag_name().name())); }
                cell.ignore(&["Name"]);
                self.finish(cell);
                cells.push(Value::Object(o));
            }
            cells.resize(columns.len(), json!({}));
            let mut o = json!({ "height": mm(self.number(&mut row, "Height").unwrap_or(18.9)), "cells": cells });
            if row.flag("AutoSize") { o["canGrow"] = true.into(); }
            self.finish(row);
            rows.push(o);
        }
        o.insert("columns".into(), columns.into());
        o.insert("rows".into(), rows.into());
        self.finish(n);
        Value::Object(o)
    }

    fn matrix(&mut self, e: Xml<'a, 'a>) -> Option<Value> {
        let (mut n, mut o) = self.start(e, "matrix");
        n.ignore(&["FixedRows", "FixedColumns", "RepeatHeaders", "AutoSize", "Style"]);
        n.ignore_prefix("Border.");
        let Some(source) = n.take("DataSource") else { self.manual(&n.name, t!("matrisin veri kaynağı yok, atlandı", "the matrix has no data source, skipped")); return None };
        let name = n.name.clone();
        // Tasarım ızgarasındaki hücreler, görünümü ve başlık metinlerini taşır.
        let grid: Vec<Vec<Xml>> = elements(e).filter(|r| r.has_tag_name("TableRow")).map(|r| elements(r).filter(|c| c.has_tag_name("TableCell")).collect()).collect();
        let text = |row: usize, col: usize| grid.get(row).and_then(|r| r.get(col)).and_then(|c| c.attribute("Text")).unwrap_or("").to_string();
        let axis = |tag: &str| child(e, tag).into_iter().flat_map(elements).collect::<Vec<_>>();
        let (columns, rows, cells) = (axis("MatrixColumns"), axis("MatrixRows"), axis("MatrixCells"));
        if rows.is_empty() || cells.is_empty() { self.manual(&name, t!("matriste satır alanı ve değer olmalı, atlandı", "a matrix needs a row field and a value, skipped")); return None; }
        let stacked = cells.len() > 1 && !n.flag("CellsSideBySide");
        if stacked { self.info(&name, &t!("değerler alt alta yerine yan yana basılır", "values are printed side by side instead of stacked")); }
        // Tasarımda satır başlıkları, alt alta değerlerde ayrıca değer adı sütunu vardır.
        let (lead, head) = (rows.len() + stacked as usize, columns.len() + (cells.len() > 1 && !stacked) as usize);
        let own = |f: &str| f.split('.').next() == Some(source.as_str());

        let column_count = columns.len();
        o.insert("source".into(), source.clone().into());
        for (key, list, is_row) in [("rows", rows, true), ("columns", columns, false)] {
            let mut out = vec![];
            for (i, h) in list.iter().enumerate() {
                let mut h = Node::new(*h);
                h.name = name.clone();
                let expression = h.take("Expression").unwrap_or_default();
                let by = expr::translate(&expression, None, &|f| (self.fields.contains(f) && own(f)).then(|| field_name(f)));
                let Some(by) = by else { self.manual(&name, t!("matris alanı çevrilmedi, matris atlandı: {expression}", "matrix field not converted, matrix skipped: {expression}")); return None };
                let mut a = Map::new();
                a.insert("by".into(), by.into());
                if let Some(s) = h.take("Sort").filter(|s| s != "Ascending") { a.insert("order".into(), s.to_lowercase().into()); }
                if is_row { let t = text(0, i); if !t.is_empty() { a.insert("title".into(), escape(&t).into()); } }
                // Başlık hücresinin biçimi, örneğin ay adı.
                let (r, c) = if is_row { (head.max(1), i) } else { (i, lead) };
                if let Some(c) = grid.get(r).and_then(|x| x.get(c)) { let mut c = Node::new(*c); c.name = name.clone(); self.format(&mut c, &mut a); a.remove("numbers"); }
                let total = h.take("Totals").as_deref() != Some("false");
                if total {
                    // Toplam başlığı, aynı düzeydeki sonraki dolu hücrededir.
                    let (from, count) = if is_row { (head.max(1) + 1, grid.len()) } else { (lead + 1, grid.first().map_or(0, Vec::len)) };
                    let label = (from..count).map(|k| if is_row { text(k, i) } else { text(i, k) }).find(|t| !t.is_empty() && !t.starts_with('['));
                    a.insert("total".into(), label.filter(|t| t != "Total").unwrap_or_else(|| "Toplam".into()).into());
                }
                self.finish(h);
                out.push(Value::Object(a));
            }
            o.insert(key.into(), out.into());
        }
        let first = (head.max(1), lead);
        let mut values = vec![];
        for (k, c) in cells.iter().enumerate() {
            let mut c = Node::new(*c);
            c.name = name.clone();
            let (expression, function) = (c.take("Expression").unwrap_or_default(), c.take("Function").unwrap_or_else(|| "Sum".into()));
            let value = expr::translate(&expression, None, &|f| (self.fields.contains(f) && own(f)).then(|| field_name(f)));
            let Some(value) = value.filter(|_| matches!(function.as_str(), "Sum" | "Min" | "Max" | "Avg" | "Count")) else {
                self.manual(&name, t!("matris değeri çevrilmedi, matris atlandı: {function} {expression}", "matrix value not converted, matrix skipped: {function} {expression}"));
                return None;
            };
            let mut v = Map::new();
            v.insert("text".into(), format!("{{{}({value})}}", function.to_lowercase()).into());
            let cell = grid.get(first.0 + if stacked { k } else { 0 }).and_then(|r| r.get(first.1 + if stacked { 0 } else { k }));
            if let Some(x) = cell {
                let mut x = Node::new(*x);
                x.name = name.clone();
                self.format(&mut x, &mut v);
            }
            if cells.len() > 1 { let t = if stacked { text(first.0 + k, lead - 1) } else { text(head - 1, lead + k) }; v.insert("title".into(), escape(&t).into()); }
            self.finish(c);
            values.push(Value::Object(v));
        }
        o.insert("values".into(), values.into());
        let height = |r: usize| elements(e).filter(|x| x.has_tag_name("TableRow")).nth(r).and_then(|x| x.attribute("Height")).and_then(|h| h.parse().ok()).map_or(5.0, mm);
        o.insert("rowHeight".into(), height(first.0).into());
        if height(0) != height(first.0) { o.insert("headerHeight".into(), height(0).into()); }
        let mut look = |at: (usize, usize)| {
            let mut style = Map::new();
            if let Some(c) = grid.get(at.0).and_then(|r| r.get(at.1)) { let mut c = Node::new(*c); c.name = name.clone(); self.style(&mut c, &mut style); }
            style
        };
        let (header, cell) = (look((0, if column_count > 0 { lead } else { 0 })), look(first));
        let mut total = look((grid.len().saturating_sub(1), lead));
        total.retain(|k, v| cell.get(k) != Some(v)); // yalnızca hücreden farklı olanlar
        for (key, style) in [("header", header), ("cell", cell), ("total", total)] { if !style.is_empty() { o.insert(key.into(), Value::Object(style)); } }
        for c in elements(e) { if !matches!(c.tag_name().name(), "MatrixColumns" | "MatrixRows" | "MatrixCells" | "TableColumn" | "TableRow") { self.unsupported(c); } }
        self.finish(n);
        Some(Value::Object(o))
    }

    fn shape(&mut self, e: Xml<'a, 'a>) -> Value {
        let (mut n, mut o) = self.start(e, "shape");
        let shape = match n.take("Shape").as_deref() {
            None | Some("Rectangle") => "rectangle",
            Some("Ellipse") => "ellipse",
            Some(s) => { self.manual(&n.name, t!("şekil '{s}' desteklenmiyor", "shape '{s}' is not supported")); "rectangle" }
        };
        o.insert("shape".into(), shape.into());
        self.border(&mut n, &mut o, true);
        self.finish(n);
        Value::Object(o)
    }

    fn border(&mut self, n: &mut Node, target: &mut Map<String, Value>, shape: bool) {
        let (lines, color) = (n.take("Border.Lines").filter(|l| l != "None"), n.take("Border.Color"));
        let width = self.number(n, "Border.Width").unwrap_or(1.0);
        if !shape && lines.is_none() {
            if color.is_some() { self.info(&n.name, &t!("kenarlık rengi var ama çizgisi yok; görünmediği için atlandı", "border has a color but no lines; skipped because it is invisible")); }
            return;
        }
        let color = self.color(color.as_deref().unwrap_or("Black"), &n.name);
        let mut stroke = json!({ "color": color, "width": round(width / (96.0 / 25.4), 2) });
        if !shape {
            let lines = lines.filter(|l| l != "All").unwrap_or_else(|| "Top, Right, Bottom, Left".into());
            stroke["sides"] = lines.split(", ").map(|s| Value::from(s.to_lowercase())).collect();
        }
        target.insert(if shape { "stroke" } else { "border" }.into(), stroke);
    }

    /// `[Kaynak.Alan]` -> `{Kaynak.Alan}`. Hesaplama içeren ifadeler olduğu gibi bırakılıp bildirilir.
    fn template(&mut self, text: &str, name: &str) -> String {
        let mut out = String::new();
        let mut pos = 0;
        for (start, end) in brackets(text) {
            out.push_str(&escape(&text[pos..start]));
            pos = end;
            let (whole, inner) = (&text[start..end], &text[start + 1..end - 1]);
            let problem = if self.fields.contains(inner) { out.push_str(&format!("{{{inner}}}")); None }
                else if let Some(x) = self.name(inner) { out.push_str(&format!("{{{x}}}")); None }
                else if self.totals.contains_key(inner) { Some(t!("toplam bu bantta çevrilemedi", "total cannot be converted in this band")) }
                else if let Some(x) = self.expression(inner, None, name) { out.push_str(&format!("{{{x}}}")); None }
                else { Some(t!("ifade çevrilmedi", "expression not converted")) };
            if let Some(p) = problem { out.push_str(&escape(whole)); self.manual(name, format!("{p}: {whole}")); }
        }
        out + &escape(&text[pos..])
    }

    /// Köşeli parantez içindeki adın karşılığı.
    fn name(&self, name: &str) -> Option<String> {
        if self.fields.contains(name) { return Some(field_name(name)); }
        if let Some(t) = self.totals.get(name) { return t.template.clone().filter(|_| t.print_on.as_deref() == Some(&self.band)); }
        Some(match name {
            "Row#" => "row.number", "AbsRow#" => "row.index", "Page" | "Page#" => "page.number", "TotalPages" | "TotalPages#" => "page.total", "Date" => "now()",
            _ => return None,
        }.into())
    }

    fn expression(&mut self, text: &str, value: Option<&str>, name: &str) -> Option<String> {
        let out = expr::translate(text, value, &|n| self.name(n))?;
        let outside: String = out.split('\'').step_by(2).collect(); // tırnak içleri hariç
        if outside.contains('/') { self.info(name, &t!("bölme var; C# tam sayı bölümünün küsuratını atar, Rapido atmaz", "contains a division; C# drops the fraction of integer division, Rapido keeps it")); }
        Some(out)
    }

    /// Koşullu görünürlük ve sabit gizleme.
    fn visible(&mut self, n: &mut Node, o: &mut Map<String, Value>) {
        if n.take("Visible").as_deref() == Some("false") { o.insert("visible".into(), "false".into()); }
        if let Some(e) = n.take("VisibleExpression").filter(|e| !e.is_empty()) {
            match self.expression(&e, None, &n.name) {
                Some(x) => { o.insert("visible".into(), x.into()); }
                None => self.manual(&n.name, t!("görünme koşulu çevrilmedi: {e}", "visibility condition not converted: {e}")),
            }
        }
    }

    fn fill(&mut self, n: &mut Node, o: &mut Map<String, Value>) {
        if let Some(c) = n.take("Fill.Color").filter(|c| c != "Transparent") { let c = self.color(&c, &n.name); o.insert("fill".into(), c.into()); }
    }

    /// Koşullu biçimler; `Value`, metindeki tek ifadenin değeridir.
    fn conditions(&mut self, e: Xml<'a, 'a>, name: &str, text: &str) -> Vec<Value> {
        let found: Vec<_> = brackets(text).into_iter().map(|(a, b)| text[a + 1..b - 1].to_string()).collect();
        let value = match found.as_slice() { [one] => self.name(one).or_else(|| self.expression(one, None, name)), _ => None };
        let mut out = vec![];
        for c in elements(e).filter(|c| c.has_tag_name("Highlight")).flat_map(elements) {
            let mut n = Node::new(c);
            n.name = name.into();
            let source = n.take("Expression").unwrap_or_default();
            let Some(test) = self.expression(&source, value.as_deref(), name) else { self.manual(name, t!("koşullu biçim çevrilmedi: {source}", "conditional format not converted: {source}")); continue };
            let mut o = Map::new();
            o.insert("if".into(), test.into());
            let color = n.take("TextFill.Color").unwrap_or_else(|| "Red".into());
            if n.take("ApplyTextFill").as_deref() != Some("false") { let c = self.color(&color, name); o.insert("color".into(), c.into()); }
            if n.flag("ApplyFill") { self.fill(&mut n, &mut o); } else { n.ignore(&["Fill.Color"]); }
            let font = n.take("Font");
            if n.flag("ApplyFont") { if let Some(f) = font { let f = self.font(&f, name); o.insert("font".into(), f); } }
            if n.take("Visible").as_deref() == Some("false") { o.insert("hide".into(), true.into()); }
            self.finish(n);
            out.push(Value::Object(o));
        }
        out
    }

    fn asset(&mut self, encoded: &str, name: &str) -> Option<String> {
        let clean: String = encoded.split_whitespace().collect();
        let Ok(bytes) = STANDARD.decode(&clean) else { self.manual(name, t!("resim verisi okunamadı", "image data could not be read")); return None };
        let id = format!("img-{}", Sha256::digest(&bytes).iter().take(6).map(|b| format!("{b:02x}")).collect::<String>());
        if !self.assets.contains_key(&id) {
            let kind = if bytes.starts_with(&[0xFF, 0xD8]) { "image/jpeg" } else if bytes.starts_with(b"\x89PNG") { "image/png" }
                else if bytes.starts_with(b"GIF") { "image/gif" } else if bytes.starts_with(b"BM") { "image/bmp" }
                else { self.manual(name, t!("resim türü tanınmadı", "unknown image type")); "application/octet-stream" };
            self.assets.insert(id.clone(), json!({ "type": kind, "data": clean }));
        }
        Some(id)
    }

    fn font(&mut self, value: &str, name: &str) -> Value {
        let regex = self.font.clone();
        let parsed = regex.captures(value).and_then(|m| Some((m.get(1)?.as_str(), m.get(2)?.as_str().parse::<f64>().ok()?, m.get(3).map_or("", |s| s.as_str()))));
        let Some((family, size, styles)) = parsed else { self.manual(name, t!("yazı tipi okunamadı: {value}", "font could not be read: {value}")); return json!({ "family": "Arial", "size": 10.0 }) };
        let mut font = json!({ "family": family, "size": size });
        for s in styles.split(", ").filter(|s| !s.is_empty()) { font[s.to_lowercase()] = true.into(); }
        font
    }

    fn color(&mut self, value: &str, name: &str) -> String {
        let parts: Option<Vec<u8>> = value.split(',').map(|p| p.trim().parse().ok()).collect();
        let (alpha, rgb) = match parts.as_deref() {
            Some([r, g, b]) => (255, u32::from_be_bytes([0, *r, *g, *b])),
            Some([a, r, g, b]) => (*a, u32::from_be_bytes([0, *r, *g, *b])),
            _ => match colors::named(value) {
                Some(c) => (255, c),
                None => { self.manual(name, t!("renk tanınmadı: {value}", "unknown color: {value}")); (255, 0) }
            },
        };
        if alpha < 255 { self.manual(name, t!("saydam renk desteklenmiyor, opak yazıldı: {value}", "transparent colors are not supported, saved as opaque: {value}")); }
        format!("#{rgb:06X}")
    }

    fn number(&mut self, n: &mut Node, key: &str) -> Option<f64> {
        let v = n.take(key)?;
        let parsed = v.parse::<f64>().ok().filter(|v| v.is_finite());
        if parsed.is_none() { self.manual(&n.name, t!("sayı okunamadı: {key}={v}", "number could not be read: {key}={v}")); }
        parsed
    }

    fn finish(&mut self, n: Node) {
        for (k, v) in &n.left {
            let short: String = v.chars().take(60).collect();
            self.manual(&n.name, t!("özellik çevrilmedi: {k}={short}{}", "property not converted: {k}={short}{}", if short.len() < v.len() { "…" } else { "" }));
        }
    }
    fn unsupported(&mut self, e: Xml) { self.manual(e.attribute("Name").unwrap_or(e.tag_name().name()), t!("{} desteklenmiyor", "{} is not supported", e.tag_name().name())); }
    fn manual(&mut self, name: &str, text: impl AsRef<str>) { self.issues.push(Issue { manual: true, text: format!("{name}: {}", text.as_ref()) }); }
    fn info(&mut self, name: &str, text: &str) {
        let text = format!("{name}: {text}");
        if !self.issues.iter().any(|i| i.text == text) { self.issues.push(Issue { manual: false, text }); }
    }
}
