//! Part 21 parser for ordinary and complex entity instances. References are
//! kept as IDs so the order of records is immaterial.
use crate::{Error, Result};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Ref(u32),
    Real(f64),
    Text(String),
    Enum(String),
    Omitted,
    Derived,
    List(Vec<Value>),
    Typed(Record),
}
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    pub name: String,
    pub args: Vec<Value>,
}
#[derive(Debug)]
pub struct Document {
    pub header: Vec<Record>,
    pub data: BTreeMap<u32, Vec<Record>>,
}

struct Parser<'a> {
    src: &'a [u8],
    i: usize,
}
impl Parser<'_> {
    fn rest(&self) -> &[u8] {
        &self.src[self.i..]
    }
    fn err<T>(&self) -> Result<T> {
        Err(Error::Syntax(self.i))
    }
    fn peek(&mut self) -> Result<u8> {
        loop {
            match self.rest() {
                [b'/', b'*', ..] => {
                    self.i += 2;
                    let Some(n) = self.rest().windows(2).position(|w| w == b"*/") else {
                        return self.err();
                    };
                    self.i += n + 2;
                }
                [c, ..] if c.is_ascii_whitespace() => self.i += 1,
                [c, ..] => return Ok(*c),
                [] => return Ok(0),
            }
        }
    }
    fn eat(&mut self, c: u8) -> Result<bool> {
        if self.peek()? == c {
            self.i += 1;
            Ok(true)
        } else {
            Ok(false)
        }
    }
    fn expect(&mut self, c: u8) -> Result<()> {
        if self.eat(c)? {
            Ok(())
        } else {
            self.err()
        }
    }
    fn word(&mut self) -> Result<String> {
        self.peek()?;
        let start = self.i;
        while self
            .rest()
            .first()
            .is_some_and(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        {
            self.i += 1
        }
        if self.i == start {
            return self.err();
        }
        Ok(String::from_utf8_lossy(&self.src[start..self.i]).to_ascii_uppercase())
    }
    fn section(&mut self, name: &str) -> Result<()> {
        if self.word()? != name {
            return self.err();
        }
        self.expect(b';')
    }
    fn reference(&mut self) -> Result<u32> {
        self.expect(b'#')?;
        // References account for most tokens in large topological
        // models. Read digits directly and reject overflow without
        // allocating an uppercase identifier for every link.
        self.peek()?;
        let mut n = 0_u32;
        while let Some(&d @ b'0'..=b'9') = self.rest().first() {
            n = n
                .checked_mul(10)
                .and_then(|v| v.checked_add((d - b'0') as u32))
                .ok_or(Error::Syntax(self.i))?;
            self.i += 1;
        }
        if n == 0 {
            return self.err();
        }
        Ok(n)
    }
    fn string(&mut self) -> Result<String> {
        self.i += 1;
        let mut bytes = vec![];
        while let Some(&c) = self.rest().first() {
            self.i += 1;
            if c == 39 {
                if self.rest().first() != Some(&39) {
                    return String::from_utf8(bytes).map_err(|_| Error::Syntax(self.i));
                }
                self.i += 1;
            }
            bytes.push(c);
        }
        self.err()
    }
    fn record(&mut self, depth: u32) -> Result<Record> {
        Ok(Record {
            name: self.word()?,
            args: self.list(depth)?,
        })
    }
    fn list(&mut self, depth: u32) -> Result<Vec<Value>> {
        if depth > 64 {
            return self.err();
        }
        self.expect(b'(')?;
        let mut args = vec![];
        if self.eat(b')')? {
            return Ok(args);
        }
        loop {
            let item = match self.peek()? {
                b'#' => Value::Ref(self.reference()?),
                b'(' => Value::List(self.list(depth + 1)?),
                39 => Value::Text(self.string()?),
                b'$' => {
                    self.i += 1;
                    Value::Omitted
                }
                b'*' => {
                    self.i += 1;
                    Value::Derived
                }
                b'.' if !self.rest().get(1).is_some_and(u8::is_ascii_digit) => {
                    self.i += 1;
                    let value = self.word()?;
                    self.expect(b'.')?;
                    Value::Enum(value)
                }
                b'0'..=b'9' | b'+' | b'-' | b'.' => {
                    let start = self.i;
                    while matches!(
                        self.rest().first(),
                        Some(b'0'..=b'9' | b'+' | b'-' | b'.' | b'E' | b'e')
                    ) {
                        self.i += 1;
                    }
                    let n = String::from_utf8_lossy(&self.src[start..self.i])
                        .parse::<f64>()
                        .map_err(|_| Error::Syntax(start))?;
                    if !n.is_finite() {
                        return self.err();
                    }
                    Value::Real(n)
                }
                b'a'..=b'z' | b'A'..=b'Z' => Value::Typed(self.record(depth + 1)?),
                _ => return self.err(),
            };
            args.push(item);
            if self.eat(b')')? {
                return Ok(args);
            }
            self.expect(b',')?;
        }
    }
}

pub fn parse(input: &str) -> Result<Document> {
    let mut p = Parser {
        src: input.as_bytes(),
        i: 0,
    };
    p.section("ISO-10303-21")?;
    p.section("HEADER")?;
    let mut header = vec![];
    loop {
        let name = p.word()?;
        if name == "ENDSEC" {
            p.expect(b';')?;
            break;
        }
        header.push(Record {
            name,
            args: p.list(0)?,
        });
        p.expect(b';')?;
    }
    p.section("DATA")?;
    let mut data = BTreeMap::new();
    while p.peek()? == b'#' {
        let id = p.reference()?;
        p.expect(b'=')?;
        let parts = if p.eat(b'(')? {
            let mut parts = Vec::new();
            while !p.eat(b')')? {
                parts.push(p.record(0)?);
            }
            parts
        } else {
            vec![p.record(0)?]
        };
        if parts.is_empty() || data.insert(id, parts).is_some() {
            return p.err();
        }
        p.expect(b';')?;
    }
    p.section("ENDSEC")?;
    p.section("END-ISO-10303-21")?;
    p.peek()?;
    if !p.rest().is_empty() {
        return p.err();
    }
    Ok(Document { header, data })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn complex_units_quotes_and_sparse_references() {
        let s="ISO-10303-21; HEADER; FILE_NAME('A''s; #9'); ENDSEC; DATA; /* #7= */ #42=(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.)); #5=A(#42,(-1.2E-3,.5),LENGTH_MEASURE(1.0)); ENDSEC; END-ISO-10303-21;";
        let d = parse(s).unwrap();
        assert_eq!(d.data[&42].len(), 3);
        let sparse = parse(&s.replace("#42", "#4294967295")).unwrap();
        assert_eq!(sparse.data[&5][0].args[0], Value::Ref(u32::MAX));
        assert_eq!(d.header[0].args[0], Value::Text("A's; #9".into()));
        for bad in [
            s.replace("#5=", "#42="),
            s.replace("#5=", "#4294967296="),
            s.replace("#5=", "#5X="),
            s.replace("#5=", "#0="),
            s.replace("(#42,", "(#4294967296,"),
            s.replace("1.0", "1E999"),
            s.replace("*/", ""),
            format!("{s};"),
        ] {
            assert!(parse(&bad).is_err());
        }
    }
}
