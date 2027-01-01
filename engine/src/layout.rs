// SPDX-License-Identifier: MPL-2.0
//! Bantları sayfalara yerleştirir. Ölçüler mm, başlangıç sayfanın sol üstü.
use crate::lang::t;
use crate::{grid::Grid, barcode::{self, Symbol}, data::{Data, Scope}, font::Fonts, model::*, picture::{Picture, Pictures}};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{collections::HashMap, ops::Range};

pub const PT: f64 = 72.0 / 25.4;
const PX: f64 = 25.4 / 96.0;
const EPS: f64 = 0.01;
pub type Rgb = [f32; 3];

pub enum Op {
    Text { font: usize, size: f64, x: f64, baseline: f64, text: String, color: Rgb, clip: Option<Box4> },
    Line { from: [f64; 2], to: [f64; 2], width: f64, color: Rgb },
    Image { picture: usize, rect: Box4, clip: Option<Box4> },
    /// Tek parça dolgu; birimler arasında ince çizgi kalmaz.
    Bars { rects: Vec<Box4>, color: Rgb },
    Shape { kind: ShapeKind, rect: Box4, width: f64, color: Rgb },
}

pub struct Sheet { pub size: [f64; 2], pub ops: Vec<Op> }

pub struct Layout<'a> {
    pub report: &'a Report,
    pub data: Data<'a>,
    pub fonts: &'a mut Fonts,
    pub pictures: &'a mut Pictures,
    pub warnings: Vec<String>,
    pub sheets: Vec<Sheet>,
    /// Açık gruplardan başlığı yeni sayfada yinelenecekler.
    pub active: Vec<(usize, &'a Band, Scope)>,
    /// Bu sayfada basılan satırlar.
    pub printed: HashMap<String, Range<usize>>,
}

/// Yüksekliği hesaplanmış, henüz konumu belli olmayan bant.
struct Block<'a> { ops: Vec<Op>, height: f64, parts: Vec<Part<'a>> }

/// Matris içeren bandın parçaları; sayfa sonunda bölünebilir.
enum Part<'a> { Fixed { ops: Vec<Op>, height: f64, ink: f64 }, Grid { grid: Grid<'a>, x: f64 } }

/// Bir metnin görünümü.
#[derive(Clone, Copy)]
pub struct Look<'a> {
    pub name: &'a str,
    pub font: &'a Font,
    pub color: Option<&'a str>,
    pub fill: Option<&'a str>,
    pub align: Align,
    pub valign: Valign,
    pub border: Option<&'a Border>,
    pub wrap: bool,
    pub grow: bool,
    pub shrink: bool,
}

impl<'a> Look<'a> {
    fn of_text(t: &'a Text, font: &'a Font) -> Self {
        Self { name: &t.name, font: t.font.as_ref().unwrap_or(font), color: t.color.as_deref(), fill: t.fill.as_deref(), align: t.align, valign: t.valign, border: t.border.as_ref(), wrap: t.wrap, grow: t.can_grow, shrink: t.can_shrink }
    }
    pub fn of_cell(name: &'a str, c: &'a Cell, font: &'a Font) -> Self {
        Self { name, font: c.font.as_ref().unwrap_or(font), color: c.color.as_deref(), fill: c.fill.as_deref(), align: c.align, valign: c.valign, border: c.border.as_ref(), wrap: true, grow: false, shrink: false }
    }
    /// `s`'de verilmeyen ayarlar `base`'den gelir.
    pub fn of_style(name: &'a str, s: &'a Style, base: Option<&'a Style>, font: &'a Font) -> Self {
        Self {
            name,
            font: s.font.as_ref().or(base.and_then(|b| b.font.as_ref())).unwrap_or(font),
            color: s.color.as_deref().or(base.and_then(|b| b.color.as_deref())),
            fill: s.fill.as_deref().or(base.and_then(|b| b.fill.as_deref())),
            align: s.align.or(base.and_then(|b| b.align)).unwrap_or_default(),
            valign: s.valign.or(base.and_then(|b| b.valign)).unwrap_or(Valign::Middle),
            border: s.border.as_ref().or(base.and_then(|b| b.border.as_ref())),
            wrap: true, grow: false, shrink: false,
        }
    }
}

impl<'a> Layout<'a> {
    pub fn run(&mut self) -> Result<(), String> {
        let report = self.report;
        for page in &report.pages { self.page(page)?; }
        Ok(())
    }

    fn page(&mut self, page: &'a Page) -> Result<(), String> {
        for b in &page.bands {
            if b.kind != BandKind::Data { continue; }
            if b.columns == 0 { return Err(t!("{}: sütun sayısı en az 1 olmalı", "{}: at least 1 column is needed", b.name)); }
            if b.source.is_none() && !b.groups.is_empty() { return Err(t!("{}: gruplama için veri kaynağı gerekli", "{}: grouping needs a data source", b.name)); }
            self.data.sort(b)?;
            if let Some(s) = &b.source { self.data.current.insert(s.clone(), 0); }
        }
        let [_, right, _, left] = page.margins;
        let width = page.size[0] - left - right;
        let mut y = self.start(page, width, true)?;
        for band in page.bands.iter().filter(|b| b.kind == BandKind::Data) { y = self.rows(page, band, width, y)?; }
        for band in page.bands.iter().filter(|b| b.kind == BandKind::ReportSummary) { y = self.print(page, band, width, y, Scope::All)?; }
        self.finish(page, width)
    }

    /// Veri bandını gruplarıyla birlikte basar.
    fn rows(&mut self, page: &'a Page, band: &'a Band, width: f64, mut y: f64) -> Result<f64, String> {
        if band.source.is_none() { return self.print(page, band, width / band.columns as f64, y, Scope::None); }
        let count = match &band.source { Some(s) => self.data.count(s)?, None => 1 };
        let cell = width / band.columns as f64;
        let at = |l: &mut Self, row: usize| if let Some(s) = &band.source { l.data.current.insert(s.clone(), row); };
        // starts[i]: i. satırda başlayan en dıştaki grup.
        let mut starts = vec![band.groups.len(); count + 1];
        for (i, start) in starts.iter_mut().enumerate().take(count) {
            for (l, g) in band.groups.iter().enumerate().rev() {
                if i == 0 || !self.data.same_group(&g.by, i - 1, i)? { *start = l; }
            }
        }
        starts[count] = 0;
        let mut first = 0; // en içteki grubun ilk satırı
        let mut scopes: Vec<Scope> = vec![Scope::None; band.groups.len()];
        let mut row = 0;
        while row < count {
            at(self, row);
            if starts[row] < band.groups.len() { first = row; }
            self.data.row = Some((row - first + 1, row + 1));
            for l in starts[row]..band.groups.len() {
                let group = &band.groups[l];
                let end = (row + 1..=count).find(|i| starts[*i] <= l).unwrap();
                scopes[l] = Scope::Rows(HashMap::from([(band.source.clone().unwrap(), row..end)]));
                if group.new_page && row > 0 { self.finish(page, width)?; y = self.start(page, width, false)?; }
                let Some(header) = &group.header else { continue };
                if group.keep_with_data {
                    let mut need = self.build(band, cell, Scope::None)?.height;
                    for (k, g) in band.groups.iter().enumerate().skip(l) {
                        if let Some(h) = &g.header { need += self.build(h, width, if k == l { scopes[l].clone() } else { Scope::All })?.height; }
                    }
                    y = self.room(page, width, y, need, &header.name)?;
                }
                y = self.print(page, header, width, y, scopes[l].clone())?;
                if group.repeat_header { self.active.push((l, header, scopes[l].clone())); }
            }
            // Yan yana basılan kayıtlar birlikte yerleşir; yeni grup yeni sıradan başlar.
            let mut last = row + 1;
            while last < count && last < row + band.columns && starts[last] == band.groups.len() { last += 1; }
            let mut blocks = vec![];
            for i in row..last {
                at(self, i);
                self.data.row = Some((i - first + 1, i + 1));
                blocks.push(self.build(band, cell, Scope::None)?);
            }
            let height = blocks.iter().map(|b| b.height).fold(0.0, f64::max);
            at(self, row);
            y = self.room(page, width, y, height, &band.name)?;
            for (i, b) in blocks.into_iter().enumerate() { self.place(b, page.margins[3] + cell * i as f64, y); }
            at(self, last - 1);
            if let Some(s) = &band.source { self.printed.entry(s.clone()).or_insert(row..row).end = last; }
            y += height;
            for l in (starts[last]..band.groups.len()).rev() {
                if let Some(footer) = &band.groups[l].footer { y = self.print(page, footer, width, y, scopes[l].clone())?; }
                self.active.retain(|a| a.0 != l);
            }
            row = last;
        }
        Ok(y)
    }

    fn print(&mut self, page: &'a Page, band: &'a Band, width: f64, y: f64, scope: Scope) -> Result<f64, String> {
        let block = self.build(band, width, scope)?;
        if !block.parts.is_empty() { return self.flow(page, band, width, block.parts, y); }
        let height = block.height;
        let y = self.room(page, width, y, height, &band.name)?;
        self.place(block, page.margins[3], y);
        Ok(y + height)
    }

    /// Matrisli bandı parça parça basar; matris satır satır sonraki sayfalara geçer.
    fn flow(&mut self, page: &'a Page, band: &'a Band, full: f64, parts: Vec<Part<'a>>, mut y: f64) -> Result<f64, String> {
        let (left, width) = (page.margins[3], page.size[0] - page.margins[1] - page.margins[3]);
        if band.fill.is_some() || band.border.is_some() { self.warn(t!("{}: matris içeren bandın zemini ve kenarlığı basılmaz", "{}: the background and border of a band with a matrix are not printed", band.name)); }
        for part in parts {
            match part {
                Part::Fixed { ops, height, ink } => {
                    y = self.room(page, width, y, ink, &band.name)?;
                    self.place(Block { ops, height, parts: vec![] }, left, y);
                    y += height;
                }
                Part::Grid { grid, x } => {
                    let (head, count) = (grid.head_height(), grid.rows.len() - grid.head);
                    for (i, cols) in grid.chunks(full - x).into_iter().enumerate() {
                        if i > 0 { y += 3.0; }
                        let first = grid.rows.get(grid.head).copied().unwrap_or(0.0);
                        y = self.room(page, width, y, head + first, &band.name)?;
                        let mut from = 0;
                        loop {
                            let (mut to, mut height) = (from, head);
                            while to < count && (to == from || y + height + grid.rows[grid.head + to] <= self.bottom(page) + EPS) { height += grid.rows[grid.head + to]; to += 1; }
                            let mut ops = vec![];
                            let used = grid.draw(self, &cols, from..to, x, 0.0, &mut ops)?;
                            self.place(Block { ops, height: used, parts: vec![] }, left, y);
                            y += used;
                            from = to;
                            if from >= count { break; }
                            self.finish(page, width)?;
                            y = self.start(page, width, false)?;
                        }
                    }
                }
            }
        }
        Ok(y)
    }

    fn build(&mut self, band: &'a Band, width: f64, scope: Scope) -> Result<Block<'a>, String> {
        self.data.scope = scope;
        self.band(band, width)
    }

    /// Bant sığmıyorsa yeni sayfaya geçer.
    fn room(&mut self, page: &'a Page, width: f64, y: f64, height: f64, name: &str) -> Result<f64, String> {
        let bottom = self.bottom(page);
        if y + height <= bottom + EPS { return Ok(y); }
        self.finish(page, width)?;
        let y = self.start(page, width, false)?;
        if y + height > bottom + EPS { self.warn(t!("{name}: bant bir sayfaya sığmıyor, taşan kısım kesilebilir", "{name}: the band does not fit on a page and may be cut off")); }
        Ok(y)
    }

    fn start(&mut self, page: &'a Page, width: f64, first: bool) -> Result<f64, String> {
        self.sheets.push(Sheet { size: page.size, ops: vec![] });
        self.data.page = self.sheets.len();
        let mut y = page.margins[0];
        for kind in [BandKind::ReportTitle, BandKind::PageHeader, BandKind::ColumnHeader] {
            if kind == BandKind::ReportTitle && !first { continue; }
            for band in page.bands.iter().filter(|b| b.kind == kind) {
                let block = self.build(band, width, if kind == BandKind::ReportTitle { Scope::All } else { Scope::None })?;
                if !block.parts.is_empty() {
                    let sheets = self.sheets.len();
                    y = self.flow(page, band, width, block.parts, y)?;
                    if self.sheets.len() > sheets { return Ok(y); } // yeni sayfanın başlıkları basıldı bile
                    continue;
                }
                let height = block.height;
                self.place(block, page.margins[3], y);
                y += height;
            }
        }
        for (_, band, scope) in self.active.clone() {
            let block = self.build(band, width, scope)?;
            if !block.parts.is_empty() { return Err(t!("{}: matris içeren grup başlığı yinelenemez", "{}: a group header with a matrix cannot be repeated", band.name)); }
            let height = block.height;
            self.place(block, page.margins[3], y);
            y += height;
        }
        Ok(y)
    }

    fn bottom(&self, page: &Page) -> f64 {
        let footers: f64 = page.bands.iter().filter(|b| matches!(b.kind, BandKind::ColumnFooter | BandKind::PageFooter)).map(|b| b.height).sum();
        page.size[1] - page.margins[2] - footers
    }

    fn finish(&mut self, page: &'a Page, width: f64) -> Result<(), String> {
        let mut y = self.bottom(page);
        let scope = Scope::Rows(std::mem::take(&mut self.printed));
        for kind in [BandKind::ColumnFooter, BandKind::PageFooter] {
            for band in page.bands.iter().filter(|b| b.kind == kind) {
                let block = self.build(band, width, scope.clone())?;
                self.place(block, page.margins[3], y);
                y += band.height;
            }
        }
        Ok(())
    }

    fn warn(&mut self, w: String) { if !self.warnings.contains(&w) { self.warnings.push(w); } }

    fn place(&mut self, block: Block<'a>, dx: f64, dy: f64) {
        let sheet = self.sheets.last_mut().unwrap();
        for mut op in block.ops {
            let shift = |r: &mut Box4| { r[0] += dx; r[1] += dy; };
            match &mut op {
                Op::Text { x, baseline, clip, .. } => { *x += dx; *baseline += dy; if let Some(c) = clip { shift(c) } }
                Op::Line { from, to, .. } => for p in [from, to] { p[0] += dx; p[1] += dy; },
                Op::Image { rect, clip, .. } => { shift(rect); if let Some(c) = clip { shift(c) } }
                Op::Bars { rects, .. } => rects.iter_mut().for_each(shift),
                Op::Shape { rect, .. } => shift(rect),
            }
            sheet.ops.push(op);
        }
    }

    fn band(&mut self, band: &'a Band, width: f64) -> Result<Block<'a>, String> {
        if !self.visible(&band.visible).map_err(|m| format!("{}: {m}", band.name))? { return Ok(Block { ops: vec![], height: 0.0, parts: vec![] }); }
        // Büyüyen veya küçülen nesnenin altındakiler onunla birlikte kayar.
        let mut changes: Vec<(f64, f64)> = vec![];
        let mut order: Vec<(usize, &'a Element)> = band.elements.iter().enumerate().collect();
        let rect_of = |e: &Element| match e { Element::Text(t) => t.rect, Element::Image(i) => i.rect, Element::Shape(s) => s.rect, Element::Barcode(b) => b.rect, Element::Table(t) => t.rect, Element::Matrix(m) => m.rect };
        order.sort_by(|a, b| rect_of(a.1)[1].total_cmp(&rect_of(b.1)[1]));
        let mut drawn: Vec<(usize, Vec<Op>)> = vec![];
        let mut content: f64 = 0.0;
        // Matrisin altındaki nesneler ondan sonra basılır. `base`: son matrisin tasarımdaki alt kenarı.
        let (mut parts, mut base) = (vec![], 0.0);
        let allowed = match band.kind { BandKind::Data => band.source.is_none(), BandKind::ReportTitle | BandKind::GroupHeader | BandKind::GroupFooter | BandKind::ReportSummary => true, _ => false };
        let collect = |drawn: &mut Vec<(usize, Vec<Op>)>| { drawn.sort_by_key(|d| d.0); std::mem::take(drawn).into_iter().flat_map(|d| d.1).collect::<Vec<Op>>() };
        for (i, e) in order {
            let (name, visible) = match e {
                Element::Text(t) => (&t.name, &t.visible), Element::Image(p) => (&p.name, &p.visible),
                Element::Shape(s) => (&s.name, &s.visible), Element::Barcode(b) => (&b.name, &b.visible),
                Element::Table(t) => (&t.name, &t.visible), Element::Matrix(m) => (&m.name, &m.visible),
            };
            if !self.visible(visible).map_err(|m| format!("{name}: {m}"))? { continue; }
            let mut rect = rect_of(e);
            if let Element::Matrix(m) = e {
                if !allowed { return Err(t!("{name}: matris yalnızca kaynağı olmayan veri bandında, grup bantlarında, rapor başlığında ve özetinde basılabilir", "{name}: a matrix can only be in a data band without a source, in group bands, or in the report title or summary")); }
                let grid = self.matrix(m).map_err(|e| format!("{name}: {e}"))?;
                parts.push(Part::Fixed { ops: collect(&mut drawn), height: (rect[1] - base).max(0.0), ink: 0.0 });
                parts.push(Part::Grid { grid, x: rect[0] });
                (base, content) = (rect[1] + rect[3], 0.0);
                changes.clear();
                continue;
            }
            rect[1] -= base;
            let original = rect;
            rect[1] += changes.iter().filter(|(bottom, _)| *bottom <= original[1] + EPS).map(|c| c.1).fold(0.0, |a: f64, b| if b.abs() > a.abs() { b } else { a });
            let mut ops = vec![];
            match e {
                Element::Text(t) => self.text(t, &mut rect, &mut ops).map_err(|m| format!("{}: {m}", t.name))?,
                Element::Image(p) => self.image(p, &mut rect, &mut ops).map_err(|m| format!("{}: {m}", p.name))?,
                Element::Barcode(b) => self.barcode(b, &mut rect, &mut ops).map_err(|m| format!("{}: {m}", b.name))?,
                Element::Table(t) => self.table(t, &mut rect, &mut ops).map_err(|m| format!("{}: {m}", t.name))?,
                Element::Matrix(_) => unreachable!(),
                Element::Shape(s) => ops.push(Op::Shape { kind: s.shape, rect, width: s.stroke.width, color: color(&s.stroke.color)? }),
            }
            let moved = rect[1] + rect[3] - original[1] - original[3];
            if moved.abs() > EPS { changes.push((original[1] + original[3], moved)); }
            content = content.max(rect[1] + rect[3]);
            drawn.push((i, ops));
        }
        let mut ops = collect(&mut drawn); // çizim sırası dosyadaki sıradır
        if !parts.is_empty() {
            parts.push(Part::Fixed { ops, height: content.max(if band.can_shrink { 0.0 } else { band.height - base }), ink: content });
            return Ok(Block { ops: vec![], height: 0.0, parts });
        }
        let height = if band.can_grow && content > band.height || band.can_shrink && content < band.height { content } else { band.height };
        if let Some(f) = &band.fill { ops.insert(0, Op::Bars { rects: vec![[0.0, 0.0, width, height]], color: color(f)? }); }
        if let Some(b) = &band.border { border(b, [0.0, 0.0, width, height], &mut ops)?; }
        Ok(Block { ops, height, parts })
    }

    fn visible(&self, test: &Option<String>) -> Result<bool, String> { test.as_ref().map_or(Ok(true), |t| self.data.test(t)) }

    fn text(&mut self, t: &'a Text, rect: &mut Box4, ops: &mut Vec<Op>) -> Result<(), String> {
        let Some(look) = self.rule(Look::of_text(t, &self.report.defaults.text.font), &t.conditions)? else { return Ok(()) };
        let text = self.data.fill(&t.text, t.format.as_deref(), t.numbers.as_ref().unwrap_or(&self.report.numbers))?;
        self.draw(&text, look, rect, ops)
    }

    /// İlk doğru koşulun görünümünü uygular; koşul gizliyorsa None.
    pub fn rule(&self, look: Look<'a>, conditions: &'a [Condition]) -> Result<Option<Look<'a>>, String> {
        for c in conditions {
            if !self.data.test(&c.test)? { continue; }
            if c.hide { return Ok(None); }
            return Ok(Some(Look { font: c.font.as_ref().unwrap_or(look.font), color: c.color.as_deref().or(look.color), fill: c.fill.as_deref().or(look.fill), ..look }));
        }
        Ok(Some(look))
    }

    /// Metnin istediği genişlik ve yükseklik, boşluklar dahil. `width` verilirse satırlara bölünür.
    pub fn measure(&mut self, text: &str, look: &Look, width: Option<f64>) -> Result<(f64, f64), String> {
        let defaults = &self.report.defaults.text;
        let id = self.fonts.get(look.font, &mut self.warnings)?;
        self.fonts.list[id].learn(text);
        let loaded = &self.fonts.list[id];
        let em = look.font.size / PT;
        let side = defaults.padding[1] + defaults.padding[3] + 2.0 * defaults.inset * em;
        let lines = loaded.lines(text, width.map(|w| (w - side + EPS) / em));
        Ok((lines.iter().map(|l| loaded.width(&l.0) * em).fold(0.0, f64::max) + side + 2.0 * EPS, lines.len() as f64 * loaded.line * em + defaults.padding[0] + defaults.padding[2]))
    }

    pub fn draw(&mut self, text: &str, t: Look<'a>, rect: &mut Box4, ops: &mut Vec<Op>) -> Result<(), String> {
        let defaults = &self.report.defaults.text;
        let font = t.font;
        let [top, right, bottom, left] = defaults.padding;
        let id = self.fonts.get(font, &mut self.warnings)?;
        let missing = self.fonts.list[id].learn(text);
        if !missing.is_empty() { self.warn(t!("{}: '{}' yazı tipinde bulunmayan karakter: {}", "{}: characters missing from font '{}': {}", t.name, font.family, missing.iter().collect::<String>())); }
        let loaded = &self.fonts.list[id];
        let em = font.size / PT; // 1 em, mm
        let (left, right) = (left + defaults.inset * em, right + defaults.inset * em);
        let inner = rect[2] - left - right;
        let lines = loaded.lines(text, t.wrap.then_some((inner + EPS) / em));
        let step = loaded.line * em;
        let needed = if text.is_empty() { 0.0 } else { step * lines.len() as f64 };
        let full = needed + top + bottom;
        if t.grow && full > rect[3] || t.shrink && full < rect[3] { rect[3] = full; }

        let free = rect[3] - top - bottom - needed;
        let widest = lines.iter().map(|l| loaded.width(&l.0) * em).fold(0.0, f64::max);
        let over = free < -EPS || widest > inner + 2.0 * EPS;
        // Sondaki boş satırlar ve harflerin üstündeki/altındaki boşluk görünmez; taşma sayılmaz.
        let visible = lines.iter().rposition(|l| !l.0.is_empty()).map_or(0, |i| i + 1);
        let ink = if visible == 0 { 0.0 } else { step * (visible - 1) as f64 + 0.94 * em };
        let lost = ink > rect[3] - top - bottom + 0.3 || widest > inner + 2.0 * EPS;
        let y = rect[1] + top + match t.valign { Valign::Top => 0.0, Valign::Middle => free / 2.0, Valign::Bottom => free };
        if let Some(f) = t.fill { ops.push(Op::Bars { rects: vec![*rect], color: color(f)? }); }
        let fill = t.color.map_or(Ok([0.0; 3]), color)?;
        let clip = over.then_some(*rect);
        let ascent = loaded.ascent * em;
        for (i, (line, last)) in lines.iter().enumerate() {
            if line.is_empty() { continue; }
            let w = loaded.width(line) * em;
            let baseline = y + step * i as f64 + ascent;
            let x = rect[0] + left + match t.align { Align::Center => (inner - w) / 2.0, Align::Right => inner - w, _ => 0.0 };
            let mut draw = |x: f64, text: &str| ops.push(Op::Text { font: id, size: font.size, x, baseline, text: text.into(), color: fill, clip });
            let gaps = line.matches(' ').count();
            let mut end = x + w;
            if t.align == Align::Justify && !last && gaps > 0 {
                let space = loaded.width(" ") * em + (inner - w) / gaps as f64;
                let mut cx = x;
                for word in line.split(' ') {
                    if !word.is_empty() { draw(cx, word); }
                    cx += loaded.width(word) * em + space;
                }
                end = x + inner;
            } else { draw(x, line); }
            for (on, dy) in [(font.underline, 0.1), (font.strikeout, -0.3)] {
                if on { ops.push(Op::Line { from: [x, baseline + dy * em], to: [end, baseline + dy * em], width: 0.06 * em, color: fill }); }
            }
        }
        if let Some(b) = t.border { border(b, *rect, ops)?; }
        if lost { self.warn(t!("{}: metin kutuya sığmadı, taşan kısmı kesildi", "{}: the text did not fit its box and was cut off", t.name)); }
        Ok(())
    }

    fn barcode(&mut self, b: &Barcode, rect: &mut Box4, ops: &mut Vec<Op>) -> Result<(), String> {
        let value = self.data.fill(&b.text, None, &self.report.numbers)?;
        if !value.is_empty() {
            let (symbol, label) = barcode::encode(b.kind, &value, b.ecc)?;
            let fill = b.color.as_deref().map_or(Ok([0.0; 3]), color)?;
            let font = b.font.as_ref().unwrap_or(&self.report.defaults.text.font);
            let id = self.fonts.get(font, &mut self.warnings)?;
            let missing = self.fonts.list[id].learn(&label);
            if !missing.is_empty() && b.show_text { self.warn(t!("{}: '{}' yazı tipinde bulunmayan karakter: {}", "{}: characters missing from font '{}': {}", b.name, font.family, missing.iter().collect::<String>())); }
            let loaded = &self.fonts.list[id];
            let em = font.size / PT;
            let text_height = if b.show_text { loaded.line * em } else { 0.0 };
            let [x, y, w, h] = *rect;
            let mut rects = vec![];
            let (center, text_y);
            match symbol {
                Symbol::Matrix(rows) => {
                    const QUIET: usize = 4; // standardın istediği boşluk
                    let n = rows.len() + 2 * QUIET;
                    let m = b.module.unwrap_or(w.min(h - text_height) / n as f64);
                    for (r, row) in rows.iter().enumerate() {
                        for (start, len) in runs(row) { rects.push([x + (QUIET + start) as f64 * m, y + (QUIET + r) as f64 * m, len as f64 * m, m]); }
                    }
                    let side = m * n as f64;
                    (center, text_y) = (x + side / 2.0, y + side);
                    rect[3] = h.max(side + text_height);
                    if m <= 0.0 { return Err(t!("kutu barkod için çok küçük", "the box is too small for the barcode")); }
                }
                Symbol::Linear(bars) => {
                    let ean13 = b.kind == BarcodeKind::Ean13 && b.show_text;
                    let guarded = b.show_text && matches!(b.kind, BarcodeKind::Ean13 | BarcodeKind::Ean8);
                    let offset = if ean13 { 8 } else { 0 }; // ilk rakam çizgilerin soluna yazılır
                    let m = b.module.unwrap_or(w / (offset + bars.len()) as f64);
                    let (left, height) = (x + offset as f64 * m, h - text_height);
                    if height <= 0.0 { return Err(t!("kutu barkod için çok küçük", "the box is too small for the barcode")); }
                    let middle = bars.len() / 2;
                    for (start, len) in runs(&bars) {
                        let guard = guarded && (start < 3 || start + 3 >= bars.len() || start.abs_diff(middle) <= 2);
                        rects.push([left + start as f64 * m, y, len as f64 * m, height + if guard { text_height / 2.0 } else { 0.0 }]);
                    }
                    (center, text_y) = (left + bars.len() as f64 * m / 2.0, y + height);
                    if guarded {
                        let quarter = bars.len() as f64 * m / 4.0;
                        let (head, rest) = label.split_at(if ean13 { 1 } else { 0 });
                        let (a, z) = rest.split_at(rest.len() / 2);
                        for (t, cx) in [(head, x + 3.0 * m), (a, center - quarter), (z, center + quarter)] {
                            if !t.is_empty() { ops.push(Op::Text { font: id, size: font.size, x: cx - loaded.width(t) * em / 2.0, baseline: text_y + loaded.ascent * em, text: t.into(), color: fill, clip: None }); }
                        }
                    }
                }
            }
            if b.show_text && !matches!(b.kind, BarcodeKind::Ean13 | BarcodeKind::Ean8) {
                ops.push(Op::Text { font: id, size: font.size, x: center - loaded.width(&label) * em / 2.0, baseline: text_y + loaded.ascent * em, text: label, color: fill, clip: None });
            }
            ops.push(Op::Bars { rects, color: fill });
        }
        if let Some(line) = &b.border { border(line, *rect, ops)?; }
        Ok(())
    }

    fn image(&mut self, p: &Image, rect: &mut Box4, ops: &mut Vec<Op>) -> Result<(), String> {
        let encoded = match (&p.field, &p.asset) {
            (Some(f), _) => {
                let (v, _) = self.data.value(f)?;
                if v.is_null() { "" } else { v.as_str().ok_or_else(|| t!("{f}: resim base64 metni olmalı", "{f}: an image must be base64 text"))? }
            }
            (None, Some(a)) => &self.report.assets.get(a).ok_or_else(|| t!("'{a}' resmi dosyada yok", "image '{a}' is not in the file"))?.data,
            (None, None) => "",
        };
        if !encoded.is_empty() {
            let bytes = STANDARD.decode(encoded).map_err(|_| t!("resim verisi geçerli base64 değil", "the image data is not valid base64"))?;
            let id = self.pictures.add(bytes)?;
            let Picture { width, height, .. } = self.pictures.list[id];
            let (iw, ih) = (width as f64 * PX, height as f64 * PX);
            let (w, h) = match p.fit {
                Fit::Fill => (rect[2], rect[3]),
                Fit::Contain => { let s = (rect[2] / iw).min(rect[3] / ih); (iw * s, ih * s) }
                Fit::Auto => {
                    let s = (p.max_width.unwrap_or(f64::MAX) / iw).min(p.max_height.unwrap_or(f64::MAX) / ih).min(1.0);
                    (iw * s, ih * s)
                }
                Fit::None | Fit::Center => (iw, ih),
            };
            let align = p.align.as_deref().unwrap_or(if matches!(p.fit, Fit::Contain | Fit::Center) { "center-center" } else { "top-left" });
            let (v, hz) = align.split_once('-').ok_or_else(|| t!("geçersiz hizalama: {align}", "invalid alignment: {align}"))?;
            let part = |s: &str| match s { "top" | "left" => Ok(0.0), "center" => Ok(0.5), "bottom" | "right" => Ok(1.0), _ => Err(t!("geçersiz hizalama: {align}", "invalid alignment: {align}")) };
            let at = [rect[0] + (rect[2] - w) * part(hz)?, rect[1] + (rect[3] - h) * part(v)?, w, h];
            if p.fit == Fit::Auto { rect[3] = rect[3].max(at[1] + h - rect[1]); }
            let over = matches!(p.fit, Fit::None | Fit::Center) && (w > rect[2] || h > rect[3]);
            ops.push(Op::Image { picture: id, rect: at, clip: over.then_some(*rect) });
        }
        if let Some(b) = &p.border { border(b, *rect, ops)?; }
        Ok(())
    }
}

fn border(b: &Border, [x, y, w, h]: Box4, ops: &mut Vec<Op>) -> Result<(), String> {
    let color = color(&b.color)?;
    for s in &b.sides {
        let (from, to) = match s {
            Side::Top => ([x, y], [x + w, y]),
            Side::Right => ([x + w, y], [x + w, y + h]),
            Side::Bottom => ([x, y + h], [x + w, y + h]),
            Side::Left => ([x, y], [x, y + h]),
        };
        ops.push(Op::Line { from, to, width: b.width, color });
    }
    Ok(())
}

fn color(s: &str) -> Result<Rgb, String> {
    let bad = || t!("geçersiz renk: {s}", "invalid color: {s}");
    let hex = s.strip_prefix('#').filter(|h| h.len() == 6 && h.is_ascii()).ok_or_else(bad)?;
    let n = u32::from_str_radix(hex, 16).map_err(|_| bad())?;
    Ok([(n >> 16) as f32 / 255.0, (n >> 8 & 255) as f32 / 255.0, (n & 255) as f32 / 255.0])
}

/// Yan yana dolu birimler: (başlangıç, uzunluk)
fn runs(row: &[bool]) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = vec![];
    for (i, on) in row.iter().enumerate() {
        if !on { continue; }
        match out.last_mut() { Some((s, n)) if *s + *n == i => *n += 1, _ => out.push((i, 1)) }
    }
    out
}
