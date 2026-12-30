//! Tells "the same receipt, saved again" from "another receipt of the same wallet".
//! Measured in forge/requirements-261230-1357/evidence/picture-fingerprint.md.

use image::RgbImage;
use image::imageops::{self, FilterType};

/// Fewer different cells than this: the same picture. To be adjusted with real receipts.
pub const SAME_PICTURE_LIMIT: u32 = 25;

/// As many cells as a phone's screen has shape, so that each one is about square.
const COLUMNS: u32 = 128;
const ROWS: u32 = 277;
const CELLS: usize = (COLUMNS * ROWS) as usize;
/// Of 16 steps of brightness. Two steps come from saving again, three do not.
const STEPS_APART: u8 = 3;

/// Width and height, then the brightness of the cells as runs. One byte holds the step (high half) and how
/// often it repeats, 1 to 15 times. For 16 to 271 times the low half is 15 and a second byte follows.
/// A receipt takes about 2 KB.
pub fn of(image: &RgbImage) -> Vec<u8> {
    let grey = imageops::grayscale(image);
    // A plain average of each cell depends on where the cell's edge falls between two pixels, and did not
    // recognise screenshots of 720 pixels after halving. This filter does.
    let grid = imageops::resize(&grey, COLUMNS, ROWS, FilterType::CatmullRom);
    let steps: Vec<u8> = grid.into_raw().iter().map(|b| b >> 4).collect();

    let mut out = Vec::new();
    out.extend(image.width().to_be_bytes());
    out.extend(image.height().to_be_bytes());
    for run in steps.chunk_by(|a, b| a == b) {
        for part in run.chunks(271) {
            let step = part[0] << 4;
            match part.len() as u16 {
                n @ 1..=15 => out.push(step | (n - 1) as u8),
                n => out.extend([step | 15, (n - 16) as u8]),
            }
        }
    }
    out
}

/// In how many cells two pictures differ. The same picture stays below `SAME_PICTURE_LIMIT`.
/// Pictures of different shape differ in every cell, and so does anything that is not a fingerprint.
pub fn difference(a: &[u8], b: &[u8]) -> u32 {
    match (read(a), read(b)) {
        (Some((shape_a, a)), Some((shape_b, b))) if same_shape(shape_a, shape_b) => {
            let apart = a
                .iter()
                .zip(&b)
                .filter(|(a, b)| a.abs_diff(**b) >= STEPS_APART);
            apart.count() as u32
        }
        _ => CELLS as u32,
    }
}

/// Saving a picture smaller rounds its sides, by far less than 1%.
fn same_shape((width_a, height_a): (u32, u32), (width_b, height_b): (u32, u32)) -> bool {
    let a = u128::from(width_a) * u128::from(height_b);
    let b = u128::from(width_b) * u128::from(height_a);
    a.abs_diff(b) * 100 <= a
}

fn read(fingerprint: &[u8]) -> Option<((u32, u32), Vec<u8>)> {
    let (width, rest) = fingerprint.split_first_chunk()?;
    let (height, runs) = rest.split_first_chunk()?;
    let mut steps = Vec::with_capacity(CELLS);
    let mut runs = runs.iter();
    while let Some(byte) = runs.next() {
        let length = match byte & 15 {
            15 => usize::from(*runs.next()?) + 16,
            n => usize::from(n) + 1,
        };
        steps.resize(steps.len() + length, byte >> 4);
    }
    let shape = (u32::from_be_bytes(*width), u32::from_be_bytes(*height));
    (steps.len() == CELLS).then_some((shape, steps))
}
