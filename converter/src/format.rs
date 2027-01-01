// SPDX-License-Identifier: MPL-2.0
//! FastReport biçim ayarlarını `#,##0.00` tarzı desene çevirir.
use crate::lang::t;
use crate::{Converter, Node};
use serde_json::{json, Map, Value};

const CURRENCY_POSITIVE: &[&str] = &["$n", "n$", "$ n", "n $"];
const CURRENCY_NEGATIVE: &[&str] = &["($n)", "-$n", "$-n", "$n-", "(n$)", "-n$", "n-$", "n$-", "-n $", "-$ n", "n $-", "$ n-", "$ -n", "n- $", "($ n)", "(n $)", "$- n"];
const NUMBER_NEGATIVE: &[&str] = &["(n)", "-n", "- n", "n-", "n -"];
const PERCENT_POSITIVE: &[&str] = &["n %", "n%", "%n", "% n"];
const PERCENT_NEGATIVE: &[&str] = &["-n %", "-n%", "-%n", "%-n", "%n-", "n-%", "n%-", "-% n", "n %-", "% n-", "% -n", "n- %"];

#[derive(Clone, Copy, PartialEq)]
enum Kind { Number, Currency, Percent }

pub fn separators(decimal: &str, group: &str) -> Value { json!({ "decimal": decimal, "group": group }) }

impl Converter<'_> {
    pub fn format(&mut self, n: &mut Node, o: &mut Map<String, Value>) {
        let (kind, custom) = (n.take("Format"), n.take("Format.Format"));
        let number = match kind.as_deref() {
            None | Some("General") => return,
            Some("Number") => Some(Kind::Number),
            Some("Currency") => Some(Kind::Currency),
            Some("Percent") => Some(Kind::Percent),
            _ => None,
        };
        if let Some(number) = number { return self.number_format(n, o, number); }
        let kind = kind.unwrap();
        match custom.as_deref().and_then(standard).filter(|_| matches!(kind.as_str(), "Date" | "Time" | "Custom")) {
            Some(p) => { o.insert("format".into(), p.into()); }
            None => self.manual(&n.name, t!("biçim çevrilmedi: {kind} {}", "format not converted: {kind} {}", custom.unwrap_or_default())),
        }
    }

    fn number_format(&mut self, n: &mut Node, o: &mut Map<String, Value>, kind: Kind) {
        let locale = n.take("Format.UseLocale").is_none_or(|v| v == "true");
        let digits = self.number(n, "Format.DecimalDigits").unwrap_or(2.0) as usize;
        let mut text = |key: &str, usual: &str| n.take(key).unwrap_or_else(|| usual.into());
        let (point, group) = (text("Format.DecimalSeparator", "."), text("Format.GroupSeparator", ","));
        let (currency, percent) = (text("Format.CurrencySymbol", "$"), text("Format.PercentSymbol", "%"));
        let positive = self.number(n, "Format.PositivePattern").unwrap_or(0.0) as usize;
        let negative = self.number(n, "Format.NegativePattern").unwrap_or(0.0) as usize;
        let pattern = if locale { turkish(kind, digits, true) } else {
            if percent != "%" { self.manual(&n.name, t!("yüzde simgesi '{percent}' çevrilmedi", "percent sign '{percent}' not converted")); }
            if (point.as_str(), group.as_str()) != (",", ".") { o.insert("numbers".into(), separators(&point, &group)); }
            build(kind, digits, true, positive, negative, &currency)
        };
        match pattern {
            Some(p) => { o.insert("format".into(), p.into()); }
            None => self.manual(&n.name, t!("sayı biçimi çevrilmedi", "number format not converted")),
        }
    }
}

fn turkish(kind: Kind, digits: usize, grouped: bool) -> Option<String> {
    let (positive, negative) = match kind { Kind::Currency => (0, 1), Kind::Percent => (2, 2), Kind::Number => (0, 1) };
    build(kind, digits, grouped, positive, negative, "₺")
}

fn build(kind: Kind, digits: usize, grouped: bool, positive: usize, negative: usize, symbol: &str) -> Option<String> {
    let mut number = String::from(if grouped { "#,##0" } else { "0" });
    if digits > 0 { number.push('.'); number.push_str(&"0".repeat(digits)); }
    let (p, n) = match kind {
        Kind::Currency => (*CURRENCY_POSITIVE.get(positive)?, *CURRENCY_NEGATIVE.get(negative)?),
        Kind::Percent => (*PERCENT_POSITIVE.get(positive)?, *PERCENT_NEGATIVE.get(negative)?),
        Kind::Number => ("n", *NUMBER_NEGATIVE.get(negative)?),
    };
    let fill = |s: &str| s.replace('n', &number).replace('$', &format!("'{symbol}'"));
    Some(if n.strip_prefix('-') == Some(p) { fill(p) } else { format!("{};{}", fill(p), fill(n)) })
}

/// "d", "N2" gibi standart biçimler Türkçe karşılığına açılır.
fn standard(f: &str) -> Option<String> {
    if let Some((letter, digits)) = f.split_at_checked(1).filter(|(_, d)| matches!(d.len(), 1 | 2)) {
        if let Ok(digits) = digits.parse() {
            match letter {
                "N" | "n" => return turkish(Kind::Number, digits, true),
                "F" | "f" => return turkish(Kind::Number, digits, false),
                "C" | "c" => return turkish(Kind::Currency, digits, true),
                "P" | "p" => return turkish(Kind::Percent, digits, true),
                _ => {}
            }
        }
    }
    let pattern = match f {
        "" => return None,
        "d" => "d.MM.yyyy",
        "t" => "HH:mm",
        "T" => "HH:mm:ss",
        "g" => "d.MM.yyyy HH:mm",
        "G" => "d.MM.yyyy HH:mm:ss",
        "D" => "d MMMM yyyy dddd",
        "f" => "d MMMM yyyy dddd HH:mm",
        "F" => "d MMMM yyyy dddd HH:mm:ss",
        "M" | "m" => "d MMMM",
        "Y" | "y" => "MMMM yyyy",
        _ if f.chars().count() == 1 && f.chars().all(char::is_alphabetic) => return None,
        _ => f,
    };
    Some(pattern.into())
}
