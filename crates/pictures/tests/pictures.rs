#![allow(clippy::unwrap_used)]

use std::io::Cursor;

use ab_glyph::{Font, FontRef, Glyph, ScaleFont, point};
use image::codecs::{jpeg::JpegEncoder, png::PngEncoder, webp::WebPEncoder};
use image::imageops::{self, FilterType};
use image::{
    ExtendedColorType, GrayImage, ImageEncoder, ImageFormat, ImageReader, Rgb, RgbImage, Rgba,
    RgbaImage,
};
use pictures::{MAX_BYTES, PictureError, SAME_PICTURE_LIMIT, difference, take, take_photo};

fn png(image: &RgbImage) -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    image.write_to(&mut out, ImageFormat::Png).unwrap();
    out.into_inner()
}

fn jpeg(image: &RgbImage, quality: u8) -> Vec<u8> {
    let mut out = Vec::new();
    let encoder = JpegEncoder::new_with_quality(&mut out, quality);
    image.write_with_encoder(encoder).unwrap();
    out
}

fn open(bytes: &[u8]) -> RgbImage {
    image::load_from_memory(bytes).unwrap().into_rgb8()
}

#[test]
fn nfr_18_a_program_renamed_to_jpg_is_refused() {
    let windows = [b"MZ\x90\0\x03\0\0\0".as_slice(), &[0; 4000]].concat();
    let linux = [b"\x7fELF\x02\x01\x01\0".as_slice(), &[0; 4000]].concat();
    let page = b"<html><script>alert(1)</script></html>".to_vec();
    let drawing = b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>".to_vec();
    let gif = b"GIF89a\x01\0\x01\0\0\0\0;".to_vec();
    for file in [windows, linux, page, drawing, gif, Vec::new()] {
        assert_eq!(take(&file), Err(PictureError::NotAPicture));
    }
    // The first bytes of a picture do not make a picture.
    let lie = [b"\xff\xd8\xff\xe0MZ".as_slice(), &[0; 4000]].concat();
    assert_eq!(take(&lie), Err(PictureError::Broken));
}

#[test]
fn nfr_18_a_50_mb_file_is_refused_and_so_is_one_byte_too_many() {
    let mut file = jpeg(&RgbImage::from_pixel(60, 40, Rgb([200, 10, 10])), 80);
    file.resize(MAX_BYTES, 0);
    assert_eq!((take(&file).unwrap().width, MAX_BYTES), (60, 10_485_760));
    file.push(0);
    assert_eq!(take(&file), Err(PictureError::TooManyBytes));
    file.resize(50 * 1024 * 1024, 0);
    let error = take(&file).unwrap_err();
    assert_eq!(
        error.to_string(),
        "This file is larger than 10 MB. Send a smaller picture."
    );
}

#[test]
fn nfr_18_a_tiny_file_that_unpacks_to_a_huge_picture_is_refused() {
    // The size stands in the header, five bytes after the marker FF C0. No pixels of that size follow, so
    // "too many pixels" instead of "broken" shows that nothing was unpacked.
    let mut bomb = jpeg(&RgbImage::new(16, 16), 80);
    let frame = bomb.windows(2).position(|w| w == [0xff, 0xc0]).unwrap();
    bomb[frame + 5..frame + 9].copy_from_slice(&[0xff, 0xdc, 0xff, 0xdc]); // 65,500 by 65,500
    assert!(bomb.len() < 2000);
    assert_eq!(take(&bomb), Err(PictureError::TooManyPixels));

    let line = |pixels: u32| {
        let mut out = Vec::new();
        let encoder = PngEncoder::new(&mut out);
        GrayImage::new(pixels, 1)
            .write_with_encoder(encoder)
            .unwrap();
        out
    };
    assert_eq!(take(&line(40_000_001)), Err(PictureError::TooManyPixels));
    assert_eq!(take(&line(40_000_000)).unwrap().width, 2000);
}

/// Orientation 6 (the camera was held upright) and a place in Manila, as a phone writes them.
fn exif() -> (Vec<u8>, Vec<u8>) {
    let place: Vec<u8> = [14, 1, 35, 1, 5820, 100]
        .iter()
        .flat_map(|n: &u32| n.to_le_bytes())
        .collect();
    let mut exif = b"II*\0\x08\0\0\0".to_vec();
    exif.extend([2, 0]);
    exif.extend([0x12, 0x01, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0]);
    exif.extend([0x25, 0x88, 4, 0, 1, 0, 0, 0, 38, 0, 0, 0]);
    exif.extend([0; 4]);
    exif.extend([2, 0]);
    exif.extend([1, 0, 2, 0, 2, 0, 0, 0, b'N', 0, 0, 0]);
    exif.extend([2, 0, 5, 0, 3, 0, 0, 0, 68, 0, 0, 0]);
    exif.extend([0; 4]);
    exif.extend(&place);
    (exif, place)
}

fn write_with_place(mut encoder: impl ImageEncoder, image: &RgbImage) {
    encoder.set_exif_metadata(exif().0).unwrap();
    let (width, height) = image.dimensions();
    encoder
        .write_image(image.as_raw(), width, height, ExtendedColorType::Rgb8)
        .unwrap();
}

#[test]
fn nfr_18_a_picture_with_its_place_is_stored_without_it() {
    let holds = |file: &[u8], what: &[u8]| file.windows(what.len()).any(|w| w == what);
    let place = exif().1;
    // Red on the left. Turned upright, red is on top.
    let image = RgbImage::from_fn(300, 200, |x, _| {
        if x < 150 {
            Rgb([220, 0, 0])
        } else {
            Rgb([0, 0, 220])
        }
    });
    let mut files = [Vec::new(), Vec::new(), Vec::new()];
    write_with_place(JpegEncoder::new(&mut files[0]), &image);
    write_with_place(PngEncoder::new(&mut files[1]), &image);
    write_with_place(WebPEncoder::new_lossless(&mut files[2]), &image);
    for file in files {
        assert!(holds(&file, &place), "the test picture has a place in it");
        let new = take(&file).unwrap();
        assert!(!holds(&new.bytes, &place));
        assert!(!holds(&new.bytes, b"Exif"));
        assert_eq!((new.mime, new.width, new.height), ("image/jpeg", 200, 300));
        let seen = open(&new.bytes);
        assert_eq!(seen.dimensions(), (200, 300));
        assert!(seen.get_pixel(100, 20)[0] > 180 && seen.get_pixel(100, 280)[2] > 180);
    }
}

#[test]
fn a_transparent_picture_lies_on_white() {
    let mut file = Cursor::new(Vec::new());
    RgbaImage::from_pixel(80, 80, Rgba([0, 0, 0, 0]))
        .write_to(&mut file, ImageFormat::Png)
        .unwrap();
    let new = take_photo(&file.into_inner(), 100 * 1024).unwrap();
    assert_eq!(open(&new.bytes).get_pixel(40, 40), &Rgb([255, 255, 255]));
}

#[test]
fn a_photo_keeps_to_the_limit_it_is_given() {
    // Fine noise is the worst that JPEG can get.
    let mut seed = 7u32;
    let noise = RgbImage::from_fn(2400, 1600, |_, _| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let [a, b, c, _] = seed.to_be_bytes();
        Rgb([a, b, c])
    });
    let new = take_photo(&jpeg(&noise, 90), 100 * 1024).unwrap();
    assert!(new.bytes.len() <= 100 * 1024);
    let shape = f64::from(new.width) / f64::from(new.height);
    assert!((1.48..1.52).contains(&shape), "{shape}");
    assert_eq!(
        ImageReader::new(Cursor::new(&new.bytes))
            .with_guessed_format()
            .unwrap()
            .format(),
        Some(ImageFormat::Jpeg)
    );
}

const FONT: &[u8] = include_bytes!("../../papers/fonts/Montserrat-SemiBold.ttf");

struct Pen<'a> {
    font: FontRef<'a>,
    sheet: RgbImage,
}

impl Pen<'_> {
    fn write(&mut self, text: &str, x: f32, y: f32, size: f32, ink: [u8; 3]) {
        let mut at = x;
        for letter in text.chars() {
            let glyph: Glyph = self
                .font
                .glyph_id(letter)
                .with_scale_and_position(size, point(at, y));
            at += self.font.as_scaled(size).h_advance(glyph.id);
            let Some(outline) = self.font.outline_glyph(glyph) else {
                continue;
            };
            let corner = outline.px_bounds().min;
            outline.draw(|dx, dy, cover| {
                let (x, y) = (corner.x as u32 + dx, corner.y as u32 + dy);
                let pixel = self.sheet.get_pixel_mut(x, y);
                for (now, ink) in pixel.0.iter_mut().zip(ink) {
                    *now = (f32::from(*now) * (1.0 - cover) + f32::from(ink) * cover) as u8;
                }
            });
        }
    }
}

/// An invented wallet's receipt over ₱400.00, 1170 by 2532 pixels: blue with a white card, or all white.
fn receipt(blue: bool, from: &str, reference: &str, time: &str) -> RgbImage {
    let ground = if blue { [20, 90, 220] } else { [255; 3] };
    let title = if blue { [255; 3] } else { [20; 3] };
    let sheet = RgbImage::from_fn(1170, 2532, |x, y| {
        let card = (70..1100).contains(&x) && (420..1900).contains(&y);
        Rgb(if card { [255; 3] } else { ground })
    });
    let font = FontRef::try_from_slice(FONT).unwrap();
    let mut pen = Pen { font, sheet };
    pen.write("Sent via wallet", 330.0, 280.0, 78.0, title);
    pen.write("400.00", 300.0, 680.0, 190.0, [30, 40, 60]);
    let rows = [
        ("To", "Baseline Pickleball"),
        ("From", from),
        ("Amount", "PHP 400.00"),
        ("Ref. No.", reference),
        ("Date", time),
    ];
    for (row, (name, value)) in (0u8..).zip(rows) {
        let y = 940.0 + 170.0 * f32::from(row);
        pen.write(name, 130.0, y, 54.0, [120, 125, 135]);
        pen.write(value, 480.0, y, 56.0, [30, 40, 60]);
    }
    pen.sheet
}

fn receipts(blue: bool) -> Vec<RgbImage> {
    [
        ("Ana R.", "1234 567 890123", "Mar 2, 2027 5:06 PM"),
        ("Ana R.", "1234 581 447092", "Mar 2, 2027 5:09 PM"),
        ("Ben T.", "4410 229 316785", "Mar 2, 2027 5:06 PM"),
        ("Mia S.", "9083 164 275510", "Mar 2, 2027 7:41 PM"),
        ("Leo P.", "7720 933 018462", "Mar 3, 2027 6:15 PM"),
    ]
    .map(|(from, reference, time)| receipt(blue, from, reference, time))
    .into()
}

#[test]
fn gv_35_the_same_screenshot_again_is_recognised_and_another_receipt_is_not() {
    for blue in [true, false] {
        let receipts = receipts(blue);
        let first: Vec<_> = receipts.iter().map(|r| take(&png(r)).unwrap()).collect();
        for (sheet, seen) in receipts.iter().zip(&first) {
            let again = take(&png(sheet)).unwrap();
            assert_eq!(again.sha256, seen.sha256);
            assert_eq!(difference(&again.fingerprint, &seen.fingerprint), 0);

            for (width, height, quality) in [(1170, 2532, 85), (737, 1595, 75), (585, 1266, 70)] {
                let copy = imageops::resize(sheet, width, height, FilterType::Lanczos3);
                let copy = take(&jpeg(&copy, quality)).unwrap();
                let cells = difference(&seen.fingerprint, &copy.fingerprint);
                assert_ne!(copy.sha256, seen.sha256);
                // Half the limit, so that real pictures have room.
                assert!(cells < SAME_PICTURE_LIMIT / 2, "{cells} at {width}");
            }
        }
        for (i, a) in first.iter().enumerate() {
            for b in &first[i + 1..] {
                let cells = difference(&a.fingerprint, &b.fingerprint);
                assert!(cells >= SAME_PICTURE_LIMIT, "{cells}");
            }
        }
    }
}

#[test]
fn gv_35_screenshots_of_a_small_phone_are_recognised_too() {
    let receipts = receipts(false);
    let small = |sheet: &RgbImage, w, h| imageops::resize(sheet, w, h, FilterType::Lanczos3);
    let first = take(&png(&small(&receipts[0], 720, 1558))).unwrap();
    let half = take(&jpeg(&small(&receipts[0], 360, 779), 75)).unwrap();
    let other = take(&png(&small(&receipts[1], 720, 1558))).unwrap();
    assert!(difference(&first.fingerprint, &half.fingerprint) < SAME_PICTURE_LIMIT);
    assert!(difference(&first.fingerprint, &other.fingerprint) >= SAME_PICTURE_LIMIT);
}

#[test]
fn gv_35_pictures_of_another_shape_are_never_the_same() {
    let white = |w, h| take(&png(&RgbImage::from_pixel(w, h, Rgb([255; 3])))).unwrap();
    let phone = white(585, 1266);
    let half = white(293, 633);
    assert_eq!(difference(&phone.fingerprint, &half.fingerprint), 0);
    for other in [white(1266, 585), white(600, 600), white(585, 1300)] {
        assert!(difference(&phone.fingerprint, &other.fingerprint) >= SAME_PICTURE_LIMIT);
    }
    assert!(difference(&phone.fingerprint, b"no fingerprint") >= SAME_PICTURE_LIMIT);
}

#[test]
fn a_screenshot_is_stored_small_and_stays_readable() {
    let new = take(&png(&receipts(true)[0])).unwrap();
    assert!(new.bytes.len() <= 200 * 1024);
    assert_eq!((new.width, new.height), (924, 2000));
    assert!(new.fingerprint.len() < 4000);
}

#[test]
fn measure_the_slowest_files() {
    use image::ImageBuffer;
    use std::time::Instant;
    let mut seed = 7u32;
    let mut noise = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    let mut paper = |w: u32, h: u32, amount: u32| {
        RgbImage::from_fn(w, h, |x, y| {
            let n = noise() % amount.max(1);
            Rgb([
                (x * 200 / w + n) as u8,
                (y * 200 / h + n) as u8,
                (90 + n) as u8,
            ])
        })
    };
    let fits = |image: &RgbImage| {
        [90, 80, 70, 60, 50, 40, 30, 20, 10]
            .into_iter()
            .map(|quality| jpeg(image, quality))
            .find(|file| file.len() <= MAX_BYTES)
            .unwrap()
    };
    let screenshot = png(&paper(1170, 2532, 2));
    let phone = fits(&paper(4032, 3024, 50));
    let largest = fits(&paper(8000, 5000, 50));
    let mut deep = ImageBuffer::<Rgba<u16>, Vec<u16>>::new(8000, 5000);
    let mut flat = RgbaImage::new(8000, 5000);
    for (x, y, pixel) in deep.enumerate_pixels_mut() {
        *pixel = Rgba([(x * 8) as u16, (y * 13) as u16, 9, 40_000]);
    }
    for (x, y, pixel) in flat.enumerate_pixels_mut() {
        *pixel = Rgba([(x / 40) as u8, (y / 40) as u8, 9, 160]);
    }
    let mut sixteen = Cursor::new(Vec::new());
    deep.write_with_encoder(PngEncoder::new(&mut sixteen))
        .unwrap();
    let sixteen = sixteen.into_inner();
    let mut webp = Vec::new();
    flat.write_with_encoder(WebPEncoder::new_lossless(&mut webp))
        .unwrap();
    let cut = sixteen[..sixteen.len() - 200].to_vec();
    let mut told = String::new();
    for (name, file) in [
        ("screenshot png", screenshot),
        ("phone 12 MP jpg", phone),
        ("40 MP jpg", largest),
        ("40 MP 16 bit png", sixteen),
        ("40 MP webp", webp),
        ("40 MP png cut", cut),
    ] {
        let mut fastest = f64::MAX;
        let mut how = String::new();
        for _ in 0..3 {
            let start = Instant::now();
            how = match take(&file) {
                Ok(new) => format!("{}x{} {} KB", new.width, new.height, new.bytes.len() / 1024),
                Err(e) => format!("{e:?}"),
            };
            fastest = fastest.min(start.elapsed().as_secs_f64());
        }
        told += &format!(
            "Error: MEASURED {name}: {} KB, {fastest:.2} s, {how}\n",
            file.len() / 1024
        );
    }
    panic!("{told}");
}
