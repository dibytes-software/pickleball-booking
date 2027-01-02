//! The words of every email, written when it is sent, from the booking as it stands then.
//!
//! What is no longer true by then is not sent and ends as "not_sent". But a paper that was issued always arrives
//! (FR-34): its email then goes out with other words. The rule for each kind:
//!
//! | Kind | Goes out while |
//! |---|---|
//! | checking | the booking still waits or was just approved, and no newer one of these waits. After a reversal: always |
//! | yours | always. Once the booking is not confirmed any more, or a newer one of these brings another paper: only the paper, as "Your invoice" or "Your payment receipt", without a QR code |
//! | not_accepted | the payment is still rejected, and no newer one of these waits |
//! | closed_court | the money for the closed hours still waits for an answer |
//! | new_time | the booking is confirmed, and no newer one of these waits |
//! | new_link | the booking has a link, and no newer one of these waits |
//! | money_back, account_changed, trouble | always |
//! | set_password | its link still works, and no newer link was sent |
//! | todays_bookings | the venue has not closed that day |
//! | waited_long | the payment is still to check |
//!
//! Nobody who was switched off gets an email any more. And when a venue has sent its share of "checking" for today, a
//! new proof causes none: `send`.

use jiff::Timestamp;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use rules::{DiscountKind, Money, PaymentMethod, RejectReason, words};
use serde::de::DeserializeOwned;
use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

use super::look::{self, Piece, Venue};
use crate::bookings::{self, BookingLine};
use crate::{App, Problem, auth, sales, venue};

/// An email that is due, as the sender took it from the table.
pub struct Due {
    pub id: Uuid,
    pub kind: String,
    pub to: Option<String>,
    pub booking: Option<Uuid>,
    pub document: Option<Uuid>,
    pub data: Value,
    pub created_at: Timestamp,
    /// When it is tried again if this try fails.
    pub next_try_at: Timestamp,
    /// There is a newer email of this kind about the same booking, or for the same person. One with the same paper
    /// does not count: it was only sent again.
    pub newer: bool,
    /// It is for a member of staff who was switched off.
    pub switched_off: bool,
}

pub struct Mail {
    /// The name of the venue.
    pub from: String,
    pub subject: String,
    pub html: String,
    pub text: String,
    pub reply_to: Option<String>,
    pub files: Vec<File>,
}

pub struct File {
    pub name: String,
    pub mime: &'static str,
    pub bytes: Vec<u8>,
    /// The name under which the HTML shows the picture.
    pub shown_as: Option<&'static str>,
}

struct Sheet {
    title: String,
    pieces: Vec<Piece>,
}

fn sheet(title: impl Into<String>, pieces: Vec<Piece>) -> Option<Sheet> {
    Some(Sheet {
        title: title.into(),
        pieces,
    })
}

fn say(text: impl Into<String>) -> Piece {
    Piece::Words(text.into())
}

/// The finished email, or `None` when it is no longer true.
pub async fn write(
    app: &App,
    db: &mut PgConnection,
    now: Timestamp,
    due: &Due,
) -> Result<Option<Mail>, Problem> {
    if due.switched_off {
        return Ok(None);
    }
    let (paper, file) = match due.document {
        Some(id) => Some(paper(app, db, id, due.data["reprint"] == true).await?),
        None => None,
    }
    .unzip();
    let booking = match due.booking {
        Some(id) => booking(app, db, id, due.id).await?,
        None => None,
    };
    let writer = Writer {
        site: &app.settings.public_url,
        venue: sender(db).await?,
        paper,
        due,
        now,
    };
    let sheet = match (due.kind.as_str(), &booking) {
        ("checking", Some(b)) => writer.checking(b),
        ("yours", Some(b)) => writer.yours(b),
        ("not_accepted", Some(b)) => writer.not_accepted(b),
        ("closed_court", Some(b)) => writer.closed_court(b),
        ("new_time", Some(b)) => writer.new_time(b),
        ("new_link", Some(b)) => writer.new_link(b),
        ("money_back", Some(b)) => writer.money_back(b),
        ("waited_long", Some(b)) => writer.waited_long(b),
        ("set_password", _) => writer.set_password(),
        ("todays_bookings", _) => writer.todays_bookings(db).await?,
        ("account_changed", _) => writer.account_changed(),
        ("trouble", _) => writer.trouble(),
        _ => None,
    };
    let door = booking.and_then(|b| b.door);
    Ok(sheet.map(|sheet| finished(sheet, &writer.venue, door, file)))
}

fn finished(sheet: Sheet, venue: &Venue, door: Option<String>, paper: Option<File>) -> Mail {
    let shows_code = |piece: &Piece| matches!(piece, Piece::Pass { picture: true, .. });
    let picture = door
        .filter(|_| sheet.pieces.iter().any(shows_code))
        .map(|token| File {
            name: "qr-code.png".into(),
            mime: "image/png",
            bytes: papers::qr_png(&token),
            shown_as: Some(look::DOOR_PICTURE),
        });
    // The name of a court is part of a subject, and a subject is one line.
    let title = sheet.title.replace(char::is_control, " ");
    Mail {
        from: venue.name.clone(),
        html: look::html(&title, &sheet.pieces, venue),
        text: look::text(&title, &sheet.pieces, venue),
        subject: title,
        reply_to: Some(venue.email.clone()).filter(|email| !email.is_empty()),
        files: picture.into_iter().chain(paper).collect(),
    }
}

async fn sender(db: &mut PgConnection) -> sqlx::Result<Venue> {
    let row = sqlx::query_as!(
        Venue,
        "select trade_name as name, public_address as address, phone, email from venue"
    )
    .fetch_optional(db)
    .await?;
    // The first people are invited before the venue has a name.
    Ok(row.unwrap_or_else(|| Venue {
        name: "Court booking".into(),
        address: String::new(),
        phone: String::new(),
        email: String::new(),
    }))
}

struct Booking {
    line: BookingLine,
    /// The private link. Gone 6 months after play.
    link: Option<String>,
    /// What the QR code for the door says.
    door: Option<String>,
    proof_at: Option<Timestamp>,
    /// The card to bring, and what the player pays at the door without it.
    card: Option<(DiscountKind, Money)>,
    /// Closed hours were answered: a new time, money back, or closed with a note.
    answered: bool,
    /// Once money went back: what came in, and what of it went back. What is between them is on the invoice. Extra
    /// money that still stands on the To settle list is in neither.
    sent_back: Option<(Money, Money)>,
}

async fn booking(
    app: &App,
    db: &mut PgConnection,
    id: Uuid,
    email: Uuid,
) -> Result<Option<Booking>, Problem> {
    let Some(line) = bookings::lines(db, &[id]).await?.pop() else {
        return Ok(None);
    };
    let b = sqlx::query!(
        r#"select b.link_secret, b.proof_at, b.discount_kind, b.card_seen_at,
             (select d.token from door_code d where d.booking_id = b.id and d.replaced_at is null) as door,
             (select bool_and(t.closed_at is not null) from to_settle t
              where t.booking_id = b.id and t.why = 'closed_court') as answered,
             (select coalesce(sum(least(p.amount_due + p.refunded_total, coalesce(p.amount_arrived, p.amount_due))), 0)
              from payment p where p.booking_id = b.id and p.decision = 'approved') as "came!",
             (select coalesce(sum(p.refunded_total), 0) from payment p
              where p.booking_id = b.id and p.decision = 'approved') as "went!",
             exists (select from email e where e.id = $2 and e.staff_id is null and e.to_address is distinct from b.email) as "moved!"
           from booking b where b.id = $1"#,
        id,
        email
    )
    .fetch_one(&mut *db)
    .await?;
    if b.moved {
        // The new link must not go to the old address. The next try takes the new one, or ends if there is none.
        return Err(Problem::broken("address corrected while its email left"));
    }
    let card = b.discount_kind.and_then(|kind| kind.parse().ok());
    let without_card = rules::to_pay_without_card(&bookings::paid_for(db, id).await?);
    Ok(Some(Booking {
        link: b
            .link_secret
            .map(|secret| auth::booking_link(app, &line.code, &secret)),
        door: b.door,
        proof_at: b.proof_at.map(|at| at.to_jiff()),
        card: card
            .filter(|_| b.card_seen_at.is_none())
            .map(|kind| (kind, without_card)),
        answered: b.answered.unwrap_or(false),
        sent_back: (b.went > Money::ZERO).then_some((b.came, b.went)),
        line,
    }))
}

impl Booking {
    fn is(&self, states: &[&str]) -> bool {
        states.contains(&self.line.state.as_str())
    }

    fn when(&self) -> String {
        words::day_hours(&self.line.slot.hours)
    }

    fn facts<const N: usize>(&self, more: [(&'static str, String); N]) -> Piece {
        let first = [
            ("Court", self.line.slot.court.clone()),
            ("When", self.when()),
        ];
        Piece::Facts(first.into_iter().chain(more).collect())
    }

    fn code(&self) -> (&'static str, String) {
        ("Booking code", self.line.code.clone())
    }

    fn at_the_door(&self) -> Piece {
        Piece::Pass {
            when: self.when(),
            court: self.line.slot.court.clone(),
            code: self.line.code.clone(),
            picture: self.door.is_some(),
        }
    }

    fn button(&self) -> Option<Piece> {
        let link = self.link.clone()?;
        Some(Piece::Button("Open your booking", link))
    }
}

/// What an email can say about the PDF that goes along.
struct Paper {
    /// "invoice", "credit memo" or "payment receipt".
    name: String,
    issued_at: Timestamp,
    words: &'static str,
    /// One more sentence if it is a copy.
    copy: &'static str,
}

async fn paper(
    app: &App,
    db: &mut PgConnection,
    id: Uuid,
    again: bool,
) -> Result<(Paper, File), Problem> {
    let d = sqlx::query!(
        "select kind, number, issued_at from sales_document where id = $1",
        id
    )
    .fetch_one(db)
    .await?;
    let words = match d.kind.as_str() {
        "invoice" => "Your invoice is attached.",
        "credit_memo" => "The credit memo is attached. It lowers or cancels your invoice.",
        _ => {
            "A payment receipt is attached. It is not a tax invoice. Your paper invoice waits for you at the counter."
        }
    };
    let copy = if again {
        " It is a copy, marked REPRINT."
    } else {
        ""
    };
    let file = File {
        name: sales::file_name(&d.kind, d.number),
        mime: "application/pdf",
        bytes: sales::pdf(app, id, again).await?,
        shown_as: None,
    };
    let paper = Paper {
        name: d.kind.replace('_', " "),
        issued_at: d.issued_at.to_jiff(),
        words,
        copy,
    };
    Ok((paper, file))
}

struct Writer<'a> {
    site: &'a str,
    venue: Venue,
    due: &'a Due,
    now: Timestamp,
    paper: Option<Paper>,
}

impl Writer<'_> {
    /// One value of `Letter::data`.
    fn given<T: DeserializeOwned>(&self, name: &str) -> Option<T> {
        serde_json::from_value(self.due.data.get(name)?.clone()).ok()
    }

    fn reach(&self, ask: &str) -> Piece {
        match self.venue.phone.as_str() {
            "" => say(format!("{ask} Reply to this email.")),
            phone => say(format!("{ask} Reply to this email or call {phone}.")),
        }
    }

    /// The end of every email to a player.
    fn ending(&self, b: &Booking) -> impl Iterator<Item = Piece> {
        let paper = self.paper.as_ref();
        let paper = paper.map(|paper| say(format!("{}{}", paper.words, paper.copy)));
        paper
            .into_iter()
            .chain(b.button())
            .chain([self.reach("Questions?")])
    }

    fn checking(&self, b: &Booking) -> Option<Sheet> {
        let why: Option<String> = self.given("why");
        let why = why.as_deref().unwrap_or("sent");
        let court_is_theirs = b.is(&["to_check", "confirmed"]);
        let no_court = b.is(&["no_court"]);
        if why != "reversed" && self.due.newer {
            return None;
        }
        let words = match why {
            "sent" if court_is_theirs => vec![
                "Your proof has arrived. We check that the money is there, and the court stays yours meanwhile. Your QR code comes with the next email.",
            ],
            "slot_gone" if no_court => vec![
                "Your proof has arrived, but we could not keep the court for you, and we are sorry about that.",
                "We check that the money is there. Then you choose: a new time, or your money back.",
            ],
            "taken_back" if court_is_theirs => vec![
                "We rejected your payment by mistake and took that back. The court is yours again while we check. Your QR code comes with the next email.",
            ],
            "taken_back" if no_court => vec![
                "We rejected your payment by mistake and took that back. The court is no longer free for your time, and we are sorry about that.",
                "We check that the money is there. Then you choose: a new time, or your money back.",
            ],
            "reversed" if court_is_theirs => vec![
                "We have to look at your payment once more, so we took our approval back. A QR code from an earlier email no longer works.",
                "The court stays yours meanwhile. When everything is right, a new QR code comes by email.",
            ],
            "reversed" => vec![
                "We had to look at your payment once more, so we took our approval back. A QR code from an earlier email no longer works.",
            ],
            _ => return None,
        };
        let title = match why {
            "reversed" | "taken_back" => "We are checking your payment again",
            _ => "We are checking your payment",
        };
        let facts = b.facts([("Amount", words::pesos(b.line.total)), b.code()]);
        let pieces = words.into_iter().map(say).chain([facts]);
        sheet(title, pieces.chain(self.ending(b)).collect())
    }

    fn yours(&self, b: &Booking) -> Option<Sheet> {
        if self.due.newer || !b.is(&["confirmed"]) {
            return self.only_the_paper(b);
        }
        let card = b.card.map(|(kind, more)| {
            say(format!(
                "Please bring the card for your discount ({}). Without it, you pay {} more at the door.",
                kind.label(),
                words::pesos(more)
            ))
        });
        // The invoice is over what is left of it, and without the second sum the two would look like a mistake.
        let paid = b.sent_back.map_or(b.line.total, |(came, _)| came);
        let mut facts = vec![("Name", b.line.name.clone()), ("Paid", words::pesos(paid))];
        facts.extend(
            b.sent_back
                .map(|(_, went)| ("Sent back", words::pesos(went))),
        );
        let first = [
            say("Show this QR code at the door. The booking code does the same."),
            b.at_the_door(),
            Piece::Facts(facts),
        ];
        sheet(
            format!("{} is yours", b.line.slot.court),
            first
                .into_iter()
                .chain(card)
                .chain(self.ending(b))
                .collect(),
        )
    }

    /// Between the approval and this moment the booking has changed, but the paper was issued.
    fn only_the_paper(&self, b: &Booking) -> Option<Sheet> {
        let Paper {
            name,
            issued_at,
            copy,
            ..
        } = self.paper.as_ref()?;
        let at = moment(*issued_at);
        let receipt = if name == "payment receipt" {
            " It is not a tax invoice."
        } else {
            ""
        };
        let first = [
            say(format!(
                "The attached {name} of {at} is for the payment that we approved.{receipt}{copy}"
            )),
            say("Your booking has changed since then, and another email tells you about it."),
            Piece::Facts(vec![b.code()]),
        ];
        let last = [self.reach("Questions?")];
        sheet(
            format!("Your {name}"),
            first.into_iter().chain(b.button()).chain(last).collect(),
        )
    }

    fn not_accepted(&self, b: &Booking) -> Option<Sheet> {
        if self.due.newer || !b.is(&["rejected", "refunded"]) {
            return None;
        }
        let note: Option<String> = self.given("note");
        let reason: RejectReason = self.given("reason").unwrap_or(RejectReason::Other);
        let reason = reason.sentence(note.as_deref()).to_owned();
        let pieces = vec![
            say(
                "We could not accept the proof for this booking, so its hours are no longer kept for you.",
            ),
            b.facts([("Reason", reason), b.code()]),
            self.reach(
                "Has the money left your account? Tell us, and we look for it or send it back.",
            ),
            Piece::Button("See free courts", format!("{}/", self.site)),
        ];
        sheet("We could not accept your payment", pieces)
    }

    fn closed_court(&self, b: &Booking) -> Option<Sheet> {
        if b.answered {
            return None;
        }
        let hours: Option<Vec<Timestamp>> = self.given("hours");
        let closed = hours.filter(|h| !h.is_empty());
        let closed = closed.map_or_else(|| b.when(), |h| words::day_hours(&h));
        let mut facts = vec![
            ("Court", b.line.slot.court.clone()),
            ("Closed", closed.clone()),
        ];
        // A block over a part of the booking leaves the rest.
        let kept = b.when();
        let keeps = b.is(&["to_check", "confirmed"]) && kept != closed;
        facts.extend(keeps.then_some(("Still yours", kept)));
        facts.extend(self.given("reason").map(|reason| ("Reason", reason)));
        facts.push(b.code());
        let mut pieces = vec![
            say(
                "We had to close your court, and we are sorry about that. For the closed hours you can have a new time or your money back.",
            ),
            Piece::Facts(facts),
        ];
        if keeps && b.is(&["confirmed"]) {
            pieces.push(say(
                "Your QR code stays good for the hours that are still yours.",
            ));
        }
        pieces.push(self.reach("Which one do you want?"));
        pieces.extend(b.button());
        sheet("We closed your court", pieces)
    }

    fn new_time(&self, b: &Booking) -> Option<Sheet> {
        if self.due.newer || !b.is(&["confirmed"]) {
            return None;
        }
        let first = [
            say(
                "We moved your booking. There is nothing more to pay. Please use this QR code at the door. An older one no longer works.",
            ),
            b.at_the_door(),
            Piece::Facts(vec![("Name", b.line.name.clone())]),
        ];
        sheet(
            "Your new time",
            first.into_iter().chain(self.ending(b)).collect(),
        )
    }

    /// The address of the booking was corrected.
    fn new_link(&self, b: &Booking) -> Option<Sheet> {
        if self.due.newer || b.link.is_none() {
            return None;
        }
        let mut pieces = vec![say(
            "Your booking has this email address now, and with it a new private link. An older link no longer works.",
        )];
        if b.is(&["confirmed"]) {
            pieces.push(say(
                "Please use this QR code at the door. An older one no longer works.",
            ));
            pieces.push(b.at_the_door());
        } else {
            pieces.push(b.facts([b.code()]));
        }
        pieces.extend(self.ending(b));
        sheet("Your booking has a new link", pieces)
    }

    fn money_back(&self, b: &Booking) -> Option<Sheet> {
        let method: Option<PaymentMethod> = self.given("method");
        let number: Option<String> = self.given("reference_number");
        let (words, way) = match method {
            Some(PaymentMethod::Cash) => ("We gave you this amount at the counter.", "Cash"),
            Some(PaymentMethod::Gcash) => (SENT_BACK, "GCash"),
            Some(PaymentMethod::Maya) => (SENT_BACK, "Maya"),
            Some(PaymentMethod::Bank) | None => (SENT_BACK, "Bank transfer"),
        };
        let amount: Option<Money> = self.given("amount");
        let mut facts = Vec::new();
        facts.extend(amount.map(|amount| ("Amount", words::pesos(amount))));
        facts.push(("How", way.to_owned()));
        facts.extend(number.map(|number| ("Reference number", number)));
        facts.push(("For", format!("{}, {}", b.line.slot.court, b.when())));
        facts.push(b.code());
        let first = [say(words), Piece::Facts(facts)];
        sheet(
            "We sent your money back",
            first.into_iter().chain(self.ending(b)).collect(),
        )
    }

    fn set_password(&self) -> Option<Sheet> {
        let link: String = self.given("link")?;
        let purpose: Option<String> = self.given("purpose");
        let (words, lasts) = match purpose.as_deref() {
            Some("invite") => (
                format!(
                    "You can now work at the booking desk of {}. Choose your password to begin.",
                    self.venue.name
                ),
                rules::INVITATION_LASTS,
            ),
            _ => (
                "Someone asked for a new password for your account. If that was not you, do nothing, and your password stays as it is.".to_owned(),
                rules::RESET_LINK_LASTS,
            ),
        };
        let ends = self.due.created_at + lasts;
        if self.due.newer || self.now >= ends {
            return None;
        }
        let ends = moment(ends);
        let pieces = vec![
            say(words),
            Piece::Button("Set your password", link),
            say(format!("The link works once, until {ends}.")),
        ];
        sheet("Set your password", pieces)
    }

    async fn todays_bookings(&self, db: &mut PgConnection) -> Result<Option<Sheet>, Problem> {
        let Some(day) = self.given::<Date>("day") else {
            return Ok(None);
        };
        let hours = venue::opening(db).await?.hours(day);
        if hours.is_none_or(|(_, closes)| self.now >= rules::at_hour(day, closes)) {
            return Ok(None);
        }
        let ids = sqlx::query_scalar!(
            "select b.id from booking b join court c on c.id = b.court_id
             where b.play_day = $1 and b.state in ('confirmed', 'to_check')
             order by b.starts_at, c.position, c.id",
            day.to_sqlx()
        )
        .fetch_all(&mut *db)
        .await?;
        let lines = bookings::lines(db, &ids).await?;
        let at = words::time(self.now);
        let pieces = if lines.is_empty() {
            vec![say(format!("There are no bookings for today at {at}."))]
        } else {
            vec![
                say(format!(
                    "These are all bookings at {at}. If the app cannot be reached, work from this list."
                )),
                Piece::Table {
                    heads: ["Court", "Hours", "Name", "Booking code"],
                    rows: lines.into_iter().map(row_of_today).collect(),
                },
            ]
        };
        let button = Piece::Button("Open the desk", format!("{}/staff", self.site));
        let pieces = pieces.into_iter().chain([button]).collect();
        Ok(sheet(
            format!("Today's bookings, {}", words::day(day)),
            pieces,
        ))
    }

    fn waited_long(&self, b: &Booking) -> Option<Sheet> {
        if !b.is(&["to_check"]) {
            return None;
        }
        let mut facts = vec![("Amount", words::pesos(b.line.total))];
        facts.extend(b.proof_at.map(|at| ("Proof arrived", moment(at))));
        facts.push(("Name", b.line.name.clone()));
        facts.push(("Court", b.line.slot.court.clone()));
        facts.push(("When", b.when()));
        facts.push(b.code());
        let pieces = vec![
            say(
                "Nobody has approved or rejected this payment yet. The court is taken until someone does.",
            ),
            Piece::Facts(facts),
            Piece::Button("Open the desk", format!("{}/staff", self.site)),
        ];
        sheet("A payment has waited 30 minutes", pieces)
    }

    /// A payment account, or the account of somebody who works here.
    fn account_changed(&self) -> Option<Sheet> {
        let what: String = self.given("what")?;
        let pieces = vec![
            say("Every owner gets this email when it changes where players pay or who works here."),
            say(what),
            say(
                "If you do not know about this change, open the settings now, put it right and switch off the staff account behind it.",
            ),
            Piece::Button("Open the settings", format!("{}/staff/settings", self.site)),
        ];
        sheet("An account was changed", pieces)
    }

    fn trouble(&self) -> Option<Sheet> {
        let what: String = self.given("what")?;
        let pieces = vec![
            say(what),
            Piece::Button("Open the desk", format!("{}/staff", self.site)),
        ];
        sheet("The booking app needs your attention", pieces)
    }
}

const SENT_BACK: &str =
    "We sent you this amount. Your account shows it with the same reference number.";

/// "Tue 2 Mar, 5:12 PM"
fn moment(at: Timestamp) -> String {
    format!("{}, {}", words::day(rules::day_of(at)), words::time(at))
}

fn row_of_today(b: BookingLine) -> [String; 4] {
    let name = match b.state.as_str() {
        "to_check" => format!("{} (payment to check)", b.name),
        _ => b.name,
    };
    [b.slot.court, words::hours(&b.slot.hours), name, b.code]
}
