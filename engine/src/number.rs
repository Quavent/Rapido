// SPDX-License-Identifier: MPL-2.0
//! Ondalık sayılar ve `#,##0.00` biçimleri. Para için ikili kayan nokta kullanılmaz.
use crate::lang::t;
use crate::model::Numbers;
use rust_decimal::{Decimal, RoundingStrategy};
use serde_json::Value;
use std::str::FromStr;

pub fn decimal(v: &Value) -> Result<Decimal, String> {
    let s = match v { Value::Number(n) => n.to_string(), Value::String(s) => s.clone(), _ => return Err(t!("sayı bekleniyordu: {v}", "a number was expected: {v}")) };
    Decimal::from_str(&s).or_else(|_| Decimal::from_scientific(&s)).map_err(|_| t!("sayı okunamadı: '{s}'", "number could not be read: '{s}'"))
}

/// Bölümler: pozitif;negatif;sıfır. `'...'` arası ve diğer karakterler olduğu gibi yazılır, `%` 100 ile çarpar.
pub fn format(value: Decimal, pattern: &str, sep: &Numbers) -> Result<String, String> {
    let sections = sections(pattern);
    if sections.len() > 3 { return Err(t!("geçersiz sayı biçimi: {pattern}", "invalid number format: {pattern}")); }
    let negative = value.is_sign_negative() && !value.is_zero();
    let (section, sign) = match sections.len() {
        3 if value.is_zero() => (&sections[2], false),
        2 | 3 if negative => (&sections[1], false),
        _ => (&sections[0], negative),
    };
    let bad = || t!("desteklenmeyen sayı biçimi: {pattern}", "unsupported number format: {pattern}");
    let (mut prefix, mut core, mut suffix) = (String::new(), String::new(), String::new());
    let mut percent = false;
    for (c, literal) in section {
        if !literal && matches!(c, '0' | '#' | ',' | '.') {
            if !suffix.is_empty() { return Err(bad()); }
            core.push(*c);
        } else {
            percent |= !literal && *c == '%';
            if core.is_empty() { prefix.push(*c) } else { suffix.push(*c) }
        }
    }
    if !core.contains(['0', '#']) { return Err(bad()); }
    let (int, frac) = core.split_once('.').unwrap_or((&core, ""));
    if frac.contains(['.', ',']) || int.ends_with(',') { return Err(bad()); }
    let zeros = |s: &str| s.matches('0').count();
    let scaled = if percent { value.checked_mul(Decimal::ONE_HUNDRED).ok_or_else(|| t!("sayı çok büyük", "the number is too large"))? } else { value };
    let mut rounded = scaled.abs().round_dp_with_strategy(frac.len() as u32, RoundingStrategy::MidpointAwayFromZero);
    let zero = rounded.is_zero();
    rounded.rescale(frac.len() as u32);
    let text = rounded.to_string();
    let (digits, decimals) = text.split_once('.').unwrap_or((&text, ""));
    let digits = format!("{:0>width$}", digits.trim_start_matches('0'), width = zeros(int));
    let mut whole = String::new();
    for (i, c) in digits.chars().enumerate() {
        if int.contains(',') && i > 0 && (digits.len() - i).is_multiple_of(3) { whole.push_str(&sep.group); }
        whole.push(c);
    }
    let mut tail = decimals;
    while tail.len() > zeros(frac) && tail.ends_with('0') { tail = &tail[..tail.len() - 1]; }
    let point = if tail.is_empty() { "" } else { &sep.decimal };
    Ok(format!("{}{prefix}{whole}{point}{tail}{suffix}", if sign && !zero { "-" } else { "" }))
}

fn sections(pattern: &str) -> Vec<Vec<(char, bool)>> {
    let mut out = vec![vec![]];
    let mut quote = None;
    let mut chars = pattern.chars();
    while let Some(c) = chars.next() {
        match (c, quote) {
            (c, Some(q)) if c == q => quote = None,
            (c, Some(_)) => out.last_mut().unwrap().push((c, true)),
            ('\'' | '"', None) => quote = Some(c),
            ('\\', None) => if let Some(n) = chars.next() { out.last_mut().unwrap().push((n, true)) },
            (';', None) => out.push(vec![]),
            (c, None) => out.last_mut().unwrap().push((c, false)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns() {
        let tr = Numbers { decimal: ",".into(), group: ".".into() };
        let f = |v: &str, p: &str| format(Decimal::from_str(v).unwrap(), p, &tr).unwrap();
        assert_eq!(f("1234567.005", "#,##0.00"), "1.234.567,01");
        assert_eq!(f("-1234.5", "#,##0.00 'TL'"), "-1.234,50 TL");
        assert_eq!(f("-1234.5", "#,##0.00;(#,##0.00)"), "(1.234,50)");
        assert_eq!(f("-0.001", "0.00"), "0,00");
        assert_eq!(f("0.125", "%0.0"), "%12,5");
        assert_eq!(f("5", "000"), "005");
        assert_eq!(f("0.5", "#.##"), ",5");
        assert_eq!(f("12.5", "0.0##"), "12,5");
        assert_eq!(f("999.995", "#,##0.00"), "1.000,00");
        assert_eq!(f("100", "#,##0"), "100");
        assert!(format(Decimal::ONE, "dd.MM.yyyy", &tr).is_err());
    }
}
