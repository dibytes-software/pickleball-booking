//! How an email looks. One list of pieces gives both the HTML and the plain text, so both say the same, and text
//! from people is escaped in this one place.
//!
//! DESIGN.md: emails have no felt and no texture, dark green on white. Mail programs that follow the dark mode of
//! the phone get Baize's felt and foil. Nothing is loaded from outside.

/// The QR code travels along as a picture with this name.
pub const DOOR_PICTURE: &str = "door-code";

pub enum Piece {
    Words(String),
    Facts(Vec<(&'static str, String)>),
    Button(&'static str, String),
    /// The booking code in large letters, below its QR code when the email brings one.
    Code {
        code: String,
        picture: bool,
    },
    Table {
        heads: [&'static str; 4],
        rows: Vec<[String; 4]>,
    },
}

/// Who writes. Without contact details while the first-day setup is not finished.
pub struct Venue {
    pub name: String,
    pub address: String,
    pub phone: String,
    pub email: String,
}

impl Venue {
    /// The last lines of every email.
    fn lines(&self) -> impl Iterator<Item = &str> {
        [&self.name, &self.address, &self.phone, &self.email]
            .into_iter()
            .map(String::as_str)
            .filter(|line| !line.is_empty())
    }
}

pub fn text(title: &str, pieces: &[Piece], venue: &Venue) -> String {
    let mut parts = vec![title.to_owned()];
    parts.extend(pieces.iter().map(|piece| match piece {
        Piece::Words(words) => words.clone(),
        Piece::Facts(facts) => {
            let lines: Vec<_> = facts
                .iter()
                .map(|(name, v)| format!("{name}: {v}"))
                .collect();
            lines.join("\n")
        }
        Piece::Button(name, link) => format!("{name}: {link}"),
        Piece::Code { code, .. } => format!("Booking code: {code}"),
        Piece::Table { heads, rows } => {
            let rows = rows.iter().map(|row| row.join(", "));
            let lines: Vec<_> = std::iter::once(heads.join(", ")).chain(rows).collect();
            lines.join("\n")
        }
    }));
    parts.push(venue.lines().collect::<Vec<_>>().join("\n"));
    parts.join("\n\n") + "\n"
}

const SERIF: &str = "font-family:Newsreader,Georgia,'Times New Roman',serif";
const SANS: &str = "font-family:Montserrat,'Segoe UI',Helvetica,Arial,sans-serif";
/// Only what changes in the dark. The nameplate and the paper with the QR code keep their colours.
const DARK: &str = ":root{color-scheme:light dark;supported-color-schemes:light dark}\
@media (prefers-color-scheme:dark){.page{background:#1f2c2a!important}.ink{color:#ecdcbb!important}\
.soft{color:#dacdae!important}.line{border-color:#a47822!important}.main{background:#c59940!important}\
.main a{color:#0d1313!important}}";

pub fn html(title: &str, pieces: &[Piece], venue: &Venue) -> String {
    let (title, name) = (escaped(title), escaped(&venue.name));
    let body: String = pieces.iter().map(piece_html).collect();
    let foot: Vec<_> = venue.lines().map(escaped).collect();
    let foot = foot.join("<br>");
    format!(
        r##"<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="color-scheme" content="light dark"><meta name="supported-color-schemes" content="light dark">
<title>{title}</title><style>{DARK}</style></head>
<body class="page" style="margin:0;padding:0;background:#ffffff">
<table role="presentation" class="page" width="100%" cellpadding="0" cellspacing="0" border="0" bgcolor="#ffffff" style="background:#ffffff"><tr><td align="center" style="padding:24px 12px 40px">
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" style="max-width:560px">
<tr><td bgcolor="#1f3633" style="background:#1f3633;border-radius:3px;padding:6px">
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0"><tr><td align="center" style="border:1px solid #c59940;padding:18px 12px;{SERIF};font-size:26px;line-height:30px;letter-spacing:0.04em;color:#ecdcbb">{name}</td></tr></table>
</td></tr>
<tr><td align="left" style="padding:32px 8px 0">
<h1 class="ink" style="margin:0 0 18px;{SERIF};font-weight:500;font-size:30px;line-height:35px;color:#1f3633">{title}</h1>
{body}</td></tr>
<tr><td align="left" class="soft line" style="padding:18px 8px 0;border-top:1px solid #ddceb1;{SANS};font-size:14px;line-height:21px;color:#2d4441">{foot}</td></tr>
</table></td></tr></table></body></html>
"##
    )
}

fn piece_html(piece: &Piece) -> String {
    match piece {
        Piece::Words(words) => format!(
            r##"<p class="ink" style="margin:0 0 18px;{SANS};font-size:16px;line-height:25px;color:#1f3633">{}</p>
"##,
            escaped(words)
        ),
        Piece::Facts(facts) => {
            let row = |(name, value): &(&str, String)| {
                let name = cell("th scope=\"row\" width=\"36%\"", SMALL, name);
                format!("<tr>{name}{}</tr>\n", cell("td", PLAIN, value))
            };
            table(&facts.iter().map(row).collect::<String>())
        }
        Piece::Button(name, link) => format!(
            r##"<table role="presentation" cellpadding="0" cellspacing="0" border="0" style="margin:0 0 24px"><tr><td class="main" bgcolor="#1f3633" style="background:#1f3633;border-radius:3px"><a href="{}" style="display:inline-block;padding:14px 24px;{SANS};font-weight:600;font-size:16px;line-height:20px;color:#ecdcbb;text-decoration:none">{}</a></td></tr></table>
"##,
            escaped(link),
            escaped(name)
        ),
        Piece::Code { code, picture } => code_html(&escaped(code), *picture),
        Piece::Table { heads, rows } => {
            let head: String = heads
                .iter()
                .map(|head| cell("th scope=\"col\"", SMALL, head))
                .collect();
            let row = |row: &[String; 4]| {
                let cells: String = row.iter().map(|words| cell("td", PLAIN, words)).collect();
                format!("<tr>{cells}</tr>\n")
            };
            let body: String = rows.iter().map(row).collect();
            table(&format!("<tr>{head}</tr>\n{body}"))
        }
    }
}

/// Class and style of the words in a cell.
type Voice = (&'static str, &'static str);
const PLAIN: Voice = ("ink", "font-size:16px;line-height:24px;color:#1f3633");
const SMALL: Voice = (
    "soft",
    "font-weight:500;font-size:14px;line-height:24px;color:#2d4441",
);

fn cell(tag: &str, (class, style): Voice, words: &str) -> String {
    let words = escaped(words);
    let name = &tag[..2];
    format!(
        r##"<{tag} align="left" valign="top" class="{class} line" style="padding:10px 10px 10px 0;border-top:1px solid #ddceb1;{SANS};{style}">{words}</{name}>"##
    )
}

fn table(rows: &str) -> String {
    format!(
        r##"<table width="100%" cellpadding="0" cellspacing="0" border="0" style="margin:0 0 24px">
{rows}</table>
"##
    )
}

/// A piece of cream paper in both modes, so that a camera can always read it.
fn code_html(code: &str, picture: bool) -> String {
    let picture = if picture {
        format!(
            r##"<img src="cid:{DOOR_PICTURE}" width="240" height="240" alt="QR code for the door" style="display:block;border:0;width:240px;height:240px;{SANS};font-size:14px;color:#1f3633">"##
        )
    } else {
        String::new()
    };
    format!(
        r##"<table role="presentation" cellpadding="0" cellspacing="0" border="0" style="margin:0 0 24px"><tr><td align="center" bgcolor="#f9edd3" style="background:#f9edd3;border:1px solid #ddceb1;border-radius:3px;padding:12px 20px 18px">{picture}<span style="display:block;padding-top:6px;{SANS};font-size:14px;line-height:20px;color:#2d4441">Booking code</span><span style="display:block;{SERIF};font-weight:500;font-size:30px;line-height:36px;letter-spacing:0.04em;color:#1f3633">{code}</span></td></tr></table>
"##
    )
}

pub fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for sign in text.chars() {
        match sign {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(sign),
        }
    }
    out
}
