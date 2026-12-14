use crate::{Error, Result};
use std::fmt::Write;

const VERSION: &str = ": TRANSMIT FILE created by modeller version 1200000";
const SCHEMA: &str = "SCH_1200000_12006";

pub(crate) fn unpack(input: &str) -> Result<String> {
    if !input
        .bytes()
        .all(|b| matches!(b, b' '..=b'~' | b'\r' | b'\n'))
    {
        return Err(Error::Syntax("non-printing character"));
    }
    let mut text = String::with_capacity(input.len());
    for line in input.split(['\r', '\n']) {
        text.push_str(line.trim_end_matches(' '));
    }
    Ok(text)
}

pub(crate) struct Reader<'a>(pub &'a str);

impl<'a> Reader<'a> {
    pub fn start(text: &'a str) -> Result<Self> {
        let (_, payload) = text
            .split_once("**END_OF_HEADER")
            .ok_or(Error::Syntax("missing header trailer"))?;
        let mut reader = Self(payload.trim_start_matches('*'));
        if reader.take(1)? != "T" {
            return Err(Error::Unsupported("expected text part"));
        }
        let version = reader.counted()?;
        if !version.starts_with(": TRANSMIT FILE created by modeller version ") {
            return Err(Error::Unsupported("modeller signature"));
        }
        let schema = reader.counted()?;
        if !matches!(schema.split('_').collect::<Vec<_>>().as_slice(),
            ["SCH", v, "12006"] if !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
        {
            return Err(Error::Unsupported("schema"));
        }
        if reader.number::<u32>()? != 0 {
            return Err(Error::Unsupported("user fields"));
        }
        Ok(reader)
    }

    // unpack guarantees ASCII, so byte offsets are always character boundaries.
    pub fn take(&mut self, length: usize) -> Result<&'a str> {
        let value = self
            .0
            .get(..length)
            .ok_or(Error::Syntax("truncated field"))?;
        self.0 = &self.0[length..];
        Ok(value)
    }

    fn counted(&mut self) -> Result<&'a str> {
        let length = self.number()?;
        self.take(length)
    }

    pub fn number<T: std::str::FromStr>(&mut self) -> Result<T> {
        let (token, rest) = self.0.split_once(' ').unwrap_or((self.0, ""));
        self.0 = rest;
        token.parse().map_err(|_| Error::Syntax("expected number"))
    }
}

pub(crate) fn wrap(payload: &str) -> Result<String> {
    let mut output = String::from(concat!(
        "**ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz************\n",
        "**PARASOLID !\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~0123456789************\n",
        "**PART1;APPL=OpenKernel;FORMAT=text;GUISE=transmit;\n",
        "**PART2;SCH=SCH_1200000_12006;USFLD_SIZE=0;\n",
        "**PART3;\n",
        "**END_OF_HEADER***************************************************\n",
    ));
    let stream = format!(
        "T{} {VERSION}{} {SCHEMA}0 {payload}1 0",
        VERSION.len(),
        SCHEMA.len()
    );
    let mut remaining = stream.as_str();
    while !remaining.is_empty() {
        let line = remaining[..remaining.len().min(80)].trim_end_matches(' ');
        if line.is_empty() {
            return Err(Error::Unsupported("run of spaces exceeds physical record"));
        }
        writeln!(output, "{line}").unwrap();
        remaining = &remaining[line.len()..];
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn read_counted_prefix_from_fixture() {
        let text = unpack(include_str!("../tests/corpus/sphere.x_t")).unwrap();
        let mut r = Reader::start(&text).unwrap();
        assert_eq!(r.number::<u32>(), Ok(12));
        assert_eq!(r.number::<u32>(), Ok(1));
    }

    #[test]
    fn preserve_delimiters_at_every_wrap_position() {
        for n in 0..81 {
            let payload = format!("{}1e-8 2 ", "0 ".repeat(n));
            let file = wrap(&payload).unwrap();
            assert!(file.lines().all(|s| s.len() <= 80 && !s.ends_with(' ')));
            let text = unpack(&file.replace('\n', "  \r\n")).unwrap();
            assert_eq!(Reader::start(&text).unwrap().0, format!("{payload}1 0"));
        }
    }
}
