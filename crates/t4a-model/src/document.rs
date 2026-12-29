//! Source documents (W-2, 1099, etc.) represented as typed box maps.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use t4a_graph::{Date, Value};
use t4a_money::Money;

/// Normalizes a 9-digit Employer Identification Number into canonical `XX-XXXXXXX` format.
///
/// Returns `None` if empty or if any character other than ASCII digits, hyphens, or whitespace
/// is present, or if the digit count is not 9.
pub fn normalize_ein(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_digit() || c == '-' || c.is_ascii_whitespace())
    {
        return None;
    }
    let digits: String = trimmed.chars().filter(char::is_ascii_digit).collect();
    if digits.len() == 9 {
        Some(format!("{}-{}", &digits[..2], &digits[2..]))
    } else {
        None
    }
}

fn normalize_ein_value(val: &Value) -> Option<String> {
    match val {
        Value::Text(s) | Value::Enum(s) => normalize_ein(s),
        Value::Integer(n) if *n >= 0 => normalize_ein(&n.to_string()),
        Value::Money(m) if m.cents() >= 0 && m.cents() % 100 == 0 => {
            normalize_ein(&(m.cents() / 100).to_string())
        }
        _ => None,
    }
}

pub(crate) fn parse_w2_box12_key(box_key: &str) -> Option<(usize, &str)> {
    const VALID_FIELDS: [&str; 4] = ["code", "amount", "year", "saver_eligible_amount"];
    if let Some(rest) = box_key.strip_prefix("12.") {
        let (idx_str, field) = rest.split_once('.')?;
        if !VALID_FIELDS.contains(&field) || idx_str.is_empty() {
            return None;
        }
        let idx = idx_str.parse::<usize>().ok()?;
        return Some((idx, field));
    }
    let rest = box_key.strip_prefix("12")?;
    let (letter, field) = rest.split_once('.')?;
    if !VALID_FIELDS.contains(&field) || letter.len() != 1 {
        return None;
    }
    let ch = letter.as_bytes()[0];
    if ch.is_ascii_lowercase() {
        Some(((ch - b'a') as usize, field))
    } else {
        None
    }
}

/// Parses structured W-2 Box 14 keys (`14.<idx>.<field>` or `14<a..z>.<field>`) into
/// `(slot_key, field)` where `slot_key` is e.g. `"14.0"` or `"14a"` and `field` is
/// `"label"`, `"code"`, or `"amount"`.
pub fn parse_w2_box14_key(box_key: &str) -> Option<(&str, &str)> {
    const VALID_FIELDS: [&str; 3] = ["label", "code", "amount"];
    if let Some(rest) = box_key.strip_prefix("14.") {
        let (idx_str, field) = rest.split_once('.')?;
        if !VALID_FIELDS.contains(&field)
            || idx_str.is_empty()
            || !idx_str.chars().all(|c| c.is_ascii_digit())
        {
            return None;
        }
        let slot_len = "14.".len() + idx_str.len();
        return Some((&box_key[..slot_len], field));
    }
    let rest = box_key.strip_prefix("14")?;
    let (letter, field) = rest.split_once('.')?;
    if !VALID_FIELDS.contains(&field) || letter.len() != 1 {
        return None;
    }
    if letter.as_bytes()[0].is_ascii_lowercase() {
        Some((&box_key[..3], field))
    } else {
        None
    }
}

/// Tax classification for a W-2 Box 14 ("Other") entry label.
///
/// Citations:
/// - `irs.fw2.2025`, p. 9 (Box 14 — Other)
/// - `irs.i1040sca.2025`, p. 3 (Line 5a — mandatory contributions to CA/NJ/NY state
///   disability funds qualify as state income taxes)
/// - `congress.usc26.2026`, §§ 164(a)(3), 262, 414(h)(2)
/// - Rev. Rul. 81-194, 1981-2 C.B. 54 (employee contributions to a California Voluntary Plan
///   for Disability Insurance (`VPDI`) are nondeductible personal expenses under IRC § 262,
///   not deductible state income taxes under IRC § 164(a))
/// - `ftb.p540.2025`, pp. 7 ("State Disability Insurance" — wage ceiling removed starting
///   Jan 1, 2024; Excess SDI/VPDI credit line eliminated from Form 540), 66 ("Line 5a – State
///   and Local Taxes" — R&TC § 17220 disallows SDI deduction on Schedule CA)
/// - `ftb.b540nr.2025`, pp. 7, 65
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum W2Box14Category {
    /// Informational item with `$0` Federal and `$0` state tax effect (e.g., California
    /// Voluntary Plan Disability Insurance, `VPDI`).
    Informational,
    /// Mandatory California State Disability Insurance / Paid Family Leave (`CASDI` / `CA SDI`
    /// / `CA PFL`), deductible on Federal Schedule A Line 5a when itemizing state and local
    /// income taxes (`irs.i1040sca.2025`, p. 3) and subtracted on California Schedule CA
    /// (`ftb.p540.2025`, p. 66), with no excess-withholding credit (`ftb.p540.2025`, p. 7).
    CaliforniaMandatorySdi,
    /// New York public employee IRC § 414(h) retirement pickup contributions (`$0` Federal
    /// change because already excluded from W-2 Box 1; added back on Form IT-201 Line 21).
    NewYork414h,
    /// Unrecognized or non-implemented Box 14 item requiring an `Unsupported` diagnostic.
    Unclassified,
}

fn normalize_w2_box14_label(raw: &str) -> String {
    let mut buf = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_alphanumeric() {
            for upper in ch.to_uppercase() {
                buf.push(upper);
            }
        } else {
            buf.push(' ');
        }
    }
    buf.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Classifies a W-2 Box 14 description/code using the W-2's Box 15 state code (if present).
pub fn classify_w2_box14_label(label: &str, state_box15: Option<&str>) -> W2Box14Category {
    let norm = normalize_w2_box14_label(label);
    if norm.is_empty() {
        return W2Box14Category::Unclassified;
    }

    let state_upper = state_box15
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_uppercase);
    let is_ca_or_blank = state_upper.as_deref().is_none_or(|s| s == "CA");
    let is_explicit_ca = state_upper.as_deref() == Some("CA");

    const EXPLICIT_CA_VPDI: &[&str] = &[
        "CA VPDI",
        "CAVPDI",
        "VPDI CA",
        "VPDICA",
        "CA VPDI EE",
        "CA VPDIEE",
        "CAVPDIEE",
        "CAVPDI EE",
        "CA VPDI TAX",
        "CAVPDI TAX",
        "CA VPDI PFL",
        "CAVPDI PFL",
        "CA VOLUNTARY PLAN",
        "CA VOLUNTARY PLAN DI",
        "CA VOLUNTARY PLAN DISABILITY",
        "CA VOLUNTARY PLAN DISABILITY INS",
        "CA VOLUNTARY PLAN DISABILITY INSURANCE",
    ];
    if EXPLICIT_CA_VPDI.contains(&norm.as_str()) {
        return W2Box14Category::Informational;
    }

    const UNPREFIXED_CA_VPDI: &[&str] = &[
        "VPDI",
        "VPDI EE",
        "VPDIEE",
        "VPDI TAX",
        "VPDI PFL",
        "VOLUNTARY PLAN DI",
        "VOLUNTARY PLAN DISABILITY",
        "VOLUNTARY PLAN DISABILITY INS",
        "VOLUNTARY PLAN DISABILITY INSURANCE",
    ];
    if is_ca_or_blank && UNPREFIXED_CA_VPDI.contains(&norm.as_str()) {
        return W2Box14Category::Informational;
    }

    const EXPLICIT_CA_SDI: &[&str] = &[
        "CASDI",
        "CA SDI",
        "SDI CA",
        "SDICA",
        "CA SDI EE",
        "CASDIEE",
        "CASDI EE",
        "CA SDIEE",
        "CA SDI TAX",
        "CASDI TAX",
        "CA PFL",
        "CAPFL",
        "PFL CA",
        "CASDI PFL",
        "CA SDI PFL",
        "CA STATE DISABILITY",
        "CA STATE DISABILITY INS",
        "CA STATE DISABILITY INSURANCE",
    ];
    if EXPLICIT_CA_SDI.contains(&norm.as_str()) {
        return W2Box14Category::CaliforniaMandatorySdi;
    }

    const UNPREFIXED_SDI: &[&str] = &[
        "SDI",
        "SDI EE",
        "SDIEE",
        "SDI TAX",
        "STATE DISABILITY",
        "STATE DISABILITY INS",
        "STATE DISABILITY INSURANCE",
    ];
    if is_explicit_ca && UNPREFIXED_SDI.contains(&norm.as_str()) {
        return W2Box14Category::CaliforniaMandatorySdi;
    }

    let tokens: Vec<&str> = norm.split(' ').collect();
    if tokens.contains(&"414H") || tokens.windows(2).any(|w| w == ["414", "H"]) {
        return W2Box14Category::NewYork414h;
    }

    W2Box14Category::Unclassified
}

/// Parses an ISO (`YYYY-MM-DD`) or US (`MM/DD/YYYY`, `MM/DD/YY`) date string into a [`Date`].
/// Two-digit years map `00..=49` to `2000..=2049` and `50..=99` to `1950..=1999`.
pub fn parse_us_or_iso_date(raw: &str) -> Option<Date> {
    let trimmed = raw.trim();
    if trimmed.len() == 10
        && trimmed.chars().nth(4) == Some('-')
        && trimmed.chars().nth(7) == Some('-')
        && let Ok(d) = trimmed.parse::<Date>()
    {
        return Some(d);
    }
    let parts: Vec<&str> = trimmed.split('/').collect();
    if parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
    {
        let month: u32 = parts[0].parse().ok()?;
        let day: u32 = parts[1].parse().ok()?;
        let raw_year: u32 = parts[2].parse().ok()?;
        let year = match parts[2].len() {
            2 => {
                if raw_year <= 49 {
                    2000 + raw_year
                } else {
                    1900 + raw_year
                }
            }
            4 => raw_year,
            _ => return None,
        };
        let iso = format!("{year:04}-{month:02}-{day:02}");
        return iso.parse::<Date>().ok();
    }
    None
}

/// Parses a multi-line Form 1099-B box key (`lines.<idx>.<field>`) into `(lot_index, inner_key)`.
/// Returns `None` for legacy flat Form 1099-B keys (e.g. `"1a"`, `"1d"`, `"payer"`).
pub fn parse_1099b_line_key(box_key: &str) -> Option<(usize, &str)> {
    let rest = box_key.strip_prefix("lines.")?;
    let (idx_str, field) = rest.split_once('.')?;
    if idx_str.is_empty() || !idx_str.chars().all(|c| c.is_ascii_digit()) || field.is_empty() {
        return None;
    }
    let idx = idx_str.parse::<usize>().ok()?;
    Some((idx, field))
}

/// Returns the number of lot rows contained in a Form 1099-B document (1 for legacy flat docs).
pub fn count_1099b_lots(doc: &Document) -> usize {
    let mut indices = std::collections::BTreeSet::new();
    for key in doc.boxes.keys() {
        if let Some((idx, _)) = parse_1099b_line_key(key) {
            indices.insert(idx);
        }
    }
    if indices.is_empty() { 1 } else { indices.len() }
}

/// Expands a Form 1099-B document into per-lot box maps in ascending `lines.<n>.*` order.
/// Statement-level `payer`, `records_complete`, and `wash_sale_reviewed` are inherited by any
/// line that does not override them. Legacy flat single-line Form 1099-B documents return a
/// single-element vector containing a clone of `doc.boxes`.
pub fn extract_1099b_lot_maps(doc: &Document) -> Vec<BTreeMap<String, Value>> {
    let mut lines: BTreeMap<usize, BTreeMap<String, Value>> = BTreeMap::new();
    for (key, val) in &doc.boxes {
        if let Some((idx, inner)) = parse_1099b_line_key(key) {
            lines
                .entry(idx)
                .or_default()
                .insert(inner.to_string(), val.clone());
        }
    }
    if lines.is_empty() {
        return vec![doc.boxes.clone()];
    }
    let inherited: Vec<(&str, &Value)> = ["payer", "records_complete", "wash_sale_reviewed"]
        .into_iter()
        .filter_map(|k| doc.boxes.get(k).map(|v| (k, v)))
        .collect();
    lines
        .into_values()
        .map(|mut lot| {
            for (k, v) in &inherited {
                lot.entry((*k).to_string()).or_insert_with(|| (*v).clone());
            }
            lot
        })
        .collect()
}

/// Normalizes persisted document box values for graph evaluation and editor display.
///
/// Legacy saves and scenario files may have parsed numeric distribution codes (such as
/// Form 1099-R Box 7 `"2"` or Form 1099-SA Box 3 `"1"`) as [`Value::Money`]; this converts
/// them back to canonical [`Value::Enum`] codes. For Form 1098 date boxes (`3`, `11`), string
/// dates in `MM/DD/YYYY` or `MM/DD/YY` format are normalized to [`Value::Date`].
pub fn normalize_doc_box_value(kind: &str, box_key: &str, val: &Value) -> Value {
    let kind_lower = kind.to_ascii_lowercase();
    if kind_lower == "1099-b"
        && let Some((_, inner)) = parse_1099b_line_key(box_key)
    {
        return normalize_doc_box_value(kind, inner, val);
    }
    let is_code =
        (kind_lower == "1099-r" && box_key == "7") || (kind_lower == "1099-sa" && box_key == "3");
    if is_code {
        return match val {
            Value::Money(m) if m.cents() % 100 == 0 => Value::Enum((m.cents() / 100).to_string()),
            Value::Integer(n) => Value::Enum(n.to_string()),
            _ => val.clone(),
        };
    }
    if kind_lower == "1098"
        && matches!(box_key, "3" | "11")
        && let Some(raw) = val.as_str()
        && let Some(d) = parse_us_or_iso_date(raw)
    {
        return Value::Date(d);
    }
    val.clone()
}

/// Parses a string box value into a typed [`Value`] using the document kind and box key so
/// code, text, and integer-count boxes (e.g. Form 1099-R Box 7 `"2"`, Form 1099-SA Box 3 `"1"`,
/// W-2 Box `b` EIN) are never misparsed as [`Value::Money`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DocBoxFieldKind {
    Code,
    Text,
    Count,
    Date1098,
    Auto,
}

/// Classifies a normalized `(kind_lower, key)` document box so code/text/count boxes are never
/// misparsed as `Value::Money`.
pub(crate) fn classify_doc_box_field(kind_lower: &str, key: &str) -> DocBoxFieldKind {
    let is_code = matches!(
        (kind_lower, key),
        ("1099-b", "2" | "entry_mode")
            | ("capital-sale", "term" | "asset_class")
            | ("1099-r", "7")
            | ("1099-sa", "3" | "5")
            | ("5498-sa", "6")
            | ("5498", "13c" | "14b" | "15b")
            | ("1099-g", "10a")
            | ("w2", "15" | "15.state")
    ) || (kind_lower == "w2" && key.starts_with("12") && key.ends_with(".code"));
    if is_code {
        return DocBoxFieldKind::Code;
    }

    let is_text = key == "payer"
        || matches!(
            (kind_lower, key),
            ("w2", "b" | "c" | "9" | "20")
                | ("1099-b", "1a" | "1b" | "1c" | "14" | "15")
                | (
                    "capital-sale",
                    "description" | "exchange" | "date_acquired" | "date_sold" | "adjustment_codes"
                )
                | ("1099-r", "15" | "18")
                | ("1099-int", "7" | "14" | "15" | "16")
                | ("1099-div", "8" | "14" | "15")
                | ("1099-oid", "7" | "12" | "13")
                | ("1099-nec", "6")
                | ("1099-misc", "17")
                | ("1099-k", "2" | "6" | "7")
                | ("1098", "10")
                | ("w2g", "3" | "13" | "14")
        )
        || (kind_lower == "w2"
            && parse_w2_box14_key(key).is_some_and(|(_, field)| matches!(field, "label" | "code")));
    if is_text {
        return DocBoxFieldKind::Text;
    }

    let is_count = matches!(
        (kind_lower, key),
        ("1099-r", "11") | ("1099-g", "3") | ("1099-k", "3") | ("1098", "9") | ("5498", "13b")
    ) || (kind_lower == "w2" && key.starts_with("12") && key.ends_with(".year"));
    if is_count {
        return DocBoxFieldKind::Count;
    }

    if kind_lower == "1098" && matches!(key, "3" | "11") {
        return DocBoxFieldKind::Date1098;
    }

    DocBoxFieldKind::Auto
}

pub fn parse_doc_box_value(kind: &str, box_key: &str, raw: &str) -> Value {
    let kind_lower = kind.trim().to_ascii_lowercase();
    let key = box_key.trim();
    let trimmed = raw.trim();

    let key = if kind_lower == "1099-b"
        && let Some((_, inner)) = parse_1099b_line_key(key)
    {
        inner.trim()
    } else {
        key
    };

    match classify_doc_box_field(&kind_lower, key) {
        DocBoxFieldKind::Code => return Value::Enum(trimmed.to_string()),
        DocBoxFieldKind::Text => return Value::Text(trimmed.to_string()),
        DocBoxFieldKind::Count => {
            if let Ok(n) = trimmed.parse::<i64>() {
                return Value::Integer(n);
            }
        }
        DocBoxFieldKind::Date1098 => {
            if let Some(d) = parse_us_or_iso_date(trimmed) {
                return Value::Date(d);
            }
        }
        DocBoxFieldKind::Auto => {}
    }

    if trimmed.len() == 10
        && trimmed.chars().nth(4) == Some('-')
        && trimmed.chars().nth(7) == Some('-')
        && let Ok(d) = trimmed.parse::<Date>()
    {
        return Value::Date(d);
    }
    if trimmed == "true" {
        return Value::Bool(true);
    }
    if trimmed == "false" {
        return Value::Bool(false);
    }
    if let Ok(m) = trimmed.parse::<Money>() {
        return Value::Money(m);
    }
    Value::Enum(trimmed.to_string())
}

fn is_ui_metadata_doc_box(kind: &str, box_key: &str) -> bool {
    if kind != "1099-b" {
        return false;
    }
    let key = parse_1099b_line_key(box_key)
        .map(|(_, inner)| inner)
        .unwrap_or(box_key);
    key == "entry_mode"
}

fn doc_box_graph_value(kind: &str, box_key: &str, val: &Value) -> Value {
    normalize_doc_box_value(kind, box_key, val)
}

/// Returns true when a Form 1098 Box 10 ("Other") text entry is empty or reports only `$0.00`
/// (for example `"$0.00"` or `"REAL ESTATE TAXES PAID $0.00"`), so it does not trigger a spurious
/// presence-only diagnostic in shipped TY2025 rules.
fn is_zero_or_empty_1098_box10(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    if matches!(lower.as_str(), "none" | "n/a" | "na" | "-" | "--") {
        return true;
    }
    let stripped_money = trimmed.trim_start_matches('$').replace(',', "");
    if let Ok(m) = stripped_money.parse::<Money>()
        && m.is_zero()
    {
        return true;
    }
    let mut saw_amount = false;
    let mut all_zero = true;
    let mut chars = trimmed.char_indices().peekable();
    while let Some((idx, ch)) = chars.next() {
        if ch == '$' {
            let start = idx + 1;
            let mut end = start;
            while let Some(&(next_i, next_c)) = chars.peek() {
                if next_c.is_ascii_digit() || next_c == '.' || next_c == ',' {
                    end = next_i + next_c.len_utf8();
                    chars.next();
                } else {
                    break;
                }
            }
            if end > start {
                saw_amount = true;
                let cleaned = trimmed[start..end].replace(',', "");
                if !cleaned.parse::<Money>().is_ok_and(|m| m.is_zero()) {
                    all_zero = false;
                }
            }
        }
    }
    saw_amount && all_zero
}

/// Returns true when a source-document box carries an explicit `$0.00` dollar amount (or
/// empty/zero-only Form 1098 Box 10 text) that has zero tax effect (identical to leaving the box
/// blank on the official IRS form) and would otherwise trigger a presence-only
/// (`!is_absent()` / `!query().is_empty()`) gate in shipped TY2025 rules.
///
/// Positive (`> $0`), negative (`< $0`), and non-money values always return `false` so real
/// Section 1202 gains, foreign taxes paid, mortgage refunds/points, and malformed inputs still
/// project into the graph.
///
/// Citations:
/// - `irs.f1099div.2024`, PDF p. 5, Box 2c (Section 1202 gain), Box 7 (Foreign tax paid)
/// - `irs.f1099int.2024`, PDF p. 5, Box 6 (Foreign tax paid)
/// - `irs.f1098.2025`, PDF pp. 3–4, Boxes 4, 5, 6, and 10
/// - `irs.f5498sa.2025`, PDF pp. 3–4, Boxes 1, 3, and 4
/// - `irs.f1099sa.2025`, PDF pp. 3–4, Boxes 2 and 4
/// - `irs.i1040sd.2025`, pp. 1, 13 (Schedule D reporting when Box 2c is reported)
/// - `irs.i1116.2025`, pp. 1–3 (Foreign tax credit applies only to paid/accrued foreign taxes)
fn is_zero_omitted_doc_box(kind: &str, box_key: &str, val: &Value) -> bool {
    if kind == "1098" && box_key == "10" {
        return val.as_str().is_some_and(is_zero_or_empty_1098_box10);
    }
    *val == Value::Money(Money::ZERO)
        && matches!(
            (kind, box_key),
            ("1099-div", "2c" | "7")
                | ("1099-int", "6")
                | ("1098", "4" | "5" | "6")
                | ("5498-sa", "1" | "3" | "4")
                | ("1099-sa", "2" | "4")
        )
}

/// Per-statement fact keys stored inside `Document.boxes` that project directly to
/// `us.<kind>.<index>.<key>` (without a `box` prefix) because tax rules read them at the
/// statement level rather than as numbered IRS form boxes.
///
/// Citations:
/// - `irs.i1116.2025`, pp. 1–3 (Per-statement foreign tax creditability, holding-period,
///   refundable excess, and related-payment disallowance checks)
pub const DIRECT_STATEMENT_FOREIGN_TAX_KEYS: [&str; 3] = [
    "foreign_tax.is_eligible",
    "foreign_tax.refundable_excess",
    "foreign_tax.related_payment_tax",
];

/// Per-statement Form 1099-B keys stored inside `Document.boxes` that project directly to
/// `us.1099-b.<index>.<key>` (without a `box` prefix).
///
/// Citations:
/// - `irs.i8949.2025`, pp. 3–13 (Form 8949 Part I Box B / Part II Box E noncovered
///   securities report taxpayer-substantiated basis in column (e) while IRS Box 1e is blank;
///   equity-compensation adjustments use substantiated corrected basis; complete basis/term
///   records and cross-account/spouse/IRA wash-sale review are required per lot)
pub const DIRECT_STATEMENT_1099B_KEYS: [&str; 3] =
    ["correct_basis", "records_complete", "wash_sale_reviewed"];

/// Per-statement Form 1099-R keys stored inside `Document.boxes` that project directly to
/// `us.1099-r.<index>.<key>` (without a `box` prefix).
///
/// Citations:
/// - `irs.i1099r.2025`, pp. 18–20, Table 1 (Traditional IRA → Roth IRA conversion classification)
/// - `irs.f8606.2025`, Part II (Lines 8 & 16, Conversions from Traditional, SEP, or SIMPLE IRAs)
pub const DIRECT_STATEMENT_1099R_KEYS: [&str; 3] = ["is_conversion", "has_qcd", "qcd_amount"];

/// Returns true when `(kind, box_key)` projects directly to `us.<kind>.<index>.<box_key>`.
pub fn is_direct_statement_fact_key(kind: &str, box_key: &str) -> bool {
    (matches!(kind, "1099-div" | "1099-int")
        && DIRECT_STATEMENT_FOREIGN_TAX_KEYS.contains(&box_key))
        || (kind == "1099-b" && DIRECT_STATEMENT_1099B_KEYS.contains(&box_key))
        || (kind == "1099-r" && DIRECT_STATEMENT_1099R_KEYS.contains(&box_key))
}

#[derive(Default)]
struct Box12Entry {
    code: Option<Value>,
    amount: Option<Value>,
    year: Option<Value>,
    saver_eligible_amount: Option<Value>,
}

impl Box12Entry {
    fn set_field(&mut self, field: &str, value: Value) {
        match field {
            "code" => self.code = Some(value),
            "amount" => self.amount = Some(value),
            "year" => self.year = Some(value),
            "saver_eligible_amount" => self.saver_eligible_amount = Some(value),
            _ => {}
        }
    }

    fn emit(&self, w2_prefix: &str, slot_suffix: &str, facts: &mut BTreeMap<String, Value>) {
        if let Some(v) = &self.code {
            facts.insert(format!("{w2_prefix}.{slot_suffix}.code"), v.clone());
        }
        if let Some(v) = &self.amount {
            facts.insert(format!("{w2_prefix}.{slot_suffix}.amount"), v.clone());
        }
        if let Some(v) = &self.year {
            facts.insert(format!("{w2_prefix}.{slot_suffix}.year"), v.clone());
        }
        if let Some(v) = &self.saver_eligible_amount {
            facts.insert(
                format!("{w2_prefix}.{slot_suffix}.saver_eligible_amount"),
                v.clone(),
            );
        }
    }
}

#[derive(Default)]
struct Box14Entry {
    label: Option<Value>,
    code: Option<Value>,
    amount: Option<Value>,
}

impl Box14Entry {
    fn set_field(&mut self, field: &str, value: Value) {
        match field {
            "label" => self.label = Some(value),
            "code" => self.code = Some(value),
            "amount" => self.amount = Some(value),
            _ => {}
        }
    }

    fn is_ty2025_informational(&self, state_box15: Option<&str>) -> bool {
        let label_str = self
            .label
            .as_ref()
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let code_str = self
            .code
            .as_ref()
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty());

        if label_str.is_none() && code_str.is_none() {
            return false;
        }
        if let Some(lbl) = label_str
            && classify_w2_box14_label(lbl, state_box15) != W2Box14Category::Informational
        {
            return false;
        }
        if let Some(cd) = code_str
            && classify_w2_box14_label(cd, state_box15) != W2Box14Category::Informational
        {
            return false;
        }
        match &self.amount {
            None | Some(Value::Absent) => true,
            Some(Value::Money(m)) => *m >= Money::ZERO,
            Some(_) => false,
        }
    }

    fn emit(&self, w2_prefix: &str, slot_key: &str, facts: &mut BTreeMap<String, Value>) {
        if let Some(v) = &self.label {
            facts.insert(format!("{w2_prefix}.box{slot_key}.label"), v.clone());
        }
        if let Some(v) = &self.code {
            facts.insert(format!("{w2_prefix}.box{slot_key}.code"), v.clone());
        }
        if let Some(v) = &self.amount {
            facts.insert(format!("{w2_prefix}.box{slot_key}.amount"), v.clone());
        }
    }
}

/// Returns `Some(total_ca_sdi)` when a W-2 has at least one non-informational Box 14 entry
/// and every such entry is mandatory California SDI/PFL (`W2Box14Category::CaliforniaMandatorySdi`).
/// Returns `None` if there are no non-informational entries, any entry is unclassified / NY 414(h),
/// or any CA SDI amount is malformed.
pub fn w2_box14_only_ca_sdi_total(doc: &Document, state_box15: Option<&str>) -> Option<Money> {
    if !doc.kind.eq_ignore_ascii_case("w2") {
        return None;
    }
    let resolved_state = state_box15.or_else(|| {
        doc.boxes
            .get("15")
            .or_else(|| doc.boxes.get("15.state"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
    });
    let mut entries: BTreeMap<String, Box14Entry> = BTreeMap::new();
    for (box_key, val) in &doc.boxes {
        if let Some((slot_key, field)) = parse_w2_box14_key(box_key) {
            entries
                .entry(slot_key.to_string())
                .or_default()
                .set_field(field, doc_box_graph_value("w2", box_key, val));
        }
    }
    let mut found_ca_sdi = false;
    let mut total = Money::ZERO;
    for entry in entries.values() {
        if entry.is_ty2025_informational(resolved_state) {
            continue;
        }
        let label_str = entry
            .label
            .as_ref()
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let code_str = entry
            .code
            .as_ref()
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty());
        if label_str.is_none() && code_str.is_none() {
            return None;
        }
        if let Some(lbl) = label_str
            && classify_w2_box14_label(lbl, resolved_state)
                != W2Box14Category::CaliforniaMandatorySdi
        {
            return None;
        }
        if let Some(cd) = code_str
            && classify_w2_box14_label(cd, resolved_state)
                != W2Box14Category::CaliforniaMandatorySdi
        {
            return None;
        }
        match &entry.amount {
            None | Some(Value::Absent) => {}
            Some(Value::Money(m)) if *m >= Money::ZERO => {
                total += *m;
            }
            Some(_) => return None,
        }
        found_ca_sdi = true;
    }
    found_ca_sdi.then_some(total)
}

/// Normalizes Form 5498-SA Box 6 and Form 1099-SA Box 5 account-type indicators (`HSA`,
/// `Archer MSA`, `MA MSA`) onto typed graph booleans (`box6.hsa` / `box5.hsa`, etc.) so both
/// immutable TY2025 (`t4a-fed-2025/src/rules/documents.rs`) and TY2026 rules evaluate HSA
/// statements cleanly while still flagging Archer/Medicare Advantage MSAs as unsupported.
///
/// Citations: `irs.f5498sa.2025` PDF pp. 3–4, Boxes 1 & 6; `irs.f1099sa.2025` PDF pp. 3–4, Box 5.
fn normalize_sa_account_type(
    doc: &Document,
    kind: &str,
    idx: usize,
    tax_year: u32,
    out_facts: &mut BTreeMap<String, Value>,
) {
    let box_num = if kind == "5498-sa" { "6" } else { "5" };
    let prefix = format!("us.{kind}.{idx}");
    let enum_key = format!("{prefix}.box{box_num}");
    let hsa_key = format!("{enum_key}.hsa");
    let archer_key = format!("{enum_key}.archer_msa");
    let ma_key = format!("{enum_key}.ma_msa");

    let raw_enum = doc
        .boxes
        .get(box_num)
        .and_then(Value::as_str)
        .map(|s| s.trim().to_ascii_lowercase().replace(['-', '_'], " "));
    let explicit_hsa = matches!(
        doc.boxes.get(&format!("{box_num}.hsa")),
        Some(Value::Bool(true))
    );
    let explicit_archer = matches!(
        doc.boxes.get(&format!("{box_num}.archer_msa")),
        Some(Value::Bool(true))
    );
    let explicit_ma = matches!(
        doc.boxes.get(&format!("{box_num}.ma_msa")),
        Some(Value::Bool(true))
    );

    let any_key_present = doc.boxes.contains_key(box_num)
        || doc.boxes.contains_key(&format!("{box_num}.hsa"))
        || doc.boxes.contains_key(&format!("{box_num}.archer_msa"))
        || doc.boxes.contains_key(&format!("{box_num}.ma_msa"));

    let resolved = if explicit_archer
        || raw_enum
            .as_deref()
            .is_some_and(|s| s == "archer msa" || s == "archer")
    {
        Some("archer_msa")
    } else if explicit_ma
        || raw_enum
            .as_deref()
            .is_some_and(|s| s == "ma msa" || s == "medicare advantage msa" || s == "medicare msa")
    {
        Some("ma_msa")
    } else if explicit_hsa || raw_enum.as_deref() == Some("hsa") {
        Some("hsa")
    } else if !any_key_present {
        // Legacy saves / imports created before Box 6 (5498-SA) / Box 5 (1099-SA) existed in the UI.
        // For 5498-SA, only default to HSA when Box 1 (Archer MSA contributions) is absent or $0.00.
        let has_archer_box1 = kind == "5498-sa"
            && doc
                .boxes
                .get("1")
                .and_then(Value::as_money)
                .is_some_and(|m| m > Money::ZERO);
        if has_archer_box1 { None } else { Some("hsa") }
    } else {
        None
    };

    match resolved {
        Some("archer_msa") => {
            out_facts.insert(archer_key, Value::Bool(true));
            out_facts.insert(hsa_key, Value::Bool(false));
            if tax_year >= 2026 {
                out_facts.insert(enum_key, Value::Enum("archer_msa".to_string()));
            } else {
                out_facts.remove(&enum_key);
            }
        }
        Some("ma_msa") => {
            out_facts.insert(ma_key, Value::Bool(true));
            out_facts.insert(hsa_key, Value::Bool(false));
            if tax_year >= 2026 {
                out_facts.insert(enum_key, Value::Enum("ma_msa".to_string()));
            } else {
                out_facts.remove(&enum_key);
            }
        }
        Some("hsa") => {
            out_facts.insert(hsa_key, Value::Bool(true));
            if tax_year >= 2026 {
                out_facts.insert(enum_key, Value::Enum("hsa".to_string()));
            } else {
                out_facts.remove(&enum_key);
            }
        }
        _ => {}
    }
}

struct W2ContinuationBatch {
    owner: String,
    employer_key: Option<String>,
    has_pa_box16: bool,
    overflow_entries: Vec<Box12Entry>,
}

/// Converts all documents into graph facts, applying W-2 `employer_key` derivation and
/// TY2025/TY2026 Box 12 (>4 items) projection rules.
///
/// Returns real document counts per lowercase kind (`us.<kind>.count`).
pub fn populate_documents_graph_facts(
    documents: &[Document],
    tax_year: u32,
    existing_facts: &BTreeMap<String, Value>,
    out_facts: &mut BTreeMap<String, Value>,
) -> BTreeMap<String, usize> {
    const FIXED_SLOTS: [&str; 4] = ["a", "b", "c", "d"];
    let mut kind_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut continuations: Vec<W2ContinuationBatch> = Vec::new();
    let mut next_capital_sale_idx: usize = existing_facts
        .keys()
        .filter_map(|k| k.strip_prefix("us.capital_sales."))
        .filter_map(|rest| rest.split('.').next()?.parse::<usize>().ok())
        .map(|n| n + 1)
        .max()
        .unwrap_or(0);

    for doc in documents {
        let kind = doc.kind.to_ascii_lowercase();
        if kind == "capital-sale" {
            // Project non-1099-B / digital-asset dispositions directly to `us.capital_sales.<idx>.*`
            // (Form 8949 Part I Box C/I or Part II Box F/L, `irs.i8949.2025` pp. 3-11).
            // Descriptive metadata (`description`, `exchange`, `date_acquired`, `date_sold`,
            // `asset_class`) remains on `Document.boxes` for UI display and Form 8949 PDF export
            // without injecting unread keys into the tax graph.
            let idx = next_capital_sale_idx;
            next_capital_sale_idx += 1;
            let prefix = format!("us.capital_sales.{idx}");
            for (box_key, val) in &doc.boxes {
                let norm = doc_box_graph_value(&kind, box_key, val);
                match box_key.as_str() {
                    "proceeds" | "basis" => {
                        if !norm.is_absent() {
                            out_facts.insert(format!("{prefix}.{box_key}"), norm);
                        }
                    }
                    "selling_expenses" | "wash_disallowed" => {
                        if let Value::Money(m) = norm
                            && m > Money::ZERO
                        {
                            out_facts.insert(format!("{prefix}.{box_key}"), Value::Money(m));
                        }
                    }
                    "term" => {
                        if let Some(s) = norm.as_str().map(str::trim).filter(|s| !s.is_empty()) {
                            out_facts.insert(
                                format!("{prefix}.term"),
                                Value::Enum(s.to_ascii_lowercase()),
                            );
                        }
                    }
                    "digital_asset" | "wash_basis_transferred" => {
                        if norm == Value::Bool(true) {
                            out_facts.insert(format!("{prefix}.{box_key}"), Value::Bool(true));
                        }
                    }
                    "collectible" => {
                        if norm == Value::Bool(true) {
                            let target = if tax_year >= 2026 {
                                "collectibles"
                            } else {
                                "collectible"
                            };
                            out_facts.insert(format!("{prefix}.{target}"), Value::Bool(true));
                        }
                    }
                    "records_complete" | "wash_sale_reviewed" => {
                        if let Value::Bool(b) = norm {
                            out_facts.insert(format!("{prefix}.{box_key}"), Value::Bool(b));
                        }
                    }
                    "adjustment_codes" => {
                        if let Some(s) = norm.as_str().map(str::trim).filter(|s| !s.is_empty()) {
                            out_facts.insert(
                                format!("{prefix}.adjustment_codes"),
                                Value::Text(s.to_string()),
                            );
                        }
                    }
                    _ => {}
                }
            }
            continue;
        }

        if kind == "1099-b" {
            let is_mfj = existing_facts
                .get("us.filing_status")
                .and_then(Value::as_str)
                .is_some_and(|s| matches!(s, "mfj" | "married_filing_jointly"));
            for lot_boxes in extract_1099b_lot_maps(doc) {
                let lot_idx = *kind_counts.entry(kind.clone()).or_insert(0);
                kind_counts.insert(kind.clone(), lot_idx + 1);
                let lot_doc = Document {
                    id: doc.id.clone(),
                    kind: doc.kind.clone(),
                    owner: doc.owner.clone(),
                    boxes: lot_boxes,
                };
                lot_doc.populate_graph_facts(lot_idx, out_facts);
                // Immutable TY2025 federal core only accepts "taxpayer" | "spouse" on 1099-B.
                if tax_year <= 2025 && doc.owner.eq_ignore_ascii_case("joint") && is_mfj {
                    out_facts.insert(
                        format!("us.1099-b.{lot_idx}.owner"),
                        Value::Enum("taxpayer".to_string()),
                    );
                }
            }
            continue;
        }

        let idx = *kind_counts.entry(kind.clone()).or_insert(0);
        kind_counts.insert(kind.clone(), idx + 1);

        if kind != "w2" {
            doc.populate_graph_facts(idx, out_facts);
            // Immutable TY2025 federal core only accepts "taxpayer" | "spouse" on joint-eligible
            // investment/mortgage forms. On MFJ returns, tax ownership combines both spouses, so
            // projecting "joint" as "taxpayer" preserves identical Form 1040 math while keeping
            // `doc.owner == "joint"` verbatim in `.t4a` saves and UI. Non-MFJ returns keep "joint"
            // so TY2025 continues refusing unallocated joint forms.
            if tax_year <= 2025
                && matches!(
                    kind.as_str(),
                    "1099-int" | "1099-div" | "1099-oid" | "1099-b" | "1098"
                )
                && doc.owner.eq_ignore_ascii_case("joint")
                && existing_facts
                    .get("us.filing_status")
                    .and_then(Value::as_str)
                    .is_some_and(|s| matches!(s, "mfj" | "married_filing_jointly"))
            {
                out_facts.insert(
                    format!("us.{kind}.{idx}.owner"),
                    Value::Enum("taxpayer".to_string()),
                );
            }
            if kind == "5498-sa" || kind == "1099-sa" {
                normalize_sa_account_type(doc, &kind, idx, tax_year, out_facts);
            }
            if kind == "1099-r" {
                let prefix = format!("us.1099-r.{idx}");
                let ira_key = format!("{prefix}.box7.ira_sep_simple");
                let conv_key = format!("{prefix}.is_conversion");
                if tax_year >= 2026 {
                    // TY2026 rules read `us.1099-r.*.ira_sep_simple` (not `box7.ira_sep_simple`)
                    // and do not yet read `is_conversion`.
                    out_facts.remove(&conv_key);
                    if let Some(val) = out_facts.remove(&ira_key) {
                        out_facts
                            .entry(format!("{prefix}.ira_sep_simple"))
                            .or_insert(val);
                    }
                } else {
                    if matches!(out_facts.get(&conv_key), Some(Value::Bool(false))) {
                        out_facts.remove(&conv_key);
                    }
                    // TY2025 rules require `us.1099-r.*.box7.ira_sep_simple` to be explicitly
                    // present; an unchecked IRS Form 1099-R IRA/SEP/SIMPLE checkbox means false.
                    let is_ira = match out_facts.get(&ira_key) {
                        Some(Value::Bool(b)) => *b,
                        None => {
                            out_facts.insert(ira_key, Value::Bool(false));
                            false
                        }
                        _ => true,
                    };
                    // TY2025 immutable federal core compatibility: a non-IRA direct rollover
                    // (Box 7 code G or H, IRA/SEP/SIMPLE unchecked, Box 2a == $0.00, taxable amount
                    // determined, and no special unsupported boxes) reports Box 1 on Form 1040
                    // Line 5a, $0 on Line 5b, and $0 Form 5329 penalty per irs.f1099r.2025 (Box 2a &
                    // Box 7 codes G/H) and irs.i1040.2025 (pp. 28-29, Lines 5a-5b "Rollovers").
                    // Document.boxes["7"] stays "G"/"H" verbatim in .t4a saves and UI; projecting
                    // "2" onto the immutable TY2025 graph yields identical Line 5a/5b and Form 5329
                    // amounts without blocking export. Any taxable rollover (Box 2a > $0) or IRA
                    // rollover still projects "G"/"H" verbatim so TY2025 emits Unsupported.
                    if tax_year == 2025 && !is_ira {
                        let code_is_direct_rollover = out_facts
                            .get(&format!("{prefix}.box7"))
                            .and_then(Value::as_str)
                            .is_some_and(|s| {
                                matches!(s.trim().to_ascii_uppercase().as_str(), "G" | "H")
                            });
                        let box2a_is_zero = matches!(
                            out_facts.get(&format!("{prefix}.box2a")),
                            Some(Value::Money(m)) if m.is_zero()
                        );
                        let not_determined = matches!(
                            out_facts.get(&format!("{prefix}.box2b.taxable_not_determined")),
                            Some(Value::Bool(true))
                        );
                        let has_special_box = [
                            "box3",
                            "box6",
                            "box8.amount",
                            "box8.percent",
                            "box9a",
                            "box10",
                            "box12",
                            "box13",
                            "rollover_amount",
                            "is_inherited",
                            "is_roth",
                            "has_qcd",
                        ]
                        .iter()
                        .any(|f| {
                            match out_facts.get(&format!("{prefix}.{f}")) {
                                None | Some(Value::Absent | Value::Bool(false)) => false,
                                Some(Value::Money(m)) => !m.is_zero(),
                                _ => true,
                            }
                        });
                        if code_is_direct_rollover
                            && box2a_is_zero
                            && !not_determined
                            && !has_special_box
                        {
                            out_facts
                                .insert(format!("{prefix}.box7"), Value::Enum("2".to_string()));
                        }
                    }
                }
            }
            continue;
        }

        let w2_prefix = format!("us.w2.{idx}");
        out_facts.insert(format!("{w2_prefix}.owner"), Value::Enum(doc.owner.clone()));

        let mut box12_entries: BTreeMap<usize, Box12Entry> = BTreeMap::new();
        let mut box14_entries: BTreeMap<String, Box14Entry> = BTreeMap::new();
        for (box_key, val) in &doc.boxes {
            if let Some((slot_idx, field)) = parse_w2_box12_key(box_key) {
                box12_entries
                    .entry(slot_idx)
                    .or_default()
                    .set_field(field, doc_box_graph_value(&kind, box_key, val));
            } else if let Some((slot_key, field)) = parse_w2_box14_key(box_key) {
                box14_entries
                    .entry(slot_key.to_string())
                    .or_default()
                    .set_field(field, doc_box_graph_value(&kind, box_key, val));
            } else {
                out_facts.insert(
                    format!("{w2_prefix}.box{box_key}"),
                    doc_box_graph_value(&kind, box_key, val),
                );
            }
        }

        let state_box15 = existing_facts
            .get(&format!("{w2_prefix}.box15"))
            .or_else(|| existing_facts.get(&format!("{w2_prefix}.box15.state")))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or_else(|| {
                doc.boxes
                    .get("15")
                    .or_else(|| doc.boxes.get("15.state"))
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
            });

        for (slot_key, entry) in box14_entries {
            if tax_year <= 2025 && entry.is_ty2025_informational(state_box15) {
                continue;
            }
            entry.emit(&w2_prefix, &slot_key, out_facts);
        }

        let emp_key_id = format!("{w2_prefix}.employer_key");
        let existing_emp = existing_facts
            .get(&emp_key_id)
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .map(ToOwned::to_owned);
        let derived_emp = doc.boxes.get("b").and_then(normalize_ein_value);
        let resolved_emp = if let Some(explicit) = existing_emp {
            Some(explicit)
        } else if let Some(ein) = derived_emp {
            out_facts
                .entry(emp_key_id)
                .or_insert_with(|| Value::Text(ein.clone()));
            Some(ein)
        } else {
            out_facts
                .get(&emp_key_id)
                .and_then(|v| v.as_str())
                .map(ToOwned::to_owned)
        };

        let mut overflow_entries = Vec::new();
        for (slot_idx, entry) in box12_entries {
            if let Some(letter) = FIXED_SLOTS.get(slot_idx) {
                entry.emit(&w2_prefix, &format!("box12{letter}"), out_facts);
            } else if tax_year >= 2026 {
                entry.emit(&w2_prefix, &format!("box12.{slot_idx}"), out_facts);
            } else {
                overflow_entries.push(entry);
            }
        }

        if tax_year <= 2025 && !overflow_entries.is_empty() {
            let is_pa = doc
                .boxes
                .get("15")
                .and_then(|v| v.as_str())
                .is_some_and(|st| st.trim().eq_ignore_ascii_case("PA"));
            let has_box16 = doc.boxes.get("16").is_some_and(|v| !v.is_absent());
            continuations.push(W2ContinuationBatch {
                owner: doc.owner.clone(),
                employer_key: resolved_emp,
                has_pa_box16: is_pa && has_box16,
                overflow_entries,
            });
        }
    }

    if tax_year <= 2025 && !continuations.is_empty() {
        let mut cont_idx = *kind_counts.get("w2").unwrap_or(&0);
        for batch in continuations {
            for chunk in batch.overflow_entries.chunks(4) {
                let w2_prefix = format!("us.w2.{cont_idx}");
                out_facts.insert(
                    format!("{w2_prefix}.owner"),
                    Value::Enum(batch.owner.clone()),
                );
                if let Some(ref key) = batch.employer_key {
                    out_facts.insert(
                        format!("{w2_prefix}.employer_key"),
                        Value::Text(key.clone()),
                    );
                }
                if batch.has_pa_box16 {
                    out_facts.insert(format!("{w2_prefix}.box15"), Value::Text("PA".into()));
                    out_facts.insert(format!("{w2_prefix}.box16"), Value::Money(Money::ZERO));
                }
                for (slot, entry) in FIXED_SLOTS.iter().zip(chunk.iter()) {
                    entry.emit(&w2_prefix, &format!("box12{slot}"), out_facts);
                }
                cont_idx += 1;
            }
        }
    }

    kind_counts
}

/// A source tax document with typed box values.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Document {
    #[serde(default = "default_doc_id")]
    pub id: String,
    pub kind: String,
    #[serde(default = "default_owner")]
    pub owner: String,
    #[serde(default)]
    pub boxes: BTreeMap<String, Value>,
}

fn default_doc_id() -> String {
    "doc".to_string()
}

fn default_owner() -> String {
    "taxpayer".to_string()
}

impl Document {
    pub fn new(id: impl Into<String>, kind: impl Into<String>, owner: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            kind: kind.into(),
            owner: owner.into(),
            boxes: BTreeMap::new(),
        }
    }

    pub fn with_box(mut self, box_num: impl Into<String>, val: impl Into<Value>) -> Self {
        self.boxes.insert(box_num.into(), val.into());
        self
    }

    /// Converts document fields into graph facts for a given instance index:
    /// `us.<kind>.<index>.box<box_key>` and `us.<kind>.<index>.owner`.
    pub fn populate_graph_facts(&self, index: usize, facts: &mut BTreeMap<String, Value>) {
        let kind = self.kind.to_ascii_lowercase();
        facts.insert(
            format!("us.{kind}.{index}.owner"),
            Value::Enum(self.owner.clone()),
        );
        for (box_key, val) in &self.boxes {
            let graph_val = doc_box_graph_value(&kind, box_key, val);
            if is_ui_metadata_doc_box(&kind, box_key)
                || is_zero_omitted_doc_box(&kind, box_key, &graph_val)
            {
                continue;
            }
            let fact_id = if is_direct_statement_fact_key(&kind, box_key) {
                format!("us.{kind}.{index}.{box_key}")
            } else {
                format!("us.{kind}.{index}.box{box_key}")
            };
            facts.insert(fact_id, graph_val);
        }
        if kind == "w2"
            && let Some(ein) = self.boxes.get("b").and_then(normalize_ein_value)
        {
            facts
                .entry(format!("us.w2.{index}.employer_key"))
                .or_insert_with(|| Value::Text(ein));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn form_1099r_is_conversion_projects_only_when_true_on_ty2025() {
        let doc_true = Document::new("d1", "1099-r", "taxpayer")
            .with_box("1", parse_doc_box_value("1099-r", "1", "7000.00"))
            .with_box("2a", parse_doc_box_value("1099-r", "2a", "7000.00"))
            .with_box("7", parse_doc_box_value("1099-r", "7", "2"))
            .with_box(
                "7.ira_sep_simple",
                parse_doc_box_value("1099-r", "7.ira_sep_simple", "true"),
            )
            .with_box(
                "is_conversion",
                parse_doc_box_value("1099-r", "is_conversion", "true"),
            );
        let doc_false = Document::new("d2", "1099-r", "spouse")
            .with_box("1", parse_doc_box_value("1099-r", "1", "5000.00"))
            .with_box("2a", parse_doc_box_value("1099-r", "2a", "5000.00"))
            .with_box("7", parse_doc_box_value("1099-r", "7", "7"))
            .with_box(
                "7.ira_sep_simple",
                parse_doc_box_value("1099-r", "7.ira_sep_simple", "true"),
            )
            .with_box(
                "is_conversion",
                parse_doc_box_value("1099-r", "is_conversion", "false"),
            );

        let mut facts_2025 = BTreeMap::new();
        populate_documents_graph_facts(
            &[doc_true.clone(), doc_false.clone()],
            2025,
            &BTreeMap::new(),
            &mut facts_2025,
        );
        assert_eq!(
            facts_2025.get("us.1099-r.0.is_conversion"),
            Some(&Value::Bool(true))
        );
        assert!(!facts_2025.contains_key("us.1099-r.1.is_conversion"));

        let mut facts_2026 = BTreeMap::new();
        populate_documents_graph_facts(
            &[doc_true, doc_false],
            2026,
            &BTreeMap::new(),
            &mut facts_2026,
        );
        assert!(!facts_2026.contains_key("us.1099-r.0.is_conversion"));
        assert!(!facts_2026.contains_key("us.1099-r.1.is_conversion"));
    }

    #[test]
    fn form_1099b_multiline_boxes_parse_and_entry_mode_is_not_projected() {
        let doc = Document::new("b1", "1099-b", "taxpayer")
            .with_box("1a", parse_doc_box_value("1099-b", "1a", "100 sh AAPL"))
            .with_box("1b", parse_doc_box_value("1099-b", "1b", "Various"))
            .with_box("1c", parse_doc_box_value("1099-b", "1c", "2025-08-20"))
            .with_box("1d", parse_doc_box_value("1099-b", "1d", "15000.00"))
            .with_box(
                "correct_basis",
                parse_doc_box_value("1099-b", "correct_basis", "12000.00"),
            )
            .with_box("2", parse_doc_box_value("1099-b", "2", "long"))
            .with_box("5", parse_doc_box_value("1099-b", "5", "true"))
            .with_box("12", parse_doc_box_value("1099-b", "12", "false"))
            .with_box(
                "entry_mode",
                parse_doc_box_value("1099-b", "entry_mode", "summary"),
            );

        assert_eq!(
            doc.boxes.get("1a"),
            Some(&Value::Text("100 sh AAPL".into()))
        );
        assert_eq!(doc.boxes.get("1b"), Some(&Value::Text("Various".into())));
        assert_eq!(doc.boxes.get("1c"), Some(&Value::Text("2025-08-20".into())));
        assert_eq!(
            doc.boxes.get("entry_mode"),
            Some(&Value::Enum("summary".into()))
        );

        let mut facts = BTreeMap::new();
        populate_documents_graph_facts(&[doc], 2025, &BTreeMap::new(), &mut facts);
        assert_eq!(
            facts.get("us.1099-b.0.box1a"),
            Some(&Value::Text("100 sh AAPL".into()))
        );
        assert_eq!(
            facts.get("us.1099-b.0.box1b"),
            Some(&Value::Text("Various".into()))
        );
        assert_eq!(
            facts.get("us.1099-b.0.box1c"),
            Some(&Value::Text("2025-08-20".into()))
        );
        assert!(!facts.contains_key("us.1099-b.0.boxentry_mode"));
        assert!(!facts.contains_key("us.1099-b.0.entry_mode"));
    }

    #[test]
    fn form_1099b_single_document_with_multiple_lines_projects_sequential_lots() {
        let doc = Document::new("b-multi", "1099-b", "joint")
            .with_box(
                "payer",
                parse_doc_box_value("1099-b", "payer", "Synthetic Brokerage"),
            )
            .with_box(
                "records_complete",
                parse_doc_box_value("1099-b", "records_complete", "true"),
            )
            .with_box(
                "wash_sale_reviewed",
                parse_doc_box_value("1099-b", "wash_sale_reviewed", "true"),
            )
            .with_box(
                "lines.0.1a",
                parse_doc_box_value("1099-b", "lines.0.1a", "10 sh AAPL"),
            )
            .with_box(
                "lines.0.1b",
                parse_doc_box_value("1099-b", "lines.0.1b", "2024-01-10"),
            )
            .with_box(
                "lines.0.1c",
                parse_doc_box_value("1099-b", "lines.0.1c", "2025-05-12"),
            )
            .with_box(
                "lines.0.1d",
                parse_doc_box_value("1099-b", "lines.0.1d", "2000.00"),
            )
            .with_box(
                "lines.0.1e",
                parse_doc_box_value("1099-b", "lines.0.1e", "1500.00"),
            )
            .with_box(
                "lines.0.2",
                parse_doc_box_value("1099-b", "lines.0.2", "long"),
            )
            .with_box(
                "lines.0.12",
                parse_doc_box_value("1099-b", "lines.0.12", "true"),
            )
            .with_box(
                "lines.0.entry_mode",
                parse_doc_box_value("1099-b", "lines.0.entry_mode", "individual"),
            )
            .with_box(
                "lines.1.1a",
                parse_doc_box_value("1099-b", "lines.1.1a", "25 sh MSFT"),
            )
            .with_box(
                "lines.1.1d",
                parse_doc_box_value("1099-b", "lines.1.1d", "9000.00"),
            )
            .with_box(
                "lines.1.correct_basis",
                parse_doc_box_value("1099-b", "lines.1.correct_basis", "7500.00"),
            )
            .with_box(
                "lines.1.2",
                parse_doc_box_value("1099-b", "lines.1.2", "short"),
            )
            .with_box(
                "lines.1.5",
                parse_doc_box_value("1099-b", "lines.1.5", "true"),
            )
            .with_box(
                "lines.1.12",
                parse_doc_box_value("1099-b", "lines.1.12", "false"),
            )
            .with_box(
                "lines.1.entry_mode",
                parse_doc_box_value("1099-b", "lines.1.entry_mode", "summary"),
            );

        assert_eq!(count_1099b_lots(&doc), 2);
        assert_eq!(
            doc.boxes.get("lines.0.2"),
            Some(&Value::Enum("long".into()))
        );
        assert_eq!(
            doc.boxes.get("lines.1.1a"),
            Some(&Value::Text("25 sh MSFT".into()))
        );
        assert_eq!(
            doc.boxes.get("lines.1.entry_mode"),
            Some(&Value::Enum("summary".into()))
        );

        let existing =
            BTreeMap::from([("us.filing_status".to_string(), Value::Enum("mfj".into()))]);
        let mut facts = BTreeMap::new();
        let counts = populate_documents_graph_facts(&[doc], 2025, &existing, &mut facts);

        assert_eq!(counts.get("1099-b"), Some(&2));
        assert_eq!(
            facts.get("us.1099-b.0.owner"),
            Some(&Value::Enum("taxpayer".into()))
        );
        assert_eq!(
            facts.get("us.1099-b.1.owner"),
            Some(&Value::Enum("taxpayer".into()))
        );
        assert_eq!(
            facts.get("us.1099-b.0.boxpayer"),
            Some(&Value::Text("Synthetic Brokerage".into()))
        );
        assert_eq!(
            facts.get("us.1099-b.1.boxpayer"),
            Some(&Value::Text("Synthetic Brokerage".into()))
        );
        assert_eq!(
            facts.get("us.1099-b.0.records_complete"),
            Some(&Value::Bool(true))
        );
        assert_eq!(
            facts.get("us.1099-b.1.wash_sale_reviewed"),
            Some(&Value::Bool(true))
        );
        assert_eq!(
            facts.get("us.1099-b.0.box1a"),
            Some(&Value::Text("10 sh AAPL".into()))
        );
        assert_eq!(
            facts.get("us.1099-b.1.correct_basis"),
            Some(&Value::Money(Money::from_dollars(7500)))
        );
        assert!(!facts.keys().any(|k| k.contains("entry_mode")));
    }
}
