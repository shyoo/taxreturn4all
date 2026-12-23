//! FBAR (FinCEN Report 114) determination for calendar year 2025, Schedule B Part III
//! lines 7a/7b and the Form 8938 screen. Spec: research/specs/2025/us/fbar.md.
//!
//! The FBAR is filed separately by each person at BSA E-Filing; these rules only decide
//! whether one is required and compute the values to enter (crate::fbar::worksheet).
//!
//! All per-account work happens once, in `us.fbar.accounts`, so the graph gains a handful of
//! wide nodes rather than hundreds of narrow ones.
use super::*;
use crate::fbar::{
    ACCOUNTS, AccountCalc, EXCEPTIONS, FIELDS, PEOPLE, Part, account_fact, belongs_to,
    cached_accounts, params, rate_text, rate_value, treasury_rate,
};

const WHO: &str =
    "FinCEN Form 114 instructions (v1.4) p.4, Who Must File an FBAR; 31 CFR 1010.350(a)-(b)";
const VALUE: &str =
    "FinCEN Form 114 instructions (v1.4) pp.10-11, Monetary amounts, Steps 1-2; p.15, Item 15";
const RATE: &str = "FinCEN Form 114 instructions (v1.4) p.10, Step 2; Treasury Reporting Rates of Exchange, effective 2025-12-31";
const ACCOUNT: &str = "FinCEN Form 114 instructions (v1.4) pp.4-5, General Definitions; pp.15-16, Items 16-23; 31 CFR 1010.350(c), (e)";
const EXC: &str =
    "FinCEN Form 114 instructions (v1.4) pp.6-8, Exceptions; 31 CFR 1010.350(c)(4), (f)(2), (g)(4)";
const PARTS: &str =
    "FinCEN Form 114 instructions (v1.4) pp.14-20, Items 14-43 (Parts II-V); 31 CFR 1010.350(g)";
const SPOUSE: &str = "FinCEN Form 114 instructions (v1.4) p.6, Certain Accounts Jointly Owned by Spouses; p.17, Part III Items 15-23 (each joint owner reports the entire value)";
const SCHB: &str = "i1040sb (2025) pp.2-3, Line 7a Questions 1-2, Line 7b";
const F8938: &str = "i8938 (Rev. 11-2021) p.4, Types of Reporting Thresholds; pp.4-5, Valuing Specified Foreign Financial Assets, Joint Interest Valuation, Example 2; p.8, Foreign Currency Conversion; IRS Comparison of Form 8938 and FBAR Requirements";
const CACHE: &str = "us.fbar.accounts";

fn field_names() -> impl Iterator<Item = &'static str> {
    FIELDS
        .iter()
        .copied()
        .chain(EXCEPTIONS.iter().map(|e| e.field))
}
/// Every account index that has at least one fact.
fn indices(c: &EvalContext) -> BTreeSet<usize> {
    field_names()
        .flat_map(|f| c.query(&format!("us.foreign_account.*.{f}")))
        .filter_map(|(id, _)| id.split('.').nth(2)?.parse::<usize>().ok())
        .collect()
}
fn married(c: &EvalContext) -> bool {
    matches!(c.get_str("us.filing_status"), Some("mfj" | "mfs"))
}
fn joint_return(c: &EvalContext) -> bool {
    c.get_str("us.filing_status") == Some("mfj")
}
/// The people this Form 1040 answers Schedule B for: both spouses on a joint return,
/// otherwise the taxpayer (f1040sb (2025): "Name(s) shown on return").
fn on_return(c: &EvalContext, a: &AccountCalc) -> bool {
    joint_return(c) || belongs_to(a.owner.as_deref(), "taxpayer")
}
fn error(c: &EvalContext, message: impl Into<String>, id: &str, cite: &str) {
    c.emit_error(message, vec![id.into()], Some(cite.into()));
}
fn unsupported_fbar(c: &EvalContext, message: impl Into<String>, id: &str, cite: &str) {
    c.emit_unsupported(message, vec![id.into()], Some(cite.into()));
}
fn accounts(c: &EvalContext) -> Vec<AccountCalc> {
    cached_accounts(c.get(CACHE))
}
/// A person's determination: `Some(true)` required, `Some(false)` not required, `None`
/// undecided (an Error or Unsupported diagnostic says why).
fn required(c: &EvalContext, person: &str) -> Option<bool> {
    c.get(&format!("us.fbar.{person}.required")).as_bool()
}

/// Checks one account's facts and computes its item 15 value, emitting a diagnostic for
/// anything missing or outside the supported cases.
fn calc(c: &EvalContext, n: usize) -> AccountCalc {
    let f = |s: &str| account_fact(n, s);
    let text = |s: &str| {
        c.get_str(&f(s))
            .map(|t| t.trim().to_owned())
            .filter(|t| !t.is_empty())
    };
    let owner = text("owner");
    let interest = text("interest");
    let mut ok = true;
    match owner.as_deref() {
        Some("taxpayer") => {}
        Some("spouse" | "joint") if married(c) => {}
        Some("spouse" | "joint") => {
            error(
                c,
                "A spouse's or joint account needs a married filing status",
                &f("owner"),
                SPOUSE,
            );
            ok = false;
        }
        _ => {
            error(
                c,
                "Choose who owns this foreign account: taxpayer, spouse or joint",
                &f("owner"),
                ACCOUNT,
            );
            ok = false;
        }
    }
    if !matches!(
        interest.as_deref(),
        Some("financial_interest" | "signature_authority")
    ) {
        error(
            c,
            "Choose financial interest or signature authority only for this foreign account",
            &f("interest"),
            ACCOUNT,
        );
        ok = false;
    }
    // Signature authority is an individual's own authority (FinCEN p.5), and its exceptions
    // turn on that individual's employer (p.7). A shared "joint" entry would apply one
    // spouse's exception to the other and treat the account as jointly owned for Form 114a
    // (p.6), so each spouse with authority enters the account separately.
    if owner.as_deref() == Some("joint") && interest.as_deref() == Some("signature_authority") {
        error(
            c,
            "Signature authority belongs to one person: enter this account once for each spouse who has signature authority over it (owner taxpayer or spouse), so each one's exceptions can be answered",
            &f("owner"),
            "FinCEN Form 114 instructions (v1.4) p.5, Signature Authority; p.6, Certain Accounts Jointly Owned by Spouses; p.7, Signature Authority exceptions; 31 CFR 1010.350(f)",
        );
        ok = false;
    }
    match text("account_type").as_deref() {
        Some("bank" | "securities") => {}
        Some("other") if text("account_type_other").is_some() => {}
        Some("other") => {
            error(
                c,
                "Describe an account of type Other (FBAR item 16)",
                &f("account_type_other"),
                ACCOUNT,
            );
            ok = false;
        }
        _ => {
            error(
                c,
                "Choose the account type: bank, securities or other (FBAR item 16)",
                &f("account_type"),
                ACCOUNT,
            );
            ok = false;
        }
    }
    // Line 7b prints the country name; the form fields accept printable ASCII.
    let country = text("country");
    if !country
        .as_deref()
        .is_some_and(|s| s.chars().all(|ch| ch.is_ascii_graphic() || ch == ' '))
    {
        error(
            c,
            "Enter the country where the account is located, in English letters (Schedule B line 7b)",
            &f("country"),
            SCHB,
        );
        ok = false;
    }
    if !text("country_code")
        .is_some_and(|s| s.len() == 2 && s.chars().all(|ch| ch.is_ascii_uppercase()))
    {
        error(
            c,
            "Enter the two-letter ISO 3166-1 country code of the institution (FBAR item 23)",
            &f("country_code"),
            "FinCEN Form 114 instructions (v1.4) p.9, Addresses; p.16, Item 23",
        );
        ok = false;
    }
    let other_owners = c.get_integer(&f("other_joint_owners"));
    if other_owners < 0 {
        error(
            c,
            "The number of other joint owners cannot be negative",
            &f("other_joint_owners"),
            "FinCEN Form 114 instructions (v1.4) p.17, Item 24",
        );
        ok = false;
    }
    if c.get_bool(&f("held_through_entity")) {
        unsupported_fbar(
            c,
            "A financial interest through an agent, nominee, corporation, partnership, trust or other entity is not supported; the FBAR determination needs the entity's facts",
            &f("held_through_entity"),
            "FinCEN Form 114 instructions (v1.4) p.5, Financial Interest item 2; 31 CFR 1010.350(e)(2)",
        );
        ok = false;
    }
    if c.get_bool(&f("may_be_excepted")) {
        unsupported_fbar(
            c,
            "An FBAR exception may apply to this account, but its facts are not known; answer the specific exception questions instead",
            &f("may_be_excepted"),
            EXC,
        );
        ok = false;
    }
    let signature = interest.as_deref() == Some("signature_authority");
    let mut excepted = false;
    for e in EXCEPTIONS {
        if !c.get_bool(&f(e.field)) {
            continue;
        }
        if e.signature_only && !signature {
            error(
                c,
                "This exception applies only to signature authority without a financial interest",
                &f(e.field),
                e.citation,
            );
            ok = false;
        } else {
            excepted = true;
        }
    }
    let part = if signature {
        Part::SignatureOnly
    } else if owner.as_deref() == Some("joint") || other_owners > 0 {
        Part::Joint
    } else {
        Part::Separate
    };

    // Exchange rate: USD needs none; otherwise the Treasury rate effective 2025-12-31, and a
    // filer-supplied verifiable rate with its source only when Treasury has none.
    let currency = text("currency");
    let supplied = c.get(&f("exchange_rate"));
    let (rate, rate_source) = match currency.as_deref() {
        None => {
            error(
                c,
                "Enter the account currency: USD, or the Treasury Reporting Rates of Exchange country-currency name (for example Korea-Won)",
                &f("currency"),
                RATE,
            );
            (None, None)
        }
        Some(currency) => {
            let official = if currency == "USD" {
                Some(Rate::ONE)
            } else {
                treasury_rate(currency)
            };
            if let Some(rate) = official {
                if !supplied.is_absent() {
                    error(
                        c,
                        "Treasury has a December 31, 2025 rate for this currency, so it must be used; remove the filer-supplied rate",
                        &f("exchange_rate"),
                        RATE,
                    );
                }
                let source = if currency == "USD" {
                    "U.S. dollar account; no conversion"
                } else {
                    "Treasury Reporting Rates of Exchange, effective December 31, 2025"
                };
                (Some(rate), Some(source.to_owned()))
            } else {
                let source = text("exchange_rate_source");
                match rate_value(supplied) {
                    Some(rate) if rate.numerator() > 0 && source.is_some() => (Some(rate), source),
                    Some(rate) if rate.numerator() > 0 => {
                        error(
                            c,
                            "Name the source of the filer-supplied exchange rate (FBAR instructions: provide the source of that rate)",
                            &f("exchange_rate_source"),
                            RATE,
                        );
                        (None, None)
                    }
                    _ => {
                        error(
                            c,
                            format!(
                                "The cited Treasury table has no December 31, 2025 rate for {currency:?}. Check the currency name, or enter another verifiable rate (units per U.S. dollar) and its source"
                            ),
                            &f("exchange_rate"),
                            RATE,
                        );
                        (None, None)
                    }
                }
            }
        }
    };

    // Item 15: maximum value in the account currency, converted and rounded up.
    let usd = if c.get_bool(&f("amount_unknown")) {
        unsupported_fbar(
            c,
            "The maximum value of this account is unknown (FBAR item 15a); the filing requirement cannot be decided",
            &f("amount_unknown"),
            "FinCEN Form 114 instructions (v1.4) p.11 and p.15, Item 15a",
        );
        None
    } else if let Some(max) = c.get(&f("max_value")).as_money() {
        // A negative value is entered as zero (Monetary amounts, NOTE).
        rate.and_then(|rate| {
            let usd = max.non_negative().div_rate_ceil_dollars(rate);
            if usd.is_none() {
                error(
                    c,
                    "The converted maximum value is out of range",
                    &f("max_value"),
                    VALUE,
                );
            }
            usd
        })
    } else {
        error(
            c,
            "Enter the account's maximum value during 2025 in the account's currency",
            &f("max_value"),
            VALUE,
        );
        None
    };
    AccountCalc {
        index: n,
        owner,
        part,
        usd: if ok { usd } else { None },
        rate: rate.map(rate_text),
        rate_source,
        excepted,
        country,
    }
}

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let fields: Vec<String> = field_names()
        .map(|f| format!("us.foreign_account.*.{f}"))
        .collect();
    let mut cache_deps: Vec<&str> = fields.iter().map(String::as_str).collect();
    cache_deps.push("us.filing_status");
    node(
        g,
        CACHE,
        "Checked foreign accounts with their FBAR item 15 values",
        "Per account: facts validated, rate chosen, maximum value converted and rounded up, exceptions applied",
        VALUE,
        &cache_deps,
        |c| {
            let mut out = Vec::new();
            for n in indices(c) {
                if n >= ACCOUNTS {
                    unsupported_fbar(
                        c,
                        format!("More than {ACCOUNTS} foreign accounts are not supported"),
                        &account_fact(n, "owner"),
                        PARTS,
                    );
                    continue;
                }
                out.push(calc(c, n));
            }
            Value::Text(serde_json::to_string(&out).expect("account calculations serialize"))
        },
    )?;
    for n in 0..ACCOUNTS {
        node(
            g,
            &format!("us.fbar.account.{n}.max_value_usd"),
            "FBAR item 15: maximum account value in U.S. dollars",
            "max(0, maximum value in the account currency) / Treasury rate for the last day of the year, rounded up to the next whole dollar",
            VALUE,
            &[CACHE],
            move |c| {
                accounts(c)
                    .into_iter()
                    .find(|a| a.index == n)
                    .and_then(|a| a.usd)
                    .map_or(Value::Absent, Value::Money)
            },
        )?;
    }

    for person in PEOPLE {
        let us_person = format!("us.foreign.{person}.is_us_person");
        node(
            g,
            &format!("us.fbar.{person}.aggregate"),
            "Aggregate maximum value of reportable foreign accounts",
            "Sum of item 15 values of this person's accounts (own and joint, entire value), excluding excepted accounts",
            "FinCEN Form 114 instructions (v1.4) pp.10-11, Monetary amounts; p.6, Certain Accounts Jointly Owned by Spouses; p.17, Part III Items 15-23 (each joint owner reports the entire value)",
            &[CACHE, "us.filing_status"],
            move |c| {
                if person == "spouse" && !married(c) {
                    return Value::Absent;
                }
                let mine: Vec<AccountCalc> = accounts(c)
                    .into_iter()
                    .filter(|a| belongs_to(a.owner.as_deref(), person) && !a.excepted)
                    .collect();
                if mine.is_empty() {
                    return Value::Absent;
                }
                mine.iter()
                    .map(|a| a.usd)
                    .sum::<Option<Money>>()
                    .map_or(Value::Absent, Value::Money)
            },
        )?;
        node(
            g,
            &format!("us.fbar.{person}.required"),
            "FBAR required for this person",
            "A United States person whose reportable accounts' aggregate maximum value exceeds the threshold at any time during the calendar year",
            WHO,
            &[CACHE, "us.filing_status", &us_person],
            move |c| {
                if person == "spouse" && !married(c) {
                    return Value::Bool(false);
                }
                let all: Vec<AccountCalc> = accounts(c)
                    .into_iter()
                    .filter(|a| belongs_to(a.owner.as_deref(), person))
                    .collect();
                if all.is_empty() {
                    return Value::Bool(false);
                }
                let us_person_id = format!("us.foreign.{person}.is_us_person");
                let is_us_person = match c.get(&us_person_id).as_bool() {
                    Some(answer) => answer,
                    None => {
                        error(
                            c,
                            format!(
                                "Answer whether the {person} is a U.S. citizen or a resident alien under 26 U.S.C. 7701(b), so the FBAR requirement can be decided"
                            ),
                            &us_person_id,
                            "FinCEN Form 114 instructions (v1.4) pp.5-6, United States Person, United States Resident; 31 CFR 1010.350(b)",
                        );
                        return Value::Absent;
                    }
                };
                if !is_us_person {
                    return Value::Bool(false);
                }
                let reportable: Vec<&AccountCalc> = all.iter().filter(|a| !a.excepted).collect();
                let threshold = params().fbar.threshold;
                let known: Money = reportable.iter().filter_map(|a| a.usd).sum();
                let decided = reportable.iter().all(|a| a.usd.is_some());
                let is_required = if known > threshold {
                    true
                } else if decided {
                    false
                } else {
                    return Value::Absent;
                };
                if is_required {
                    let financial = reportable
                        .iter()
                        .filter(|a| a.part != Part::SignatureOnly)
                        .count();
                    let many = financial >= params().fbar.many_accounts;
                    if !many && reportable.iter().any(|a| a.part == Part::Joint) {
                        unsupported_fbar(
                            c,
                            format!(
                                "The {person}'s FBAR has a jointly owned account (Part III). Part III joint-owner entries are not prepared; the requirement and Schedule B answers are computed, but the FBAR worksheet is incomplete"
                            ),
                            &format!("us.fbar.{person}.part3"),
                            PARTS,
                        );
                    }
                    if reportable.iter().any(|a| a.part == Part::SignatureOnly) {
                        unsupported_fbar(
                            c,
                            format!(
                                "The {person}'s FBAR has a signature-authority-only account (Part IV). Part IV account-owner entries are not prepared; the requirement and Schedule B answers are computed, but the FBAR worksheet is incomplete"
                            ),
                            &format!("us.fbar.{person}.part4"),
                            PARTS,
                        );
                    }
                }
                Value::Bool(is_required)
            },
        )?;
    }

    let return_deps = [
        CACHE,
        "us.filing_status",
        "us.foreign.has_accounts",
        "us.fbar.taxpayer.required",
        "us.fbar.spouse.required",
    ];
    node(
        g,
        "us.schb.l7a.account",
        "Line 7a Question 1: financial interest in or signature authority over a foreign account",
        "Yes if any foreign account of a person on this return exists, whether or not an FBAR is required and without regard to signature-authority exceptions",
        SCHB,
        &return_deps,
        |c| {
            let all = accounts(c);
            let mine = all.iter().filter(|a| on_return(c, a)).count();
            match c.get("us.foreign.has_accounts").as_bool() {
                Some(true) if all.is_empty() => error(
                    c,
                    "You said you have foreign accounts. Enter each account's details (owner, interest, institution country, type, currency and maximum 2025 value) so the FBAR requirement and Schedule B line 7a can be decided",
                    "us.foreign.has_accounts",
                    SCHB,
                ),
                Some(false) if mine > 0 => error(
                    c,
                    "Foreign account details are entered, but you answered that you have no foreign accounts",
                    "us.foreign.has_accounts",
                    SCHB,
                ),
                _ => {}
            }
            Value::Bool(c.get_bool("us.foreign.has_accounts") || mine > 0)
        },
    )?;
    let mut fbar_deps = return_deps.to_vec();
    fbar_deps.push("us.schb.l7a.account");
    node(
        g,
        "us.schb.l7a.fbar",
        "Line 7a Question 2: required to file FinCEN Form 114",
        "Asked only after Question 1 is Yes. Yes if a person on this return must file an FBAR",
        SCHB,
        &fbar_deps,
        |c| {
            if !c.get_bool("us.schb.l7a.account") || accounts(c).is_empty() {
                return Value::Absent;
            }
            let people: &[&str] = if joint_return(c) {
                &PEOPLE
            } else {
                &PEOPLE[..1]
            };
            let answers: Vec<Option<bool>> = people.iter().map(|p| required(c, p)).collect();
            if answers.contains(&Some(true)) {
                Value::Bool(true)
            } else if answers.iter().all(|a| *a == Some(false)) {
                Value::Bool(false)
            } else {
                Value::Absent
            }
        },
    )?;
    let mut countries_deps = fbar_deps.clone();
    countries_deps.push("us.schb.l7a.fbar");
    node(
        g,
        "us.schb.l7b",
        "Line 7b: countries of the accounts reported on an FBAR",
        "Country names, in account order without repeats, of the reportable accounts of each person on this return who must file",
        SCHB,
        &countries_deps,
        |c| {
            if c.get("us.schb.l7a.fbar").as_bool() != Some(true) {
                return Value::Absent;
            }
            let mut countries: Vec<String> = Vec::new();
            for a in accounts(c) {
                let filer = PEOPLE.iter().any(|p| {
                    belongs_to(a.owner.as_deref(), p)
                        && required(c, p) == Some(true)
                        && (joint_return(c) || *p == "taxpayer")
                });
                if !filer || a.excepted {
                    continue;
                }
                if let Some(country) = a.country
                    && !countries.contains(&country)
                {
                    countries.push(country);
                }
            }
            Value::Text(countries.join(", "))
        },
    )?;
    // Two printed lines on f1040sb (2025) p.1; a longer list needs a separate statement.
    for row in 0..2usize {
        node(
            g,
            &format!("us.schb.l7b.countries.{row}"),
            "Line 7b printed line",
            "The country list split at commas over the two printed lines",
            "f1040sb (2025) p.1, line 7b; i1040sb (2025) p.3, Line 7b (attach a statement if you need more space)",
            &["us.schb.l7b"],
            move |c| {
                let Some(list) = c.get_str("us.schb.l7b") else {
                    return Value::Absent;
                };
                let lines = split_countries(list);
                if row == 0 && lines.len() > 2 {
                    unsupported_fbar(
                        c,
                        "The line 7b country list does not fit the form; a separate statement is not prepared",
                        "us.schb.l7b",
                        SCHB,
                    );
                }
                lines
                    .get(row)
                    .map_or(Value::Absent, |l| Value::Text(l.clone()))
            },
        )?;
    }

    let mut f8938_deps = return_deps.to_vec();
    f8938_deps.extend(["us.f8938.has_other_assets", "us.f8938.lives_abroad"]);
    node(
        g,
        "us.f8938.may_be_required",
        "Form 8938 may be required",
        "Sum of the maximum values of the financial-interest foreign accounts on this return (joint accounts once), compared with the lower last-day threshold for the filing status. Not above it, with no other specified foreign financial assets: Form 8938 is not required. Otherwise Form 8938 may be required and is unsupported",
        F8938,
        &f8938_deps,
        |c| {
            let held: Vec<AccountCalc> = accounts(c)
                .into_iter()
                .filter(|a| on_return(c, a) && a.part != Part::SignatureOnly)
                .collect();
            // Other specified foreign financial assets are read first: they can require Form
            // 8938 with no foreign account at all (IRS Comparison of Form 8938 and FBAR
            // Requirements: foreign stock not in an account, foreign partnership interests).
            let other_assets = c.get("us.f8938.has_other_assets").as_bool();
            if held.is_empty()
                && !c.get_bool("us.foreign.has_accounts")
                && other_assets != Some(true)
            {
                return Value::Bool(false);
            }
            match other_assets {
                None => {
                    error(
                        c,
                        "Answer whether you (or your spouse, on a joint return) hold specified foreign financial assets outside a financial account, such as foreign stock, a foreign partnership interest or a foreign pension, so Form 8938 can be screened",
                        "us.f8938.has_other_assets",
                        F8938,
                    );
                    return Value::Absent;
                }
                Some(true) => {
                    unsupported_fbar(
                        c,
                        "Form 8938 (Statement of Specified Foreign Financial Assets) may be required: other specified foreign financial assets are held. Form 8938 is not produced, so this return is incomplete",
                        "us.f8938",
                        F8938,
                    );
                    return Value::Bool(true);
                }
                Some(false) => {}
            }
            if held.is_empty() {
                return Value::Absent;
            }
            let Some(total) = held.iter().map(|a| a.usd).sum::<Option<Money>>() else {
                return Value::Absent;
            };
            let status = c.get_str("us.filing_status").unwrap_or("single");
            let abroad = c.get_bool("us.f8938.lives_abroad");
            let threshold = params().f8938.last_day_threshold(status, abroad);
            if total > threshold {
                let hint = if c.get("us.f8938.lives_abroad").is_absent() {
                    " (thresholds for taxpayers living in the United States were used; answer us.f8938.lives_abroad if you meet a presence abroad test)"
                } else {
                    ""
                };
                unsupported_fbar(
                    c,
                    format!(
                        "Form 8938 (Statement of Specified Foreign Financial Assets) may be required: the foreign accounts' maximum values total {}, more than the {} last-day threshold{hint}. Form 8938 is not produced, so this return is incomplete",
                        total.display_us(),
                        threshold.display_us()
                    ),
                    "us.f8938",
                    F8938,
                );
                return Value::Bool(true);
            }
            Value::Bool(false)
        },
    )?;
    Ok(())
}

/// Splits a ", "-joined country list over line 7b's two printed lines (50 and 80 characters,
/// which keeps the output font at 8 points or larger in the official field rectangles).
fn split_countries(list: &str) -> Vec<String> {
    let capacity = [50usize, 80];
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for name in list.split(", ") {
        let candidate = if current.is_empty() {
            name.to_owned()
        } else {
            format!("{current}, {name}")
        };
        let limit = capacity.get(lines.len()).copied().unwrap_or(80);
        if candidate.len() <= limit || current.is_empty() {
            current = candidate;
        } else {
            lines.push(format!("{current},"));
            current = name.to_owned();
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

/// Fact id, kind, help, citation and choices of one interview question.
type Question = (
    String,
    QuestionKind,
    &'static str,
    &'static str,
    Option<Vec<Choice>>,
);

/// Interview questions for the per-account facts and the person-level answers.
pub fn interview(interview: &mut InterviewRegistry) {
    let account = |field: &str| format!("us.foreign_account.*.{field}");
    let mut questions: Vec<Question> = vec![
        (
            account("owner"),
            QuestionKind::Choice,
            "Whose account is this? Joint means owned by you and your spouse together.",
            ACCOUNT,
            Some(vec![
                Choice::new("taxpayer", "Taxpayer"),
                Choice::new("spouse", "Spouse"),
                Choice::new("joint", "Taxpayer and spouse jointly"),
            ]),
        ),
        (
            account("interest"),
            QuestionKind::Choice,
            "Financial interest: you are the owner of record or hold legal title (alone or with others). Signature authority only: you can control the account by instructing the institution, but have no financial interest.",
            "FinCEN Form 114 instructions (v1.4) p.5, Financial Interest, Signature Authority",
            Some(vec![
                Choice::new("financial_interest", "Financial interest"),
                Choice::new("signature_authority", "Signature authority only"),
            ]),
        ),
        (
            account("other_joint_owners"),
            QuestionKind::Count,
            "Number of joint owners other than you and your spouse. Enter 0 if none.",
            "FinCEN Form 114 instructions (v1.4) p.17, Item 24",
            None,
        ),
        (
            account("held_through_entity"),
            QuestionKind::Bool,
            "Is your interest held through an agent, nominee, corporation, partnership, trust or other entity rather than in your own name? (Not supported.)",
            "FinCEN Form 114 instructions (v1.4) p.5, Financial Interest item 2",
            None,
        ),
        (
            account("country"),
            QuestionKind::Text,
            "Country where the account is located, in English (for example Korea). Printed on Schedule B line 7b.",
            SCHB,
            None,
        ),
        (
            account("country_code"),
            QuestionKind::Text,
            "Two-letter ISO 3166-1 country code of the institution's address (for example KR), for FBAR item 23.",
            "FinCEN Form 114 instructions (v1.4) p.9, Addresses; p.16, Item 23",
            None,
        ),
        (
            account("account_type"),
            QuestionKind::Choice,
            "FBAR item 16 account type. Savings, checking and deposit accounts are bank accounts; brokerage accounts are securities accounts.",
            "FinCEN Form 114 instructions (v1.4) pp.15-16, Item 16; 31 CFR 1010.350(c)",
            Some(vec![
                Choice::new("bank", "Bank"),
                Choice::new("securities", "Securities"),
                Choice::new("other", "Other"),
            ]),
        ),
        (
            account("account_type_other"),
            QuestionKind::Text,
            "Brief description when the account type is Other (for example an insurance policy with a cash value).",
            "FinCEN Form 114 instructions (v1.4) p.16, Item 16",
            None,
        ),
        (
            account("currency"),
            QuestionKind::Text,
            "Currency of the account: USD, or the Treasury Reporting Rates of Exchange country-currency name (for example Korea-Won, Japan-Yen, Euro Zone-Euro).",
            RATE,
            None,
        ),
        (
            account("max_value"),
            QuestionKind::Money,
            "Largest value of the account at any time during 2025, in the account's own currency (a reasonable approximation; periodic statements may be used).",
            VALUE,
            None,
        ),
        (
            account("amount_unknown"),
            QuestionKind::Bool,
            "Check only if the account's maximum value cannot be determined (FBAR item 15a). Not supported.",
            "FinCEN Form 114 instructions (v1.4) p.15, Item 15a",
            None,
        ),
        (
            account("exchange_rate"),
            QuestionKind::Text,
            "Only if the Treasury table has no December 31, 2025 rate for this currency: another verifiable rate, in units of the currency per U.S. dollar.",
            RATE,
            None,
        ),
        (
            account("exchange_rate_source"),
            QuestionKind::Text,
            "Where the filer-supplied exchange rate comes from.",
            RATE,
            None,
        ),
        (
            account("may_be_excepted"),
            QuestionKind::Bool,
            "Check if you think an FBAR exception may apply but are not sure which. Not supported; answer the specific exception questions if you can.",
            EXC,
            None,
        ),
        (
            "us.foreign.has_accounts".into(),
            QuestionKind::Bool,
            "At any time during 2025, did you have a financial interest in or signature authority over a financial account located in a foreign country? If yes, add each account.",
            SCHB,
            None,
        ),
        (
            "us.f8938.has_other_assets".into(),
            QuestionKind::Bool,
            "Do you hold specified foreign financial assets outside a financial account, such as foreign stock or securities, an interest in a foreign entity, or a foreign pension or deferred compensation plan? Answer Yes also if you report a child's income on Form 8814 and the child has any specified foreign financial asset, including a foreign account.",
            "i8938 (Rev. 11-2021) p.7, Specified Foreign Financial Assets; p.8, Interests in Assets Generating Certain Unearned Income of Children; IRS Comparison of Form 8938 and FBAR Requirements",
            None,
        ),
        (
            "us.f8938.lives_abroad".into(),
            QuestionKind::Bool,
            "Is your tax home in a foreign country, and do you meet a presence abroad test (bona fide resident of a foreign country for the whole year, or present abroad at least 330 full days in 12 consecutive months)? On a joint return, answer Yes only if this is true of both spouses; otherwise the lower U.S. thresholds are used, which can only flag Form 8938 more often.",
            "i8938 (Rev. 11-2021) p.4, Taxpayers living outside the United States, Presence abroad; p.6, Example 10",
            None,
        ),
    ];
    for person in PEOPLE {
        questions.push((
            format!("us.foreign.{person}.is_us_person"),
            QuestionKind::Bool,
            "Is this person a U.S. citizen, or a resident alien under the green card or substantial presence test of 26 U.S.C. 7701(b)?",
            "FinCEN Form 114 instructions (v1.4) pp.5-6, United States Person; 31 CFR 1010.350(b)",
            None,
        ));
    }
    for e in EXCEPTIONS {
        questions.push((
            account(e.field),
            QuestionKind::Bool,
            e.label,
            e.citation,
            None,
        ));
    }
    for (id, kind, help, cite, choices) in questions {
        let mut q = QuestionDef::new(&id, kind, "federal", input_label(&id))
            .with_help(help)
            .with_citation(cite)
            .with_condition(|_| true);
        if let Some(choices) = choices {
            q = q.with_choices(choices);
        }
        interview.register_question(q);
    }
    interview.register_group(
        RepeatGroupDef::new("us.foreign_account", "us.foreign_account", "federal", "Foreign account", ACCOUNTS)
            .owning("us.foreign_account.{i}.")
            .owning("id.foreign_account.{i}.")
            .with_help("Add each financial account located outside the United States that you or your spouse had a financial interest in or signature authority over at any time during 2025. The FBAR is filed separately at FinCEN's BSA E-Filing System; this app prepares a worksheet, not the FBAR.")
            .with_citation(SCHB),
    );
}

/// Whether a fact id belongs to the FBAR interview registered above.
pub fn owns_question(id: &str) -> bool {
    id.starts_with("us.foreign_account.")
        || id == "us.foreign.has_accounts"
        || id.starts_with("us.foreign.taxpayer.")
        || id.starts_with("us.foreign.spouse.")
        || id.starts_with("us.f8938.")
}

#[cfg(test)]
mod tests {
    use super::split_countries;

    #[test]
    fn countries_split_at_commas_over_two_lines() {
        assert_eq!(split_countries("Korea"), vec!["Korea"]);
        let long = "Korea, Japan, United Kingdom, Germany, France, Canada, Australia";
        let lines = split_countries(long);
        assert_eq!(lines.len(), 2);
        assert!(lines[0].len() <= 50 && lines[0].ends_with(','));
        assert_eq!(lines.join(" "), long);
    }
}
