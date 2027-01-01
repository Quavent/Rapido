// SPDX-License-Identifier: MPL-2.0
//! Yazı tipi bulma, ölçme ve satırlara bölme.
use crate::lang::t;
use crate::model::Font;
use fontdb::{Database, Family, Query, Style, Weight};
use std::{collections::{BTreeMap, HashMap}, sync::{OnceLock, RwLock}};
use subsetter::GlyphRemapper;

pub struct Loaded {
    pub data: Vec<u8>,
    pub index: u32,
    pub name: String,
    pub units: f64,
    pub ascent: f64,
    pub descent: f64,
    pub line: f64,
    glyphs: HashMap<char, (u16, f64)>,
    pub used: GlyphRemapper,
    pub unicode: BTreeMap<u16, (char, f64)>,
}

#[derive(Default)]
pub struct Fonts {
    pub list: Vec<Loaded>,
    keys: HashMap<(String, bool, bool), usize>,
}

fn database() -> &'static RwLock<Database> {
    static DB: OnceLock<RwLock<Database>> = OnceLock::new();
    DB.get_or_init(|| {
        #[allow(unused_mut)]
        let mut db = Database::new();
        #[cfg(not(target_family = "wasm"))] // tarayıcıda sistem yazı tiplerine erişilemez
        db.load_system_fonts();
        RwLock::new(db)
    })
}

/// Bilgisayarda kurulu olmayan bir TTF'yi kullanıma açar.
pub fn add(data: Vec<u8>) -> Result<(), String> {
    let mut db = database().write().unwrap_or_else(|e| e.into_inner());
    let before = db.len();
    db.load_font_data(data);
    if db.len() == before { return Err(t!("yazı tipi dosyası okunamadı", "the font file could not be read")); }
    Ok(())
}

impl Fonts {
    pub fn get(&mut self, font: &Font, warnings: &mut Vec<String>) -> Result<usize, String> {
        let key = (font.family.clone(), font.bold, font.italic);
        if let Some(i) = self.keys.get(&key) { return Ok(*i); }
        let db = database().read().unwrap_or_else(|e| e.into_inner());
        // Ölçüleri aynı olan özgür yazı tipleri (Linux'ta ve tarayıcıda Arial/Times bulunmaz).
        let twins: &[&str] = match font.family.as_str() {
            "Arial" => &["Arimo", "Liberation Sans"],
            "Times New Roman" => &["Tinos", "Liberation Serif"],
            "Courier New" => &["Cousine", "Liberation Mono"],
            _ => &[],
        };
        let find = |name: &str| db.query(&Query {
            families: &[Family::Name(name)],
            weight: if font.bold { Weight::BOLD } else { Weight::NORMAL },
            style: if font.italic { Style::Italic } else { Style::Normal },
            ..Default::default()
        });
        let id = match find(&font.family).or_else(|| twins.iter().find_map(|t| find(t))) {
            Some(id) => id,
            None => {
                let other = ["Arial", "Arimo", "Liberation Sans", "DejaVu Sans"].into_iter().find_map(|n| find(n).map(|id| (n, id)));
                let (n, id) = other.ok_or_else(|| t!("'{}' yazı tipi ve yedekleri bu bilgisayarda yok", "font '{}' and its substitutes are not installed", font.family))?;
                warnings.push(t!("'{}' yazı tipi bulunamadı, yerine '{n}' kullanıldı", "font '{}' was not found, used '{n}' instead", font.family));
                id
            }
        };
        let name = db.face(id).unwrap().post_script_name.clone();
        let (data, index) = db.with_face_data(id, |d, i| (d.to_vec(), i)).ok_or_else(|| t!("yazı tipi dosyası okunamadı", "the font file could not be read"))?;
        let face = ttf_parser::Face::parse(&data, index).map_err(|e| format!("{name}: {e}"))?;
        if face.tables().glyf.is_none() { return Err(t!("{name}: yalnızca TrueType yazı tipleri destekleniyor", "{name}: only TrueType fonts are supported")); }
        let units = face.units_per_em() as f64;
        let (ascent, descent) = (face.ascender() as f64 / units, face.descender() as f64 / units);
        let line = ascent - descent + face.line_gap() as f64 / units;
        self.list.push(Loaded { index, name, units, ascent, descent, line, glyphs: HashMap::new(), used: GlyphRemapper::new(), unicode: BTreeMap::new(), data });
        self.keys.insert(key, self.list.len() - 1);
        Ok(self.list.len() - 1)
    }
}

impl Loaded {
    /// Karakterleri öğrenir; yazı tipinde olmayanları döndürür.
    pub fn learn(&mut self, text: &str) -> Vec<char> {
        let mut missing = vec![];
        let new: Vec<char> = text.chars().filter(|c| *c != '\n' && !self.glyphs.contains_key(c)).collect();
        if new.is_empty() { return missing; }
        let face = ttf_parser::Face::parse(&self.data, self.index).unwrap();
        for c in new {
            let id = face.glyph_index(if c == '\t' { ' ' } else { c });
            if id.is_none() { missing.push(c); }
            let id = id.unwrap_or_default();
            self.glyphs.insert(c, (id.0, face.glyph_hor_advance(id).unwrap_or(0) as f64 / self.units));
        }
        missing
    }

    /// Punto cinsinden genişlik / yazı boyutu.
    pub fn width(&self, text: &str) -> f64 { text.chars().map(|c| self.glyphs[&c].1).sum() }

    pub fn encode(&mut self, text: &str) -> Vec<u8> {
        text.chars().flat_map(|c| {
            let (old, advance) = self.glyphs[&c];
            let new = self.used.remap(old);
            self.unicode.entry(new).or_insert((c, advance));
            new.to_be_bytes()
        }).collect()
    }

    /// (satır, paragrafın son satırı mı)
    pub fn lines(&self, text: &str, max: Option<f64>) -> Vec<(String, bool)> {
        let mut out = vec![];
        for paragraph in text.split('\n') {
            let mut line = String::new();
            if let Some(max) = max {
                for word in paragraph.split_inclusive(' ') {
                    if !line.is_empty() && self.width(&line) + self.width(word.trim_end()) > max {
                        out.push((std::mem::take(&mut line).trim_end().to_string(), false));
                    }
                    if self.width(word.trim_end()) <= max { line.push_str(word); continue; }
                    for c in word.chars() { // satıra sığmayan tek kelime
                        if !line.is_empty() && self.width(&line) + self.glyphs[&c].1 > max { out.push((std::mem::take(&mut line), false)); }
                        line.push(c);
                    }
                }
            } else { line.push_str(paragraph); }
            out.push((line.trim_end().to_string(), true));
        }
        out
    }
}
