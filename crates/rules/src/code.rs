//! Booking codes such as KT7-42Q.

use crate::input::without_fillers;

/// No B, I, L, O, S, U or Z and no 0 or 1: each looks like another one.
const SIGNS: &[u8; 27] = b"ACDEFGHJKMNPQRTVWXY23456789";

/// `random` is a fresh random number. Another booking may already have the code (there are 387
/// million), so take a new number when the database refuses it.
pub fn booking_code(random: u64) -> String {
    let base = SIGNS.len() as u64;
    let sign = |place: u32| char::from(SIGNS[(random / base.pow(place) % base) as usize]);
    dashed(&(0..6).map(sign).collect::<String>())
}

/// The code as it is stored, from what someone typed: small letters, spaces and a missing dash are
/// fine. `None` when it cannot be a booking code.
pub fn parse_booking_code(typed: &str) -> Option<String> {
    let bare = without_fillers(typed).to_ascii_uppercase();
    let fits = bare.len() == 6 && bare.bytes().all(|sign| SIGNS.contains(&sign));
    fits.then(|| dashed(&bare))
}

fn dashed(six: &str) -> String {
    format!("{}-{}", &six[..3], &six[3..])
}
