//! How an email looks. One list of pieces gives both the HTML and the plain text, so both say the same, and text
//! from people is escaped in this one place.
//!
//! DESIGN.md: an email is Baize's letter, paper in a gilt frame on felt, in plain colours and with one look in light and
//! dark. Nothing is loaded from outside. Mail programs know little: tables for the arrangement, every style on its tag.

/// The QR code travels along as a picture with this name.
pub const DOOR_PICTURE: &str = "door-code";

pub enum Piece {
    Words(String),
    Facts(Vec<(&'static str, String)>),
    Button(&'static str, String),
    /// What opens the door: the time and the court over the QR code and the booking code.
    Pass {
        when: String,
        court: String,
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
        Piece::Pass {
            when, court, code, ..
        } => format!("When: {when}\nCourt: {court}\nBooking code: {code}"),
        Piece::Table { heads, rows } => {
            let rows = rows.iter().map(|row| row.join(", "));
            let lines: Vec<_> = std::iter::once(heads.join(", ")).chain(rows).collect();
            lines.join("\n")
        }
    }));
    parts.push(venue.lines().collect::<Vec<_>>().join("\n"));
    parts.join("\n\n") + "\n"
}

/// Palatino before Georgia, because its figures stand on the line: times, amounts and codes are read from it.
const SERIF: &str =
    "font-family:Newsreader,Palatino,'Palatino Linotype','Book Antiqua',Georgia,serif";
const SANS: &str = "font-family:Montserrat,'Segoe UI',Helvetica,Arial,sans-serif";
/// Where a mail program reads it: no colours of its own, neither for the dark nor for an address it turns into a link,
/// and less room around the words on a phone.
const STYLE: &str = ":root{color-scheme:only light}a[x-apple-data-detectors]{color:inherit!important;\
text-decoration:none!important}@media (max-width:480px){.felt{padding:22px 8px 32px!important}\
.paper{padding:24px 16px 10px!important}}";

pub fn html(title: &str, pieces: &[Piece], venue: &Venue) -> String {
    let (title, name) = (escaped(title), escaped(&venue.name));
    let body: String = pieces.iter().map(piece_html).collect();
    // What a list of emails shows behind the subject.
    let first = pieces.iter().find_map(|piece| match piece {
        Piece::Words(words) => Some(escaped(words)),
        _ => None,
    });
    let first = first.unwrap_or_default();
    let foot = foot_html(venue);
    format!(
        r##"<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="color-scheme" content="only light"><title>{title}</title><style>{STYLE}</style></head>
<body style="margin:0;padding:0;background:#1f2c2a">
<div style="display:none;max-height:0;overflow:hidden">{first}</div>
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" bgcolor="#1f2c2a" style="background:#1f2c2a"><tr><td align="center" class="felt" style="padding:36px 14px 48px">
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" style="max-width:560px">
<tr><td align="center" style="padding:0 8px 22px;{SERIF};font-size:30px;line-height:36px;letter-spacing:0.04em;font-variant:small-caps;color:#ecdcbb">{name}</td></tr>
<tr><td bgcolor="#b68a33" style="background:#b68a33;border-radius:3px;padding:0 10px 10px">
<div style="height:7px;margin:0 14px 8px;border-radius:0 0 7px 7px;background:#e5ba5f;font-size:0;line-height:0">&nbsp;</div>
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0"><tr><td align="left" class="paper" bgcolor="#ecdec3" style="background:#ecdec3;border:1px solid #7a571a;border-radius:10px;padding:36px 36px 18px">
<h1 style="margin:0 0 18px;{SERIF};font-weight:500;font-size:32px;line-height:38px;color:#1f3633;text-align:center">{title}</h1>
{body}</td></tr></table></td></tr>
<tr><td align="center" style="padding:24px 8px 0;{SANS};font-size:14px;line-height:22px;color:#dacdae">{foot}</td></tr>
</table></td></tr></table></body></html>
"##
    )
}

/// The phone number and the email address are links already, or a mail program makes them so, in blue on the dark felt.
fn foot_html(venue: &Venue) -> String {
    let dial: String = venue
        .phone
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '+')
        .collect();
    let link = |to: String, words: &str| {
        let (to, words) = (escaped(&to), escaped(words));
        format!(r##"<a href="{to}" style="color:#dacdae;text-decoration:underline">{words}</a>"##)
    };
    let lines: Vec<_> = venue
        .lines()
        .map(|line| match line {
            line if line == venue.phone => link(format!("tel:{dial}"), line),
            line if line == venue.email => link(format!("mailto:{line}"), line),
            line => escaped(line),
        })
        .collect();
    lines.join("<br>")
}

fn piece_html(piece: &Piece) -> String {
    match piece {
        Piece::Words(words) => format!(
            r##"<p style="margin:0 0 18px;{SANS};font-size:16px;line-height:25px;color:#1f3633">{}</p>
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
            r##"<table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" style="margin:6px 0 24px"><tr><td align="center" bgcolor="#1f3633" style="background:#1f3633;border-radius:3px;padding:4px"><a href="{}" style="display:block;padding:14px 16px;border:1px solid #c59940;{SANS};font-weight:600;font-size:16px;line-height:20px;color:#ecdcbb;text-decoration:none">{}</a></td></tr></table>
"##,
            escaped(link),
            escaped(name)
        ),
        Piece::Pass {
            when,
            court,
            code,
            picture,
        } => pass_html(&escaped(when), &escaped(court), &escaped(code), *picture),
        Piece::Table { heads, rows } => {
            let head: String = heads
                .iter()
                .map(|head| cell("th scope=\"col\"", SMALL, head))
                .collect();
            let row = |row: &[String; 4]| {
                let [more @ .., code] = row;
                let cells: String = more.iter().map(|words| cell("td", PLAIN, words)).collect();
                format!("<tr>{cells}{}</tr>\n", cell("td nowrap", PLAIN, code))
            };
            let body: String = rows.iter().map(row).collect();
            table(&format!("<tr>{head}</tr>\n{body}"))
        }
    }
}

const PLAIN: &str = "font-size:16px;line-height:24px;color:#1f3633";
const SMALL: &str = "font-weight:500;font-size:14px;line-height:24px;color:#2d4441";

fn cell(tag: &str, style: &str, words: &str) -> String {
    let words = escaped(words);
    let name = &tag[..2];
    format!(
        r##"<{tag} align="left" valign="top" style="padding:10px 10px 10px 0;border-top:1px solid #a47822;{SANS};{style}">{words}</{name}>"##
    )
}

fn table(rows: &str) -> String {
    format!(
        r##"<table width="100%" cellpadding="0" cellspacing="0" border="0" style="margin:0 0 24px">
{rows}</table>
"##
    )
}

/// Lighter paper than the letter around it, cut off below the time, so that a camera can always read it.
fn pass_html(when: &str, court: &str, code: &str, picture: bool) -> String {
    let picture = if picture {
        format!(
            r##"<img src="cid:{DOOR_PICTURE}" width="240" height="240" alt="QR code for the door" style="display:block;border:0;width:100%;max-width:240px;height:auto;margin:0 auto;{SANS};font-size:14px;color:#1f3633">"##
        )
    } else {
        String::new()
    };
    format!(
        r##"<table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" bgcolor="#f9edd3" style="margin:0 0 24px;background:#f9edd3;border:1px solid #a47822;border-radius:3px">
<tr><td align="center" style="padding:20px 12px 18px;border-bottom:2px dashed #a47822;{SERIF};font-weight:500;font-size:26px;line-height:32px;color:#1f3633">{when}<span style="display:block;padding-top:4px;{SANS};font-weight:600;font-size:16px;line-height:24px">{court}</span></td></tr>
<tr><td align="center" style="padding:10px 12px 18px">{picture}<span style="display:block;padding-top:6px;{SANS};font-size:14px;line-height:20px;color:#2d4441">Booking code</span><span style="display:block;{SERIF};font-weight:500;font-size:32px;line-height:38px;letter-spacing:0.06em;color:#1f3633">{code}</span></td></tr></table>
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
