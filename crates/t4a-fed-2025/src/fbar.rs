//! FBAR (FinCEN Report 114) for calendar year 2025: parameters, the Treasury rate table and
//! the per-filer worksheet. Spec: `research/specs/2025/us/fbar.md`.
//!
//! The FBAR is not part of the income tax return. Each person files it at FinCEN's BSA
//! E-Filing System; this crate decides whether one is required and lists what to enter.
//! It never files, signs or submits anything. The graph rules live in `rules/fbar.rs`.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use t4a_graph::{Graph, Value};
use t4a_money::{Money, Rate};

/// Account instances the engine computes (`us.foreign_account.0` to `.99`). Facts for a
/// later index are reported as unsupported, never ignored.
pub const ACCOUNTS: usize = 100;

/// The two people an FBAR determination is made for on a Form 1040.
pub const PEOPLE: [&str; 2] = ["taxpayer", "spouse"];

/// Per-account fact suffixes under `us.foreign_account.<n>.`.
pub const FIELDS: &[&str] = &[
    "owner",
    "interest",
    "other_joint_owners",
    "held_through_entity",
    "country",
    "country_code",
    "account_type",
    "account_type_other",
    "currency",
    "max_value",
    "amount_unknown",
    "exchange_rate",
    "exchange_rate_source",
    "may_be_excepted",
];

/// One reporting exception the FinCEN instructions list for an individual's account.
pub struct Exception {
    /// Fact suffix under `us.foreign_account.<n>.`.
    pub field: &'static str,
    /// Applies only to signature authority without a financial interest.
    pub signature_only: bool,
    pub label: &'static str,
    pub citation: &'static str,
}

/// Each exception is its own fact (FinCEN Form 114 instructions (v1.4) pp.6-8, Exceptions).
/// Entity-only exceptions (consolidated FBAR) and the trust-beneficiary exception are not
/// facts here: an account held through an entity or trust is unsupported.
pub const EXCEPTIONS: &[Exception] = &[
    Exception {
        field: "excepted.ira",
        signature_only: false,
        label: "Held in an IRA you own or are a beneficiary of",
        citation: "FinCEN Form 114 instructions (v1.4) p.7, IRA Owners and Beneficiaries; 31 CFR 1010.350(g)(4)",
    },
    Exception {
        field: "excepted.qualified_plan",
        signature_only: false,
        label: "Held by or for a 401(a), 403(a) or 403(b) plan you participate in or are a beneficiary of",
        citation: "FinCEN Form 114 instructions (v1.4) p.7, Participants in and Beneficiaries of Tax-Qualified Retirement Plans; 31 CFR 1010.350(g)(4)",
    },
    Exception {
        field: "excepted.military_banking_facility",
        signature_only: false,
        label: "Maintained with a United States military banking facility",
        citation: "FinCEN Form 114 instructions (v1.4) p.8, United States Military Banking Facility; 31 CFR 1010.350(c)(4)(iii)",
    },
    Exception {
        field: "excepted.governmental_entity",
        signature_only: false,
        label: "An account of a United States governmental entity",
        citation: "FinCEN Form 114 instructions (v1.4) pp.6-7, Governmental Entity; 31 CFR 1010.350(c)(4)(i)",
    },
    Exception {
        field: "excepted.international_financial_institution",
        signature_only: false,
        label: "An account of an international financial institution the United States is a member of",
        citation: "FinCEN Form 114 instructions (v1.4) p.7, International Financial Institution; 31 CFR 1010.350(c)(4)(ii)",
    },
    Exception {
        field: "excepted.correspondent_account",
        signature_only: false,
        label: "A bank's correspondent or nostro account used solely for bank-to-bank settlements",
        citation: "FinCEN Form 114 instructions (v1.4) p.6, Correspondent/Nostro Account; 31 CFR 1010.350(c)(4)(iv)",
    },
    Exception {
        field: "excepted.signature.bank_officer",
        signature_only: true,
        label: "Officer or employee of an OCC/Fed/FDIC/OTS/NCUA-examined bank, for the bank's account",
        citation: "FinCEN Form 114 instructions (v1.4) p.7, Signature Authority item 1; 31 CFR 1010.350(f)(2)(i)",
    },
    Exception {
        field: "excepted.signature.sec_cftc_institution",
        signature_only: true,
        label: "Officer or employee of an SEC- or CFTC-registered and examined institution, for its account",
        citation: "FinCEN Form 114 instructions (v1.4) p.7, Signature Authority item 2; 31 CFR 1010.350(f)(2)(ii)",
    },
    Exception {
        field: "excepted.signature.authorized_service_provider",
        signature_only: true,
        label: "Officer or employee of an Authorized Service Provider, for a registered investment company's account",
        citation: "FinCEN Form 114 instructions (v1.4) p.7, Signature Authority item 3; 31 CFR 1010.350(f)(2)(iii)",
    },
    Exception {
        field: "excepted.signature.listed_entity",
        signature_only: true,
        label: "Officer or employee of an entity with equity listed on a U.S. national securities exchange, for its account",
        citation: "FinCEN Form 114 instructions (v1.4) p.7, Signature Authority item 4; 31 CFR 1010.350(f)(2)(iv)",
    },
    Exception {
        field: "excepted.signature.listed_parent_subsidiary",
        signature_only: true,
        label: "Officer or employee of a U.S. subsidiary in its listed U.S. parent's consolidated FBAR, for the subsidiary's account",
        citation: "FinCEN Form 114 instructions (v1.4) p.7, Signature Authority item 5; 31 CFR 1010.350(f)(2)(iv)",
    },
    Exception {
        field: "excepted.signature.section_12g_entity",
        signature_only: true,
        label: "Officer or employee of an entity with equity registered under Exchange Act section 12(g), for its account",
        citation: "FinCEN Form 114 instructions (v1.4) p.7, Signature Authority item 6; 31 CFR 1010.350(f)(2)(v)",
    },
];

/// Identity facts (`id.foreign_account.<n>.<suffix>`) the worksheet prints. They never affect
/// the determination and never enter a scenario file (docs/CONVENTIONS.md#pii).
pub const IDENTITY_FIELDS: &[(&str, &str)] = &[
    ("institution.name", "Item 17: Name of financial institution"),
    ("number", "Item 18: Account number or other designation"),
    (
        "institution.address",
        "Item 19: Mailing address of financial institution",
    ),
    ("institution.city", "Item 20: City"),
    ("institution.state", "Item 21: State, if known"),
    (
        "institution.postal_code",
        "Item 22: Foreign postal code, if known",
    ),
];

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FbarParams {
    pub fbar: Fbar,
    pub f8938: F8938,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fbar {
    pub source: String,
    /// The aggregate maximum value must exceed this amount.
    pub threshold: Money,
    /// Item 14: a financial interest in this many accounts or more lists only the count.
    pub many_accounts: usize,
    pub calendar_year: i32,
    pub due: Due,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Due {
    pub source: String,
    pub due_date: String,
    pub extended_due_date: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct F8938 {
    pub source: String,
    pub us_unmarried_last_day: Money,
    pub us_unmarried_any_time: Money,
    pub us_mfj_last_day: Money,
    pub us_mfj_any_time: Money,
    pub us_mfs_last_day: Money,
    pub us_mfs_any_time: Money,
    pub abroad_unmarried_last_day: Money,
    pub abroad_unmarried_any_time: Money,
    pub abroad_mfj_last_day: Money,
    pub abroad_mfj_any_time: Money,
    pub abroad_mfs_last_day: Money,
    pub abroad_mfs_any_time: Money,
}

impl F8938 {
    /// The lower, last-day-of-the-year threshold for a filing status. Single, head of
    /// household and qualifying surviving spouse filers are unmarried or file separately;
    /// both use the same amounts (i8938 (Rev. 11-2021) p.4).
    pub fn last_day_threshold(&self, status: &str, abroad: bool) -> Money {
        match (status, abroad) {
            ("mfj", false) => self.us_mfj_last_day,
            ("mfj", true) => self.abroad_mfj_last_day,
            ("mfs", false) => self.us_mfs_last_day,
            ("mfs", true) => self.abroad_mfs_last_day,
            (_, false) => self.us_unmarried_last_day,
            (_, true) => self.abroad_unmarried_last_day,
        }
    }
}

pub const PARAMS_TOML: &str = include_str!("../fbar-params.toml");
pub const RATES_TOML: &str = include_str!("../fbar-rates-2025.toml");

/// The compiled-in FBAR and Form 8938 parameters, parsed once.
pub fn params() -> &'static FbarParams {
    static P: OnceLock<FbarParams> = OnceLock::new();
    P.get_or_init(|| toml::from_str(PARAMS_TOML).expect("fbar-params.toml is valid"))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RateTable {
    source: String,
    effective_date: String,
    rate: Vec<RateRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RateRow {
    currency: String,
    rate: String,
}

fn rate_table() -> &'static BTreeMap<String, Rate> {
    static T: OnceLock<BTreeMap<String, Rate>> = OnceLock::new();
    T.get_or_init(|| {
        let table: RateTable = toml::from_str(RATES_TOML).expect("fbar-rates-2025.toml is valid");
        assert!(!table.source.is_empty() && table.effective_date == "2025-12-31");
        table
            .rate
            .into_iter()
            .map(|row| {
                let rate = Rate::decimal(&row.rate).expect("exact decimal rate");
                (row.currency, rate)
            })
            .collect()
    })
}

/// The Treasury Reporting Rate of Exchange effective December 31, 2025, in units of the
/// currency per U.S. dollar, keyed by Treasury's "Country-Currency" description (for
/// example `Korea-Won`). `None` when the cited table has no rate for that currency.
pub fn treasury_rate(currency: &str) -> Option<Rate> {
    rate_table().get(currency).copied()
}

/// Every currency the cited table has a December 31, 2025 rate for.
pub fn treasury_currencies() -> impl Iterator<Item = &'static str> {
    rate_table().keys().map(String::as_str)
}

/// A rate fact entered as a decimal (`"1443.75"`, `"0.851"`), however the scenario parser
/// typed it. Floats never appear: the text is parsed exactly.
pub fn rate_value(value: &Value) -> Option<Rate> {
    match value {
        Value::Rate(r) => Some(*r),
        Value::Money(m) => Some(Rate::new(i128::from(m.cents()), 100)),
        Value::Integer(i) => Some(Rate::new(i128::from(*i), 1)),
        Value::Enum(s) | Value::Text(s) => Rate::decimal(s).ok(),
        _ => None,
    }
}

/// `n/d` as a plain decimal, for display of exact rates (`1443.75`).
pub fn rate_text(rate: Rate) -> String {
    let (n, d) = (rate.numerator(), rate.denominator());
    let whole = n / d;
    let mut rem = (n % d).abs();
    if rem == 0 {
        return whole.to_string();
    }
    let mut digits = String::new();
    while rem != 0 && digits.len() < 12 {
        rem *= 10;
        digits.push(char::from(b'0' + u8::try_from(rem / d).unwrap_or(0)));
        rem %= d;
    }
    format!("{whole}.{digits}")
}

pub fn account_fact(n: usize, field: &str) -> String {
    format!("us.foreign_account.{n}.{field}")
}

/// Which FBAR Part an account goes in (FinCEN Form 114 instructions (v1.4) pp.15-19).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Part {
    /// Part II: owned separately, financial interest.
    #[serde(rename = "II")]
    Separate,
    /// Part III: owned jointly.
    #[serde(rename = "III")]
    Joint,
    /// Part IV: signature authority but no financial interest.
    #[serde(rename = "IV")]
    SignatureOnly,
}

impl Part {
    pub fn title(self) -> &'static str {
        match self {
            Part::Separate => "Part II, financial account owned separately",
            Part::Joint => "Part III, financial account owned jointly",
            Part::SignatureOnly => "Part IV, signature authority but no financial interest",
        }
    }
}

/// One account's checked facts and computed item 15 value, as cached by the rules in
/// `us.fbar.accounts`. `usd` is `None` while a diagnostic leaves the value undecided.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountCalc {
    pub index: usize,
    pub owner: Option<String>,
    pub part: Part,
    pub usd: Option<Money>,
    /// Units of the account currency per U.S. dollar, as exact decimal text.
    pub rate: Option<String>,
    pub rate_source: Option<String>,
    pub excepted: bool,
    pub country: Option<String>,
}

/// Reads the rules' per-account cache (`us.fbar.accounts`).
pub fn cached_accounts(value: &Value) -> Vec<AccountCalc> {
    value
        .as_str()
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default()
}

/// Whether account `n` belongs to `person`: owned by them, or jointly by both spouses.
pub fn belongs_to(owner: Option<&str>, person: &str) -> bool {
    owner == Some(person) || owner == Some("joint")
}

/// One account as the filer enters it at BSA E-Filing.
#[derive(Debug, Clone, Serialize)]
pub struct AccountEntry {
    /// Zero-based `us.foreign_account.<n>` index.
    pub index: usize,
    pub part: Part,
    /// Item 15: maximum value in U.S. dollars, rounded up to the next whole dollar.
    pub item15_max_value_usd: Option<Money>,
    /// The maximum value in the account's currency, before conversion.
    pub max_value_in_currency: Option<Money>,
    pub currency: Option<String>,
    /// Units of the currency per U.S. dollar used for item 15.
    pub exchange_rate: Option<String>,
    pub exchange_rate_source: Option<String>,
    /// Item 16: Bank, Securities or Other.
    pub item16_account_type: Option<String>,
    pub item16_other_description: Option<String>,
    /// Items 17-22 come from identity facts; `None` means not entered.
    pub identity: BTreeMap<String, Option<String>>,
    /// Item 23: two-letter country code.
    pub item23_country_code: Option<String>,
    /// Country name, as listed on Schedule B line 7b.
    pub country: Option<String>,
    /// Item 24, for a Part III account: joint owners other than the filer.
    pub item24_joint_owners: Option<i64>,
}

/// An account not reported because a listed exception applies.
#[derive(Debug, Clone, Serialize)]
pub struct ExceptedAccount {
    pub index: usize,
    pub reason: String,
    pub citation: String,
}

/// The FBAR determination and entries for one person.
#[derive(Debug, Clone, Serialize)]
pub struct FilerSheet {
    /// `taxpayer` or `spouse`.
    pub person: String,
    /// `Some(true)`: this person must file. `None`: not decided; see the return's diagnostics.
    pub required: Option<bool>,
    /// Sum of item 15 values of reportable accounts, compared with the threshold.
    pub aggregate_max_value_usd: Option<Money>,
    /// Item 14a: a financial interest in 25 or more accounts lists the count instead.
    pub item14a_account_count: Option<usize>,
    pub accounts: Vec<AccountEntry>,
    pub excepted: Vec<ExceptedAccount>,
    /// Items this program does not prepare for this person (FBAR Parts III-V owner data).
    pub not_prepared: Vec<String>,
    /// The spouse's own-FBAR exception may apply (all reportable accounts owned jointly with
    /// the filing spouse; FinCEN p.6).
    pub spouse_joint_exception_possible: bool,
}

/// The FBAR worksheet: per-person determination, every item to enter and the deadlines.
#[derive(Debug, Clone, Serialize)]
pub struct Worksheet {
    pub calendar_year: i32,
    pub threshold: Money,
    pub due_date: String,
    pub extended_due_date: String,
    pub filers: Vec<FilerSheet>,
    /// Notes the filer must read: separate filing, Form 114a, record keeping.
    pub notes: Vec<String>,
    pub citations: Vec<String>,
}

fn text(graph: &Graph, id: &str) -> Option<String> {
    graph
        .get_value(id)
        .as_str()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

/// Builds the worksheet from an evaluated graph. Identity facts (`id.foreign_account.*`)
/// are read from the graph when present; missing ones are listed as not entered.
pub fn worksheet(graph: &Graph) -> Worksheet {
    let p = params();
    let married = matches!(
        graph.get_value("us.filing_status").as_str(),
        Some("mfj" | "mfs")
    );
    let calcs = cached_accounts(graph.get_value("us.fbar.accounts"));
    let mut filers = Vec::new();
    for person in PEOPLE {
        if person == "spouse" && !married {
            continue;
        }
        let mine: Vec<&AccountCalc> = calcs
            .iter()
            .filter(|a| belongs_to(a.owner.as_deref(), person))
            .collect();
        if mine.is_empty() {
            continue;
        }
        let mut accounts = Vec::new();
        let mut excepted = Vec::new();
        for calc in mine {
            let n = calc.index;
            let applied: Vec<&Exception> = EXCEPTIONS
                .iter()
                .filter(|e| graph.get_value(&account_fact(n, e.field)).as_bool() == Some(true))
                .collect();
            if calc.excepted {
                excepted.push(ExceptedAccount {
                    index: n,
                    reason: applied
                        .iter()
                        .map(|e| e.label)
                        .collect::<Vec<_>>()
                        .join("; "),
                    citation: applied
                        .iter()
                        .map(|e| e.citation)
                        .collect::<Vec<_>>()
                        .join("; "),
                });
                continue;
            }
            let part = calc.part;
            let fact = |f: &str| account_fact(n, f);
            accounts.push(AccountEntry {
                index: n,
                part,
                item15_max_value_usd: calc.usd,
                max_value_in_currency: graph.get_value(&fact("max_value")).as_money(),
                currency: text(graph, &fact("currency")),
                exchange_rate: calc.rate.clone(),
                exchange_rate_source: calc.rate_source.clone(),
                item16_account_type: text(graph, &fact("account_type")),
                item16_other_description: text(graph, &fact("account_type_other")),
                identity: IDENTITY_FIELDS
                    .iter()
                    .map(|(suffix, _)| {
                        (
                            (*suffix).to_owned(),
                            text(graph, &format!("id.foreign_account.{n}.{suffix}")),
                        )
                    })
                    .collect(),
                item23_country_code: text(graph, &fact("country_code")),
                country: calc.country.clone(),
                item24_joint_owners: (part == Part::Joint).then(|| {
                    let others = graph
                        .get_value(&fact("other_joint_owners"))
                        .as_integer()
                        .unwrap_or(0);
                    others + i64::from(text(graph, &fact("owner")).as_deref() == Some("joint"))
                }),
            });
        }
        let required = graph
            .get_value(&format!("us.fbar.{person}.required"))
            .as_bool();
        let financial = accounts
            .iter()
            .filter(|a| a.part != Part::SignatureOnly)
            .count();
        let many = financial >= p.fbar.many_accounts;
        let mut not_prepared = Vec::new();
        if required == Some(true) {
            if !many && accounts.iter().any(|a| a.part == Part::Joint) {
                not_prepared.push(
                    "Part III items 24-33 (joint owner identity) are not prepared; FBAR Part III is unsupported"
                        .to_owned(),
                );
            }
            if accounts.iter().any(|a| a.part == Part::SignatureOnly) {
                not_prepared.push(
                    "Part IV items 34-43 (account owner identity and your title) are not prepared; FBAR Part IV is unsupported"
                        .to_owned(),
                );
            }
        }
        // FinCEN p.6, condition (1): every account this spouse must report is jointly
        // *owned* with the filing spouse. Signature authority is not ownership (p.5), so a
        // Part IV account rules the exception out.
        let spouse_joint_exception_possible = married
            && !accounts.is_empty()
            && accounts.iter().all(|a| {
                a.part == Part::Joint
                    && calcs
                        .iter()
                        .any(|c| c.index == a.index && c.owner.as_deref() == Some("joint"))
            });
        filers.push(FilerSheet {
            person: person.to_owned(),
            required,
            aggregate_max_value_usd: graph
                .get_value(&format!("us.fbar.{person}.aggregate"))
                .as_money(),
            item14a_account_count: many.then_some(financial),
            accounts,
            excepted,
            not_prepared,
            spouse_joint_exception_possible,
        });
    }
    Worksheet {
        calendar_year: p.fbar.calendar_year,
        threshold: p.fbar.threshold,
        due_date: p.fbar.due.due_date.clone(),
        extended_due_date: p.fbar.due.extended_due_date.clone(),
        filers,
        notes: vec![
            "The FBAR (FinCEN Report 114) is not part of your income tax return. Do not attach it to Form 1040 or mail it to the IRS. Each person who must file submits it themselves, electronically, on FinCEN's BSA E-Filing System; this program does not file, sign or submit it.".to_owned(),
            format!(
                "The FBAR for calendar year {} is due {}. FinCEN grants every filer an automatic extension to {}; no request is needed.",
                p.fbar.calendar_year, p.fbar.due.due_date, p.fbar.due.extended_due_date
            ),
            format!(
                "An FBAR is required when the maximum values of a person's reportable foreign accounts total more than {}. Report every reportable account of a filer who must file, including accounts worth less than that on their own.",
                p.fbar.threshold.display_us()
            ),
            "Item 15 is the account's maximum value during the year, converted at the Treasury Reporting Rate of Exchange for December 31 and rounded up to the next whole dollar.".to_owned(),
            "Spouses: a spouse need not file a separate FBAR only if all of that spouse's reportable accounts are jointly owned with the filing spouse, the filing spouse reports them on a timely FBAR, and both complete and keep Form 114a (not sent to FinCEN). Otherwise each spouse files and reports the entire value of each joint account.".to_owned(),
            "Keep records of each account (name on the account, number, institution name and address, type and maximum value) for 5 years from April 15, 2026.".to_owned(),
        ],
        citations: vec![
            "FinCEN Form 114 instructions (v1.4) p.4 (Who Must File), pp.6-8 (Exceptions, Filing Information), pp.10-11 (Monetary amounts), pp.14-20 (Items 14-43)".to_owned(),
            "31 CFR 1010.350; 31 CFR 1010.306(c) as superseded by P.L. 114-41 sec. 2006(b)(11)".to_owned(),
            "Treasury Reporting Rates of Exchange, effective 2025-12-31".to_owned(),
            "i1040sb (2025) pp.2-3, Lines 7a and 7b".to_owned(),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parameters_and_rates_parse_with_sources() {
        let p = params();
        assert!(!p.fbar.source.is_empty() && !p.fbar.due.source.is_empty());
        assert!(!p.f8938.source.is_empty());
        assert_eq!(p.fbar.threshold, Money::from_dollars(10_000));
        // Treasury Reporting Rates of Exchange, record and effective date 2025-12-31.
        assert_eq!(treasury_rate("Korea-Won"), Rate::decimal("1443.75").ok());
        assert_eq!(treasury_rate("Euro Zone-Euro"), Rate::decimal("0.851").ok());
        assert_eq!(treasury_rate("Atlantis-Shell"), None);
        // The 2026 amendments are excluded: Bulgaria keeps its 2025-12-31 line.
        assert_eq!(
            treasury_rate("Bulgaria-Lev New"),
            Rate::decimal("1.664").ok()
        );
        assert_eq!(treasury_currencies().count(), 167);
    }

    #[test]
    fn rate_text_is_exact() {
        assert_eq!(rate_text(Rate::decimal("1443.75").unwrap()), "1443.75");
        assert_eq!(rate_text(Rate::decimal("0.851").unwrap()), "0.851");
        assert_eq!(rate_text(Rate::ONE), "1");
    }
}
