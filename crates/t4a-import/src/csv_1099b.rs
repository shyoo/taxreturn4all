//! Pure-Rust RFC-4180 CSV parser and Form 1099-B brokerage lot importer.
//!
//! Converts brokerage realized gain/loss and 1099-B CSV exports into typed [`ImportedLot`]
//! records and `us.1099-b.<n>.*` facts compatible with `t4a-fed-2025`'s capital transaction rules.
//!
//! Invariants enforced by this module:
//! - Missing cost basis is never invented as `$0`; `box1e` is omitted and an [`ImportWarning`]
//!   is emitted.
//! - Missing holding-period term (`short` / `long`) is never guessed from dates.
//! - PII columns (account numbers, TINs/SSNs, taxpayer/recipient names) are stripped and ignored.
//! - All dollar values are parsed into [`t4a_money::Money`] using integer cents without floats.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use t4a_graph::{Date, Value};
use t4a_money::Money;

use crate::{ImportError, ImportWarning, WarningKind};

/// Options controlling Form 1099-B CSV import behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CsvImportOptions {
    /// Starting index `<n>` for `us.1099-b.<n>.*` facts (default `0`).
    pub start_index: usize,
    /// Whether the taxpayer has completed cross-account/spouse/IRA wash-sale review.
    /// Defaults to `false` so imported lots require explicit confirmation before filing.
    pub wash_sale_reviewed: bool,
}

/// Holding period classification for Form 1099-B box 2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HoldingTerm {
    Short,
    Long,
    Ordinary,
}

impl HoldingTerm {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Short => "short",
            Self::Long => "long",
            Self::Ordinary => "ordinary",
        }
    }
}

/// A single Form 1099-B lot parsed from a brokerage CSV row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportedLot {
    pub index: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date_acquired: Option<Date>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date_acquired_raw: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date_sold: Option<Date>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date_sold_raw: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proceeds: Option<Money>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_basis: Option<Money>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accrued_market_discount: Option<Money>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wash_sale_disallowed: Option<Money>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub federal_tax_withheld: Option<Money>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state_tax_withheld: Option<Money>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub term: Option<HoldingTerm>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub covered: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form_8949_box: Option<char>,
    pub collectible: bool,
    pub qof: bool,
    pub records_complete: bool,
    pub wash_sale_reviewed: bool,
}

/// Result of importing a Form 1099-B CSV export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CsvImportResult {
    pub lots: Vec<ImportedLot>,
    pub facts: BTreeMap<String, Value>,
    pub warnings: Vec<ImportWarning>,
    pub stripped_pii_columns: Vec<String>,
}

/// Parses an RFC-4180 CSV string into rows of trimmed field strings.
///
/// Supports quoted fields, escaped `""` quotes, embedded commas and newlines inside quotes,
/// CRLF and LF line endings, and optional UTF-8 BOM. Completely empty rows are omitted.
pub fn parse_csv(input: &str) -> Result<Vec<Vec<String>>, ImportError> {
    let input = input.strip_prefix('\u{FEFF}').unwrap_or(input);

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum State {
        StartField,
        UnquotedField,
        QuotedField,
        AfterClosingQuote,
    }

    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut current_row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut state = State::StartField;

    let mut line = 1usize;
    let mut col = 0usize;
    let mut chars = input.chars().peekable();

    let finish_field = |current_row: &mut Vec<String>, field: &mut String| {
        current_row.push(field.trim().to_string());
        field.clear();
    };

    let finish_row = |rows: &mut Vec<Vec<String>>, current_row: &mut Vec<String>| {
        if !current_row.iter().all(|c| c.is_empty()) {
            rows.push(std::mem::take(current_row));
        } else {
            current_row.clear();
        }
    };

    while let Some(ch) = chars.next() {
        col += 1;
        match state {
            State::StartField => match ch {
                '"' => state = State::QuotedField,
                ',' => {
                    finish_field(&mut current_row, &mut field);
                }
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    finish_field(&mut current_row, &mut field);
                    finish_row(&mut rows, &mut current_row);
                    line += 1;
                    col = 0;
                }
                '\n' => {
                    finish_field(&mut current_row, &mut field);
                    finish_row(&mut rows, &mut current_row);
                    line += 1;
                    col = 0;
                }
                _ => {
                    field.push(ch);
                    state = State::UnquotedField;
                }
            },
            State::UnquotedField => match ch {
                ',' => {
                    finish_field(&mut current_row, &mut field);
                    state = State::StartField;
                }
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    finish_field(&mut current_row, &mut field);
                    finish_row(&mut rows, &mut current_row);
                    state = State::StartField;
                    line += 1;
                    col = 0;
                }
                '\n' => {
                    finish_field(&mut current_row, &mut field);
                    finish_row(&mut rows, &mut current_row);
                    state = State::StartField;
                    line += 1;
                    col = 0;
                }
                '"' => {
                    return Err(ImportError::CsvParse {
                        line,
                        column: col,
                        message: "unexpected quote inside unquoted field".into(),
                    });
                }
                _ => field.push(ch),
            },
            State::QuotedField => match ch {
                '"' => {
                    if chars.peek() == Some(&'"') {
                        chars.next();
                        col += 1;
                        field.push('"');
                    } else {
                        state = State::AfterClosingQuote;
                    }
                }
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                        field.push('\n');
                    } else {
                        field.push('\r');
                    }
                    line += 1;
                    col = 0;
                }
                '\n' => {
                    field.push('\n');
                    line += 1;
                    col = 0;
                }
                _ => field.push(ch),
            },
            State::AfterClosingQuote => match ch {
                ',' => {
                    finish_field(&mut current_row, &mut field);
                    state = State::StartField;
                }
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    finish_field(&mut current_row, &mut field);
                    finish_row(&mut rows, &mut current_row);
                    state = State::StartField;
                    line += 1;
                    col = 0;
                }
                '\n' => {
                    finish_field(&mut current_row, &mut field);
                    finish_row(&mut rows, &mut current_row);
                    state = State::StartField;
                    line += 1;
                    col = 0;
                }
                ' ' | '\t' => {}
                _ => {
                    return Err(ImportError::CsvParse {
                        line,
                        column: col,
                        message: format!("unexpected character {ch:?} after closing quote"),
                    });
                }
            },
        }
    }

    match state {
        State::QuotedField => {
            return Err(ImportError::CsvParse {
                line,
                column: col,
                message: "unclosed quoted field at end of input".into(),
            });
        }
        State::UnquotedField | State::AfterClosingQuote => {
            finish_field(&mut current_row, &mut field);
            finish_row(&mut rows, &mut current_row);
        }
        State::StartField => {
            if !current_row.is_empty() {
                finish_field(&mut current_row, &mut field);
                finish_row(&mut rows, &mut current_row);
            }
        }
    }

    Ok(rows)
}

/// Parses a monetary string into exact [`Money`] without floating-point arithmetic.
///
/// Accepts optional `$`, commas, leading `+`/`-`, and accounting parentheses `(1,234.56)` or
/// `($1,234.56)` / `$(1,234.56)`.
pub fn parse_money(raw: &str) -> Result<Money, t4a_money::ParseError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(t4a_money::ParseError::Empty);
    }

    // Handle `$(1,234.56)` and `-$1,234.56` / `$-1,234.56` / `$ 1,234.56` before delegating
    // to `Money::from_str`.
    let (negative, body) = if let Some(inner) = trimmed
        .strip_prefix('$')
        .map(str::trim)
        .and_then(|s| s.strip_prefix('(').and_then(|t| t.strip_suffix(')')))
    {
        (true, inner.trim())
    } else if let Some(inner) = trimmed.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
        let inner = inner.trim();
        (true, inner.strip_prefix('$').unwrap_or(inner).trim())
    } else if let Some(rest) = trimmed.strip_prefix('-') {
        let rest = rest.trim();
        (true, rest.strip_prefix('$').unwrap_or(rest).trim())
    } else if let Some(rest) = trimmed
        .strip_prefix('$')
        .map(str::trim)
        .and_then(|s| s.strip_prefix('-'))
    {
        (true, rest.trim())
    } else {
        let rest = trimmed.strip_prefix('+').unwrap_or(trimmed).trim();
        let rest = rest.strip_prefix('$').unwrap_or(rest).trim();
        (false, rest)
    };

    let parsed: Money = body.parse()?;
    Ok(if negative { -parsed } else { parsed })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ColumnKind {
    Description,
    Symbol,
    DateAcquired,
    DateSold,
    Proceeds,
    CostBasis,
    MarketDiscount,
    WashSaleDisallowed,
    Term,
    Covered,
    Noncovered,
    Form8949Box,
    Collectible,
    Qof,
    FedWithheld,
    StateWithheld,
}

fn normalize_header(header: &str) -> String {
    let mut out = String::with_capacity(header.len());
    let mut prev_space = true;
    for ch in header.chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_alphanumeric() {
            out.push(lower);
            prev_space = false;
        } else if !prev_space {
            out.push(' ');
            prev_space = true;
        }
    }
    out.trim().to_string()
}

fn is_pii_header(norm: &str) -> bool {
    const EXACT_PII: &[&str] = &[
        "account",
        "account number",
        "account no",
        "account id",
        "account name",
        "account holder",
        "acct",
        "acct number",
        "acct no",
        "acct id",
        "acct name",
        "ssn",
        "tin",
        "ein",
        "fein",
        "tax id",
        "taxpayer id",
        "taxpayer",
        "taxpayer name",
        "recipient",
        "recipient name",
        "recipient tin",
        "recipient ssn",
        "recipient account",
        "payer tin",
        "owner name",
        "name",
        "first name",
        "last name",
        "address",
        "street",
        "email",
        "phone",
    ];
    if EXACT_PII.contains(&norm) {
        return true;
    }
    norm.contains("account number")
        || norm.contains("acct number")
        || norm.contains("account no")
        || norm.contains("acct no")
        || norm.contains("taxpayer")
        || norm.contains("recipient tin")
        || norm.contains("recipient ssn")
        || norm.ends_with(" ssn")
        || norm.ends_with(" tin")
}

fn classify_header(norm: &str) -> Option<ColumnKind> {
    match norm {
        "description"
        | "description of property"
        | "box 1a"
        | "box1a"
        | "1a"
        | "security description"
        | "property"
        | "property description"
        | "asset"
        | "asset name"
        | "investment"
        | "security name" => Some(ColumnKind::Description),

        "symbol" | "ticker" | "ticker symbol" | "security" => Some(ColumnKind::Symbol),

        "date acquired"
        | "acquired"
        | "date of acquisition"
        | "acquisition date"
        | "purchase date"
        | "open date"
        | "box 1b"
        | "box1b"
        | "1b"
        | "date acquired box 1b" => Some(ColumnKind::DateAcquired),

        "date sold"
        | "date sold or disposed"
        | "sold"
        | "sale date"
        | "date of sale"
        | "close date"
        | "disposition date"
        | "box 1c"
        | "box1c"
        | "1c"
        | "date sold or disposed box 1c" => Some(ColumnKind::DateSold),

        "proceeds" | "gross proceeds" | "sales proceeds" | "sale proceeds" | "net proceeds"
        | "box 1d" | "box1d" | "1d" | "proceeds box 1d" => Some(ColumnKind::Proceeds),

        "cost basis"
        | "cost or other basis"
        | "cost"
        | "basis"
        | "adjusted cost basis"
        | "box 1e"
        | "box1e"
        | "1e"
        | "cost or other basis box 1e" => Some(ColumnKind::CostBasis),

        "accrued market discount" | "market discount" | "box 1f" | "box1f" | "1f" => {
            Some(ColumnKind::MarketDiscount)
        }

        "wash sale"
        | "wash sale loss disallowed"
        | "wash sale disallowed"
        | "wash disallowed"
        | "wash sale adjustment"
        | "box 1g"
        | "box1g"
        | "1g"
        | "wash sale loss disallowed box 1g" => Some(ColumnKind::WashSaleDisallowed),

        "term" | "holding period" | "short long" | "short or long" | "gain loss term" | "type"
        | "box 2" | "box2" | "2" => Some(ColumnKind::Term),

        "covered"
        | "covered security"
        | "covered status"
        | "basis reported to irs"
        | "reported to irs"
        | "box 12"
        | "box12"
        | "12" => Some(ColumnKind::Covered),

        "noncovered" | "non covered" | "noncovered security" | "box 5" | "box5" | "5" => {
            Some(ColumnKind::Noncovered)
        }

        "form 8949 box" | "form 8949 category" | "8949 box" | "8949 category" | "form 8949"
        | "box" | "category" | "irs box" => Some(ColumnKind::Form8949Box),

        "collectible" | "collectibles" | "box 3 collectibles" | "box3 collectibles" => {
            Some(ColumnKind::Collectible)
        }

        "qof" | "qualified opportunity fund" | "box 3 qof" | "box3 qof" => Some(ColumnKind::Qof),

        "federal tax withheld"
        | "federal income tax withheld"
        | "fed tax withheld"
        | "box 4"
        | "box4" => Some(ColumnKind::FedWithheld),

        "state tax withheld" | "state income tax withheld" | "box 16" | "box16" => {
            Some(ColumnKind::StateWithheld)
        }

        _ => None,
    }
}

fn is_missing_marker(raw: &str) -> bool {
    let norm = raw.trim().to_ascii_lowercase();
    norm.is_empty()
        || matches!(
            norm.as_str(),
            "n/a" | "na" | "--" | "-" | "none" | "unknown" | "missing" | "unreported"
        )
}

fn parse_date_field(raw: &str) -> Option<Date> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(d) = trimmed.parse::<Date>() {
        return Some(d);
    }
    let sep = if trimmed.contains('/') {
        '/'
    } else if trimmed.contains('-') {
        '-'
    } else {
        return None;
    };
    let parts: Vec<&str> = trimmed.split(sep).collect();
    if parts.len() != 3 {
        return None;
    }
    let a: i32 = parts[0].parse().ok()?;
    let b: i32 = parts[1].parse().ok()?;
    let c: i32 = parts[2].parse().ok()?;

    // YYYY/MM/DD vs MM/DD/YYYY or MM-DD-YYYY
    if parts[0].len() == 4 {
        Date::from_ymd(a, u8::try_from(b).ok()?, u8::try_from(c).ok()?).ok()
    } else if parts[2].len() == 4 {
        Date::from_ymd(c, u8::try_from(a).ok()?, u8::try_from(b).ok()?).ok()
    } else {
        None
    }
}

fn parse_term(raw: &str) -> Option<HoldingTerm> {
    match normalize_header(raw).as_str() {
        "short" | "short term" | "st" | "s" => Some(HoldingTerm::Short),
        "long" | "long term" | "lt" | "l" => Some(HoldingTerm::Long),
        "ordinary" | "ord" => Some(HoldingTerm::Ordinary),
        _ => None,
    }
}

fn parse_bool_flag(raw: &str) -> Option<bool> {
    match normalize_header(raw).as_str() {
        "true" | "yes" | "y" | "1" | "covered" | "reported" | "x" => Some(true),
        "false" | "no" | "n" | "0" | "noncovered" | "non covered" | "unreported" => Some(false),
        _ => None,
    }
}

fn parse_8949_box(raw: &str) -> Option<char> {
    let norm = normalize_header(raw);
    let token = norm.strip_prefix("box ").unwrap_or(&norm);
    let token = token.strip_prefix("8949 ").unwrap_or(token);
    let token = token.strip_prefix("category ").unwrap_or(token);
    if token.len() == 1 {
        let ch = token.chars().next()?.to_ascii_uppercase();
        if matches!(ch, 'A'..='F' | 'I' | 'L') {
            return Some(ch);
        }
    }
    None
}

/// Reads and imports a Form 1099-B CSV file from disk.
pub fn import_1099b_csv_file(
    path: impl AsRef<Path>,
    options: CsvImportOptions,
) -> Result<CsvImportResult, ImportError> {
    let path_ref = path.as_ref();
    let content = fs::read_to_string(path_ref).map_err(|e| ImportError::Io {
        path: path_ref.display().to_string(),
        message: e.to_string(),
    })?;
    import_1099b_csv(&content, options)
}

/// Parses and imports a Form 1099-B CSV string into [`ImportedLot`]s and `us.1099-b.<n>.*` facts.
pub fn import_1099b_csv(
    csv_text: &str,
    options: CsvImportOptions,
) -> Result<CsvImportResult, ImportError> {
    let rows = parse_csv(csv_text)?;
    let Some(header_row) = rows.first() else {
        return Err(ImportError::EmptyCsv);
    };

    let mut column_map: Vec<Option<ColumnKind>> = Vec::with_capacity(header_row.len());
    let mut stripped_pii_columns = Vec::new();
    let mut warnings = Vec::new();
    let mut recognized_count = 0usize;

    for raw_header in header_row {
        let norm = normalize_header(raw_header);
        if is_pii_header(&norm) {
            stripped_pii_columns.push(raw_header.clone());
            column_map.push(None);
        } else {
            let kind = classify_header(&norm);
            if kind.is_some() {
                recognized_count += 1;
            }
            column_map.push(kind);
        }
    }

    if !stripped_pii_columns.is_empty() {
        warnings.push(ImportWarning::new(
            WarningKind::PiiColumnStripped,
            format!(
                "Stripped {} PII column(s): {}",
                stripped_pii_columns.len(),
                stripped_pii_columns.join(", ")
            ),
        ));
    }

    if recognized_count == 0 {
        return Err(ImportError::NoRecognizedColumns);
    }

    let mut lots = Vec::new();
    let mut facts = BTreeMap::new();

    for (data_offset, row) in rows.iter().skip(1).enumerate() {
        let row_num = data_offset + 2;
        let lot_index = options.start_index + data_offset;

        if row.len() != header_row.len() {
            warnings.push(ImportWarning::for_lot(
                WarningKind::RowColumnCountMismatch,
                lot_index,
                row_num,
                "row",
                format!(
                    "Row {row_num} has {} column(s), expected {}",
                    row.len(),
                    header_row.len()
                ),
            ));
        }

        let lot = parse_lot_row(lot_index, row_num, row, &column_map, options, &mut warnings);
        emit_lot_facts(&lot, &mut facts);
        lots.push(lot);
    }

    Ok(CsvImportResult {
        lots,
        facts,
        warnings,
        stripped_pii_columns,
    })
}

fn parse_lot_row(
    lot_index: usize,
    row_num: usize,
    row: &[String],
    column_map: &[Option<ColumnKind>],
    options: CsvImportOptions,
    warnings: &mut Vec<ImportWarning>,
) -> ImportedLot {
    let mut description: Option<String> = None;
    let mut symbol: Option<String> = None;
    let mut date_acquired: Option<Date> = None;
    let mut date_acquired_raw: Option<String> = None;
    let mut date_sold: Option<Date> = None;
    let mut date_sold_raw: Option<String> = None;
    let mut proceeds: Option<Money> = None;
    let mut cost_basis: Option<Money> = None;
    let mut accrued_market_discount: Option<Money> = None;
    let mut wash_sale_disallowed: Option<Money> = None;
    let mut federal_tax_withheld: Option<Money> = None;
    let mut state_tax_withheld: Option<Money> = None;
    let mut explicit_term: Option<HoldingTerm> = None;
    let mut explicit_covered: Option<bool> = None;
    let mut explicit_noncovered: Option<bool> = None;
    let mut form_8949_box: Option<char> = None;
    let mut collectible = false;
    let mut qof = false;
    let mut has_conflict = false;

    for (col_idx, kind_opt) in column_map.iter().enumerate() {
        let Some(kind) = kind_opt else { continue };
        let cell = row.get(col_idx).map(String::as_str).unwrap_or("").trim();
        if cell.is_empty() {
            continue;
        }

        match kind {
            ColumnKind::Description => description = Some(cell.to_string()),
            ColumnKind::Symbol => symbol = Some(cell.to_string()),
            ColumnKind::DateAcquired => {
                date_acquired_raw = Some(cell.to_string());
                if !is_missing_marker(cell) {
                    if let Some(d) = parse_date_field(cell) {
                        date_acquired = Some(d);
                    } else {
                        warnings.push(ImportWarning::for_lot(
                            WarningKind::AmbiguousDate,
                            lot_index,
                            row_num,
                            "box1b",
                            format!(
                                "Date acquired {cell:?} on row {row_num} could not be parsed as YYYY-MM-DD or MM/DD/YYYY; leaving box1b absent"
                            ),
                        ));
                    }
                }
            }
            ColumnKind::DateSold => {
                date_sold_raw = Some(cell.to_string());
                if !is_missing_marker(cell) {
                    if let Some(d) = parse_date_field(cell) {
                        date_sold = Some(d);
                    } else {
                        warnings.push(ImportWarning::for_lot(
                            WarningKind::AmbiguousDate,
                            lot_index,
                            row_num,
                            "box1c",
                            format!(
                                "Date sold {cell:?} on row {row_num} could not be parsed as YYYY-MM-DD or MM/DD/YYYY; leaving box1c absent"
                            ),
                        ));
                    }
                }
            }
            ColumnKind::Proceeds => {
                proceeds =
                    parse_nonnegative_money_cell(cell, "box1d", lot_index, row_num, warnings);
            }
            ColumnKind::CostBasis => {
                cost_basis =
                    parse_nonnegative_money_cell(cell, "box1e", lot_index, row_num, warnings);
            }
            ColumnKind::MarketDiscount => {
                accrued_market_discount =
                    parse_nonnegative_money_cell(cell, "box1f", lot_index, row_num, warnings);
            }
            ColumnKind::WashSaleDisallowed => {
                wash_sale_disallowed =
                    parse_nonnegative_money_cell(cell, "box1g", lot_index, row_num, warnings);
            }
            ColumnKind::FedWithheld => {
                federal_tax_withheld =
                    parse_nonnegative_money_cell(cell, "box4", lot_index, row_num, warnings);
            }
            ColumnKind::StateWithheld => {
                state_tax_withheld =
                    parse_nonnegative_money_cell(cell, "box16", lot_index, row_num, warnings);
            }
            ColumnKind::Term => {
                if !is_missing_marker(cell) {
                    if let Some(t) = parse_term(cell) {
                        explicit_term = Some(t);
                    } else {
                        warnings.push(ImportWarning::for_lot(
                            WarningKind::MissingTerm,
                            lot_index,
                            row_num,
                            "box2",
                            format!(
                                "Unrecognized holding period {cell:?} on row {row_num}; leaving box2 absent"
                            ),
                        ));
                    }
                }
            }
            ColumnKind::Covered => {
                if !is_missing_marker(cell) {
                    explicit_covered = parse_bool_flag(cell);
                }
            }
            ColumnKind::Noncovered => {
                if !is_missing_marker(cell) {
                    explicit_noncovered = parse_bool_flag(cell);
                }
            }
            ColumnKind::Form8949Box => {
                if !is_missing_marker(cell) {
                    form_8949_box = parse_8949_box(cell);
                }
            }
            ColumnKind::Collectible => {
                collectible = parse_bool_flag(cell).unwrap_or(false);
            }
            ColumnKind::Qof => {
                qof = parse_bool_flag(cell).unwrap_or(false);
            }
        }
    }

    if description.is_none() {
        description = symbol;
    }

    // Resolve covered status without conflicting `box5` and `box12`.
    let box_implied_covered = match form_8949_box {
        Some('A' | 'D') => Some(true),
        Some('B' | 'E') => Some(false),
        _ => None,
    };
    let mut covered_sources = BTreeSet::new();
    if let Some(c) = explicit_covered {
        covered_sources.insert(c);
    }
    if let Some(nc) = explicit_noncovered {
        covered_sources.insert(!nc);
    }
    if let Some(bc) = box_implied_covered {
        covered_sources.insert(bc);
    }
    let covered = if covered_sources.len() > 1 {
        has_conflict = true;
        warnings.push(ImportWarning::for_lot(
            WarningKind::ConflictingFlags,
            lot_index,
            row_num,
            "box5/box12",
            format!(
                "Conflicting covered/noncovered indicators on row {row_num}; leaving box5 and box12 absent"
            ),
        ));
        None
    } else {
        covered_sources.into_iter().next()
    };

    // Resolve holding-period term only from explicit term or unambiguous Form 8949 box.
    // Never infer holding period from acquisition/sale dates.
    let box_implied_term = match form_8949_box {
        Some('A' | 'B' | 'C' | 'I') => Some(HoldingTerm::Short),
        Some('D' | 'E' | 'F' | 'L') => Some(HoldingTerm::Long),
        _ => None,
    };
    let term = match (explicit_term, box_implied_term) {
        (Some(t), Some(bt)) if t != bt => {
            has_conflict = true;
            warnings.push(ImportWarning::for_lot(
                WarningKind::ConflictingFlags,
                lot_index,
                row_num,
                "box2",
                format!(
                    "Term {t:?} conflicts with Form 8949 box {:?} on row {row_num}; leaving box2 absent",
                    form_8949_box
                ),
            ));
            None
        }
        (Some(t), _) => Some(t),
        (None, Some(bt)) => Some(bt),
        (None, None) => None,
    };

    if proceeds.is_none() {
        warnings.push(ImportWarning::for_lot(
            WarningKind::MissingProceeds,
            lot_index,
            row_num,
            "box1d",
            format!("Missing proceeds on row {row_num}; leaving box1d absent"),
        ));
    }

    if cost_basis.is_none() {
        warnings.push(ImportWarning::for_lot(
            WarningKind::MissingBasis,
            lot_index,
            row_num,
            "box1e",
            format!(
                "Missing cost basis on row {row_num}; leaving box1e absent (never invented as $0)"
            ),
        ));
    }

    if term.is_none() {
        warnings.push(ImportWarning::for_lot(
            WarningKind::MissingTerm,
            lot_index,
            row_num,
            "box2",
            format!(
                "Missing or undetermined holding period on row {row_num}; leaving box2 absent (never guessed from dates)"
            ),
        ));
    } else if term == Some(HoldingTerm::Ordinary) {
        warnings.push(ImportWarning::for_lot(
            WarningKind::UnsupportedSpecialTransaction,
            lot_index,
            row_num,
            "box2",
            format!("Ordinary holding period on row {row_num} is unsupported in Schedule D"),
        ));
    }

    if qof {
        warnings.push(ImportWarning::for_lot(
            WarningKind::UnsupportedSpecialTransaction,
            lot_index,
            row_num,
            "box3.qof",
            format!(
                "Qualified Opportunity Fund transaction on row {row_num} requires special handling"
            ),
        ));
    }

    if wash_sale_disallowed.is_some_and(|w| w > Money::ZERO) {
        warnings.push(ImportWarning::for_lot(
            WarningKind::WashSaleReviewRequired,
            lot_index,
            row_num,
            "box1g",
            format!(
                "Wash sale loss disallowed on row {row_num} requires verification of replacement-lot basis allocation (wash_basis_transferred)"
            ),
        ));
    }

    if !options.wash_sale_reviewed {
        warnings.push(ImportWarning::for_lot(
            WarningKind::WashSaleReviewRequired,
            lot_index,
            row_num,
            "wash_sale_reviewed",
            format!(
                "Cross-account/spouse/IRA wash-sale review not yet confirmed for lot {lot_index}"
            ),
        ));
    }

    let records_complete = proceeds.is_some()
        && cost_basis.is_some()
        && matches!(term, Some(HoldingTerm::Short | HoldingTerm::Long))
        && !has_conflict;

    ImportedLot {
        index: lot_index,
        description,
        date_acquired,
        date_acquired_raw,
        date_sold,
        date_sold_raw,
        proceeds,
        cost_basis,
        accrued_market_discount,
        wash_sale_disallowed,
        federal_tax_withheld,
        state_tax_withheld,
        term,
        covered,
        form_8949_box,
        collectible,
        qof,
        records_complete,
        wash_sale_reviewed: options.wash_sale_reviewed,
    }
}

fn parse_nonnegative_money_cell(
    cell: &str,
    field: &str,
    lot_index: usize,
    row_num: usize,
    warnings: &mut Vec<ImportWarning>,
) -> Option<Money> {
    if is_missing_marker(cell) {
        return None;
    }
    match parse_money(cell) {
        Ok(m) if m < Money::ZERO => {
            warnings.push(ImportWarning::for_lot(
                WarningKind::NegativeAmount,
                lot_index,
                row_num,
                field,
                format!(
                    "Negative monetary value ({m}) for {field} on row {row_num}; Form 1099-B boxes require nonnegative money"
                ),
            ));
            None
        }
        Ok(m) => Some(m),
        Err(_) => {
            warnings.push(ImportWarning::for_lot(
                WarningKind::MissingBasis,
                lot_index,
                row_num,
                field,
                format!("Unparseable monetary value {cell:?} for {field} on row {row_num}"),
            ));
            None
        }
    }
}

fn emit_lot_facts(lot: &ImportedLot, facts: &mut BTreeMap<String, Value>) {
    let root = format!("us.1099-b.{}", lot.index);

    if let Some(ref desc) = lot.description {
        facts.insert(format!("{root}.box1a"), Value::Text(desc.clone()));
    }
    if let Some(d) = lot.date_acquired {
        facts.insert(format!("{root}.box1b"), Value::Date(d));
    }
    if let Some(d) = lot.date_sold {
        facts.insert(format!("{root}.box1c"), Value::Date(d));
    }
    if let Some(m) = lot.proceeds {
        facts.insert(format!("{root}.box1d"), Value::Money(m));
    }
    if let Some(m) = lot.cost_basis {
        facts.insert(format!("{root}.box1e"), Value::Money(m));
    }
    if let Some(m) = lot.accrued_market_discount {
        if m > Money::ZERO {
            facts.insert(format!("{root}.box1f"), Value::Money(m));
        }
    }
    if let Some(m) = lot.wash_sale_disallowed {
        if m > Money::ZERO {
            facts.insert(format!("{root}.box1g"), Value::Money(m));
        }
    }
    if let Some(t) = lot.term {
        facts.insert(format!("{root}.box2"), Value::Enum(t.as_str().into()));
    }
    if lot.collectible {
        facts.insert(format!("{root}.box3.collectibles"), Value::Bool(true));
    }
    if lot.qof {
        facts.insert(format!("{root}.box3.qof"), Value::Bool(true));
    }
    if let Some(m) = lot.federal_tax_withheld {
        if m > Money::ZERO {
            facts.insert(format!("{root}.box4"), Value::Money(m));
        }
    }
    match lot.covered {
        Some(true) => {
            facts.insert(format!("{root}.box12"), Value::Bool(true));
        }
        Some(false) => {
            facts.insert(format!("{root}.box5"), Value::Bool(true));
        }
        None => {}
    }
    if let Some(m) = lot.state_tax_withheld {
        if m > Money::ZERO {
            facts.insert(format!("{root}.box16"), Value::Money(m));
        }
    }

    facts.insert(
        format!("{root}.records_complete"),
        Value::Bool(lot.records_complete),
    );
    facts.insert(
        format!("{root}.wash_sale_reviewed"),
        Value::Bool(lot.wash_sale_reviewed),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_csv_handles_rfc4180_quotes_commas_crlf_and_escaped_quotes() {
        let csv = "\u{FEFF}Description,Date Sold,Proceeds\r\n\"ACME \"\"Alpha\"\", Inc.\",03/15/2025,\"$1,234.56\"\r\n\"Beta\nCorp\",2025-04-01,500.00\r\n";
        let rows = parse_csv(csv).unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0], vec!["Description", "Date Sold", "Proceeds"]);
        assert_eq!(
            rows[1],
            vec!["ACME \"Alpha\", Inc.", "03/15/2025", "$1,234.56"]
        );
        assert_eq!(rows[2], vec!["Beta\nCorp", "2025-04-01", "500.00"]);
    }

    #[test]
    fn parse_csv_rejects_unclosed_quote() {
        let err = parse_csv("A,B\n\"unclosed,2\n").unwrap_err();
        assert!(matches!(err, ImportError::CsvParse { .. }));
    }

    #[test]
    fn parse_money_accepts_dollar_commas_and_parentheses_without_floats() {
        assert_eq!(
            parse_money("$1,234.56").unwrap(),
            Money::from_cents(123_456)
        );
        assert_eq!(
            parse_money("  (1,234.56) ").unwrap(),
            Money::from_cents(-123_456)
        );
        assert_eq!(parse_money("($42.50)").unwrap(), Money::from_cents(-4_250));
        assert_eq!(parse_money("$(42.50)").unwrap(), Money::from_cents(-4_250));
        assert_eq!(parse_money("-$100").unwrap(), Money::from_dollars(-100));
        assert_eq!(parse_money("+$25.00").unwrap(), Money::from_dollars(25));
    }

    #[test]
    fn import_never_invents_missing_basis_or_term_and_strips_pii() {
        let csv = concat!(
            "Account Number,Recipient TIN,Description,Date Acquired,Date Sold,Proceeds,Cost Basis,Term,Covered\n", // pii-ok: header labels only
            "ACCT-9999,111-00-2222,\"Vanguard Total Stock, ETF\",Various,2025-06-10,\"$10,000.00\",,,Yes\n" // pii-ok: synthetic test account/TIN
        );
        let res = import_1099b_csv(csv, CsvImportOptions::default()).unwrap();

        assert_eq!(
            res.stripped_pii_columns,
            vec!["Account Number", "Recipient TIN"]
        );
        assert_eq!(res.lots.len(), 1);
        let lot = &res.lots[0];
        assert_eq!(lot.cost_basis, None);
        assert_eq!(lot.term, None);
        assert_eq!(lot.covered, Some(true));
        assert!(!lot.records_complete);

        assert!(!res.facts.contains_key("us.1099-b.0.box1e"));
        assert!(!res.facts.contains_key("us.1099-b.0.box1b"));
        assert!(!res.facts.contains_key("us.1099-b.0.box2"));
        assert_eq!(
            res.facts.get("us.1099-b.0.box1d"),
            Some(&Value::Money(Money::from_dollars(10_000)))
        );
        assert_eq!(res.facts.get("us.1099-b.0.box12"), Some(&Value::Bool(true)));
        assert!(!res.facts.contains_key("us.1099-b.0.box5"));
        assert_eq!(
            res.facts.get("us.1099-b.0.records_complete"),
            Some(&Value::Bool(false))
        );

        assert!(
            res.warnings
                .iter()
                .any(|w| w.kind == WarningKind::MissingBasis)
        );
        assert!(
            res.warnings
                .iter()
                .any(|w| w.kind == WarningKind::MissingTerm)
        );
        assert!(
            res.warnings
                .iter()
                .any(|w| w.kind == WarningKind::PiiColumnStripped)
        );
        assert!(
            res.warnings
                .iter()
                .any(|w| w.kind == WarningKind::AmbiguousDate)
        );

        // Verify no PII leaked into facts JSON
        let json = serde_json::to_string(&res).unwrap();
        assert!(!json.contains("ACCT-9999"));
        assert!(!json.contains("111-00-2222")); // pii-ok: negative assertion on synthetic TIN
    }

    #[test]
    fn import_maps_wash_sales_noncovered_and_start_index() {
        let csv = concat!(
            "Security,Date Acquired,Date Sold,Gross Proceeds,Cost or Other Basis,Wash Sale Loss Disallowed,Form 8949 Box\n",
            "AAPL,01/10/2024,05/20/2025,$2500.00,\"$3,000.00\",$200.00,E\n"
        );
        let res = import_1099b_csv(
            csv,
            CsvImportOptions {
                start_index: 4,
                wash_sale_reviewed: true,
            },
        )
        .unwrap();

        assert_eq!(res.lots.len(), 1);
        let lot = &res.lots[0];
        assert_eq!(lot.index, 4);
        assert_eq!(lot.term, Some(HoldingTerm::Long));
        assert_eq!(lot.covered, Some(false));
        assert!(lot.records_complete);

        assert_eq!(
            res.facts.get("us.1099-b.4.box1a"),
            Some(&Value::Text("AAPL".into()))
        );
        assert_eq!(
            res.facts.get("us.1099-b.4.box1b"),
            Some(&Value::Date(Date::new(2024, 1, 10)))
        );
        assert_eq!(
            res.facts.get("us.1099-b.4.box1c"),
            Some(&Value::Date(Date::new(2025, 5, 20)))
        );
        assert_eq!(
            res.facts.get("us.1099-b.4.box1g"),
            Some(&Value::Money(Money::from_dollars(200)))
        );
        assert_eq!(
            res.facts.get("us.1099-b.4.box2"),
            Some(&Value::Enum("long".into()))
        );
        assert_eq!(res.facts.get("us.1099-b.4.box5"), Some(&Value::Bool(true)));
        assert!(!res.facts.contains_key("us.1099-b.4.box12"));
        assert!(
            res.warnings
                .iter()
                .any(|w| w.kind == WarningKind::WashSaleReviewRequired)
        );
    }
}
