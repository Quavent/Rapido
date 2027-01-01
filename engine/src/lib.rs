// SPDX-License-Identifier: MPL-2.0
//! Quavent rapor motoru: .qrpt + JSON veri -> PDF.
use crate::lang::t;
mod barcode;
mod clock;
mod data;
mod expr;
mod ffi;
mod font;
mod grid;
mod lang;
mod layout;
mod model;
mod number;
mod pdf;
mod picture;

pub use font::add as add_font;
pub use lang::{set_language, Language};

pub struct Output { pub pdf: Vec<u8>, pub warnings: Vec<String> }

/// `data`, kaynak adından satır listesine giden JSON: `{"Student":[{"FirstName":"Ali"}]}`
///
/// `{now()}` bilgisayarın yerel saatini kullanır.
pub fn render(report: &str, data: &str) -> Result<Output, String> { render_at(report, data, clock::local().as_deref()) }

/// `render` gibi, ama `{now()}` için saati çağıran verir: `2027-01-01T20:00:00`
pub fn render_at(report: &str, data: &str, now: Option<&str>) -> Result<Output, String> {
    let now = now.map(data::parse_date).transpose()?;
    let json = report.trim_start_matches('\u{feff}');
    let report: model::Report = serde_json::from_str(json).map_err(|e| t!("rapor dosyası okunamadı: {e}", "the report could not be read: {e}"))?;
    if report.qrpt != "0.1" { return Err(t!("desteklenmeyen .qrpt sürümü: {}", "unsupported .qrpt version: {}", report.qrpt)); }
    let rows: data::Rows = serde_json::from_str(data.trim_start_matches('\u{feff}')).map_err(|e| t!("veri okunamadı: {e}", "the data could not be read: {e}"))?;
    let (mut fonts, mut pictures) = (font::Fonts::default(), picture::Pictures::default());

    // Toplam sayfa sayısı ancak ilk yerleşimden sonra bilinir.
    let passes = if json.contains("page.total") { 2 } else { 1 };
    let mut total = 0;
    let mut result = (vec![], vec![]);
    for _ in 0..passes {
        let mut data = data::Data::new(&report, rows.clone());
        data.total = total;
        data.now = now;
        let mut l = layout::Layout { report: &report, data, fonts: &mut fonts, pictures: &mut pictures, warnings: vec![], sheets: vec![], active: vec![], printed: Default::default() };
        l.run()?;
        let notes = l.data.warnings.take();
        for w in notes { if !l.warnings.contains(&w) { l.warnings.push(w); } }
        total = l.sheets.len();
        result = (l.sheets, l.warnings);
    }
    let (sheets, warnings) = result;
    Ok(Output { pdf: pdf::write(&report.name, &sheets, &mut fonts, &pictures)?, warnings })
}
