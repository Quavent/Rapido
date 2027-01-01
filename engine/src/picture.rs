// SPDX-License-Identifier: MPL-2.0
//! Resimleri PDF'e girecek hale getirir. JPEG yeniden sıkıştırılmadan aktarılır.
use crate::lang::t;
use miniz_oxide::deflate::compress_to_vec_zlib;
use std::collections::HashMap;

pub struct Picture { pub width: u32, pub height: u32, pub jpeg: bool, pub gray: bool, pub data: Vec<u8>, pub mask: Option<Vec<u8>> }

#[derive(Default)]
pub struct Pictures { pub list: Vec<Picture>, seen: HashMap<Vec<u8>, usize> }

impl Pictures {
    pub fn add(&mut self, bytes: Vec<u8>) -> Result<usize, String> {
        if let Some(i) = self.seen.get(&bytes) { return Ok(*i); }
        self.list.push(load(&bytes)?);
        self.seen.insert(bytes, self.list.len() - 1);
        Ok(self.list.len() - 1)
    }
}

fn load(bytes: &[u8]) -> Result<Picture, String> {
    if let Some((width, height, n @ (1 | 3))) = jpeg_header(bytes) {
        return Ok(Picture { width, height, jpeg: true, gray: n == 1, data: bytes.to_vec(), mask: None });
    }
    let img = image::load_from_memory(bytes).map_err(|e| t!("resim açılamadı: {e}", "the image could not be opened: {e}"))?;
    let rgba = img.to_rgba8();
    let alpha: Vec<u8> = rgba.pixels().map(|p| p.0[3]).collect();
    let mask = alpha.iter().any(|a| *a < 255).then(|| compress_to_vec_zlib(&alpha, 6));
    Ok(Picture { width: img.width(), height: img.height(), jpeg: false, gray: false, data: compress_to_vec_zlib(img.to_rgb8().as_raw(), 6), mask })
}

/// (genişlik, yükseklik, renk bileşeni sayısı)
fn jpeg_header(b: &[u8]) -> Option<(u32, u32, u8)> {
    if !b.starts_with(&[0xFF, 0xD8]) { return None; }
    let mut i = 2;
    loop {
        while *b.get(i)? == 0xFF && *b.get(i + 1)? == 0xFF { i += 1; }
        if b[i] != 0xFF { return None; }
        let (marker, len) = (*b.get(i + 1)?, u16::from_be_bytes([*b.get(i + 2)?, *b.get(i + 3)?]) as usize);
        if matches!(marker, 0xC0..=0xC2) {
            let s = b.get(i + 4..i + 10)?;
            let (h, w) = (u16::from_be_bytes([s[1], s[2]]) as u32, u16::from_be_bytes([s[3], s[4]]) as u32);
            return (s[0] == 8 && w > 0 && h > 0).then_some((w, h, s[5]));
        }
        i += 2 + len;
    }
}
