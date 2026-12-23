//! Open-Closed `DocumentImporter` trait and `ImporterRegistry`.
//!
//! New document or statement importers implement [`DocumentImporter`] and register with
//! [`ImporterRegistry`] without modifying existing importer code or callers.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use t4a_session::Session;
use t4a_session::crypto::{CodecRegistry, MAGIC_HEADER, MAGIC_HEADER_V2};

use crate::{
    CsvImportOptions, ImportError, ImportWarning, extract_carryovers_from_pdf_bytes,
    extract_carryovers_from_session, extract_tax_documents_from_pdf_bytes, import_1099b_csv,
};

/// Broad category of an importer registered in [`ImporterRegistry`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImporterKind {
    Csv1099b,
    PdfForms,
    PriorYearCarryover,
    External,
}

/// Raw bytes and optional metadata passed to [`DocumentImporter::can_handle`] and [`DocumentImporter::extract`].
#[derive(Debug, Clone, Copy)]
pub struct ImportInput<'a> {
    pub bytes: &'a [u8],
    pub filename: Option<&'a str>,
    pub mime_type: Option<&'a str>,
}

impl<'a> ImportInput<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            filename: None,
            mime_type: None,
        }
    }

    pub fn with_filename(mut self, filename: Option<&'a str>) -> Self {
        self.filename = filename;
        self
    }

    pub fn with_mime_type(mut self, mime_type: Option<&'a str>) -> Self {
        self.mime_type = mime_type;
        self
    }

    fn has_extension(&self, ext: &str) -> bool {
        self.filename.is_some_and(|name| {
            name.rsplit_once('.')
                .is_some_and(|(_, e)| e.eq_ignore_ascii_case(ext))
        })
    }
}

/// A candidate source document (W-2, 1099-INT, etc.) produced by an importer before user approval.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportedDocumentCandidate {
    pub kind: String,
    pub owner: String,
    pub boxes: BTreeMap<String, String>,
    pub confidence_notes: Vec<String>,
}

/// Normalized extraction payload returned by any [`DocumentImporter`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportExtraction {
    pub importer_id: String,
    pub importer_kind: ImporterKind,
    pub documents: Vec<ImportedDocumentCandidate>,
    pub facts: BTreeMap<String, t4a_graph::Value>,
    pub source_tax_year: Option<u32>,
    pub warnings: Vec<ImportWarning>,
}

/// Extensible document/data importer contract.
pub trait DocumentImporter: Send + Sync {
    fn id(&self) -> &str;
    fn display_name(&self) -> &str;
    fn kind(&self) -> ImporterKind;
    fn can_handle(&self, input: &ImportInput<'_>) -> bool;
    fn extract(
        &self,
        input: &ImportInput<'_>,
        passphrase: Option<&str>,
    ) -> Result<ImportExtraction, ImportError>;
}

/// Registry of available [`DocumentImporter`] implementations.
#[derive(Default)]
pub struct ImporterRegistry {
    importers: Vec<Box<dyn DocumentImporter>>,
}

impl ImporterRegistry {
    /// Creates an empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a registry pre-populated with all built-in importers.
    pub fn default_registry() -> Self {
        let mut reg = Self::new();
        reg.register(Csv1099bImporter);
        reg.register(PdfFormImporter);
        reg.register(PriorYearCarryoverImporter);
        reg
    }

    /// Registers an importer, replacing any existing importer with the same [`DocumentImporter::id`].
    pub fn register<I>(&mut self, importer: I)
    where
        I: DocumentImporter + 'static,
    {
        self.register_boxed(Box::new(importer));
    }

    /// Registers a boxed importer, replacing any existing importer with the same id.
    pub fn register_boxed(&mut self, importer: Box<dyn DocumentImporter>) {
        let id = importer.id().to_string();
        if let Some(pos) = self.importers.iter().position(|item| item.id() == id) {
            self.importers[pos] = importer;
        } else {
            self.importers.push(importer);
        }
    }

    /// Returns all registered importers in registration order.
    pub fn list(&self) -> Vec<&dyn DocumentImporter> {
        self.importers.iter().map(|i| i.as_ref()).collect()
    }

    /// Finds an importer by its unique identifier.
    pub fn get(&self, id: &str) -> Option<&dyn DocumentImporter> {
        self.importers
            .iter()
            .find(|i| i.id() == id)
            .map(|i| i.as_ref())
    }

    /// Returns all importers whose [`DocumentImporter::can_handle`] returns `true` for `input`.
    pub fn matching<'a>(&'a self, input: &ImportInput<'_>) -> Vec<&'a dyn DocumentImporter> {
        self.importers
            .iter()
            .filter(|i| i.can_handle(input))
            .map(|i| i.as_ref())
            .collect()
    }

    /// Extracts using the first importer matching `input`.
    pub fn extract_first(
        &self,
        input: &ImportInput<'_>,
        passphrase: Option<&str>,
    ) -> Result<ImportExtraction, ImportError> {
        let importer = self.matching(input).into_iter().next().ok_or_else(|| {
            ImportError::Serialization("no registered importer matches input".into())
        })?;
        importer.extract(input, passphrase)
    }
}

/// Built-in importer for brokerage Form 1099-B CSV exports.
pub struct Csv1099bImporter;

impl DocumentImporter for Csv1099bImporter {
    fn id(&self) -> &str {
        "csv-1099b"
    }

    fn display_name(&self) -> &str {
        "Brokerage Form 1099-B CSV"
    }

    fn kind(&self) -> ImporterKind {
        ImporterKind::Csv1099b
    }

    fn can_handle(&self, input: &ImportInput<'_>) -> bool {
        if input.has_extension("csv") {
            return true;
        }
        if input
            .mime_type
            .is_some_and(|m| m.to_ascii_lowercase().contains("csv"))
        {
            return true;
        }
        if input.filename.is_none()
            && input.mime_type.is_none()
            && !input.bytes.starts_with(b"%PDF-")
            && !input.bytes.starts_with(MAGIC_HEADER)
            && !input.bytes.starts_with(b"T4A_ENC_")
        {
            if let Ok(text) = std::str::from_utf8(input.bytes) {
                let first_line = text.lines().next().unwrap_or("");
                let trimmed = first_line.trim_start();
                return !trimmed.starts_with('{') && trimmed.contains(',');
            }
        }
        false
    }

    fn extract(
        &self,
        input: &ImportInput<'_>,
        _passphrase: Option<&str>,
    ) -> Result<ImportExtraction, ImportError> {
        let text = std::str::from_utf8(input.bytes).map_err(|e| ImportError::CsvParse {
            line: 1,
            column: 1,
            message: format!("input is not valid UTF-8: {e}"),
        })?;
        let res = import_1099b_csv(text, CsvImportOptions::default())?;
        Ok(ImportExtraction {
            importer_id: self.id().to_string(),
            importer_kind: self.kind(),
            documents: Vec::new(),
            facts: res.facts,
            source_tax_year: None,
            warnings: res.warnings,
        })
    }
}

/// Built-in importer for local text-based W-2 and 1099 PDF statements.
pub struct PdfFormImporter;

impl DocumentImporter for PdfFormImporter {
    fn id(&self) -> &str {
        "pdf-forms"
    }

    fn display_name(&self) -> &str {
        "Local Tax Form PDF (W-2 / 1099)"
    }

    fn kind(&self) -> ImporterKind {
        ImporterKind::PdfForms
    }

    fn can_handle(&self, input: &ImportInput<'_>) -> bool {
        input.bytes.starts_with(b"%PDF-")
            || input.has_extension("pdf")
            || input
                .mime_type
                .is_some_and(|m| m.eq_ignore_ascii_case("application/pdf"))
    }

    fn extract(
        &self,
        input: &ImportInput<'_>,
        _passphrase: Option<&str>,
    ) -> Result<ImportExtraction, ImportError> {
        let preview = extract_tax_documents_from_pdf_bytes(input.bytes)?;
        let documents = preview
            .documents
            .into_iter()
            .map(|doc| ImportedDocumentCandidate {
                kind: doc.kind,
                owner: "taxpayer".to_string(),
                boxes: doc.boxes,
                confidence_notes: doc.confidence_notes,
            })
            .collect();
        Ok(ImportExtraction {
            importer_id: self.id().to_string(),
            importer_kind: self.kind(),
            documents,
            facts: BTreeMap::new(),
            source_tax_year: None,
            warnings: preview.warnings,
        })
    }
}

/// Built-in importer for prior-year `.t4a` save files or flattened prior-year return PDFs.
pub struct PriorYearCarryoverImporter;

impl DocumentImporter for PriorYearCarryoverImporter {
    fn id(&self) -> &str {
        "prior-year-carryover"
    }

    fn display_name(&self) -> &str {
        "Prior-Year Return Carryovers (.t4a / PDF)"
    }

    fn kind(&self) -> ImporterKind {
        ImporterKind::PriorYearCarryover
    }

    fn can_handle(&self, input: &ImportInput<'_>) -> bool {
        if input.has_extension("t4a")
            || input.bytes.starts_with(MAGIC_HEADER)
            || input.bytes.starts_with(MAGIC_HEADER_V2)
        {
            return true;
        }
        if let Ok(text) = std::str::from_utf8(input.bytes) {
            let trimmed = text.trim_start();
            if trimmed.starts_with('{')
                && trimmed.contains("\"tax_year\"")
                && trimmed.contains("\"jurisdictions\"")
            {
                return true;
            }
        }
        false
    }

    fn extract(
        &self,
        input: &ImportInput<'_>,
        passphrase: Option<&str>,
    ) -> Result<ImportExtraction, ImportError> {
        let bundle = if input.bytes.starts_with(b"%PDF-") || input.has_extension("pdf") {
            extract_carryovers_from_pdf_bytes(input.bytes)?
        } else {
            if CodecRegistry::default_registry().requires_passphrase(input.bytes)
                && passphrase.is_none_or(str::is_empty)
            {
                return Err(ImportError::PassphraseRequired);
            }
            let mut session = Session::new();
            session.open_return_bytes(input.bytes, passphrase)?;
            extract_carryovers_from_session(&session)
        };

        Ok(ImportExtraction {
            importer_id: self.id().to_string(),
            importer_kind: self.kind(),
            documents: Vec::new(),
            facts: bundle.facts,
            source_tax_year: Some(bundle.source_tax_year),
            warnings: bundle.warnings,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::Value;
    use t4a_money::Money;
    use t4a_session::{NewReturnRequest, SetFactRequest};

    struct CustomMockImporter;

    impl DocumentImporter for CustomMockImporter {
        fn id(&self) -> &str {
            "custom-mock"
        }

        fn display_name(&self) -> &str {
            "Custom Mock"
        }

        fn kind(&self) -> ImporterKind {
            ImporterKind::External
        }

        fn can_handle(&self, input: &ImportInput<'_>) -> bool {
            input.has_extension("mock")
        }

        fn extract(
            &self,
            _input: &ImportInput<'_>,
            _passphrase: Option<&str>,
        ) -> Result<ImportExtraction, ImportError> {
            Ok(ImportExtraction {
                importer_id: self.id().to_string(),
                importer_kind: self.kind(),
                documents: vec![ImportedDocumentCandidate {
                    kind: "1099-int".into(),
                    owner: "taxpayer".into(),
                    boxes: BTreeMap::from([("1".into(), "42.00".into())]),
                    confidence_notes: vec!["mock".into()],
                }],
                facts: BTreeMap::new(),
                source_tax_year: Some(2025),
                warnings: Vec::new(),
            })
        }
    }

    #[test]
    fn default_registry_registers_three_builtin_importers() {
        let reg = ImporterRegistry::default_registry();
        let ids: Vec<&str> = reg.list().iter().map(|i| i.id()).collect();
        assert_eq!(ids, vec!["csv-1099b", "pdf-forms", "prior-year-carryover"]);
        assert_eq!(reg.get("csv-1099b").unwrap().kind(), ImporterKind::Csv1099b);
        assert_eq!(reg.get("pdf-forms").unwrap().kind(), ImporterKind::PdfForms);
        assert_eq!(
            reg.get("prior-year-carryover").unwrap().kind(),
            ImporterKind::PriorYearCarryover
        );
    }

    #[test]
    fn registry_extracts_csv_1099b_and_supports_extension_importers() {
        let mut reg = ImporterRegistry::default_registry();
        let csv = b"Description,Date Acquired,Date Sold,Proceeds,Cost Basis,Term,Covered\nETF,2025-01-10,2025-08-01,$1200.00,$1000.00,Short,Yes\n";
        let input = ImportInput::new(csv).with_filename(Some("lots.csv"));
        let extracted = reg.extract_first(&input, None).unwrap();
        assert_eq!(extracted.importer_id, "csv-1099b");
        assert_eq!(extracted.importer_kind, ImporterKind::Csv1099b);
        assert_eq!(
            extracted.facts.get("us.1099-b.0.box1d"),
            Some(&Value::Money(Money::from_dollars(1200)))
        );

        reg.register(CustomMockImporter);
        let mock_input = ImportInput::new(b"anything").with_filename(Some("test.mock"));
        let mock_res = reg.extract_first(&mock_input, None).unwrap();
        assert_eq!(mock_res.importer_id, "custom-mock");
        assert_eq!(mock_res.importer_kind, ImporterKind::External);
        assert_eq!(mock_res.documents.len(), 1);
    }

    #[test]
    fn prior_year_importer_handles_t4a_json_and_encrypted_passphrase_requirement() {
        let reg = ImporterRegistry::default_registry();
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec![],
            })
            .unwrap();
        session
            .set_fact(SetFactRequest {
                id: "us.filing_status".into(),
                value: Some(serde_json::json!("single")),
            })
            .unwrap();
        let bytes = session.save_return_bytes(None).unwrap();
        let input = ImportInput::new(&bytes).with_filename(Some("prior.t4a"));
        let extracted = reg.extract_first(&input, None).unwrap();
        assert_eq!(extracted.importer_id, "prior-year-carryover");
        assert_eq!(extracted.source_tax_year, Some(2025));

        let enc = session.save_return_bytes(Some("secret-pw")).unwrap();
        let enc_input = ImportInput::new(&enc).with_filename(Some("prior.t4a"));
        let err = reg.extract_first(&enc_input, None).unwrap_err();
        assert_eq!(err, ImportError::PassphraseRequired);
        let ok = reg.extract_first(&enc_input, Some("secret-pw")).unwrap();
        assert_eq!(ok.source_tax_year, Some(2025));
    }
}
