//! Pictures that visitors send: checked, made anew, compared.

/// Exactly this many bytes are taken, one more is refused.
pub const MAX_BYTES: usize = 10 * 1024 * 1024;
/// Exactly this many pixels are taken, one more is refused.
pub const MAX_PIXELS: u64 = 40_000_000;
/// Fewer different cells than this: the same picture (evidence/picture-fingerprint.md).
pub const SAME_PICTURE_LIMIT: u32 = 25;

/// The new picture. Nothing of the original file is in it except what can be seen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub bytes: Vec<u8>,
    pub mime: &'static str,
    pub width: u32,
    pub height: u32,
    /// Of the file as it was sent.
    pub sha256: [u8; 32],
    /// For `difference`.
    pub fingerprint: Vec<u8>,
}

/// The texts are for the person who sent the picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PictureError {
    #[error("This file is larger than 10 MB. Take a screenshot and send that.")]
    TooManyBytes,
    #[error("This picture has more than 40 million pixels. Take a screenshot and send that.")]
    TooManyPixels,
    #[error("This is not a JPG, PNG or WebP picture. Send your payment screenshot.")]
    NotAPicture,
    #[error("This picture cannot be opened. Save it again or take a new one, then send that.")]
    Broken,
}

/// Checks a payment screenshot and makes it anew at about 200 KB.
pub fn take(bytes: &[u8]) -> Result<Picture, PictureError> {
    take_photo(bytes, 200 * 1024)
}

/// The same for the venue's photo, payment QR pictures and certificates, at no more than `max_bytes`.
pub fn take_photo(_bytes: &[u8], _max_bytes: usize) -> Result<Picture, PictureError> {
    Err(PictureError::Broken)
}

/// How many cells of two fingerprints differ. The same picture stays below `SAME_PICTURE_LIMIT`.
pub fn difference(_a: &[u8], _b: &[u8]) -> u32 {
    u32::MAX
}
