//! Tells "the same receipt, saved again" from "another receipt of the same wallet".
//! Measured in forge/requirements-261230-1357/evidence/picture-fingerprint.md.

use image::RgbImage;
use image::imageops::{self, FilterType};

/// Fewer different cells than this: the same picture. To be adjusted with real receipts.
pub const SAME_PICTURE_LIMIT: u32 = 25;

/// As many cells as a phone's screen has shape, so that each one is about square.
const COLUMNS: u32 = 128;
const ROWS: u32 = 277;
const CELLS: u32 = COLUMNS * ROWS;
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
    compare(a, b, CELLS)
}

/// Whether fewer than `limit` cells differ. Stops at the first one too many, so that one picture can be compared with
/// thousands of others.
pub fn is_same(a: &[u8], b: &[u8], limit: u32) -> bool {
    compare(a, b, limit) < limit
}

/// Walks through the runs of both without unpacking them, until `enough` cells differ.
fn compare(a: &[u8], b: &[u8], enough: u32) -> u32 {
    let (Some((shape_a, mut a)), Some((shape_b, mut b))) = (open(a), open(b)) else {
        return CELLS;
    };
    if !same_shape(shape_a, shape_b) {
        return CELLS;
    }
    let (mut run_a, mut run_b) = (a.next(), b.next());
    let (mut cells, mut apart) = (0, 0);
    while let (Some((step_a, left_a)), Some((step_b, left_b))) = (run_a, run_b) {
        let both = left_a.min(left_b);
        cells += both;
        if step_a.abs_diff(step_b) >= STEPS_APART {
            apart += both;
            if apart >= enough {
                return apart;
            }
        }
        run_a = if left_a > both {
            Some((step_a, left_a - both))
        } else {
            a.next()
        };
        run_b = if left_b > both {
            Some((step_b, left_b - both))
        } else {
            b.next()
        };
    }
    if cells == CELLS && run_a.is_none() && run_b.is_none() {
        apart
    } else {
        CELLS
    }
}

/// Saving a picture smaller rounds its sides, by far less than 1%.
fn same_shape((width_a, height_a): (u32, u32), (width_b, height_b): (u32, u32)) -> bool {
    let a = u128::from(width_a) * u128::from(height_b);
    let b = u128::from(width_b) * u128::from(height_a);
    a.abs_diff(b) * 100 <= a
}

/// Width and height, and the runs: a step of brightness and in how many cells it stands.
fn open(fingerprint: &[u8]) -> Option<((u32, u32), impl Iterator<Item = (u8, u32)>)> {
    let (width, rest) = fingerprint.split_first_chunk()?;
    let (height, runs) = rest.split_first_chunk()?;
    let mut bytes = runs.iter();
    let runs = std::iter::from_fn(move || {
        let byte = bytes.next()?;
        let cells = match byte & 15 {
            // Without its second byte it is no fingerprint, and then the sum must not be right.
            15 => bytes.next().map_or(CELLS + 1, |more| u32::from(*more) + 16),
            n => u32::from(n) + 1,
        };
        Some((byte >> 4, cells))
    });
    Some((
        (u32::from_be_bytes(*width), u32::from_be_bytes(*height)),
        runs,
    ))
}
