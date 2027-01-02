//! Pictures that visitors send: checked, made anew, compared.

use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::{self, FilterType};
use image::metadata::Orientation;
use image::{
    DynamicImage, ImageDecoder, ImageError, ImageFormat, ImageReader, Limits, Rgb, RgbImage,
};
use sha2::{Digest, Sha256};

mod fingerprint;

pub use fingerprint::{SAME_PICTURE_LIMIT, difference, is_same};

/// Exactly this many bytes are taken, one more is refused.
pub const MAX_BYTES: usize = 10 * 1024 * 1024;
/// Exactly this many pixels are taken, one more is refused.
pub const MAX_PIXELS: u64 = 40_000_000;

/// A phone screenshot of 1170 by 2532 pixels becomes 924 by 2000: small print stays readable.
const LONGEST_SIDE: u32 = 2000;

/// Up to here a picture is an ordinary one: every screenshot, and the photos that phones take unless told otherwise. While
/// it is open it needs up to 160 MB, and a larger one up to 480 MB (tests/memory.rs). The caller sees to it that only as
/// many are open at once as there is memory for.
pub const ORDINARY_PIXELS: u64 = 13_000_000;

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
    #[error("This file is larger than 10 MB. Send a smaller picture.")]
    TooManyBytes,
    #[error("This picture has more than 40 million pixels. Send a smaller one.")]
    TooManyPixels,
    #[error("This is not a JPG, PNG or WebP picture. Send one of these.")]
    NotAPicture,
    #[error("This picture cannot be opened. Save it again or take a new one, then send that.")]
    Broken,
}

impl From<ImageError> for PictureError {
    fn from(error: ImageError) -> Self {
        match error {
            ImageError::Limits(_) => Self::TooManyPixels,
            _ => Self::Broken,
        }
    }
}

/// Checks a payment screenshot and makes it anew, at most 200 KB large.
pub fn take(bytes: &[u8]) -> Result<Picture, PictureError> {
    take_photo(bytes, 200 * 1024)
}

/// The same for the venue's photo, payment QR pictures and certificates, at most `max_bytes` large.
pub fn take_photo(bytes: &[u8], max_bytes: usize) -> Result<Picture, PictureError> {
    let seen = open(bytes)?;
    let (width, height, new) = encode(&seen, max_bytes)?;
    Ok(Picture {
        bytes: new,
        mime: "image/jpeg",
        width,
        height,
        sha256: Sha256::digest(bytes).into(),
        fingerprint: fingerprint::of(&seen),
    })
}

/// What the first bytes already tell: how many pixels it has, or that it is too large or no picture. Costs next to
/// nothing.
pub fn look(bytes: &[u8]) -> Result<u64, PictureError> {
    header(bytes).map(|picture| pixels(&picture))
}

fn pixels(picture: &impl ImageDecoder) -> u64 {
    let (width, height) = picture.dimensions();
    u64::from(width) * u64::from(height)
}

/// Reads the file by what is in it, never by its name, and only its header.
fn header(bytes: &[u8]) -> Result<impl ImageDecoder, PictureError> {
    if bytes.len() > MAX_BYTES {
        return Err(PictureError::TooManyBytes);
    }
    let format = image::guess_format(bytes).map_err(|_| PictureError::NotAPicture)?;
    if !matches!(
        format,
        ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP
    ) {
        return Err(PictureError::NotAPicture);
    }
    let mut limits = Limits::no_limits();
    limits.max_alloc = Some(MAX_PIXELS * 8); // four channels of 16 bits
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    reader.limits(limits);

    let decoder = reader.into_decoder()?;
    if pixels(&decoder) > MAX_PIXELS {
        return Err(PictureError::TooManyPixels);
    }
    Ok(decoder)
}

/// What a person sees: upright, on white, and no larger than the next steps need.
fn open(bytes: &[u8]) -> Result<RgbImage, PictureError> {
    let mut decoder = header(bytes)?;
    let (width, height) = decoder.dimensions();
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);

    let mut image = DynamicImage::from_decoder(decoder)?;
    // `thumbnail` needs no memory between input and output. The finer filters do: for a picture of 40,000,000 by
    // 1 pixels they would ask for gigabytes.
    if width.max(height) > 2 * LONGEST_SIDE {
        image = image.thumbnail(2 * LONGEST_SIDE, 2 * LONGEST_SIDE);
    }
    image.apply_orientation(orientation);
    Ok(on_white(image))
}

/// JPEG has no transparency. Without this a transparent QR picture would turn black.
fn on_white(image: DynamicImage) -> RgbImage {
    if !image.color().has_alpha() {
        return image.into_rgb8();
    }
    let image = image.into_rgba8();
    RgbImage::from_fn(image.width(), image.height(), |x, y| {
        let [r, g, b, alpha] = image.get_pixel(x, y).0;
        let alpha = u16::from(alpha);
        Rgb([r, g, b].map(|c| ((u16::from(c) * alpha + 255 * (255 - alpha)) / 255) as u8))
    })
}

/// Lowers the quality first and the size after that, until the file fits.
fn encode(image: &RgbImage, max_bytes: usize) -> Result<(u32, u32, Vec<u8>), PictureError> {
    let mut longest = LONGEST_SIDE;
    while longest >= 100 {
        let small = fit(image, longest);
        for quality in [85, 75, 65, 55] {
            let mut out = Vec::new();
            JpegEncoder::new_with_quality(&mut out, quality).encode_image(&small)?;
            if out.len() <= max_bytes {
                return Ok((small.width(), small.height(), out));
            }
        }
        longest = longest * 4 / 5;
    }
    Err(PictureError::Broken) // only if a caller asks for a few hundred bytes
}

fn fit(image: &RgbImage, longest: u32) -> RgbImage {
    let (width, height) = image.dimensions();
    let now = width.max(height);
    if now <= longest {
        return image.clone();
    }
    let side = |s: u32| (s * longest / now).max(1);
    imageops::resize(image, side(width), side(height), FilterType::CatmullRom)
}
