use crate::{Error, Result};

const VERSION: &str = ": TRANSMIT FILE created by modeller version 1200000";
const SCHEMA: &str = "SCH_1200000_12006";

pub(crate) fn unpack(input: &str) -> Result<String> {
    let mut text = String::with_capacity(input.len());
    let mut start = 0;
    for (i, b) in input.bytes().enumerate() {
        match b {
            b' '..=b'~' => {}
            b'\r' | b'\n' => {
                text.push_str(input[start..i].trim_end_matches(' '));
                start = i + 1;
            }
            _ => return Err(Error::Syntax("non-printing character")),
        }
    }
    text.push_str(input[start..].trim_end_matches(' '));
    Ok(text)
}

// Keyword values may contain the trailer spelling, even immediately
// after an escaped semicolon. A doubled caret quotes a literal caret.
pub(crate) fn split_header(text: &str) -> Result<(&str, &str)> {
    const END: &str = "**END_OF_HEADER";
    for (i, _) in text.match_indices(END) {
        let head = &text[..i];
        if let Some(prefix) = head.strip_suffix(';') {
            if prefix.bytes().rev().take_while(|&b| b == b'^').count() % 2 == 1 {
                continue;
            }
        } else if !head.is_empty() {
            continue;
        }
        return Ok((head, text[i + END.len()..].trim_start_matches('*')));
    }
    Err(Error::Syntax("missing header trailer"))
}

pub(crate) struct Reader<'a>(pub &'a str);

impl<'a> Reader<'a> {
    pub fn start(text: &'a str) -> Result<(Self, usize)> {
        let (_, payload) = split_header(text)?;
        let mut reader = Self(payload);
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
        let width = reader.number::<usize>()?;
        if width > 16 {
            return Err(Error::Syntax("user field width"));
        }
        Ok((reader, width))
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
    wrap_fields(payload, 0)
}

pub(crate) fn wrap_fields(payload: &str, width: usize) -> Result<String> {
    let mut output = String::from(concat!(
        "**ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz**************************\n",
        "**PARASOLID !\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~0123456789**************************\n",
        "**PART1;APPL=OpenKernel;FORMAT=text;GUISE=transmit;\n",
        "**PART2;SCH=SCH_1200000_12006;USFLD_SIZE=0;\n",
        "**PART3;\n",
        "**END_OF_HEADER*****************************************************************\n",
    ));
    if width > 0 {
        output = output.replace("USFLD_SIZE=0", &format!("USFLD_SIZE={width}"));
    }
    let stream = format!(
        "T{} {VERSION}{} {SCHEMA}{width} {payload}1 0",
        VERSION.len(),
        SCHEMA.len()
    );
    output.reserve(stream.len() + stream.len() / 75 + 1);
    let mut remaining = stream.as_str();
    while !remaining.is_empty() {
        let line = remaining[..remaining.len().min(80)].trim_end_matches(' ');
        if line.is_empty() {
            return Err(Error::Unsupported("run of spaces exceeds physical record"));
        }
        output.push_str(line);
        output.push('\n');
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
        let (mut r, width) = Reader::start(&text).unwrap();
        assert_eq!(width, 0);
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
            let (reader, _) = Reader::start(&text).unwrap();
            assert_eq!(reader.0, format!("{payload}1 0"));
        }
    }
}

#[cfg(test)]
#[test]
fn physical_padding_and_mixed_terminators() {
    assert_eq!(unpack("a   \nb  \r\n  c   \rd  ").unwrap(), "ab  cd");
    for bad in ["\t", "\x7f", "a\r\nß", "\0"] {
        assert!(unpack(bad).is_err());
    }
}
