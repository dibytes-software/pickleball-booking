//! What lets somebody in goes out of the download of everything, row by row, while pg_dump writes it (FR-62). The
//! encrypted copies keep it: the venue that comes back from them has to work with the links that its players have.

use std::io::{self, Write};

/// What stands there instead, and the word without which a value may stay. NULL is `\N` in the text of pg_dump.
type Instead = (&'static [u8], Option<&'static [u8]>);

/// Table and column.
const PRIVATE: [(&str, &str, Instead); 4] = [
    ("booking", "link_secret", (br"\N", None)),
    // Links that were replaced. They open nothing any more, but nobody needs them.
    ("booking", "old_links", (b"{}", None)),
    ("staff", "password_hash", (br"\N", None)),
    // Only the emails that bring a link for staff hold one in their data. The others say why, and keep it.
    ("email", "data", (b"{}", Some(br#""link""#))),
];

/// The columns of a table that go, by their place in a row.
type Gone = Vec<(usize, Instead)>;

/// Takes the text of `pg_dump --format=plain` and passes it on without them.
pub struct Redacted<W> {
    into: W,
    /// The line under way. A payment picture is one of 400 KB.
    line: Vec<u8>,
    /// Only while the rows of a table come.
    rows_of: Option<Gone>,
}

impl<W: Write> Redacted<W> {
    pub fn new(into: W) -> Self {
        Self {
            into,
            line: Vec::new(),
            rows_of: None,
        }
    }

    /// Passes on what is left when the last line has no end.
    pub fn finish(mut self) -> io::Result<()> {
        self.pass_on()
    }

    fn pass_on(&mut self) -> io::Result<()> {
        let line = std::mem::take(&mut self.line);
        match &self.rows_of {
            None => self.rows_of = table_begins(&line),
            Some(_) if line == b"\\.\n" => self.rows_of = None,
            Some(gone) if !gone.is_empty() => {
                return self.into.write_all(&without(&line, gone));
            }
            Some(_) => {}
        }
        self.into.write_all(&line)
    }
}

impl<W: Write> Write for Redacted<W> {
    fn write(&mut self, part: &[u8]) -> io::Result<usize> {
        for piece in part.split_inclusive(|byte| *byte == b'\n') {
            self.line.extend_from_slice(piece);
            if piece.ends_with(b"\n") {
                self.pass_on()?;
            }
        }
        Ok(part.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.into.flush()
    }
}

/// `COPY public.staff (id, name, password_hash) FROM stdin;` begins the rows of a table. None for every other line.
fn table_begins(line: &[u8]) -> Option<Gone> {
    let line = std::str::from_utf8(line).ok()?;
    let head = line
        .strip_prefix("COPY public.")?
        .strip_suffix(") FROM stdin;\n")?;
    let (table, columns) = head.split_once(" (")?;
    let instead = |column: &str| {
        let mut all = PRIVATE.iter();
        let found = all.find(|(of, name, _)| (*of, *name) == (table, column));
        found.map(|(_, _, instead)| *instead)
    };
    let columns = columns.split(", ").enumerate();
    Some(
        columns
            .filter_map(|(at, column)| Some((at, instead(column)?)))
            .collect(),
    )
}

/// The same row. A tab or a line break inside a value is written as `\t` or `\n`, so tabs only stand between values.
fn without(row: &[u8], gone: &Gone) -> Vec<u8> {
    let row = row.strip_suffix(b"\n").unwrap_or(row);
    let mut values: Vec<&[u8]> = row.split(|byte| *byte == b'\t').collect();
    for &(at, (instead, only_with)) in gone {
        if let Some(value) = values.get_mut(at)
            && only_with.is_none_or(|word| value.windows(word.len()).any(|part| part == word))
        {
            *value = instead;
        }
    }
    let mut row = values.join(&b'\t');
    row.push(b'\n');
    row
}

#[cfg(test)]
mod tests {
    use super::*;

    /// However the text is cut into pieces on its way.
    #[test]
    fn fr_62_what_lets_somebody_in_goes_and_everything_else_stays() {
        let before = r#"-- a booking
COPY public.booking (id, link_secret, name, old_links) FROM stdin;
1	\\x0102	Ana\tCruz	{"\\\\x0304","\\\\x0506"}
2	\N	COPY public.staff (password_hash) FROM stdin;	{}
\.
COPY public.staff (name, password_hash) FROM stdin;
Ben	made-up-hash
\.
COPY public.email (kind, data) FROM stdin;
set_password	{"link": "https://made.up", "purpose": "invite"}
not_accepted	{"reason": "no money"}
\.
COPY public.court (name, password_hash) FROM stdin;
1	another table
\.
select 1;"#;
        let after = before
            .replace(r"\\x0102", r"\N")
            .replace(r#"{"\\\\x0304","\\\\x0506"}"#, "{}")
            .replace("made-up-hash", r"\N")
            .replace(r#"{"link": "https://made.up", "purpose": "invite"}"#, "{}");
        for size in [1, 7, 10_000] {
            let mut into = Vec::new();
            let mut text = Redacted::new(&mut into);
            for part in before.as_bytes().chunks(size) {
                text.write_all(part).expect("written");
            }
            text.finish().expect("finished");
            assert_eq!(String::from_utf8_lossy(&into), after, "pieces of {size}");
        }
    }
}
