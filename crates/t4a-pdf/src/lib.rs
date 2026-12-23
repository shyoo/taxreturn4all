//! Official tax-form PDF output. See `docs/PDF.md` for the supported contract.

mod fields;
mod fill;
mod load;
mod migrate;
mod package;
pub mod unicode_font;

pub use fields::{FieldInfo, FieldKind, FieldMap, Mapping, NegativeStyle, inspect, read_values};
pub use fill::{FillOptions, FilledForm, PrintedForm, Value, fill, fill_with_options};
pub use load::{load, load_mem};
pub use migrate::{
    MigrationEntry, MigrationReport, MigrationStatus, MigrationSummary, diff_field_map,
    render_migrated_toml,
};
pub use package::{Cover, assemble, assemble_with_options, merge_documents};
pub use unicode_font::UnicodeFont;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Pdf(#[from] lopdf::Error),
    #[error(transparent)]
    Map(#[from] toml::de::Error),
    #[error("unsupported or invalid PDF input: {0}")]
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, Error>;
