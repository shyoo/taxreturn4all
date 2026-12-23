//! FBAR worksheet for a scenario: per filer, every item to enter at FinCEN's BSA E-Filing
//! System for each foreign account (research/specs/2025/us/fbar.md).
//!
//! The FBAR is not part of the income tax return. This prints what to enter; it never files,
//! signs or submits anything.

use std::collections::BTreeMap;

use serde::Serialize;
use t4a_fed_2025::fbar::{AccountEntry, FilerSheet, IDENTITY_FIELDS, Part, Worksheet};
use t4a_graph::{Diagnostic, Graph, Severity};
use t4a_model::Scenario;

use crate::CliError;

fn map_2026_part(part: t4a_fed_2026::fbar::Part) -> Part {
    match part {
        t4a_fed_2026::fbar::Part::Separate => Part::Separate,
        t4a_fed_2026::fbar::Part::Joint => Part::Joint,
        t4a_fed_2026::fbar::Part::SignatureOnly => Part::SignatureOnly,
    }
}

fn map_2026_worksheet(w: t4a_fed_2026::fbar::Worksheet) -> Worksheet {
    Worksheet {
        calendar_year: w.calendar_year,
        threshold: w.threshold,
        due_date: w.due_date,
        extended_due_date: w.extended_due_date,
        filers: w
            .filers
            .into_iter()
            .map(|f| FilerSheet {
                person: f.person,
                required: f.required,
                aggregate_max_value_usd: f.aggregate_max_value_usd,
                item14a_account_count: f.item14a_account_count,
                accounts: f
                    .accounts
                    .into_iter()
                    .map(|a| AccountEntry {
                        index: a.index,
                        part: map_2026_part(a.part),
                        item15_max_value_usd: a.item15_max_value_usd,
                        max_value_in_currency: a.max_value_in_currency,
                        currency: a.currency,
                        exchange_rate: a.exchange_rate,
                        exchange_rate_source: a.exchange_rate_source,
                        item16_account_type: a.item16_account_type,
                        item16_other_description: a.item16_other_description,
                        identity: a.identity,
                        item23_country_code: a.item23_country_code,
                        country: a.country,
                        item24_joint_owners: a.item24_joint_owners,
                    })
                    .collect(),
                excepted: f
                    .excepted
                    .into_iter()
                    .map(|e| t4a_fed_2025::fbar::ExceptedAccount {
                        index: e.index,
                        reason: e.reason,
                        citation: e.citation,
                    })
                    .collect(),
                not_prepared: f.not_prepared,
                spouse_joint_exception_possible: f.spouse_joint_exception_possible,
            })
            .collect(),
        notes: w.notes,
        citations: w.citations,
    }
}

fn worksheet_for_year(tax_year: u32, graph: &Graph) -> Result<Worksheet, CliError> {
    match tax_year {
        2025 => Ok(t4a_fed_2025::fbar::worksheet(graph)),
        2026 => Ok(map_2026_worksheet(t4a_fed_2026::fbar::worksheet(graph))),
        _ => Err(CliError::UnsupportedJurisdiction {
            jurisdiction: "us".into(),
            tax_year,
        }),
    }
}

/// The worksheet and the return's diagnostics that concern foreign accounts.
#[derive(Debug, Clone, Serialize)]
pub struct FbarReport {
    pub scenario: String,
    pub worksheet: Worksheet,
    /// Error and Unsupported diagnostics on FBAR, Schedule B Part III or Form 8938 facts.
    pub unresolved: Vec<Diagnostic>,
}

fn concerns_foreign_accounts(d: &Diagnostic) -> bool {
    d.ids.iter().any(|id| {
        id.starts_with("us.foreign_account.")
            || id.starts_with("us.foreign.")
            || id.starts_with("us.fbar.")
            || id.starts_with("us.schb.l7")
            || id.starts_with("us.f8938")
    })
}

/// Computes the scenario (with an optional fictitious identity for items 17-22) and builds
/// the FBAR worksheet. The library function the app can call is
/// [`t4a_fed_2025::fbar::worksheet`] (or [`t4a_fed_2026::fbar::worksheet`]); this adds the scenario's diagnostics.
pub fn fbar_report(
    scenario: &Scenario,
    identity: &BTreeMap<String, String>,
) -> Result<FbarReport, CliError> {
    let _ = crate::register_rules(scenario)?;
    let session =
        crate::parity::session_with_identity(scenario, identity).map_err(CliError::Graph)?;
    let graph = session.graph();
    let worksheet = worksheet_for_year(scenario.meta.tax_year, graph)?;
    Ok(FbarReport {
        scenario: scenario.meta.id.clone(),
        worksheet,
        unresolved: graph
            .get_diagnostics()
            .into_iter()
            .filter(|d| matches!(d.severity, Severity::Error | Severity::Unsupported))
            .filter(concerns_foreign_accounts)
            .collect(),
    })
}

fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace('\n', " ")
}

fn or_missing(value: Option<&str>, fact: &str) -> String {
    value.map_or_else(
        || format!("(not entered: `{fact}`; copy it from your statement)"),
        cell,
    )
}

fn person_title(person: &str) -> &'static str {
    if person == "spouse" {
        "Spouse"
    } else {
        "Taxpayer"
    }
}

fn type_label(kind: Option<&str>) -> &'static str {
    match kind {
        Some("bank") => "Bank",
        Some("securities") => "Securities",
        Some("other") => "Other",
        _ => "(not entered)",
    }
}

fn account_table(s: &mut String, a: &AccountEntry, position: usize) {
    s.push_str(&format!(
        "### Account {position} (`us.foreign_account.{}`): {}\n\n| Item | Enter |\n|---|---|\n",
        a.index,
        a.part.title()
    ));
    let value = a.item15_max_value_usd.map_or_else(
        || "(not decided; see Unresolved)".to_owned(),
        |m| format!("{}", m.whole_dollars().unwrap_or_default()),
    );
    s.push_str(&format!(
        "| 15. Maximum value of account during calendar year (U.S. dollars) | {value} |\n"
    ));
    if let (Some(max), Some(currency)) = (a.max_value_in_currency, a.currency.as_deref()) {
        let how = if currency == "USD" {
            format!("{} U.S. dollars, rounded up to the next whole dollar", max)
        } else {
            format!(
                "{max} {currency} / {} {currency} per U.S. dollar ({}), rounded up to the next whole dollar",
                a.exchange_rate.as_deref().unwrap_or("?"),
                a.exchange_rate_source
                    .as_deref()
                    .unwrap_or("rate not decided")
            )
        };
        s.push_str(&format!("| How item 15 was figured | {} |\n", cell(&how)));
    }
    let mut kind = type_label(a.item16_account_type.as_deref()).to_owned();
    if let Some(other) = &a.item16_other_description {
        kind = format!("{kind}: {other}");
    }
    s.push_str(&format!("| 16. Type of account | {} |\n", cell(&kind)));
    for (suffix, label) in IDENTITY_FIELDS {
        let fact = format!("id.foreign_account.{}.{suffix}", a.index);
        let value = a.identity.get(*suffix).and_then(Option::as_deref);
        let shown = if value.is_none()
            && matches!(*suffix, "institution.state" | "institution.postal_code")
        {
            "(leave blank if not known)".to_owned()
        } else {
            or_missing(value, &fact)
        };
        s.push_str(&format!("| {label} | {shown} |\n"));
    }
    s.push_str(&format!(
        "| 23. Country (two-letter code) | {} |\n",
        or_missing(
            a.item23_country_code.as_deref(),
            &format!("us.foreign_account.{}.country_code", a.index)
        )
    ));
    if let Some(owners) = a.item24_joint_owners {
        s.push_str(&format!(
            "| 24. Number of joint owners for this account (not counting you) | {owners} |\n\
             | 25-33. Principal joint owner (your spouse, if a joint owner) | Not prepared by this program; enter from your records |\n"
        ));
    }
    if a.part == Part::SignatureOnly {
        s.push_str(
            "| 34-43. Account owner and your title with the owner | Not prepared by this program; enter from your records |\n",
        );
    }
    s.push('\n');
}

fn filer_section(s: &mut String, f: &FilerSheet, w: &Worksheet) {
    let title = person_title(&f.person);
    let verdict = match f.required {
        Some(true) => "FBAR required",
        Some(false) => "FBAR not required",
        None => "not decided (see Unresolved)",
    };
    s.push_str(&format!("## {title}: {verdict}\n\n"));
    if let Some(total) = f.aggregate_max_value_usd {
        s.push_str(&format!(
            "Aggregate maximum value of reportable foreign accounts: {} (an FBAR is required when this is more than {}).\n\n",
            total.display_us(),
            w.threshold.display_us()
        ));
    }
    if f.required == Some(true) {
        s.push_str(&format!(
            "File FinCEN Report 114 for calendar year {} yourself at FinCEN's BSA E-Filing System, as an individual (item 2a). Due {}; automatic extension to {}.\n\n",
            w.calendar_year, w.due_date, w.extended_due_date
        ));
        if let Some(count) = f.item14a_account_count {
            s.push_str(&format!(
                "Item 14a: Yes, {count} accounts. With a financial interest in 25 or more accounts, do not complete Part II or Part III; keep the account details below in your records instead.\n\n"
            ));
        } else {
            s.push_str("Item 14a: No.\n\n");
        }
        for (i, a) in f.accounts.iter().enumerate() {
            account_table(s, a, i + 1);
        }
        if f.spouse_joint_exception_possible {
            s.push_str("All of this person's reportable accounts are jointly owned with the spouse. One spouse may report them on a single FBAR for both only if both complete and keep Form 114a; otherwise each spouse files and reports the entire value of each joint account.\n\n");
        }
    } else if f.required == Some(false) && !f.accounts.is_empty() {
        s.push_str("No FBAR is required for these accounts. Keep your account statements.\n\n");
    }
    if !f.excepted.is_empty() {
        s.push_str("Accounts not reported because an exception applies:\n\n");
        for e in &f.excepted {
            s.push_str(&format!(
                "- `us.foreign_account.{}`: {} ({})\n",
                e.index, e.reason, e.citation
            ));
        }
        s.push('\n');
    }
    for line in &f.not_prepared {
        s.push_str(&format!("> {line}\n"));
    }
    if !f.not_prepared.is_empty() {
        s.push('\n');
    }
}

/// Renders the report as Markdown.
pub fn render_markdown(report: &FbarReport) -> String {
    let w = &report.worksheet;
    let mut s = format!(
        "# FBAR worksheet: calendar year {} ({})\n\n",
        w.calendar_year, report.scenario
    );
    s.push_str(&format!(
        "> **File this separately.** The FBAR (FinCEN Report 114) is not part of your income tax return and is not mailed with it. Each person who must file submits it themselves on FinCEN's BSA E-Filing System. This program does not file, sign or submit it. Due {}; automatic extension to {}.\n\n",
        w.due_date, w.extended_due_date
    ));
    if w.filers.is_empty() {
        s.push_str("No foreign accounts are entered for this return.\n\n");
    }
    for f in &w.filers {
        filer_section(&mut s, f, w);
    }
    if !report.unresolved.is_empty() {
        s.push_str("## Unresolved\n\n");
        for d in &report.unresolved {
            s.push_str(&format!(
                "- [{:?}] {} ({})\n",
                d.severity,
                d.message,
                d.ids.join(", ")
            ));
        }
        s.push('\n');
    }
    s.push_str("## Notes\n\n");
    for note in &w.notes {
        s.push_str(&format!("- {note}\n"));
    }
    s.push_str("\nSources: ");
    s.push_str(&w.citations.join("; "));
    s.push('\n');
    s
}

/// Renders the report as JSON.
pub fn render_json(report: &FbarReport) -> Result<String, CliError> {
    serde_json::to_string_pretty(report).map_err(|e| CliError::Graph(e.to_string()))
}
