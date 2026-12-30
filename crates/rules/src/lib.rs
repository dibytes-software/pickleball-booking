//! The rules of this venue: prices, tax, time limits. No database, no clock, no network.
//!
//! Every function gets the moment it needs as an argument. The numbers and the sentences come
//! from "Rules and exact numbers" and the golden examples GV-1 to GV-57 in `requirements.md`.

mod booking;
mod code;
mod day;
mod door;
pub mod input;
mod keep;
mod money;
mod numbers;
mod opening;
mod payment;
mod staff;
pub mod words;

pub use booking::*;
pub use code::*;
pub use day::*;
pub use door::*;
pub use keep::*;
pub use money::*;
pub use numbers::*;
pub use opening::*;
pub use payment::*;
pub use staff::*;

/// Text from the database or a form that is none of the words an enum knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("Choose one of the options")]
pub struct UnknownWord;

/// An enum that is the same lower-case word in JSON, in the database, printed and parsed.
macro_rules! word_enum {
    ($(#[$about:meta])* $name:ident { $($(#[$note:meta])* $variant:ident = $word:literal,)+ }) => {
        $(#[$about])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($(#[$note])* $variant,)+ }

        impl $name {
            pub const ALL: &[Self] = &[$(Self::$variant),+];

            pub fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $word),+ }
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl std::str::FromStr for $name {
            type Err = $crate::UnknownWord;

            fn from_str(word: &str) -> Result<Self, Self::Err> {
                match word { $($word => Ok(Self::$variant),)+ _ => Err($crate::UnknownWord) }
            }
        }
    };
}
pub(crate) use word_enum;
