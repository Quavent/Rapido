// SPDX-License-Identifier: MPL-2.0
//! FastReport'un C# ifadelerini Rapido ifadesine çevirir. Tanımadığı her şeyde None döner.

/// `resolve`, köşeli parantez içindeki adın karşılığını verir; `value`, koşullardaki `Value` sözcüğünün karşılığıdır.
pub fn translate(text: &str, value: Option<&str>, resolve: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let mut p = Parser { rest: text.trim_start(), value, resolve, depth: 0 };
    let out = p.expression()?;
    (p.rest.is_empty() && !out.is_empty()).then_some(out)
}

struct Parser<'a> { rest: &'a str, value: Option<&'a str>, resolve: &'a dyn Fn(&str) -> Option<String>, depth: usize }

impl<'a> Parser<'a> {
    fn skip(&mut self, n: usize) -> &'a str {
        let (a, b) = self.rest.split_at(n);
        self.rest = b.trim_start();
        a
    }
    fn eat(&mut self, s: &str) -> bool { let hit = self.rest.starts_with(s); if hit { self.skip(s.len()); } hit }

    /// Değer (işleç değer)*
    fn expression(&mut self) -> Option<String> {
        self.depth += 1;
        if self.depth > 40 { return None; }
        let mut out = self.operand()?;
        while let Some(op) = ["==", "!=", "<=", ">=", "&&", "||", "<", ">", "+", "-", "*", "/", "%"].iter().find(|o| self.rest.starts_with(**o)) {
            self.skip(op.len());
            let op = match *op { "==" => "=", "&&" => "and", "||" => "or", o => o };
            out = format!("{out} {op} {}", self.operand()?);
        }
        self.depth -= 1;
        Some(out)
    }

    fn operand(&mut self) -> Option<String> {
        if self.eat("-") { return Some(format!("-{}", self.operand()?)); }
        if self.eat("!") { return Some(format!("!{}", self.operand()?)); }
        let c = self.rest.chars().next()?;
        let out = if self.eat("(") {
            let e = self.expression()?;
            if !self.eat(")") { return None; }
            format!("({e})")
        } else if c == '[' {
            let end = self.rest.find(']')?;
            let name = &self.skip(end + 1)[1..end];
            (self.resolve)(name)?
        } else if c.is_ascii_digit() {
            let len = self.rest.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(self.rest.len());
            let number = self.skip(len).to_string();
            if let Some(s) = self.rest.chars().next().filter(|c| "mMfFdDlL".contains(*c)) { self.skip(s.len_utf8()); }
            number
        } else if c == '"' { self.text('"')? } else if c == '\'' { self.text('\'')? }
        else if c.is_alphabetic() || c == '_' {
            let len = self.rest.find(|c: char| !c.is_alphanumeric() && c != '_').unwrap_or(self.rest.len());
            let word = self.skip(len);
            if self.eat("(") { self.call(word)? } else {
                match word { "true" | "false" | "null" => word.into(), "Value" => format!("({})", self.value?), _ => return None }
            }
        } else { return None };
        // .ToString() gibi üye erişimi veya ?: çevrilmez.
        (!self.rest.starts_with(['.', '[', '?'])).then_some(out)
    }

    fn text(&mut self, quote: char) -> Option<String> {
        let mut out = String::from("'");
        let mut chars = self.rest.char_indices().skip(1);
        while let Some((i, c)) = chars.next() {
            let c = if c == quote { self.skip(i + 1); return Some(out + "'"); } else if c == '\\' {
                match chars.next()?.1 { 'n' => '\n', 't' => '\t', c @ ('"' | '\'' | '\\') => c, _ => return None }
            } else { c };
            out.push(c);
            if c == '\'' { out.push(c); }
        }
        None
    }

    fn call(&mut self, name: &str) -> Option<String> {
        let mut args = vec![];
        while !self.eat(")") {
            if !args.is_empty() && !self.eat(",") { return None; }
            args.push(self.expression()?);
        }
        let to = match (name, args.len()) {
            ("IIf", 3) => "if",
            ("UpperCase", 1) => "upper",
            ("LowerCase", 1) => "lower",
            ("Trim", 1) => "trim",
            ("Length", 1) => "len",
            ("Replace", 3) => "replace",
            ("Contains", 2) => "contains",
            ("Abs", 1) => "abs",
            ("Floor", 1) => "floor",
            ("Ceiling", 1) => "ceil",
            ("Round", 1 | 2) => "round",
            ("Year", 1) => "year",
            ("Month", 1) => "month",
            ("Day", 1) => "day",
            ("ToString", 1) => "text",
            ("ToDecimal" | "ToDouble" | "ToSingle", 1) => "number",
            ("Substring", 2 | 3) => { args[1] = format!("{} + 1", args[1]); "mid" } // C# sıfırdan sayar
            _ => return None,
        };
        Some(format!("{to}({})", args.join(", ")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_or_refuses() {
        let t = |s: &str| translate(s, Some("S.A"), &|n| n.starts_with("S.").then(|| n.to_string()));
        for (from, to) in [
            ("[S.A] * 1.20m", "S.A * 1.20"), ("IIf([S.A] < 0 && ![S.B], \"Ali'nin\", 'x')", "if(S.A < 0 and !S.B, 'Ali''nin', 'x')"),
            ("Substring([S.A], 0, 3) + \"\\\"\"", "mid(S.A, 0 + 1, 3) + '\"'"), ("Value == null", "(S.A) = null"), ("-([S.A] - 1)", "-(S.A - 1)"),
        ] { assert_eq!(t(from).as_deref(), Some(to), "{from}"); }
        for bad in ["", "[S.A].ToString()", "[S.A] > 1 ? 2 : 3", "[Yok]", "Format(\"{0}\", 1)", "new X()", "[S.A] +", "\"x", "@\"x\""] { assert_eq!(t(bad), None, "{bad}"); }
    }
}
