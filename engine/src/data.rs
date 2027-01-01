// SPDX-License-Identifier: MPL-2.0
//! Uygulamanın verdiği satırlar, alan okuma, metin şablonları ve tarih biçimleri.
use crate::{model::*, number};
use chrono::{DateTime, Datelike, NaiveDate, NaiveDateTime, Timelike};
use rust_decimal::Decimal;
use serde_json::{Map, Value};
use std::{borrow::Cow, cmp::Ordering, collections::HashMap, ops::Range};

pub type Rows = HashMap<String, Vec<Map<String, Value>>>;

/// `{sum(...)}` gibi toplamların kapsadığı satırlar.
#[derive(Clone, Default)]
pub enum Scope {
    #[default]
    None,
    All,
    Rows(HashMap<String, Range<usize>>),
}

pub struct Data<'a> {
    report: &'a Report,
    rows: Rows,
    pub current: HashMap<String, usize>,
    pub page: usize,
    pub total: usize,
    pub scope: Scope,
    /// (grup içindeki sıra, baştan sıra), 1'den başlar.
    pub row: Option<(usize, usize)>,
}

impl<'a> Data<'a> {
    pub fn new(report: &'a Report, rows: Rows) -> Self {
        Self { report, rows, current: HashMap::new(), page: 1, total: 0, scope: Scope::None, row: None }
    }

    pub fn count(&self, source: &str) -> Result<usize, String> {
        if !self.report.data.contains_key(source) { return Err(format!("raporda '{source}' veri kaynağı tanımlı değil")); }
        self.rows.get(source).map(Vec::len).ok_or_else(|| format!("'{source}' için veri verilmedi"))
    }

    fn split<'p>(&self, path: &'p str) -> Result<(&'p str, &'p str, &'a Field), String> {
        let (source, name) = path.split_once('.').ok_or_else(|| format!("geçersiz alan adı: {path}"))?;
        let field = self.report.data.get(source).and_then(|s| s.fields.get(name));
        Ok((source, name, field.ok_or_else(|| format!("raporda '{path}' alanı tanımlı değil"))?))
    }

    /// Kaynağın o anki satırındaki değer. Satır yoksa Null; satırda alan hiç yoksa hata.
    pub fn value(&self, path: &str) -> Result<(&Value, FieldKind), String> {
        let (source, _, _) = self.split(path)?;
        self.cell(path, self.current.get(source).copied().unwrap_or(0))
    }

    fn cell(&self, path: &str, index: usize) -> Result<(&Value, FieldKind), String> {
        let (source, name, field) = self.split(path)?;
        self.count(source)?;
        let Some(row) = self.rows[source].get(index) else { return Ok((&Value::Null, field.kind)) };
        let key = field.source.as_deref().unwrap_or(name);
        let value = row.get(key).ok_or_else(|| format!("'{source}' verisinin {}. satırında '{key}' alanı yok", index + 1))?;
        Ok((value, field.kind))
    }

    /// Satırın, bir öncekiyle aynı grupta olup olmadığı.
    pub fn same_group(&self, path: &str, a: usize, b: usize) -> Result<bool, String> {
        Ok(self.cell(path, a)?.0 == self.cell(path, b)?.0)
    }

    pub fn sort(&mut self, band: &Band) -> Result<(), String> {
        let Some(source) = &band.source else { return Ok(()) };
        let count = self.count(source)?;
        let keys = band.groups.iter().filter(|g| g.order != Order::None).map(|g| (&g.by, g.order == Order::Descending))
            .chain(band.sort.iter().map(|s| (&s.by, s.descending)));
        let mut columns = vec![];
        for (by, descending) in keys {
            let (s, name, field) = self.split(by)?;
            if s != source { return Err(format!("{}: sıralama veya grup alanı başka kaynaktan: {by}", band.name)); }
            for i in 0..count { self.cell(by, i)?; }
            columns.push((field.source.clone().unwrap_or_else(|| name.into()), descending));
        }
        self.rows.get_mut(source).unwrap().sort_by(|a, b| {
            columns.iter().map(|(key, desc)| {
                let o = compare(&a[key], &b[key]);
                if *desc { o.reverse() } else { o }
            }).find(|o| o.is_ne()).unwrap_or(Ordering::Equal)
        });
        Ok(())
    }

    /// `sum(Kaynak.Alan)`, `avg`, `min`, `max` veya `count(Kaynak)`.
    fn aggregate(&self, function: &str, arg: &str) -> Result<(Value, FieldKind), String> {
        let source = arg.split('.').next().unwrap();
        let count = self.count(source)?;
        let range = match &self.scope {
            Scope::All => 0..count,
            Scope::Rows(r) => r.get(source).cloned().unwrap_or(0..0),
            Scope::None => return Err("toplam yalnızca grup başlığı/altı, rapor başlığı/özeti ve alt bilgi bantlarında kullanılabilir".into()),
        };
        if function == "count" && arg == source { return Ok((range.len().into(), FieldKind::Integer)); }
        let mut values = vec![];
        let (_, _, field) = self.split(arg)?;
        for i in range { let (v, _) = self.cell(arg, i)?; if !v.is_null() { values.push(v); } }
        match function {
            "count" => return Ok((values.len().into(), FieldKind::Integer)),
            "min" | "max" => {
                let v = if function == "min" { values.into_iter().min_by(|a, b| compare(a, b)) } else { values.into_iter().max_by(|a, b| compare(a, b)) };
                return Ok((v.cloned().unwrap_or(Value::Null), field.kind));
            }
            "sum" | "avg" => {}
            _ => return Err(format!("bilinmeyen işlev: {function}")),
        }
        if !matches!(field.kind, FieldKind::Integer | FieldKind::Number) { return Err("toplanan alan sayı olmalı".into()); }
        let mut sum = Decimal::ZERO;
        for v in &values { sum = sum.checked_add(number::decimal(v)?).ok_or("toplam çok büyük")?; }
        if function == "avg" {
            if values.is_empty() { return Ok((Value::Null, FieldKind::Number)); }
            sum /= Decimal::from(values.len());
        }
        Ok((Value::String(sum.normalize().to_string()), FieldKind::Number))
    }

    fn resolve(&self, name: &str) -> Result<(Cow<'_, Value>, FieldKind), String> {
        let integer = |n: usize| Ok((Cow::Owned(n.into()), FieldKind::Integer));
        let row = || self.row.ok_or("satır numarası yalnızca veri basılırken kullanılabilir");
        match name {
            "page.number" => return integer(self.page),
            "page.total" => return integer(self.total),
            "row.number" => return integer(row()?.0),
            "row.index" => return integer(row()?.1),
            _ => {}
        }
        if let Some((function, arg)) = name.strip_suffix(')').and_then(|n| n.split_once('(')) {
            return self.aggregate(function, arg).map(|(v, k)| (Cow::Owned(v), k));
        }
        self.value(name).map(|(v, k)| (Cow::Borrowed(v), k))
    }

    /// `{Kaynak.Alan}` yerlerini doldurur; `{{` ve `}}` gerçek parantezdir.
    pub fn fill(&self, template: &str, format: Option<&str>, numbers: &Numbers) -> Result<String, String> {
        let mut out = String::new();
        let mut rest = template;
        while let Some(i) = rest.find(['{', '}']) {
            out.push_str(&rest[..i]);
            let c = &rest[i..i + 1];
            rest = &rest[i + 1..];
            if rest.starts_with(c) { out.push_str(c); rest = &rest[1..]; continue; }
            if c == "}" { return Err(format!("eşi olmayan '}}': {template}")); }
            let end = rest.find('}').ok_or_else(|| format!("kapanmayan '{{': {template}"))?;
            let name = &rest[..end];
            let shown = self.resolve(name).and_then(|(v, kind)| show(&v, kind, format, numbers));
            out.push_str(&shown.map_err(|e| format!("{{{name}}}: {e}"))?);
            rest = &rest[end + 1..];
        }
        out.push_str(rest);
        Ok(out)
    }
}

fn show(v: &Value, kind: FieldKind, format: Option<&str>, numbers: &Numbers) -> Result<String, String> {
    if v.is_null() { return Ok(String::new()); }
    if kind == FieldKind::Datetime {
        let s = v.as_str().ok_or("tarih ISO 8601 metni olmalı")?;
        return format_date(parse_date(s)?, format.unwrap_or("dd.MM.yyyy HH:mm:ss"));
    }
    if matches!(kind, FieldKind::Integer | FieldKind::Number) {
        let d = number::decimal(v)?;
        return match format { Some(f) => number::format(d, f, numbers), None => Ok(d.to_string().replace('.', &numbers.decimal)) };
    }
    match v {
        Value::String(s) => Ok(s.replace("\r\n", "\n")),
        Value::Number(n) => Ok(n.to_string().replace('.', &numbers.decimal)),
        Value::Bool(b) => Ok(b.to_string()),
        _ => Err("liste veya nesne metin olarak basılamaz".into()),
    }
}

fn parse_date(s: &str) -> Result<NaiveDateTime, String> {
    // Saat dilimi varsa bile yazılan yerel saat basılır.
    DateTime::parse_from_rfc3339(s).map(|d| d.naive_local())
        .or_else(|_| NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S%.f"))
        .or_else(|_| NaiveDate::parse_from_str(s, "%Y-%m-%d").map(|d| d.and_hms_opt(0, 0, 0).unwrap()))
        .map_err(|_| format!("tarih okunamadı: '{s}'"))
}

fn format_date(d: NaiveDateTime, pattern: &str) -> Result<String, String> {
    let chars: Vec<char> = pattern.chars().collect();
    let (mut out, mut i, mut found) = (String::new(), 0, false);
    while i < chars.len() {
        let c = chars[i];
        let n = chars[i..].iter().take_while(|x| **x == c).count();
        i += n;
        let number = match (c, n) {
            ('d', 1 | 2) => d.day(),
            ('M', 1 | 2) => d.month(),
            ('y', 4) => d.year() as u32,
            ('y', 2) => d.year() as u32 % 100,
            ('H', 1 | 2) => d.hour(),
            ('m', 1 | 2) => d.minute(),
            ('s', 1 | 2) => d.second(),
            _ if c.is_alphabetic() => return Err(format!("desteklenmeyen tarih biçimi: {pattern}")),
            _ => { out.extend(std::iter::repeat_n(c, n)); continue; }
        };
        found = true;
        out.push_str(&format!("{number:0n$}"));
    }
    if !found { return Err(format!("desteklenmeyen tarih biçimi: {pattern}")); }
    Ok(out)
}

fn compare(a: &Value, b: &Value) -> Ordering {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => match (x.as_i64(), y.as_i64()) {
            (Some(x), Some(y)) => x.cmp(&y),
            _ => x.as_f64().partial_cmp(&y.as_f64()).unwrap_or(Ordering::Equal),
        },
        (Value::String(x), Value::String(y)) => turkish(x).cmp(&turkish(y)),
        (Value::Bool(x), Value::Bool(y)) => x.cmp(y),
        _ => b.is_null().cmp(&a.is_null()), // boş değerler önce
    }
}

/// Türk alfabesine göre sıralama anahtarı.
fn turkish(s: &str) -> Vec<u32> {
    const ORDER: &str = "abcçdefgğhıijklmnoöpqrsştuüvwxyz";
    s.chars().flat_map(|c| match c { 'I' => vec!['ı'], 'İ' => vec!['i'], c => c.to_lowercase().collect() })
        .map(|c| ORDER.chars().position(|o| o == c).map_or(if c.is_alphabetic() { 1000 + c as u32 } else { c as u32 }, |p| 500 + p as u32))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        let d = parse_date("2026-06-07T09:05:00").unwrap();
        assert_eq!(format_date(d, "dd.MM.yyyy").unwrap(), "07.06.2026");
        assert_eq!(format_date(d, "HH:mm").unwrap(), "09:05");
        assert_eq!(format_date(d, "d/M/yy H").unwrap(), "7/6/26 9");
        assert!(format_date(d, "MMMM").is_err());
        assert!(parse_date("07.06.2026").is_err());
    }

    #[test]
    fn turkish_order() {
        let mut v = vec!["Zeynep", "Çağla", "Ceyda", "İpek", "Irmak", "Şule", "Selin", "Davut"];
        v.sort_by_key(|s| turkish(s));
        assert_eq!(v, ["Ceyda", "Çağla", "Davut", "Irmak", "İpek", "Selin", "Şule", "Zeynep"]);
    }
}
