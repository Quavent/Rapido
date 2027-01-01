// SPDX-License-Identifier: MPL-2.0
//! .qrpt dosyasının karşılığı. Bilinmeyen özellikler hata verir, sessizce yok sayılmaz.
use serde::Deserialize;
use std::collections::BTreeMap;

pub type Box4 = [f64; 4];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Report {
    pub qrpt: String,
    pub name: String,
    pub data: BTreeMap<String, Source>,
    #[serde(default)]
    pub defaults: Defaults,
    /// Sayılardaki ayraçlar.
    #[serde(default)]
    pub numbers: Numbers,
    /// Tarihlerdeki ay ve gün adlarının dili.
    #[serde(default)]
    pub language: Names,
    pub pages: Vec<Page>,
    #[serde(default)]
    pub assets: BTreeMap<String, Asset>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub fields: BTreeMap<String, Field>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    #[serde(rename = "type")]
    pub kind: FieldKind,
    pub source: Option<String>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum FieldKind { String, Integer, Number, Boolean, Datetime, Image, Bytes }

#[derive(Deserialize, Clone, Copy, PartialEq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Names { #[default] En, Tr }

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Numbers { pub decimal: String, pub group: String }
impl Default for Numbers {
    fn default() -> Self { Self { decimal: ".".into(), group: ",".into() } }
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Defaults {
    #[serde(default)]
    pub text: TextDefaults,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct TextDefaults {
    pub font: Font,
    pub padding: Box4,
    /// Sol ve sağda, yazı boyutunun katı olarak ek boşluk.
    pub inset: f64,
}
impl Default for TextDefaults {
    fn default() -> Self {
        let font = Font { family: "Arial".into(), size: 10.0, bold: false, italic: false, underline: false, strikeout: false };
        Self { font, padding: [0.0; 4], inset: 0.0 }
    }
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Font {
    pub family: String,
    pub size: f64,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub italic: bool,
    #[serde(default)]
    pub underline: bool,
    #[serde(default)]
    pub strikeout: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Asset {
    #[serde(rename = "type")]
    pub _kind: String,
    pub data: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Page {
    #[serde(rename = "name")]
    pub _name: String,
    pub size: [f64; 2],
    pub margins: Box4,
    pub bands: Vec<Band>,
}

#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum BandKind { ReportTitle, PageHeader, ColumnHeader, GroupHeader, Data, GroupFooter, ColumnFooter, ReportSummary, PageFooter }

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Band {
    #[serde(rename = "type")]
    pub kind: BandKind,
    pub name: String,
    pub height: f64,
    #[serde(default)]
    pub can_grow: bool,
    #[serde(default)]
    pub can_shrink: bool,
    #[serde(default = "one")]
    pub columns: usize,
    pub source: Option<String>,
    #[serde(default)]
    pub sort: Vec<Sort>,
    /// Dıştan içe gruplar; yalnızca veri bandında.
    #[serde(default)]
    pub groups: Vec<Group>,
    /// Zemin rengi.
    pub fill: Option<String>,
    /// Yanlışsa bant basılmaz ve yer kaplamaz.
    pub visible: Option<String>,
    pub border: Option<Border>,
    pub elements: Vec<Element>,
}
fn one() -> usize { 1 }

#[derive(Deserialize, Clone, Copy, PartialEq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Order { #[default] Ascending, Descending, None }

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Group {
    pub by: String,
    #[serde(default)]
    pub order: Order,
    /// İlk grup dışında her grup yeni sayfada başlar.
    #[serde(default)]
    pub new_page: bool,
    /// Grup sonraki sayfaya taşarsa başlığı orada yinelenir.
    #[serde(default)]
    pub repeat_header: bool,
    /// Başlık, ilk satırından ayrı sayfada kalmaz.
    #[serde(default)]
    pub keep_with_data: bool,
    pub header: Option<Band>,
    pub footer: Option<Band>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sort {
    pub by: String,
    #[serde(default)]
    pub descending: bool,
}

#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Side { Top, Right, Bottom, Left }

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Border {
    pub color: String,
    pub width: f64,
    pub sides: Vec<Side>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stroke {
    pub color: String,
    pub width: f64,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Element { Text(Text), Image(Image), Shape(Shape), Barcode(Barcode), Table(Table), Matrix(Box<Matrix>) }

#[derive(Deserialize, Clone, Copy, PartialEq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Align { #[default] Left, Center, Right, Justify }

#[derive(Deserialize, Clone, Copy, PartialEq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Valign { #[default] Top, Middle, Bottom }

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Text {
    pub name: String,
    #[serde(rename = "box")]
    pub rect: Box4,
    pub text: String,
    pub format: Option<String>,
    pub numbers: Option<Numbers>,
    pub font: Option<Font>,
    pub color: Option<String>,
    pub fill: Option<String>,
    pub visible: Option<String>,
    /// İlk doğru koşulun görünümü uygulanır.
    #[serde(default)]
    pub conditions: Vec<Condition>,
    #[serde(default)]
    pub align: Align,
    #[serde(default)]
    pub valign: Valign,
    #[serde(default)]
    pub can_grow: bool,
    #[serde(default)]
    pub can_shrink: bool,
    #[serde(default = "yes")]
    pub wrap: bool,
    pub border: Option<Border>,
}
fn yes() -> bool { true }

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Condition {
    #[serde(rename = "if")]
    pub test: String,
    pub color: Option<String>,
    pub fill: Option<String>,
    pub font: Option<Font>,
    #[serde(default)]
    pub hide: bool,
}

#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Fit { Contain, Fill, Auto, None, Center }

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Image {
    pub name: String,
    #[serde(rename = "box")]
    pub rect: Box4,
    pub visible: Option<String>,
    pub field: Option<String>,
    pub asset: Option<String>,
    pub fit: Fit,
    pub max_width: Option<f64>,
    pub max_height: Option<f64>,
    pub align: Option<String>,
    pub border: Option<Border>,
}

#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum ShapeKind { Rectangle, Ellipse }

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shape {
    pub name: String,
    pub visible: Option<String>,
    #[serde(rename = "box")]
    pub rect: Box4,
    pub shape: ShapeKind,
    pub stroke: Stroke,
}

#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum BarcodeKind { Qr, Code128, Ean13, Ean8, Code39, Itf }

#[derive(Deserialize, Clone, Copy, Default)]
pub enum Ecc { L, #[default] M, Q, H }

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Barcode {
    pub name: String,
    #[serde(rename = "box")]
    pub rect: Box4,
    pub visible: Option<String>,
    pub kind: BarcodeKind,
    pub text: String,
    #[serde(default)]
    pub ecc: Ecc,
    /// En ince çizginin genişliği, mm. Verilmezse barkod kutuya sığdırılır.
    pub module: Option<f64>,
    #[serde(default = "yes")]
    pub show_text: bool,
    pub font: Option<Font>,
    pub color: Option<String>,
    pub border: Option<Border>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Table {
    pub name: String,
    #[serde(rename = "box")]
    pub rect: Box4,
    pub visible: Option<String>,
    /// Sütun genişlikleri, mm.
    pub columns: Vec<f64>,
    pub rows: Vec<TableRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct TableRow {
    pub height: f64,
    #[serde(default)]
    pub can_grow: bool,
    /// Her sütun için bir hücre; birleşik hücrenin altında kalanlar basılmaz.
    pub cells: Vec<Cell>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Cell {
    #[serde(default)]
    pub text: String,
    #[serde(default = "one")]
    pub col_span: usize,
    #[serde(default = "one")]
    pub row_span: usize,
    pub format: Option<String>,
    pub numbers: Option<Numbers>,
    pub font: Option<Font>,
    pub color: Option<String>,
    pub fill: Option<String>,
    #[serde(default)]
    pub conditions: Vec<Condition>,
    #[serde(default)]
    pub align: Align,
    #[serde(default)]
    pub valign: Valign,
    pub border: Option<Border>,
}

/// Satır ve sütunları veriden oluşan özet tablo.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Matrix {
    pub name: String,
    #[serde(rename = "box")]
    pub rect: Box4,
    pub visible: Option<String>,
    pub source: String,
    pub rows: Vec<Axis>,
    #[serde(default)]
    pub columns: Vec<Axis>,
    pub values: Vec<MatrixValue>,
    #[serde(default = "six")]
    pub row_height: f64,
    pub header_height: Option<f64>,
    #[serde(default)]
    pub header: Style,
    #[serde(default)]
    pub cell: Style,
    /// Toplam hücreleri; verilmeyen ayarlar `header` veya `cell`'den gelir.
    #[serde(default)]
    pub total: Style,
}
fn six() -> f64 { 6.0 }

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Axis {
    /// Gruplanan alan veya ifade.
    pub by: String,
    #[serde(default)]
    pub order: Order,
    /// Satır alanının sol üst köşedeki adı.
    pub title: Option<String>,
    /// Başlıkta değerin yerine basılacak metin.
    pub text: Option<String>,
    pub format: Option<String>,
    /// Yalnızca satır alanlarında; verilmezse içeriğe göre.
    pub width: Option<f64>,
    /// Toplamın başlığı; verilmezse toplam basılmaz.
    pub total: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MatrixValue {
    pub text: String,
    pub title: Option<String>,
    pub format: Option<String>,
    pub numbers: Option<Numbers>,
    pub width: Option<f64>,
    #[serde(default)]
    pub conditions: Vec<Condition>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Style {
    pub font: Option<Font>,
    pub color: Option<String>,
    pub fill: Option<String>,
    pub align: Option<Align>,
    pub valign: Option<Valign>,
    pub border: Option<Border>,
}
