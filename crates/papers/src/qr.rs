use std::io::Cursor;

use image::{ImageFormat, Rgb, RgbImage};
use qrcode::{Color, QrCode};

const GREEN: Rgb<u8> = Rgb([0x1f, 0x36, 0x33]);
const CREAM_LIT: Rgb<u8> = Rgb([0xf9, 0xed, 0xd3]);
/// The standard asks for four modules of empty space around the code.
const QUIET: u32 = 4;
/// Wide enough to stay sharp when a phone shows or prints the saved picture.
const MIN_WIDTH: u32 = 720;

/// A QR code as PNG, at least 720 pixels wide.
///
/// # Panics
/// If `text` is longer than a QR code can hold (2,331 bytes). Ours are links of our own making.
pub fn qr_png(text: &str) -> Vec<u8> {
    let code = QrCode::new(text).expect("a link fits into a QR code");
    let modules = code.width() as u32;
    let size = MIN_WIDTH.div_ceil(modules + 2 * QUIET);
    let width = (modules + 2 * QUIET) * size;
    let picture = RgbImage::from_fn(width, width, |x, y| {
        let (x, y) = (
            (x / size).wrapping_sub(QUIET),
            (y / size).wrapping_sub(QUIET),
        );
        let dark = x < modules && y < modules && code[(x as usize, y as usize)] == Color::Dark;
        if dark { GREEN } else { CREAM_LIT }
    });
    let mut png = Cursor::new(Vec::new());
    picture
        .write_to(&mut png, ImageFormat::Png)
        .expect("writing to memory works");
    png.into_inner()
}
