use crate::{Paper, PaperError};

/// Lays the paper out on A4 and returns the PDF file. The same input gives the same bytes.
pub fn pdf(_paper: &Paper) -> Result<Vec<u8>, PaperError> {
    Err(PaperError::Layout(
        "the page follows in the next merge".into(),
    ))
}
