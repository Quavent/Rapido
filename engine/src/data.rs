// SPDX-License-Identifier: MPL-2.0
//! Uygulamanın verdiği satırlar, alan okuma, metin şablonları ve tarih biçimleri.
use crate::lang::t;
use crate::{expr::{self, Expr, Op}, model::*, number};
use chrono::{DateTime, Datelike, NaiveDate, NaiveDateTime, Timelike};
use rust_decimal::{prelude::ToPrimitive, Decimal};
use serde_json::{Map, Value};
use std::{cell::RefCell, cmp::Ordering, collections::{hash_map::Entry, HashMap}, ops::Range, rc::Rc};

pub type Rows = HashMap<String, Vec<Map<String, Value>>>;

/// `{sum(...)}` gibi toplamların kapsadığı satırlar.
#[derive(Clone, Default)]
pub enum Scope {
    #[default]
    None,
    All,
    Rows(HashMap<String, Range<usize>>),
    /// Matris hücresi: seçilmiş satırlar.
    Set(String, Rc<[usize]>),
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
    pub now: Option<NaiveDateTime>,
    pub warnings: RefCell<Vec<String>>,
    parsed: RefCell<HashMap<String, Rc<Expr>>>,
}

/// Bir ifadenin sonucu.
#[derive(Clone, Debug)]
enum Val { Null, Number(Decimal), Text(String), Bool(bool), Date(NaiveDateTime) }

/// Hesaplanan satır; verilmezse kaynağın o anki satırı.
type At<'a> = Option<(&'a str, usize)>;

impl<'a> Data<'a> {
    pub fn new(report: &'a Report, rows: Rows) -> Self {
        Self { report, rows, current: HashMap::new(), page: 1, total: 0, scope: Scope::None, row: None, now: None, warnings: RefCell::default(), parsed: RefCell::default() }
    }

    pub fn count(&self, source: &str) -> Result<usize, String> {
        if !self.report.data.contains_key(source) { return Err(t!("raporda '{source}' veri kaynağı tanımlı değil", "the report has no data source '{source}'")); }
        self.rows.get(source).map(Vec::len).ok_or_else(|| t!("'{source}' için veri verilmedi", "no data was given for '{source}'"))
    }

    fn split<'p>(&self, path: &'p str) -> Result<(&'p str, &'p str, &'a Field), String> {
        let (source, name) = path.split_once('.').ok_or_else(|| t!("geçersiz alan adı: {path}", "invalid field name: {path}"))?;
        let field = self.report.data.get(source).and_then(|s| s.fields.get(name));
        Ok((source, name, field.ok_or_else(|| t!("raporda '{path}' alanı tanımlı değil", "the report has no field '{path}'"))?))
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
        let value = row.get(key).ok_or_else(|| t!("'{source}' verisinin {}. satırında '{key}' alanı yok", "row {} of '{source}' has no field '{key}'", index + 1))?;
        Ok((value, field.kind))
    }

    /// Satırın, bir öncekiyle aynı grupta olup olmadığı.
    pub fn same_group(&self, path: &str, a: usize, b: usize) -> Result<bool, String> {
        Ok(self.cell(path, a)?.0 == self.cell(path, b)?.0)
    }

    /// Matrisin kapsadığı satırlar: grup bandında o grup, diğerlerinde hepsi.
    pub fn scope_rows(&self, source: &str) -> Result<Vec<usize>, String> {
        let count = self.count(source)?;
        Ok(match &self.scope { Scope::Rows(r) => r.get(source).cloned().unwrap_or(0..count).collect(), Scope::Set(s, rows) if s == source => rows.to_vec(), _ => (0..count).collect() })
    }

    /// Satırları ifadenin değerine göre böler: (değerin metni, satırlar)
    pub fn divide(&self, source: &str, by: &str, rows: &[usize], order: Order, format: Option<&str>, numbers: &Numbers) -> Result<Vec<(String, Vec<usize>)>, String> {
        let wrap = |e: String| format!("{by}: {e}");
        let e = self.parse(by).map_err(wrap)?;
        let mut used = vec![];
        expr::sources(&e, &mut used);
        if used != [source] { return Err(t!("{by}: yalnızca '{source}' alanları kullanılmalı", "{by}: use fields of '{source}' only")); }
        let mut groups: Vec<(Val, Vec<usize>)> = vec![];
        let mut index: HashMap<String, usize> = HashMap::new();
        for i in rows {
            let v = self.eval(&e, Some((source, *i))).map_err(wrap)?;
            match index.entry(format!("{v:?}")) {
                Entry::Occupied(at) => groups[*at.get()].1.push(*i),
                Entry::Vacant(at) => { at.insert(groups.len()); groups.push((v, vec![*i])); }
            }
        }
        if order != Order::None { groups.sort_by(|a, b| { let o = rank(&a.0, &b.0); if order == Order::Descending { o.reverse() } else { o } }); }
        groups.into_iter().map(|(v, rows)| Ok((self.show(v, format, numbers).map_err(wrap)?, rows))).collect()
    }

    pub fn sort(&mut self, band: &Band) -> Result<(), String> {
        let Some(source) = &band.source else { return Ok(()) };
        let count = self.count(source)?;
        let keys = band.groups.iter().filter(|g| g.order != Order::None).map(|g| (&g.by, g.order == Order::Descending))
            .chain(band.sort.iter().map(|s| (&s.by, s.descending)));
        let mut columns = vec![];
        for (by, descending) in keys {
            let (s, name, field) = self.split(by)?;
            if s != source { return Err(t!("{}: sıralama veya grup alanı başka kaynaktan: {by}", "{}: sort or group field is from another source: {by}", band.name)); }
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

    fn field(&self, path: &str, at: At) -> Result<Val, String> {
        let source = self.split(path)?.0;
        let index = match at { Some((s, i)) if s == source => i, _ => self.current.get(source).copied().unwrap_or(0) };
        let (v, kind) = self.cell(path, index)?;
        Ok(match (kind, v) {
            (_, Value::Null) => Val::Null,
            (FieldKind::Integer | FieldKind::Number, v) => Val::Number(number::decimal(v)?),
            (FieldKind::Datetime, v) => Val::Date(parse_date(v.as_str().ok_or_else(|| t!("tarih ISO 8601 metni olmalı", "a date must be ISO 8601 text"))?)?),
            (_, Value::Bool(b)) => Val::Bool(*b),
            (_, Value::String(s)) => Val::Text(s.replace("\r\n", "\n")),
            (_, Value::Number(n)) => Val::Text(n.to_string()),
            _ => return Err(t!("liste veya nesne metin olarak basılamaz", "a list or object cannot be printed as text")),
        })
    }

    fn known(&self, path: &str) -> bool { self.split(path).is_ok() }

    /// Önce olduğu gibi alan adı aranır; böylece adında `-` geçen alanlar da çalışır.
    fn parse(&self, text: &str) -> Result<Rc<Expr>, String> {
        if let Some(e) = self.parsed.borrow().get(text) { return Ok(e.clone()); }
        let call = text.strip_suffix(')').and_then(|t| t.split_once('('))
            .filter(|(f, arg)| is_aggregate(f) && (self.known(arg) || self.report.data.contains_key(*arg)));
        let e = Rc::new(if self.known(text) { Expr::Name(text.into()) }
            else if let Some((f, arg)) = call { Expr::Call(f.into(), vec![Expr::Name(arg.into())]) }
            else { expr::parse(text)? });
        self.parsed.borrow_mut().insert(text.into(), e.clone());
        Ok(e)
    }

    /// Koşul; boş değer yanlış sayılır.
    pub fn test(&self, text: &str) -> Result<bool, String> {
        self.parse(text).and_then(|e| self.eval(&e, None)).and_then(truth).map_err(|e| t!("koşul {text}: {e}", "condition {text}: {e}"))
    }

    fn eval(&self, e: &Expr, at: At) -> Result<Val, String> {
        let integer = |n: usize| Ok(Val::Number(n.into()));
        let row = || self.row.ok_or_else(|| t!("satır numarası yalnızca veri basılırken kullanılabilir", "the row number is only available while printing data"));
        Ok(match e {
            Expr::Number(n) => Val::Number(*n),
            Expr::Text(s) => Val::Text(s.clone()),
            Expr::Bool(b) => Val::Bool(*b),
            Expr::Null => Val::Null,
            Expr::Name(n) => return match n.as_str() {
                "page.number" => integer(self.page),
                "page.total" => integer(self.total),
                "row.number" => integer(row()?.0),
                "row.index" => integer(row()?.1),
                _ => self.field(n, at),
            },
            Expr::Not(a) => Val::Bool(!truth(self.eval(a, at)?)?),
            Expr::Neg(a) => match self.eval(a, at)? { Val::Null => Val::Null, v => Val::Number(-num(v)?) },
            Expr::Binary(Op::And, a, b) => Val::Bool(truth(self.eval(a, at)?)? && truth(self.eval(b, at)?)?),
            Expr::Binary(Op::Or, a, b) => Val::Bool(truth(self.eval(a, at)?)? || truth(self.eval(b, at)?)?),
            Expr::Binary(op, a, b) => return self.binary(*op, self.eval(a, at)?, self.eval(b, at)?),
            Expr::Call(f, args) if is_aggregate(f) => {
                if at.is_some() { return Err(t!("toplam içinde toplam kullanılamaz", "a total cannot contain another total")); }
                let [arg] = args.as_slice() else { return Err(t!("{f} bir değer ister", "{f} needs one value")) };
                return self.aggregate(f, arg);
            }
            Expr::Call(f, args) => return self.call(f, args, at),
        })
    }

    fn binary(&self, op: Op, a: Val, b: Val) -> Result<Val, String> {
        let order = |a: &Val, b: &Val| match (a, b) {
            (Val::Number(x), Val::Number(y)) => Ok(x.cmp(y)),
            (Val::Date(x), Val::Date(y)) => Ok(x.cmp(y)),
            (Val::Text(x), Val::Text(y)) => Ok(if x == y { Ordering::Equal } else { turkish(x).cmp(&turkish(y)).then_with(|| x.cmp(y)) }),
            (Val::Bool(x), Val::Bool(y)) => Ok(x.cmp(y)),
            _ => Err(t!("{} ile {} karşılaştırılamaz", "cannot compare {} with {}", kind(a), kind(b))),
        };
        if matches!(op, Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge) {
            let (x, y) = (matches!(a, Val::Null), matches!(b, Val::Null));
            return Ok(Val::Bool(if x || y { match op { Op::Eq => x && y, Op::Ne => x != y, _ => false } } else {
                let o = order(&a, &b)?;
                match op { Op::Eq => o.is_eq(), Op::Ne => o.is_ne(), Op::Lt => o.is_lt(), Op::Le => o.is_le(), Op::Gt => o.is_gt(), _ => o.is_ge() }
            }));
        }
        if op == Op::Join || op == Op::Add && (matches!(a, Val::Text(_)) || matches!(b, Val::Text(_))) {
            return Ok(Val::Text(self.show(a, None, &self.report.numbers)? + &self.show(b, None, &self.report.numbers)?));
        }
        let big = || t!("sonuç çok büyük", "the result is too large");
        Ok(match (op, a, b) {
            (_, Val::Null, _) | (_, _, Val::Null) => Val::Null,
            (Op::Sub, Val::Date(x), Val::Date(y)) => Val::Number((Decimal::from((x - y).num_seconds()) / Decimal::from(86400)).normalize()),
            (Op::Add | Op::Sub, Val::Date(x), Val::Number(n)) => {
                let seconds = n.checked_mul(Decimal::from(86400)).and_then(|s| s.round().to_i64()).ok_or_else(big)?;
                let step = chrono::TimeDelta::try_seconds(if op == Op::Add { seconds } else { -seconds }).ok_or_else(big)?;
                Val::Date(x.checked_add_signed(step).ok_or_else(big)?)
            }
            (op, a, b) => {
                let (x, y) = (num(a)?, num(b)?);
                if matches!(op, Op::Div | Op::Rem) && y.is_zero() {
                    self.warnings.borrow_mut().push(t!("sıfıra bölme: sonuç boş bırakıldı", "division by zero: the result was left empty"));
                    return Ok(Val::Null);
                }
                Val::Number(match op { Op::Add => x.checked_add(y), Op::Sub => x.checked_sub(y), Op::Mul => x.checked_mul(y), Op::Div => x.checked_div(y), _ => x.checked_rem(y) }.ok_or_else(big)?.normalize())
            }
        })
    }

    fn call(&self, f: &str, args: &[Expr], at: At) -> Result<Val, String> {
        let arity = match f {
            "now" | "today" => 0..=0,
            "if" | "replace" => 3..=3,
            "mid" => 2..=3,
            "round" | "text" => 1..=2,
            "contains" | "starts" => 2..=2,
            "coalesce" => 1..=usize::MAX,
            "empty" | "abs" | "floor" | "ceil" | "upper" | "lower" | "trim" | "len" | "number" | "year" | "month" | "day" => 1..=1,
            _ => return Err(t!("bilinmeyen işlev: {f}", "unknown function: {f}")),
        };
        if !arity.contains(&args.len()) { return Err(t!("{f}: değer sayısı yanlış", "{f}: wrong number of values")); }
        let get = |i: usize| self.eval(&args[i], at);
        let text = |i: usize| get(i).and_then(|v| self.show(v, None, &self.report.numbers));
        // Yalnızca gereken seçenek hesaplanır; if(x = 0, 0, a / x) güvenlidir.
        match f {
            "if" => return get(if truth(get(0)?)? { 1 } else { 2 }),
            "coalesce" => { for i in 0..args.len() { let v = get(i)?; if !matches!(v, Val::Null) { return Ok(v); } } return Ok(Val::Null); }
            "now" | "today" => {
                let now = self.now.ok_or_else(|| t!("saat bilgisi verilmedi", "the current time was not given"))?;
                return Ok(Val::Date(if f == "now" { now } else { now.date().and_hms_opt(0, 0, 0).unwrap() }));
            }
            _ => {}
        }
        let first = get(0)?;
        if f == "empty" { return Ok(Val::Bool(match first { Val::Null => true, Val::Text(s) => s.trim().is_empty(), _ => false })); }
        if matches!(first, Val::Null) { return Ok(match f { "len" => Val::Number(Decimal::ZERO), "contains" | "starts" => Val::Bool(false), _ => Val::Null }); }
        let count = |i: usize| num(get(i)?)?.to_usize().ok_or_else(|| t!("{f}: 0 veya daha büyük tam sayı gerekli", "{f}: a whole number of 0 or more is needed"));
        Ok(match f {
            "abs" => Val::Number(num(first)?.abs()),
            "floor" => Val::Number(num(first)?.floor()),
            "ceil" => Val::Number(num(first)?.ceil()),
            "round" => {
                let digits = if args.len() == 2 { count(1)?.min(28) as u32 } else { 0 };
                Val::Number(num(first)?.round_dp_with_strategy(digits, rust_decimal::RoundingStrategy::MidpointAwayFromZero))
            }
            "number" => match first { Val::Text(s) => Val::Number(number::decimal(&Value::String(s.trim().into()))?), v => Val::Number(num(v)?) },
            "year" | "month" | "day" => {
                let Val::Date(d) = first else { return Err(t!("{f}: tarih bekleniyordu", "{f}: a date was expected")) };
                Val::Number(match f { "year" => Decimal::from(d.year()), "month" => d.month().into(), _ => d.day().into() })
            }
            "text" => {
                let pattern = if args.len() == 2 { Some(text(1)?) } else { None };
                Val::Text(self.show(first, pattern.as_deref(), &self.report.numbers)?)
            }
            _ => {
                let s = self.show(first, None, &self.report.numbers)?;
                match f {
                    "upper" => Val::Text(s.chars().flat_map(|c| if c == 'i' { vec!['İ'] } else { c.to_uppercase().collect() }).collect()),
                    "lower" => Val::Text(s.chars().flat_map(|c| match c { 'I' => vec!['ı'], 'İ' => vec!['i'], c => c.to_lowercase().collect() }).collect()),
                    "trim" => Val::Text(s.trim().into()),
                    "len" => Val::Number(s.chars().count().into()),
                    "contains" => Val::Bool(s.contains(&text(1)?)),
                    "starts" => Val::Bool(s.starts_with(&text(1)?)),
                    "replace" => { let from = text(1)?; Val::Text(if from.is_empty() { s } else { s.replace(&from, &text(2)?) }) }
                    _ => { // mid: ilk harf 1
                        let (start, len) = (count(1)?.max(1) - 1, if args.len() == 3 { count(2)? } else { usize::MAX });
                        Val::Text(s.chars().skip(start).take(len).collect())
                    }
                }
            }
        })
    }

    /// `sum(Kaynak.Alan)`, `avg`, `min`, `max`, `count(Kaynak)`; içinde hesap da olabilir: `sum(K.Fiyat * K.Adet)`.
    fn aggregate(&self, function: &str, arg: &Expr) -> Result<Val, String> {
        let whole = match arg { Expr::Name(n) if self.report.data.contains_key(n) => Some(n.as_str()), _ => None };
        let mut found = vec![];
        expr::sources(arg, &mut found);
        let source = match (whole, found.as_slice()) { (Some(s), _) => s, (None, [s]) => s, _ => return Err(t!("{function}: tek bir kaynağın alanları kullanılmalı", "{function}: use fields of a single source")) };
        let count = self.count(source)?;
        let rows: Vec<usize> = match &self.scope {
            Scope::All => (0..count).collect(),
            Scope::Rows(r) => r.get(source).cloned().unwrap_or(0..0).collect(),
            Scope::Set(s, rows) => if s == source { rows.to_vec() } else { vec![] },
            Scope::None => return Err(t!("toplam yalnızca grup başlığı/altı, rapor başlığı/özeti ve alt bilgi bantlarında kullanılabilir", "totals are only available in group headers and footers, the report title and summary, and footer bands")),
        };
        if whole.is_some() { return if function == "count" { Ok(Val::Number(rows.len().into())) } else { Err(t!("{function}: alan adı gerekli", "{function}: a field name is needed")) }; }
        let mut best: Option<Val> = None;
        let (mut sum, mut n) = (Decimal::ZERO, 0usize);
        for i in rows {
            let v = self.eval(arg, Some((source, i)))?;
            if matches!(v, Val::Null) { continue; }
            n += 1;
            match function {
                "count" => {}
                "min" | "max" => {
                    let better = match &best { None => true, Some(b) => truth(self.binary(if function == "min" { Op::Lt } else { Op::Gt }, v.clone(), b.clone())?)? };
                    if better { best = Some(v); }
                }
                _ => {
                    let Val::Number(x) = v else { return Err(t!("toplanan alan sayı olmalı", "only numbers can be totaled")) };
                    sum = sum.checked_add(x).ok_or_else(|| t!("toplam çok büyük", "the total is too large"))?;
                }
            }
        }
        Ok(match function {
            "count" => Val::Number(n.into()),
            "min" | "max" => best.unwrap_or(Val::Null),
            "avg" if n == 0 => Val::Null,
            "avg" => Val::Number((sum / Decimal::from(n)).normalize()),
            _ => Val::Number(sum.normalize()),
        })
    }

    /// `{...}` yerlerini doldurur; `{{` ve `}}` gerçek parantezdir.
    pub fn fill(&self, template: &str, format: Option<&str>, numbers: &Numbers) -> Result<String, String> {
        let mut out = String::new();
        let mut rest = template;
        while let Some(i) = rest.find(['{', '}']) {
            out.push_str(&rest[..i]);
            let c = &rest[i..i + 1];
            rest = &rest[i + 1..];
            if rest.starts_with(c) { out.push_str(c); rest = &rest[1..]; continue; }
            if c == "}" { return Err(t!("eşi olmayan '}}': {template}", "unmatched '}}': {template}")); }
            let end = closing(rest).ok_or_else(|| t!("kapanmayan '{{': {template}", "unclosed '{{': {template}"))?;
            let name = rest[..end].trim();
            let shown = self.parse(name).and_then(|e| self.eval(&e, None)).and_then(|v| self.show(v, format, numbers));
            out.push_str(&shown.map_err(|e| format!("{{{name}}}: {e}"))?);
            rest = &rest[end + 1..];
        }
        out.push_str(rest);
        Ok(out)
    }

    fn show(&self, v: Val, format: Option<&str>, numbers: &Numbers) -> Result<String, String> {
        Ok(match v {
            Val::Null => String::new(),
            Val::Text(s) => s,
            Val::Bool(b) => b.to_string(),
            Val::Date(d) => format_date(d, format.unwrap_or("dd.MM.yyyy HH:mm:ss"), self.report.language)?,
            Val::Number(d) => match format { Some(f) => number::format(d, f, numbers)?, None => d.to_string().replace('.', &numbers.decimal) },
        })
    }
}

/// İfadenin bittiği `}`; tırnak içindekiler sayılmaz.
fn closing(text: &str) -> Option<usize> {
    let mut quote = None;
    for (i, c) in text.char_indices() {
        match (quote, c) {
            (None, '}') => return Some(i),
            (None, '\'' | '"') => quote = Some(c),
            (Some(q), c) if q == c => quote = None,
            _ => {}
        }
    }
    text.find('}')
}

/// Başlık sırası: boş değerler önce, metinler Türk alfabesine göre.
fn rank(a: &Val, b: &Val) -> Ordering {
    let place = |v: &Val| match v { Val::Null => 0, Val::Bool(_) => 1, Val::Number(_) => 2, Val::Date(_) => 3, Val::Text(_) => 4 };
    match (a, b) {
        (Val::Bool(x), Val::Bool(y)) => x.cmp(y),
        (Val::Number(x), Val::Number(y)) => x.cmp(y),
        (Val::Date(x), Val::Date(y)) => x.cmp(y),
        (Val::Text(x), Val::Text(y)) => turkish(x).cmp(&turkish(y)).then_with(|| x.cmp(y)),
        _ => place(a).cmp(&place(b)),
    }
}

fn is_aggregate(f: &str) -> bool { matches!(f, "sum" | "avg" | "min" | "max" | "count") }

fn kind(v: &Val) -> String {
    match v {
        Val::Null => t!("boş", "empty"), Val::Number(_) => t!("sayı", "number"), Val::Text(_) => t!("metin", "text"),
        Val::Bool(_) => t!("evet/hayır", "yes/no"), Val::Date(_) => t!("tarih", "date"),
    }
}
fn truth(v: Val) -> Result<bool, String> {
    match v { Val::Bool(b) => Ok(b), Val::Null => Ok(false), v => Err(t!("evet/hayır sonucu bekleniyordu, {} geldi", "a yes/no result was expected, got {}", kind(&v))) }
}
fn num(v: Val) -> Result<Decimal, String> {
    match v { Val::Number(n) => Ok(n), v => Err(t!("sayı bekleniyordu, {} geldi", "a number was expected, got {}", kind(&v))) }
}

pub fn parse_date(s: &str) -> Result<NaiveDateTime, String> {
    // Saat dilimi varsa bile yazılan yerel saat basılır.
    DateTime::parse_from_rfc3339(s).map(|d| d.naive_local())
        .or_else(|_| NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S%.f"))
        .or_else(|_| NaiveDate::parse_from_str(s, "%Y-%m-%d").map(|d| d.and_hms_opt(0, 0, 0).unwrap()))
        .map_err(|_| t!("tarih okunamadı: '{s}'", "date could not be read: '{s}'"))
}

const MONTHS: [[&str; 12]; 2] = [
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"],
    ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"],
];
const DAYS: [[&str; 7]; 2] = [
    ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"],
    ["Pazar", "Pazartesi", "Salı", "Çarşamba", "Perşembe", "Cuma", "Cumartesi"],
];
const SHORT_DAYS: [[&str; 7]; 2] = [["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"], ["Paz", "Pzt", "Sal", "Çar", "Per", "Cum", "Cmt"]];

fn format_date(d: NaiveDateTime, pattern: &str, names: Names) -> Result<String, String> {
    let chars: Vec<char> = pattern.chars().collect();
    let language = (names == Names::Tr) as usize;
    let (month, day) = (MONTHS[language][d.month0() as usize], d.weekday().num_days_from_sunday() as usize);
    let (mut out, mut i, mut found) = (String::new(), 0, false);
    while i < chars.len() {
        let c = chars[i];
        // Tırnak içi olduğu gibi basılır: d MMMM 'saat' HH:mm
        if c == '\'' || c == '"' {
            let len = chars[i + 1..].iter().position(|x| *x == c).ok_or_else(|| t!("desteklenmeyen tarih biçimi: {pattern}", "unsupported date format: {pattern}"))?;
            out.extend(&chars[i + 1..i + 1 + len]);
            i += len + 2;
            continue;
        }
        let n = chars[i..].iter().take_while(|x| **x == c).count();
        i += n;
        found |= c.is_alphabetic();
        let number = match (c, n) {
            ('M', 4) => { out.push_str(month); continue; }
            ('M', 3) => { out.extend(month.chars().take(3)); continue; }
            ('d', 4) => { out.push_str(DAYS[language][day]); continue; }
            ('d', 3) => { out.push_str(SHORT_DAYS[language][day]); continue; }
            ('t', 2) => { out.push_str([["AM", "PM"], ["ÖÖ", "ÖS"]][language][(d.hour() >= 12) as usize]); continue; }
            ('d', 1 | 2) => d.day(),
            ('M', 1 | 2) => d.month(),
            ('y', 4) => d.year() as u32,
            ('y', 2) => d.year() as u32 % 100,
            ('H', 1 | 2) => d.hour(),
            ('h', 1 | 2) => d.hour12().1,
            ('m', 1 | 2) => d.minute(),
            ('s', 1 | 2) => d.second(),
            _ if c.is_alphabetic() => return Err(t!("desteklenmeyen tarih biçimi: {pattern}", "unsupported date format: {pattern}")),
            _ => { out.extend(std::iter::repeat_n(c, n)); continue; }
        };
        out.push_str(&format!("{number:0n$}"));
    }
    if !found { return Err(t!("desteklenmeyen tarih biçimi: {pattern}", "unsupported date format: {pattern}")); }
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
        let tr = |p: &str| format_date(d, p, Names::Tr);
        assert_eq!(tr("dd.MM.yyyy").unwrap(), "07.06.2026");
        assert_eq!(tr("HH:mm").unwrap(), "09:05");
        assert_eq!(tr("d/M/yy H").unwrap(), "7/6/26 9");
        assert_eq!(tr("d MMMM yyyy dddd").unwrap(), "7 Haziran 2026 Pazar");
        assert_eq!(tr("ddd, d MMM 'saat' h tt").unwrap(), "Paz, 7 Haz saat 9 ÖÖ");
        assert_eq!(format_date(d, "dddd, MMMM d, yyyy h:mm tt", Names::En).unwrap(), "Sunday, June 7, 2026 9:05 AM");
        for bad in ["MMMMM", "#,##0", "d 'x", "saat"] { assert!(tr(bad).is_err(), "{bad}"); }
        assert!(parse_date("07.06.2026").is_err());
    }

    #[test]
    fn turkish_order() {
        let mut v = vec!["Zeynep", "Çağla", "Ceyda", "İpek", "Irmak", "Şule", "Selin", "Davut"];
        v.sort_by_key(|s| turkish(s));
        assert_eq!(v, ["Ceyda", "Çağla", "Davut", "Irmak", "İpek", "Selin", "Şule", "Zeynep"]);
    }
}
