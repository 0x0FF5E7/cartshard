//! The part of TOML that Cartshard writes: tables, lists of tables, and simple values on one line.
//!
//! Dates, multi-line text, inline tables and dotted keys are refused. One line that is not understood refuses the whole file: half
//! of the settings of the user would be worse than an error.

use std::fmt::Write;

/// A value of a key.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// Between `"` or `'`.
    Text(String),
    /// Decimal, or hexadecimal with `0x`.
    Whole(i64),
    /// With a point or an exponent.
    Real(f64),
    /// `true` or `false`.
    Bool(bool),
    /// On one line, with at most four lists inside each other.
    List(Vec<Value>),
}

/// `[a.b]`, or `[[a.b]]` when it is an item of a list. The values before the first header have an empty path.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    /// `a` and `b` for `[a.b]`.
    pub path: Vec<String>,
    /// `true` with two brackets.
    pub item: bool,
    /// In the order of the file.
    pub values: Vec<(String, Value)>,
}

/// The number of the line that is wrong, from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WrongLine(pub usize);

impl std::fmt::Display for WrongLine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {} is not understood", self.0)
    }
}

impl std::error::Error for WrongLine {}

impl Value {
    /// `None` for another kind of value.
    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            _ => None,
        }
    }

    /// `None` for another kind of value.
    pub fn whole(&self) -> Option<i64> {
        match self {
            Self::Whole(value) => Some(*value),
            _ => None,
        }
    }

    /// Empty for another kind of value.
    pub fn list(&self) -> &[Value] {
        match self {
            Self::List(values) => values,
            _ => &[],
        }
    }
}

impl Table {
    /// An empty table with this header.
    pub fn new(path: &[&str]) -> Self {
        Self {
            path: path.iter().map(|&name| name.to_owned()).collect(),
            ..Self::default()
        }
    }

    /// The value of a key.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.values
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value)
    }

    /// Is this the table with this header?
    pub fn is(&self, path: &[&str]) -> bool {
        self.path == path
    }
}

/// Reads tables in their order. The first one holds the values before any header.
pub fn read(text: &str) -> Result<Vec<Table>, WrongLine> {
    let mut tables = vec![Table::default()];
    for (index, line) in text.lines().enumerate() {
        let wrong = WrongLine(index + 1);
        let mut line = Line(line);
        line.space();
        if line.ended() {
            continue;
        }
        if line.take('[') {
            tables.push(line.header().ok_or(wrong)?);
        } else {
            let (key, value) = line.pair().ok_or(wrong)?;
            let table = tables.last_mut().ok_or(wrong)?;
            if table.get(&key).is_some() {
                return Err(wrong);
            }
            table.values.push((key, value));
        }
        line.space();
        if !line.ended() {
            return Err(wrong);
        }
    }
    Ok(tables)
}

/// Gives the text of a file. [`read`] gives the same tables back.
pub fn write(tables: &[Table]) -> String {
    let mut out = String::new();
    for table in tables {
        if !table.path.is_empty() {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(if table.item { "[[" } else { "[" });
            for (index, name) in table.path.iter().enumerate() {
                if index > 0 {
                    out.push('.');
                }
                write_key(name, &mut out);
            }
            out.push_str(if table.item { "]]\n" } else { "]\n" });
        }
        for (key, value) in &table.values {
            write_key(key, &mut out);
            out.push_str(" = ");
            write_value(value, &mut out);
            out.push('\n');
        }
    }
    out
}

fn write_key(key: &str, out: &mut String) {
    if !key.is_empty() && key.chars().all(plain) {
        out.push_str(key);
    } else {
        write_text(key, out);
    }
}

fn write_text(text: &str, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04X}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn write_value(value: &Value, out: &mut String) {
    match value {
        Value::Text(text) => write_text(text, out),
        Value::Whole(value) => out.push_str(&value.to_string()),
        Value::Real(value) => out.push_str(&format!("{value:?}")),
        Value::Bool(value) => out.push_str(&value.to_string()),
        Value::List(values) => {
            out.push('[');
            for (index, value) in values.iter().enumerate() {
                if index > 0 {
                    out.push_str(", ");
                }
                write_value(value, out);
            }
            out.push(']');
        }
    }
}

/// A character of a key without quotes.
fn plain(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '-'
}

/// What is left of a line.
struct Line<'a>(&'a str);

impl<'a> Line<'a> {
    fn space(&mut self) {
        self.0 = self.0.trim_start_matches([' ', '\t']);
    }

    /// Nothing more, or only a comment.
    fn ended(&self) -> bool {
        self.0.is_empty() || self.0.starts_with('#')
    }

    fn take(&mut self, c: char) -> bool {
        let rest = self.0.strip_prefix(c);
        self.0 = rest.unwrap_or(self.0);
        rest.is_some()
    }

    fn take_while(&mut self, test: impl Fn(char) -> bool) -> &'a str {
        let end = self.0.find(|c| !test(c)).unwrap_or(self.0.len());
        let (word, rest) = self.0.split_at(end);
        self.0 = rest;
        word
    }

    fn header(&mut self) -> Option<Table> {
        let item = self.take('[');
        let mut path = Vec::new();
        loop {
            self.space();
            path.push(self.key()?);
            self.space();
            if !self.take('.') {
                break;
            }
        }
        let closed = self.take(']') && (!item || self.take(']'));
        closed.then_some(Table {
            path,
            item,
            values: Vec::new(),
        })
    }

    fn key(&mut self) -> Option<String> {
        if self.0.starts_with(['"', '\'']) {
            return self.text();
        }
        let key = self.take_while(plain);
        (!key.is_empty()).then(|| key.to_owned())
    }

    fn pair(&mut self) -> Option<(String, Value)> {
        let key = self.key()?;
        self.space();
        if !self.take('=') {
            return None;
        }
        Some((key, self.value(0)?))
    }

    fn value(&mut self, depth: u8) -> Option<Value> {
        self.space();
        if self.0.starts_with(['"', '\'']) {
            return self.text().map(Value::Text);
        }
        if self.take('[') {
            return self.list(depth);
        }
        let word = self.take_while(|c| plain(c) || c == '.' || c == '+');
        match word {
            "true" => return Some(Value::Bool(true)),
            "false" => return Some(Value::Bool(false)),
            _ => {}
        }
        if let Some(digits) = word.strip_prefix("0x") {
            // Without this test, a sign would be accepted.
            let clean = digits.bytes().all(|c| c.is_ascii_hexdigit());
            let value = i64::from_str_radix(digits, 16).ok().filter(|_| clean);
            return value.map(Value::Whole);
        }
        let numeric = |c: char| c.is_ascii_digit() || "+-.eE".contains(c);
        if !word.chars().all(numeric) {
            return None;
        }
        word.parse()
            .map(Value::Whole)
            .or_else(|_| word.parse().map(Value::Real))
            .ok()
    }

    fn list(&mut self, depth: u8) -> Option<Value> {
        if depth == 4 {
            return None;
        }
        let mut values = Vec::new();
        loop {
            self.space();
            if self.take(']') {
                return Some(Value::List(values));
            }
            values.push(self.value(depth + 1)?);
            self.space();
            if !self.take(',') && !self.0.starts_with(']') {
                return None;
            }
        }
    }

    fn text(&mut self) -> Option<String> {
        if self.take('\'') {
            let text = self.take_while(|c| c != '\'').to_owned();
            return self.take('\'').then_some(text);
        }
        self.take('"');
        let mut text = String::new();
        loop {
            text.push_str(self.take_while(|c| c != '"' && c != '\\'));
            if self.take('"') {
                return Some(text);
            }
            if !self.take('\\') {
                return None;
            }
            let c = self.0.chars().next()?;
            self.take(c);
            text.push(match c {
                '"' | '\\' => c,
                'n' => '\n',
                't' => '\t',
                'r' => '\r',
                'u' => self.code(4)?,
                'U' => self.code(8)?,
                _ => return None,
            });
        }
    }

    fn code(&mut self, digits: usize) -> Option<char> {
        let (code, rest) = self.0.split_at_checked(digits)?;
        self.0 = rest;
        if !code.bytes().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        char::from_u32(u32::from_str_radix(code, 16).ok()?)
    }
}

#[cfg(test)]
mod tests {
    use super::Value::{Bool, List, Real, Text, Whole};
    use super::*;

    #[test]
    fn the_examples_of_the_specification_are_read() {
        let tables = read(
            "[game]\nhash = \"sha256:12\"          # only for this exact version\n\n[[cheat]]\nname    = \"Infinite lives\"\naddress = 0x0123             # example\nvalue   = 3\n\n[theme]\ncolors = [\"#FFE9B0\", \"#F0785F\"]   # lightest first\n",
        )
        .unwrap();
        assert_eq!(tables.len(), 4);
        assert!(tables[0].path.is_empty() && tables[0].values.is_empty());
        assert_eq!(tables[1].get("hash"), Some(&Text("sha256:12".into())));
        assert!(tables[2].is(&["cheat"]) && tables[2].item);
        assert_eq!(tables[2].get("address"), Some(&Whole(0x123)));
        assert_eq!(
            tables[3].get("colors"),
            Some(&List(vec![Text("#FFE9B0".into()), Text("#F0785F".into())]))
        );
    }

    #[test]
    fn what_is_written_is_read_back() {
        let tables = vec![
            Table {
                values: vec![
                    ("whole".into(), Whole(-12)),
                    ("real".into(), Real(1.0)),
                    ("yes".into(), Bool(true)),
                    ("text".into(), Text("a \"b\" \\ # é\n\t\u{1}".into())),
                    (
                        "list".into(),
                        List(vec![Whole(1), List(vec![]), Text("],".into())]),
                    ),
                ],
                ..Table::default()
            },
            Table {
                values: vec![("Key W".into(), Text(String::new()))],
                ..Table::new(&["controls", "Pad \"X\". One"])
            },
            Table {
                item: true,
                ..Table::new(&["cheat"])
            },
        ];
        assert_eq!(read(&write(&tables)), Ok(tables));
    }

    #[test]
    fn a_wrong_line_is_named() {
        for (text, line) in [
            ("a = 1\nb", 2),
            ("a = ", 1),
            ("a = \"x", 1),
            ("a = [1", 1),
            ("a = 1 2", 1),
            ("[a", 1),
            ("[a]]", 1),
            ("[[a]", 1),
            ("\n\na = 1979-05-27", 3),
            ("a.b = 1", 1),
            ("a = 1\na = 2", 2),
            ("a = \"\\q\"", 1),
        ] {
            assert_eq!(read(text), Err(WrongLine(line)), "{text}");
        }
    }

    #[test]
    fn deep_lists_and_broken_files_never_crash() {
        assert!(read(&format!("a = {}", "[".repeat(100_000))).is_err());
        let good = "[a.\"b\"]\nc = [1, \"\\u00e9\", true] # x\nd = 0x1F\ne = -1.5\n";
        for place in 0..good.len() {
            for byte in 0..128 {
                let mut bytes = good.as_bytes().to_vec();
                bytes[place] = byte;
                let _ = read(std::str::from_utf8(&bytes).unwrap());
            }
            let _ = read(&good[place..]);
            let _ = read(&good[..place]);
        }
    }
}
