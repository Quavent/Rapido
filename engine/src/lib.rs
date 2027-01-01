// SPDX-License-Identifier: MPL-2.0
//! Quavent rapor motoru: .qrpt + JSON veri -> PDF.
mod barcode;
mod data;
mod ffi;
mod font;
mod layout;
mod model;
mod number;
mod pdf;
mod picture;

pub use font::add as add_font;

pub struct Output { pub pdf: Vec<u8>, pub warnings: Vec<String> }

/// `data`, kaynak adından satır listesine giden JSON: `{"Student":[{"FirstName":"Ali"}]}`
pub fn render(report: &str, data: &str) -> Result<Output, String> {
    let json = report.trim_start_matches('\u{feff}');
    let report: model::Report = serde_json::from_str(json).map_err(|e| format!("rapor dosyası okunamadı: {e}"))?;
    if report.qrpt != "0.1" { return Err(format!("desteklenmeyen .qrpt sürümü: {}", report.qrpt)); }
    let rows: data::Rows = serde_json::from_str(data.trim_start_matches('\u{feff}')).map_err(|e| format!("veri okunamadı: {e}"))?;
    let (mut fonts, mut pictures) = (font::Fonts::default(), picture::Pictures::default());

    // Toplam sayfa sayısı ancak ilk yerleşimden sonra bilinir.
    let passes = if json.contains("{page.total}") { 2 } else { 1 };
    let mut total = 0;
    let mut result = (vec![], vec![]);
    for _ in 0..passes {
        let mut data = data::Data::new(&report, rows.clone());
        data.total = total;
        let mut l = layout::Layout { report: &report, data, fonts: &mut fonts, pictures: &mut pictures, warnings: vec![], sheets: vec![], active: vec![], printed: Default::default() };
        l.run()?;
        total = l.sheets.len();
        result = (l.sheets, l.warnings);
    }
    let (sheets, warnings) = result;
    Ok(Output { pdf: pdf::write(&report.name, &sheets, &mut fonts, &pictures)?, warnings })
}
