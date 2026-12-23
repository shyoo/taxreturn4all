//! Brokerage 1099-B CSV importer, PDF form preview extractor, prior-year `.t4a` carryover
//! extractor, and year-over-year comparison.
//!
//! All monetary parsing and arithmetic uses exact integer cents via [`t4a_money::Money`] without
//! floating-point arithmetic. Missing cost basis or holding-period term values are never invented;
//! instead they are left absent and surfaced through explicit [`ImportWarning`] entries.

pub mod csv_1099b;
pub mod pdf_forms;
pub mod prior_year;
pub mod registry;
pub mod yoy;

use serde::{Deserialize, Serialize};
use t4a_session::SessionError;

pub use csv_1099b::{
    CsvImportOptions, CsvImportResult, HoldingTerm, ImportedLot, import_1099b_csv,
    import_1099b_csv_file, parse_csv, parse_money,
};
pub use pdf_forms::{
    ExtractedPdfDocument, PdfDocumentPreviewResult, extract_pdf_plain_text,
    extract_tax_documents_from_pdf_bytes, extract_tax_documents_from_pdf_file,
};
pub use prior_year::{
    CapitalLossCarryover, CarryoverBundle, CharitableCarryoverEntry, DepreciableAssetRollForward,
    RentalPassiveCarryover, extract_carryovers_from_bytes, extract_carryovers_from_file,
    extract_carryovers_from_pdf_bytes, extract_carryovers_from_pdf_file,
    extract_carryovers_from_session,
};
pub use registry::{
    DocumentImporter, ImportExtraction, ImportInput, ImportedDocumentCandidate, ImporterKind,
    ImporterRegistry,
};
pub use yoy::{
    YearOverYearComparison, YearOverYearLine, YoyCategory, compare_sessions,
    compare_with_prior_bytes, compare_with_prior_file,
};

/// Errors produced during import, PDF preview extraction, or prior-year comparison.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ImportError {
    #[error("failed to read {path}: {message}")]
    Io { path: String, message: String },
    #[error("CSV parse error at line {line}, column {column}: {message}")]
    CsvParse {
        line: usize,
        column: usize,
        message: String,
    },
    #[error("CSV input has no header row")]
    EmptyCsv,
    #[error("CSV header contains no recognized Form 1099-B columns")]
    NoRecognizedColumns,
    #[error("PDF parse error: {0}")]
    Pdf(String),
    #[error("prior-year save file is encrypted; a passphrase is required")]
    PassphraseRequired,
    #[error("session error: {0}")]
    Session(#[from] SessionError),
    #[error("serialization error: {0}")]
    Serialization(String),
}

/// Classification of non-fatal warnings emitted during import.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WarningKind {
    MissingBasis,
    MissingProceeds,
    MissingTerm,
    AmbiguousDate,
    NegativeAmount,
    ConflictingFlags,
    WashSaleReviewRequired,
    UnsupportedSpecialTransaction,
    PiiColumnStripped,
    RowColumnCountMismatch,
    CarryoverRowLimitExceeded,
    CarryoverReviewRequired,
}

/// Explicit warning surfaced to the user or caller during import.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportWarning {
    pub kind: WarningKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lot_index: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    pub message: String,
}

impl ImportWarning {
    pub fn new(kind: WarningKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            lot_index: None,
            row: None,
            field: None,
            message: message.into(),
        }
    }

    pub fn for_lot(
        kind: WarningKind,
        lot_index: usize,
        row: usize,
        field: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            lot_index: Some(lot_index),
            row: Some(row),
            field: Some(field.into()),
            message: message.into(),
        }
    }
}
