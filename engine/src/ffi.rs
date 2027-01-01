// SPDX-License-Identifier: MPL-2.0
//! Diğer dillerin kullandığı C arayüzü. Bkz. include/quavent.h
use std::{panic::catch_unwind, ptr, slice, str};

#[repr(C)]
pub struct QuaventBuffer { data: *mut u8, len: usize }

impl QuaventBuffer {
    fn new(v: Vec<u8>) -> Self {
        let len = v.len();
        Self { data: Box::into_raw(v.into_boxed_slice()) as *mut u8, len }
    }
}

/// # Safety
/// Girdiler belirtilen uzunlukta okunabilir, çıktılar yazılabilir olmalıdır.
#[no_mangle]
pub unsafe extern "C" fn quavent_render_pdf(
    report: *const u8, report_len: usize, data: *const u8, data_len: usize,
    pdf: *mut QuaventBuffer, message: *mut QuaventBuffer,
) -> i32 {
    if report.is_null() || data.is_null() || pdf.is_null() || message.is_null() { return 2; }
    let (report, data) = (slice::from_raw_parts(report, report_len), slice::from_raw_parts(data, data_len));
    let result = catch_unwind(|| {
        let text = |b| str::from_utf8(b).map_err(|_| "girdi UTF-8 değil".to_string());
        crate::render(text(report)?, text(data)?)
    }).unwrap_or_else(|_| Err("motorda beklenmeyen hata".into()));
    let (code, bytes, text) = match result {
        Ok(o) => (0, o.pdf, o.warnings.join("\n")),
        Err(e) => (1, vec![], e),
    };
    ptr::write(pdf, QuaventBuffer::new(bytes));
    ptr::write(message, QuaventBuffer::new(text.into_bytes()));
    code
}

/// Bir TTF dosyasını kullanıma açar. 0: başarılı, 1: hata (nedeni `message`), 2: boş işaretçi.
///
/// # Safety
/// `font` belirtilen uzunlukta okunabilir, `message` yazılabilir olmalıdır.
#[no_mangle]
pub unsafe extern "C" fn quavent_add_font(font: *const u8, font_len: usize, message: *mut QuaventBuffer) -> i32 {
    if font.is_null() || message.is_null() { return 2; }
    let font = slice::from_raw_parts(font, font_len).to_vec();
    let result = catch_unwind(|| crate::add_font(font)).unwrap_or_else(|_| Err("motorda beklenmeyen hata".into()));
    let (code, text) = match result { Ok(()) => (0, String::new()), Err(e) => (1, e) };
    ptr::write(message, QuaventBuffer::new(text.into_bytes()));
    code
}

/// # Safety
/// Yalnızca bu kütüphanenin çıktısı, bir kez verilmelidir.
#[no_mangle]
pub unsafe extern "C" fn quavent_free(buffer: QuaventBuffer) {
    if !buffer.data.is_null() { drop(Box::from_raw(ptr::slice_from_raw_parts_mut(buffer.data, buffer.len))); }
}
