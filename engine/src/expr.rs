// SPDX-License-Identifier: MPL-2.0
//! Süslü parantez içindeki ifadeler: `Odeme.Ucret * 1.2`, `if(S.Not >= 50, 'Geçti', 'Kaldı')`.
use crate::lang::t;
use rust_decimal::Decimal;
use std::str::FromStr;

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Op { Or, And, Eq, Ne, Lt, Le, Gt, Ge, Add, Sub, Join, Mul, Div, Rem }

#[derive(Debug, PartialEq)]
pub enum Expr {
    Number(Decimal),
    Text(String),
    Bool(bool),
    Null,
    /// Alan, kaynak veya `page.number` gibi bir değişken.
    Name(String),
    Not(Box<Expr>),
    Neg(Box<Expr>),
    Binary(Op, Box<Expr>, Box<Expr>),
    Call(String, Vec<Expr>),
}

#[derive(Debug, PartialEq, Clone)]
enum Token { Number(Decimal), Text(String), Name(String), Sign(&'static str) }

const SIGNS: &[&str] = &["<>", "<=", ">=", "!=", "==", "&&", "||", "+", "-", "*", "/", "%", "&", "=", "<", ">", "!", "(", ")", ","];
const DEPTH: usize = 64;

fn tokens(text: &str) -> Result<Vec<Token>, String> {
    let mut out = vec![];
    let mut rest = text.trim_start();
    while let Some(c) = rest.chars().next() {
        let used = if c.is_ascii_digit() {
            let len = rest.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(rest.len());
            out.push(Token::Number(Decimal::from_str(&rest[..len]).map_err(|_| t!("sayı okunamadı: {}", "number could not be read: {}", &rest[..len]))?));
            len
        } else if c == '\'' || c == '"' {
            // Tırnağın kendisi iki kez yazılır: 'Ali''nin'
            let (mut s, mut i) = (String::new(), 1);
            loop {
                let end = rest[i..].find(c).ok_or_else(|| t!("kapanmayan tırnak", "unclosed quote"))? + i;
                s.push_str(&rest[i..end]);
                i = end + 1;
                if !rest[i..].starts_with(c) { break; }
                s.push(c);
                i += 1;
            }
            out.push(Token::Text(s));
            i
        } else if c == '[' {
            let end = rest.find(']').ok_or_else(|| t!("kapanmayan '['", "unclosed '['"))?;
            out.push(Token::Name(rest[1..end].trim().into()));
            end + 1
        } else if c.is_alphabetic() || c == '_' {
            let len = rest.find(|c: char| !c.is_alphanumeric() && c != '_' && c != '.').unwrap_or(rest.len());
            out.push(Token::Name(rest[..len].into()));
            len
        } else {
            let sign = SIGNS.iter().find(|s| rest.starts_with(**s)).ok_or_else(|| t!("beklenmeyen karakter: {c}", "unexpected character: {c}"))?;
            out.push(Token::Sign(sign));
            sign.len()
        };
        rest = rest[used..].trim_start();
    }
    Ok(out)
}

struct Parser { tokens: Vec<Token>, at: usize, depth: usize }

pub fn parse(text: &str) -> Result<Expr, String> {
    let mut p = Parser { tokens: tokens(text)?, at: 0, depth: 0 };
    let e = p.binary(0)?;
    match p.tokens.get(p.at) { None => Ok(e), Some(t) => Err(t!("ifade anlaşılamadı, fazlalık: {}", "expression not understood, unexpected: {}", show(t))) }
}

fn show(t: &Token) -> String {
    match t { Token::Number(n) => n.to_string(), Token::Text(s) => format!("'{s}'"), Token::Name(s) => s.clone(), Token::Sign(s) => s.to_string() }
}

impl Parser {
    fn sign(&mut self, s: &str) -> bool {
        let hit = matches!(self.tokens.get(self.at), Some(Token::Sign(x)) if *x == s);
        self.at += hit as usize;
        hit
    }

    fn operator(&self, level: usize) -> Option<Op> {
        let word = match self.tokens.get(self.at)? {
            Token::Sign(s) => s.to_string(),
            Token::Name(n) => n.to_lowercase(),
            _ => return None,
        };
        Some(match (level, word.as_str()) {
            (0, "||" | "or") => Op::Or,
            (1, "&&" | "and") => Op::And,
            (2, "=" | "==") => Op::Eq,
            (2, "!=" | "<>") => Op::Ne,
            (2, "<") => Op::Lt,
            (2, "<=") => Op::Le,
            (2, ">") => Op::Gt,
            (2, ">=") => Op::Ge,
            (3, "+") => Op::Add,
            (3, "-") => Op::Sub,
            (3, "&") => Op::Join,
            (4, "*") => Op::Mul,
            (4, "/") => Op::Div,
            (4, "%") => Op::Rem,
            _ => return None,
        })
    }

    fn binary(&mut self, level: usize) -> Result<Expr, String> {
        if level == 5 { return self.unary(); }
        let mut left = self.binary(level + 1)?;
        let mut count = 0;
        while let Some(op) = self.operator(level) {
            count += 1;
            if count > 500 { return Err(t!("ifade çok uzun", "the expression is too long")); }
            self.at += 1;
            left = Expr::Binary(op, Box::new(left), Box::new(self.binary(level + 1)?));
        }
        Ok(left)
    }

    fn unary(&mut self) -> Result<Expr, String> {
        self.depth += 1;
        if self.depth > DEPTH { return Err(t!("ifade çok iç içe", "the expression is nested too deeply")); }
        let word = matches!(self.tokens.get(self.at), Some(Token::Name(n)) if n.eq_ignore_ascii_case("not"));
        let e = if word || matches!(self.tokens.get(self.at), Some(Token::Sign("!"))) {
            self.at += 1;
            // "not a = b", karşılaştırmanın tamamını tersine çevirir.
            Expr::Not(Box::new(if word { self.binary(2)? } else { self.unary()? }))
        } else if self.sign("-") { Expr::Neg(Box::new(self.unary()?)) } else { self.primary()? };
        self.depth -= 1;
        Ok(e)
    }

    fn primary(&mut self) -> Result<Expr, String> {
        if self.sign("(") {
            let e = self.binary(0)?;
            return if self.sign(")") { Ok(e) } else { Err(t!("kapanmayan '('", "unclosed '('")) };
        }
        let token = self.tokens.get(self.at).cloned().ok_or_else(|| t!("ifade yarım kaldı", "the expression is incomplete"))?;
        self.at += 1;
        Ok(match token {
            Token::Number(n) => Expr::Number(n),
            Token::Text(s) => Expr::Text(s),
            Token::Sign(s) => return Err(t!("beklenmeyen işaret: {s}", "unexpected symbol: {s}")),
            Token::Name(n) => {
                if self.sign("(") {
                    let mut args = vec![];
                    while !self.sign(")") {
                        if !args.is_empty() && !self.sign(",") { return Err(t!("{n}: ',' veya ')' bekleniyordu", "{n}: ',' or ')' was expected")); }
                        args.push(self.binary(0)?);
                    }
                    return Ok(Expr::Call(n.to_lowercase(), args));
                }
                match n.to_lowercase().as_str() { "true" => Expr::Bool(true), "false" => Expr::Bool(false), "null" => Expr::Null, _ => Expr::Name(n) }
            }
        })
    }
}

/// İfadede geçen alanların kaynakları.
pub fn sources<'a>(e: &'a Expr, out: &mut Vec<&'a str>) {
    match e {
        Expr::Name(n) => if let Some((s, _)) = n.split_once('.') { if !matches!(s, "page" | "row") && !out.contains(&s) { out.push(s); } },
        Expr::Not(a) | Expr::Neg(a) => sources(a, out),
        Expr::Binary(_, a, b) => { sources(a, out); sources(b, out); }
        Expr::Call(_, args) => args.iter().for_each(|a| sources(a, out)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn precedence_and_errors() {
        let same = |a: &str, b: &str| assert_eq!(parse(a).unwrap(), parse(b).unwrap(), "{a}");
        same("1 + 2 * 3", "1 + (2 * 3)");
        same("10 - 4 - 3", "(10 - 4) - 3");
        same("a = 1 or b = 2 and c = 3", "(a = 1) || ((b == 2) && (c = 3))");
        same("not a = 1", "!(a = 1)");
        same("-2 * 3", "(-2) * 3");
        assert_eq!(parse("'Ali''nin'").unwrap(), Expr::Text("Ali'nin".into()));
        assert_eq!(parse("[S.Ad-Soyad]").unwrap(), Expr::Name("S.Ad-Soyad".into()));
        for bad in ["", "1 +", "(1", "1 2", "'x", "if(1", "@"] { assert!(parse(bad).is_err(), "{bad}"); }
        assert!(parse(&"(".repeat(100_000)).is_err());
        assert!(parse(&"-".repeat(100_000)).is_err());
    }
}
