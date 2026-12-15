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
        let name = self.word()?;
        // Vec's usual 4 then 8 slots waste three Values per oriented
        // edge. Use common entity arities only as allocation hints.
        // Part 21 still accepts arbitrary argument lists and extensions.
        let capacity = match name.as_str() {
            "CARTESIAN_POINT" | "DIRECTION" | "VERTEX_POINT" | "PLANE" | "EDGE_LOOP" => 2,
            "LINE" | "VECTOR" | "FACE_BOUND" | "FACE_OUTER_BOUND" => 3,
            "EDGE_CURVE" | "ORIENTED_EDGE" => 5,
            _ => 0,
        };
        let args = self.list(depth, capacity)?;
        Ok(Record { name, args })
    }
    fn list(&mut self, depth: u32, capacity: usize) -> Result<Vec<Value>> {
        if depth > 64 {
            return self.err();
        }
        self.expect(b'(')?;
        let mut args = Vec::with_capacity(capacity);
        if self.eat(b')')? {
            return Ok(args);
        }
        loop {
            let item = match self.peek()? {
                b'#' => Value::Ref(self.reference()?),
                b'(' => Value::List(self.list(depth + 1, 0)?),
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
    fn entity(&mut self) -> Result<(u32, Vec<Record>)> {
        let id = self.reference()?;
        self.expect(b'=')?;
        let parts = if self.eat(b'(')? {
            let mut parts = Vec::new();
            while !self.eat(b')')? {
                parts.push(self.record(0)?);
            }
            if parts.is_empty() {
                return self.err();
            }
            parts
        } else {
            vec![self.record(0)?]
        };
        Ok((id, parts))
    }

    fn data(&mut self) -> Result<BTreeMap<u32, Vec<Record>>> {
        let mut data = BTreeMap::new();
        while self.peek()? == b'#' {
            let (id, parts) = self.entity()?;
            if data.insert(id, parts).is_some() {
                return self.err();
            }
            self.expect(b';')?;
        }
        Ok(data)
    }

    // Tentative cuts just after semicolons. Each worker must consume
    // complete records up to its exact cut using a bounded input slice.
    // A cut inside a comment or string cannot finish that token. Retry
    // serially on any ambiguity or duplicate to retain byte diagnostics.
    #[cfg(feature = "rayon")]
    fn parallel_data(&mut self) -> Option<BTreeMap<u32, Vec<Record>>> {
        use rayon::prelude::*;
        const BLOCK: usize = 128 * 1024;
        if self.rest().len() < 2 * BLOCK || rayon::current_num_threads() == 1 {
            return None;
        }
        let mut start = self.i;
        let mut ranges = Vec::new();
        while let Some(tail) = self.src.get(start + BLOCK..) {
            let Some(n) = tail.iter().position(|&b| b == b';') else {
                break;
            };
            let end = start + BLOCK + n + 1;
            if self.src.len() - end < BLOCK / 2 {
                break;
            }
            ranges.push(start..end);
            start = end;
        }
        if ranges.is_empty() {
            return None;
        }
        ranges.push(start..self.src.len());
        let chunks: Vec<_> = ranges
            .into_par_iter()
            .map(|range| {
                let mut p = Parser {
                    src: &self.src[..range.end],
                    i: range.start,
                };
                let mut rows = Vec::new();
                while p.peek().ok()? == b'#' {
                    rows.push(p.entity().ok()?);
                    p.expect(b';').ok()?;
                }
                (range.end == self.src.len() || p.i == range.end).then_some((p.i, rows))
            })
            .collect::<Option<Vec<_>>>()?;
        let end = chunks.last()?.0;
        let count: usize = chunks.iter().map(|(_, v)| v.len()).sum();
        let data: BTreeMap<_, _> = chunks.into_iter().flat_map(|(_, v)| v).collect();
        if data.len() != count {
            return None;
        }
        self.i = end;
        Some(data)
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
            args: p.list(0, 0)?,
        });
        p.expect(b';')?;
    }
    p.section("DATA")?;
    #[cfg(feature = "rayon")]
    let data = match p.parallel_data() {
        Some(data) => data,
        None => p.data()?,
    };
    #[cfg(not(feature = "rayon"))]
    let data = p.data()?;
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
    #[cfg(feature = "rayon")]
    #[test]
    fn parallel_records_keep_sparse_labels_and_serial_diagnostics() {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(3)
            .build()
            .unwrap();
        let mut input = String::from("ISO-10303-21;HEADER;ENDSEC;DATA;");
        use std::fmt::Write;
        for i in (1..=18000).rev() {
            writeln!(input, "#{}=A(#1,1.25,'');", 2 * i).unwrap();
        }
        let finish = |tail: &str| format!("{input}{tail}ENDSEC;END-ISO-10303-21;");
        let good = finish("#1=A('ok');");
        pool.install(|| {
            let mut parser = Parser {
                src: good.as_bytes(),
                i: good.find("DATA;").unwrap() + 5,
            };
            assert_eq!(parser.parallel_data().unwrap().len(), 18001);
        });
        let serial = rayon::ThreadPoolBuilder::new()
            .num_threads(1)
            .build()
            .unwrap();
        for s in [finish("#2=B();"), finish("#1=C(1e999);"), finish("#0=A();")] {
            let error = || parse(&s).unwrap_err().to_string();
            assert_eq!(pool.install(error), serial.install(error));
        }
        for embedded in [
            format!("#1=A('{};#8=Z();');", "x".repeat(150000)),
            format!("/*{};#9=Z();*/ #1=A();", "x".repeat(150000)),
        ] {
            let s = good
                .replacen("DATA;", "DATA;PLACE", 1)
                .replace("PLACE", &embedded)
                .replace("#1=A('ok');", "");
            assert_eq!(
                pool.install(|| parse(&s)).unwrap().data,
                serial.install(|| parse(&s)).unwrap().data
            );
        }
    }

    #[test]
    fn capacity_hints_leave_complex_and_extended_records_intact() {
        let d = parse("ISO-10303-21;HEADER;ENDSEC;DATA;#1=(DIRECTION() PLANE(#2,#3,#4));#2=ORIENTED_EDGE(*);ENDSEC;END-ISO-10303-21;").unwrap();
        assert!(d.data[&1][0].args.is_empty());
        assert_eq!(d.data[&1][1].args[2], Value::Ref(4));
        assert_eq!(d.data[&2][0].args, [Value::Derived]);
    }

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
