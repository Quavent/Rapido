// SPDX-License-Identifier: MPL-2.0
//! Motoru ve dönüştürücüyü tarayıcıya açar. Çağıran taraf: ../web/engine.js
use serde_json::json;

/// 1: Türkçe, diğerleri: İngilizce. Motor ve dönüştürücü dili ayrı tutar.
fn speak(language: u32) -> bool {
    let turkish = language == 1;
    quavent_engine::set_language(if turkish { quavent_engine::Language::Turkish } else { quavent_engine::Language::English });
    frx2qrpt::set_language(if turkish { frx2qrpt::Language::Turkish } else { frx2qrpt::Language::English });
    turkish
}

/// JavaScript'in içine yazacağı alan; `q_*` işlevleri bu alanı geri bırakır.
#[no_mangle]
pub extern "C" fn q_alloc(len: usize) -> *mut u8 { Box::into_raw(vec![0u8; len].into_boxed_slice()) as *mut u8 }

/// # Safety
/// `ptr` ve `len`, bu modülün verdiği bir alanı göstermelidir.
#[no_mangle]
pub unsafe extern "C" fn q_free(ptr: *mut u8, len: usize) { drop(take(ptr, len)); }

unsafe fn take(ptr: *mut u8, len: usize) -> Vec<u8> { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)).into_vec() }

/// Yanıt: 4 bayt JSON uzunluğu, 4 bayt ek veri uzunluğu, JSON, ek veri.
fn reply(result: Result<(serde_json::Value, Vec<u8>), String>) -> *mut u8 {
    let (json, extra) = result.unwrap_or_else(|e| (json!({ "error": e }), vec![]));
    let json = json.to_string().into_bytes();
    let mut out = Vec::with_capacity(8 + json.len() + extra.len());
    out.extend((json.len() as u32).to_le_bytes());
    out.extend((extra.len() as u32).to_le_bytes());
    out.extend(json);
    out.extend(extra);
    Box::into_raw(out.into_boxed_slice()) as *mut u8
}

/// # Safety
/// Alanlar `q_alloc` ile ayrılmış olmalıdır.
#[no_mangle]
pub unsafe extern "C" fn q_font(ptr: *mut u8, len: usize, language: u32) -> *mut u8 {
    speak(language);
    reply(quavent_engine::add_font(take(ptr, len)).map(|_| (json!({}), vec![])))
}

/// # Safety
/// Alanlar `q_alloc` ile ayrılmış olmalıdır.
#[no_mangle]
pub unsafe extern "C" fn q_render(report: *mut u8, report_len: usize, data: *mut u8, data_len: usize, now: *mut u8, now_len: usize, language: u32) -> *mut u8 {
    let turkish = speak(language);
    let (report, data, now) = (take(report, report_len), take(data, data_len), take(now, now_len));
    reply((|| {
        let text = |b| String::from_utf8(b).map_err(|_| if turkish { "girdi UTF-8 değil" } else { "the input is not UTF-8" }.to_string());
        let out = quavent_engine::render_at(&text(report)?, &text(data)?, Some(&text(now)?))?;
        Ok((json!({ "warnings": out.warnings }), out.pdf))
    })())
}

/// # Safety
/// Alanlar `q_alloc` ile ayrılmış olmalıdır.
#[no_mangle]
pub unsafe extern "C" fn q_import(frx: *mut u8, frx_len: usize, name: *mut u8, name_len: usize, language: u32) -> *mut u8 {
    speak(language);
    let (frx, name) = (take(frx, frx_len), take(name, name_len));
    reply(frx2qrpt::convert(&frx, &String::from_utf8_lossy(&name)).map(|c| {
        let issues: Vec<_> = c.issues.iter().map(|i| json!({ "manual": i.manual, "text": i.text })).collect();
        (json!({ "report": c.report, "issues": issues }), vec![])
    }))
}
