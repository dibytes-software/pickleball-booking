//! How much memory a picture needs while it is open. As many may be open at once as public/picture_line.rs in the server
//! has places for, and it counts on these numbers.
#![cfg(target_os = "linux")]

use std::fs;
use std::io::Cursor;

use image::{DynamicImage, ImageFormat};

/// The most memory that this process had at one moment, in MB.
fn most() -> u64 {
    let status = fs::read_to_string("/proc/self/status").expect("status");
    let most = status.lines().find_map(|line| line.strip_prefix("VmHWM:"));
    let most = most.and_then(|line| line.trim().strip_suffix(" kB"));
    most.expect("VmHWM").parse::<u64>().expect("a number") / 1024
}

/// A PNG with 16 bits for each color. It needs 9.5 bytes for each pixel, the most of all kinds that can be made here. Of
/// those that can only be read, a JPEG for printing needs 11.5, which still fits.
fn needs(width: u32, height: u32) -> u64 {
    let mut file = Cursor::new(Vec::new());
    DynamicImage::new_rgba16(width, height)
        .write_to(&mut file, ImageFormat::Png)
        .expect("a picture");
    // From here on the kernel counts anew.
    fs::write("/proc/self/clear_refs", "5").expect("forgotten");
    let before = most();
    pictures::take(file.get_ref()).expect("a picture");
    most() - before
}

#[test]
fn nfr_18_open_pictures_fit_into_memory() {
    let ordinary = needs(4_000, (pictures::ORDINARY_PIXELS / 4_000) as u32);
    let largest = needs(8_000, 5_000);
    println!("ordinary: {ordinary} MB, the largest: {largest} MB");
    assert!((50..=160).contains(&ordinary), "{ordinary} MB");
    assert!((150..=480).contains(&largest), "{largest} MB");
}
