// SPDX-License-Identifier: MPL-2.0
//! Barkod verisini siyah/beyaz birimlere çevirir.
use crate::lang::t;
use crate::model::{BarcodeKind, Ecc};
use barcoders::sym::{code128::Code128, code39::Code39, ean13::EAN13, ean8::EAN8, tf::TF};
use qrcodegen::{QrCode, QrCodeEcc};

pub enum Symbol { Linear(Vec<bool>), Matrix(Vec<Vec<bool>>) }

/// (simge, altına yazılacak metin)
pub fn encode(kind: BarcodeKind, text: &str, ecc: Ecc) -> Result<(Symbol, String), String> {
    let bad = |e: &str| t!("'{text}' bu barkod türünde basılamaz: {e}", "'{text}' cannot be printed as this barcode: {e}");
    let bars = |v: Vec<u8>| Symbol::Linear(v.into_iter().map(|b| b == 1).collect());
    let lib = |e: barcoders::error::Error| bad(&e.to_string());
    Ok(match kind {
        BarcodeKind::Qr => {
            let level = match ecc { Ecc::L => QrCodeEcc::Low, Ecc::M => QrCodeEcc::Medium, Ecc::Q => QrCodeEcc::Quartile, Ecc::H => QrCodeEcc::High };
            let qr = QrCode::encode_text(text, level).map_err(|_| bad(&t!("metin çok uzun", "the text is too long")))?;
            (Symbol::Matrix((0..qr.size()).map(|y| (0..qr.size()).map(|x| qr.get_module(x, y)).collect()).collect()), text.into())
        }
        BarcodeKind::Ean13 | BarcodeKind::Ean8 => {
            let n = if kind == BarcodeKind::Ean13 { 13 } else { 8 };
            if !text.bytes().all(|b| b.is_ascii_digit()) || !(n - 1..=n).contains(&text.len()) { return Err(bad(&t!("{n} rakam olmalı", "it must have {n} digits"))); }
            let body = &text[..n - 1];
            let sum: u32 = body.bytes().rev().enumerate().map(|(i, b)| (b - b'0') as u32 * if i % 2 == 0 { 3 } else { 1 }).sum();
            let full = format!("{body}{}", (10 - sum % 10) % 10);
            if text.len() == n && text != full { return Err(bad(&t!("son rakam (kontrol) {} olmalı", "the last (check) digit must be {}", &full[n - 1..]))); }
            let code = if n == 13 { EAN13::new(body).map_err(lib)?.encode() } else { EAN8::new(body).map_err(lib)?.encode() };
            (bars(code), full)
        }
        BarcodeKind::Code128 => {
            if !text.bytes().all(|b| (32..127).contains(&b)) { return Err(bad(&t!("yalnızca ASCII harf, rakam ve işaret", "only ASCII letters, digits and symbols"))); }
            // Çift sayıda rakam C kümesiyle yarı genişlikte basılır.
            let digits = text.len() >= 4 && text.len() % 2 == 0 && text.bytes().all(|b| b.is_ascii_digit());
            (bars(Code128::new(format!("{}{text}", if digits { 'Ć' } else { 'Ɓ' })).map_err(lib)?.encode()), text.into())
        }
        BarcodeKind::Code39 => (bars(Code39::new(text).map_err(lib)?.encode()), text.into()),
        BarcodeKind::Itf => {
            if text.len() % 2 != 0 { return Err(bad(&t!("rakam sayısı çift olmalı", "the number of digits must be even"))); }
            (bars(TF::interleaved(text).map_err(lib)?.encode()), text.into())
        }
    })
}
