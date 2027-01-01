// SPDX-License-Identifier: MPL-2.0
//! Tablo ve matris. İkisi de önce metinleri hazır bir ızgaraya çevrilir, sonra çizilir.
use crate::{data::Scope, lang::t, layout::{Layout, Look, Op}, model::*};
use std::{ops::Range, rc::Rc};

const MAX_CELLS: usize = 500_000;

pub struct GridCell<'a> { pub row: usize, pub col: usize, pub row_span: usize, pub col_span: usize, pub text: String, pub look: Look<'a> }

/// İlk `head` satır her sayfada, ilk `lead` sütun her parçada yinelenir.
pub struct Grid<'a> { pub lead: usize, pub head: usize, pub cols: Vec<f64>, pub rows: Vec<f64>, pub cells: Vec<GridCell<'a>> }

struct Leaf { rows: Vec<usize>, total: bool }
/// Başlık hücresi: `start`'tan başlayıp `len` yaprağı ve `depth` düzeyi kaplar.
struct Head { level: usize, depth: usize, start: usize, len: usize, text: String, total: bool }

impl<'a> Grid<'a> {
    pub fn head_height(&self) -> f64 { self.rows[..self.head].iter().sum() }

    /// Genişliğe sığan sütun parçaları.
    pub fn chunks(&self, width: f64) -> Vec<Range<usize>> {
        let lead: f64 = self.cols[..self.lead].iter().sum();
        let (mut out, mut start, mut used) = (vec![], self.lead, lead);
        for (c, w) in self.cols.iter().enumerate().skip(self.lead) {
            if c > start && used + w > width + 0.05 { out.push(start..c); start = c; used = lead; }
            used += w;
        }
        out.push(start..self.cols.len());
        out
    }

    /// Seçilen sütun ve satırları (`rows`, başlıktan sonraki satırlar) başlıkla birlikte çizer; yüksekliği döndürür.
    pub fn draw(&self, layout: &mut Layout<'a>, cols: &Range<usize>, rows: Range<usize>, x: f64, y: f64, ops: &mut Vec<Op>) -> Result<f64, String> {
        let pick = |fixed: usize, range: Range<usize>, sizes: &[f64]| {
            let mut at = 0.0;
            (0..fixed).chain(range).map(|i| { let p = at; at += sizes[i]; (i, p, sizes[i]) }).collect::<Vec<_>>()
        };
        let (xs, ys) = (pick(self.lead, cols.clone(), &self.cols), pick(self.head, rows.start + self.head..rows.end + self.head, &self.rows));
        // Sayfa veya parça sınırında bölünen birleşik hücre, görünen kısmıyla yeniden çizilir.
        let cut = |list: &[(usize, f64, f64)], start: usize, span: usize| {
            let mut hit = list.iter().filter(|(i, ..)| (start..start + span).contains(i));
            let first = *hit.next()?;
            let last = hit.next_back().copied().unwrap_or(first);
            Some((first.1, last.1 + last.2 - first.1))
        };
        for c in &self.cells {
            let (Some((left, w)), Some((top, h))) = (cut(&xs, c.col, c.col_span), cut(&ys, c.row, c.row_span)) else { continue };
            layout.draw(&c.text, Look { grow: false, shrink: false, ..c.look }, &mut [x + left, y + top, w, h], ops)?;
        }
        Ok(ys.last().map_or(0.0, |l| l.1 + l.2))
    }

    /// Genişliği verilmeyen sütunları içeriğe göre, satırları sığmayan metne göre büyütür.
    fn fit(&mut self, layout: &mut Layout<'a>, auto: &[bool], grow: impl Fn(usize) -> bool) -> Result<(), String> {
        for c in self.cells.iter().filter(|c| c.col_span == 1 && auto[c.col]) {
            let w = layout.measure(&c.text, &c.look, None)?.0;
            self.cols[c.col] = self.cols[c.col].max((w + 1.0).min(80.0));
        }
        for c in self.cells.iter().filter(|c| c.row_span == 1 && !c.text.is_empty() && grow(c.row)) {
            let w = self.cols[c.col..c.col + c.col_span].iter().sum();
            let h = layout.measure(&c.text, &c.look, Some(w))?.1;
            self.rows[c.row] = self.rows[c.row].max(h);
        }
        Ok(())
    }
}

impl<'a> Layout<'a> {
    pub fn table(&mut self, table: &'a Table, rect: &mut Box4, ops: &mut Vec<Op>) -> Result<(), String> {
        let n = table.columns.len();
        let mut covered = vec![vec![false; n]; table.rows.len()];
        let mut cells = vec![];
        for (r, row) in table.rows.iter().enumerate() {
            if row.cells.len() != n { return Err(t!("{}. satırda {} hücre var, {n} olmalı", "row {} has {} cells, it needs {n}", r + 1, row.cells.len())); }
            for (c, cell) in row.cells.iter().enumerate() {
                if covered[r][c] { continue; }
                let (col_span, row_span) = (cell.col_span.clamp(1, n - c), cell.row_span.clamp(1, table.rows.len() - r));
                for line in &mut covered[r..r + row_span] { line[c..c + col_span].fill(true); }
                let Some(look) = self.rule(Look::of_cell(&table.name, cell, &self.report.defaults.text.font), &cell.conditions)? else { continue };
                let text = self.data.fill(&cell.text, cell.format.as_deref(), cell.numbers.as_ref().unwrap_or(&self.report.numbers))?;
                cells.push(GridCell { row: r, col: c, row_span, col_span, text, look });
            }
        }
        let mut grid = Grid { lead: 0, head: 0, cols: table.columns.clone(), rows: table.rows.iter().map(|r| r.height).collect(), cells };
        grid.fit(self, &vec![false; n], |r| table.rows[r].can_grow)?;
        rect[2] = grid.cols.iter().sum();
        rect[3] = grid.draw(self, &(0..n), 0..table.rows.len(), rect[0], rect[1], ops)?;
        Ok(())
    }

    pub fn matrix(&mut self, m: &'a Matrix) -> Result<Grid<'a>, String> {
        if m.values.is_empty() || m.rows.is_empty() { return Err(t!("matriste en az bir satır alanı ve bir değer olmalı", "a matrix needs at least one row field and one value")); }
        let all = self.data.scope_rows(&m.source)?;
        let (scope, row) = (self.data.scope.clone(), self.data.row);
        let current = self.data.current.get(&m.source).copied();
        let grid = self.matrix_grid(m, &all);
        self.data.scope = scope;
        self.data.row = row;
        match current { Some(c) => self.data.current.insert(m.source.clone(), c), None => self.data.current.remove(&m.source) };
        grid
    }

    fn matrix_grid(&mut self, m: &'a Matrix, all: &[usize]) -> Result<Grid<'a>, String> {
        let (mut rows, mut row_heads, mut cols, mut col_heads) = (vec![], vec![], vec![], vec![]);
        self.axis(m, &m.rows, 0, all, &mut rows, &mut row_heads)?;
        self.axis(m, &m.columns, 0, all, &mut cols, &mut col_heads)?;
        if all.is_empty() { rows.clear(); }
        let (lead, per) = (m.rows.len(), m.values.len());
        let titles = per > 1 || m.values.iter().any(|v| v.title.is_some());
        let head = (m.columns.len() + titles as usize).max(m.rows.iter().any(|r| r.title.is_some()) as usize);
        if rows.len().saturating_mul(cols.len() * per) > MAX_CELLS { return Err(t!("matris çok büyük: {} satır, {} sütun", "the matrix is too large: {} rows, {} columns", rows.len(), cols.len() * per)); }

        let base = &self.report.defaults.text.font;
        let (header, cell) = (Look::of_style(&m.name, &m.header, None, base), Look::of_style(&m.name, &m.cell, None, base));
        let (total_header, total) = (Look::of_style(&m.name, &m.total, Some(&m.header), base), Look::of_style(&m.name, &m.total, Some(&m.cell), base));
        // Toplamın sayı hizalaması başlığına uygulanmaz.
        let total_header = Look { align: header.align, valign: header.valign, ..total_header };
        let mut cells = vec![];
        if head > 0 {
            for (c, r) in m.rows.iter().enumerate() { cells.push(GridCell { row: 0, col: c, row_span: head, col_span: 1, text: r.title.clone().unwrap_or_default(), look: header }); }
        }
        for h in col_heads { cells.push(GridCell { row: h.level, col: lead + h.start * per, row_span: h.depth, col_span: h.len * per, text: h.text, look: if h.total { total_header } else { header } }); }
        if titles {
            for (i, leaf) in cols.iter().enumerate() {
                for (k, v) in m.values.iter().enumerate() {
                    cells.push(GridCell { row: head - 1, col: lead + i * per + k, row_span: 1, col_span: 1, text: v.title.clone().unwrap_or_default(), look: if leaf.total { total_header } else { header } });
                }
            }
        }
        for h in row_heads { cells.push(GridCell { row: head + h.start, col: h.level, row_span: h.len, col_span: h.depth, text: h.text, look: if h.total { total_header } else { header } }); }

        // Her veri satırının girdiği sütunlar: kendi sütunu ve toplamlar.
        let mut member = vec![vec![]; all.iter().max().map_or(0, |m| m + 1)];
        for (c, leaf) in cols.iter().enumerate() { for r in &leaf.rows { member[*r].push(c); } }
        for (r, leaf) in rows.iter().enumerate() {
            let mut buckets = vec![vec![]; cols.len()];
            for i in &leaf.rows { for c in &member[*i] { buckets[*c].push(*i); } }
            for (c, bucket) in buckets.into_iter().enumerate() {
                let look = if leaf.total || cols[c].total { total } else { cell };
                let empty = bucket.is_empty();
                if let Some(first) = bucket.first() { self.data.current.insert(m.source.clone(), *first); }
                self.data.scope = Scope::Set(m.source.clone(), Rc::from(bucket));
                self.data.row = None;
                for (k, v) in m.values.iter().enumerate() {
                    let (mut text, mut look) = (String::new(), Some(look));
                    if !empty {
                        look = self.rule(look.unwrap(), &v.conditions)?;
                        if look.is_some() { text = self.data.fill(&v.text, v.format.as_deref(), v.numbers.as_ref().unwrap_or(&self.report.numbers))?; }
                    }
                    cells.push(GridCell { row: head + r, col: lead + c * per + k, row_span: 1, col_span: 1, text, look: look.unwrap_or(cell) });
                }
            }
        }

        let widths: Vec<Option<f64>> = m.rows.iter().map(|r| r.width).chain(cols.iter().flat_map(|_| m.values.iter().map(|v| v.width))).collect();
        let auto: Vec<bool> = widths.iter().map(Option::is_none).collect();
        let heights = (0..head + rows.len()).map(|r| if r < head { m.header_height.unwrap_or(m.row_height) } else { m.row_height }).collect();
        let mut grid = Grid { lead, head, cols: widths.iter().map(|w| w.unwrap_or(8.0)).collect(), rows: heights, cells };
        grid.fit(self, &auto, |_| true)?;
        Ok(grid)
    }

    /// Bir yönün başlıklarını ve yapraklarını çıkarır; toplamı olan her düzeyin sonuna toplam ekler.
    fn axis(&mut self, m: &'a Matrix, levels: &'a [Axis], level: usize, rows: &[usize], leaves: &mut Vec<Leaf>, heads: &mut Vec<Head>) -> Result<(), String> {
        let Some(axis) = levels.get(level) else { leaves.push(Leaf { rows: rows.to_vec(), total: false }); return Ok(()) };
        let numbers = &self.report.numbers;
        for (mut text, part) in self.data.divide(&m.source, &axis.by, rows, axis.order, axis.format.as_deref(), numbers)? {
            if let Some(template) = &axis.text {
                self.data.current.insert(m.source.clone(), part[0]);
                self.data.scope = Scope::Set(m.source.clone(), Rc::from(part.as_slice()));
                text = self.data.fill(template, axis.format.as_deref(), numbers)?;
            }
            let (start, at) = (leaves.len(), heads.len());
            self.axis(m, levels, level + 1, &part, leaves, heads)?;
            heads.insert(at, Head { level, depth: 1, start, len: leaves.len() - start, text, total: false });
        }
        if let Some(label) = axis.total.as_ref().filter(|_| !rows.is_empty()) {
            heads.push(Head { level, depth: levels.len() - level, start: leaves.len(), len: 1, text: label.clone(), total: true });
            leaves.push(Leaf { rows: rows.to_vec(), total: true });
        }
        Ok(())
    }
}
