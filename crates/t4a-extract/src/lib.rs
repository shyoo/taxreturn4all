//! Redacting extractor for official 2025 tax return PDF printouts.

pub mod extract;
pub mod matrix;
pub mod output;
pub mod page_id;
mod state_page_id;
pub mod tokens;

pub use extract::{
    DEFAULT_TOLERANCE_PT, ExtractError, extract_and_write, extract_document,
    extract_document_with_tolerance, extract_file, extract_pdf, format_line_id, is_checkbox_token,
    output_line_id, readable_line_ids, select_field, validate_and_normalize_amount,
};
pub use matrix::{Matrix, Rect};
pub use output::{ExtractOutput, OutputError, is_inside_repo};
pub use page_id::{PageClassification, classify_page};
pub use tokens::{TextToken, extract_page_tokens};
