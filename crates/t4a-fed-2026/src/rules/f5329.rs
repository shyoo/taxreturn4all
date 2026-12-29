//! Form 5329 — Additional Taxes on Qualified Plans (Including IRAs) and Other
//! Tax-Favored Accounts (TY2026 Parts I–XI).
//!
//! Per final `irs.f5329.2026` (Created 11/12/26), `irs.dft.i5329.2026`, and
//! `irs.dft.f1040s2.2026`:
//! - Parts I (`l4`), II (`l8`), and XI (`l63`) -> **Schedule 2 Line 5**
//! - Parts III (`l17`), IV (`l25`), V (`l33`), VI (`l41`), VII (`l49`), VIII (`l51`),
//!   IX (`l55`), and X (`l61`) -> **Schedule 2 Line 18**
//! - Parts V, VI, X, XI (Trump accounts § 530A), `"RC"` waiver, and specialty exceptions emit
//!   cited `Unsupported` diagnostics when triggered.

use super::document_fields::w2_active_retirement_participant;
use super::{
    attained_age_by_year_end, copy, difference, doc_owner_matches, money, node, person_death_date,
    status, sum, unsupported,
};
use crate::{Params, Phase3Params};
use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_model::FilingStatus;
use t4a_money::{ExactRate, Money, Rate};
use t4a_tax_kernel::credits_retirement::{
    compute_f5329_early_distribution_tax, compute_f5329_excess_contribution_tax,
    compute_f5329_flat_rate_tax, compute_f5329_rmd_shortfall_tax, compute_ira_contribution_limit,
    compute_roth_ira_contribution_cap,
};

fn exact_rate(r: Rate) -> ExactRate {
    ExactRate {
        num: r.numerator(),
        den: r.denominator(),
    }
}

const CITE_5329: &str =
    "irs.f5329.2026, pp. 1-3; irs.dft.i5329.2026, pp. 3-11; irs.dft.f1040s2.2026, Lines 5, 18";
const CITE_P1: &str = "irs.f5329.2026, p. 1, Part I; irs.dft.i5329.2026, pp. 3-6";
const CITE_P2: &str = "irs.f5329.2026, p. 1, Part II; irs.dft.i5329.2026, p. 6";
const CITE_P3: &str =
    "irs.f5329.2026, p. 1, Part III; irs.dft.i5329.2026, pp. 6-7; irs.n-25-67.2025, pp. 4-5";
const CITE_P4: &str =
    "irs.f5329.2026, p. 1, Part IV; irs.dft.i5329.2026, pp. 7-8; irs.n-25-67.2025, p. 4";
const CITE_P5: &str = "irs.f5329.2026, p. 2, Part V; irs.dft.i5329.2026, p. 8";
const CITE_P6: &str = "irs.f5329.2026, p. 2, Part VI; irs.dft.i5329.2026, pp. 8-9";
const CITE_P7: &str = "irs.f5329.2026, p. 2, Part VII; irs.dft.i5329.2026, p. 9; irs.rp-25-19.2025";
const CITE_P8: &str =
    "irs.f5329.2026, p. 2, Part VIII; irs.dft.i5329.2026, p. 9; irs.rp-25-32.2025";
const CITE_P9: &str = "irs.f5329.2026, p. 3, Part IX; irs.dft.i5329.2026, pp. 9-11";
const CITE_P10_11: &str =
    "irs.f5329.2026, p. 3, Parts X-XI; irs.dft.i5329.2026, pp. 10-11; congress.pl119-21.2025";

const SUPPORTED_PART1_EXCEPTIONS: [&str; 6] = ["03", "10", "12", "15", "18", "21"];

fn code_as_upper(v: &Value, zero_pad_2: bool) -> String {
    match v {
        Value::Text(s) | Value::Enum(s) => s.trim().to_ascii_uppercase(),
        Value::Integer(n) => {
            if zero_pad_2 && (0..100).contains(n) {
                format!("{n:02}")
            } else {
                n.to_string()
            }
        }
        Value::Money(m) if m.cents() >= 0 && m.cents() % 100 == 0 => {
            let d = m.cents() / 100;
            if zero_pad_2 && (0..100).contains(&d) {
                format!("{d:02}")
            } else {
                d.to_string()
            }
        }
        _ => String::new(),
    }
}

fn ira_contributions_for(c: &EvalContext, person: &str) -> (Money, Money) {
    let trad = (c.get_money(&format!("us.ira.{person}.traditional_contribution"))
        + c.get_money(&format!("us.ira.{person}.traditional"))
        + c.get_money(&format!("us.ira.{person}.contributions"))
        + c.get_money(&format!("us.ira_contributions.{person}")))
    .non_negative();
    let roth = (c.get_money(&format!("us.ira.{person}.roth_contribution"))
        + c.get_money(&format!("us.ira.{person}.roth")))
    .non_negative();
    (trad, roth)
}

fn ira_cap_for(c: &EvalContext, person: &str) -> Money {
    let p = Params::load();
    let age_50_plus = c.get_date(&format!("us.{person}.dob")).is_some_and(|dob| {
        attained_age_by_year_end(dob, person_death_date(c, person), p.ira.catch_up_age)
    });
    Money::from_cents(compute_ira_contribution_limit(
        p.ira.limit.cents(),
        p.ira.catch_up_50_plus.cents(),
        age_50_plus,
        p.ira.limit.cents() + p.ira.catch_up_50_plus.cents(),
    ))
}

fn person_active(c: &EvalContext, person: &str) -> bool {
    person == "taxpayer" || status(c) == FilingStatus::Mfj
}

fn mfs_lived_apart_all_year(c: &EvalContext) -> bool {
    c.get_bool("us.spouse.lived_apart_all_year") || c.get_bool("us.married.lived_apart_all_year")
}

fn roth_cap_for(c: &EvalContext, person: &str, trad_contrib: Money, contrib_limit: Money) -> Money {
    let fs = status(c);
    if person == "spouse" && fs != FilingStatus::Mfj {
        return Money::ZERO;
    }
    let eff_fs = if fs == FilingStatus::Mfs && mfs_lived_apart_all_year(c) {
        FilingStatus::Single
    } else {
        fs
    };
    let p = Params::load();
    let f5329 = &Phase3Params::load().f5329;
    let [low, high] = match eff_fs {
        FilingStatus::Mfj | FilingStatus::Qss => p.ira.roth_mfj,
        FilingStatus::Mfs => p.ira.roth_mfs,
        FilingStatus::Single | FilingStatus::Hoh => p.ira.roth_single,
    };
    // Roth MAGI = AGI - IRA deduction (already excluded from pre_ira_magi, and AGI has IRA ded subtracted).
    let magi = if !c.get("us.f5329.roth_magi").is_absent() {
        c.get_money("us.f5329.roth_magi").non_negative()
    } else {
        c.get_money("us.f1040.l11b").non_negative()
    };
    Money::from_cents(compute_roth_ira_contribution_cap(
        contrib_limit.cents(),
        trad_contrib.cents(),
        magi.cents(),
        low.cents(),
        high.cents(),
        f5329.ratio_places,
        f5329.ira_round_step.cents(),
        f5329.ira_minimum.cents(),
    ))
}

fn eval_1099r_early_bases(c: &EvalContext, person: &str) -> (Money, Money, Money, Money, bool) {
    let mut ord = c
        .get_money(&format!("us.retirement.{person}.early_taxable"))
        .non_negative();
    let mut simple = c
        .get_money(&format!("us.retirement.{person}.simple_early_taxable"))
        .non_negative();
    let mut ord_exc = Money::ZERO;
    let mut simple_exc = Money::ZERO;
    let mut has_1099r_early = false;

    for (id, val) in c.query("us.1099-r.*.box7") {
        let code = code_as_upper(val, false);
        if !code.contains('1') && !code.contains('S') {
            continue;
        }
        let prefix = id.strip_suffix("box7").unwrap_or("");
        let doc_root = prefix.trim_end_matches('.');
        if !doc_owner_matches(c, doc_root, person) {
            continue;
        }
        has_1099r_early = true;
        let gross = c.get_money(&format!("{prefix}box1")).non_negative();
        let taxable = if let Some(b2a) = c.get(&format!("{prefix}box2a")).as_money() {
            b2a.non_negative()
        } else {
            gross
        };
        let form_exc = c
            .get_money(&format!("{prefix}exception_amount"))
            .non_negative();
        if form_exc > Money::ZERO {
            let exc_code = code_as_upper(c.get(&format!("{prefix}exception_code")), true);
            let confirmed = c.get_bool(&format!("{prefix}exception_confirmed"));
            if !confirmed || !SUPPORTED_PART1_EXCEPTIONS.contains(&exc_code.as_str()) {
                unsupported(c, &format!("{prefix}exception_amount"), CITE_P1);
            } else if code.contains('S') {
                simple_exc += form_exc.min(taxable);
            } else {
                ord_exc += form_exc.min(taxable);
            }
        }
        if code.contains('S') {
            simple += taxable;
        } else {
            ord += taxable;
        }
    }

    if person == "taxpayer" {
        let direct = c.get_money("us.early_distribution.taxable").non_negative();
        if direct > Money::ZERO {
            if has_1099r_early {
                c.emit_error(
                    "Do not enter both us.early_distribution.taxable and Form 1099-R code 1/S distributions",
                    vec!["us.early_distribution.taxable".into()],
                    Some(CITE_P1.into()),
                );
            } else {
                ord += direct;
            }
        }
    }

    (ord, simple, ord_exc, simple_exc, has_1099r_early)
}

/// Registers Form 5329 Parts I–XI per person (`taxpayer` / `spouse`) and Schedule 2 totals.
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    g.register_input(
        "us.early_distribution.taxable",
        "Direct taxable early retirement distribution (10%)",
    );
    g.register_input(
        "us.f5329.roth_magi",
        "Optional explicit MAGI override for Form 5329 Part IV Roth IRA limit",
    );
    g.register_input(
        "us.1099-r.*.box7d",
        "1099-R box 7d Trump account excess contribution earnings",
    );
    g.register_input(
        "us.1099-r.*.exception_amount",
        "Form 1099-R early distribution exception amount",
    );
    g.register_input(
        "us.1099-r.*.exception_code",
        "Form 1099-R early distribution exception code",
    );
    g.register_input(
        "us.1099-r.*.exception_confirmed",
        "Form 1099-R early distribution exception confirmed",
    );
    g.register_input(
        "us.trump_account.*",
        "Trump account (§ 530A) input (unsupported)",
    );

    for person in ["taxpayer", "spouse"] {
        register_person(g, person)?;
    }

    // Schedule 2 Line 5: Parts I + II + XI
    money(
        g,
        "us.f5329.part1_2_11_tax",
        "Form 5329 Parts I, II, and XI additional taxes",
        "Sum of Form 5329 lines 4, 8, and 63 for taxpayer and spouse (-> Schedule 2 line 5)",
        CITE_5329,
        &[
            "us.f5329.taxpayer.l4",
            "us.f5329.spouse.l4",
            "us.f5329.taxpayer.l8",
            "us.f5329.spouse.l8",
            "us.f5329.taxpayer.l63",
            "us.f5329.spouse.l63",
            "us.retirement.taxpayer.supported_scope",
            "us.retirement.spouse.supported_scope",
            "us.f5329.taxpayer.supported_scope",
            "us.f5329.spouse.supported_scope",
        ],
        |c| {
            let _ = (
                c.get("us.retirement.taxpayer.supported_scope"),
                c.get("us.retirement.spouse.supported_scope"),
                c.get("us.f5329.taxpayer.supported_scope"),
                c.get("us.f5329.spouse.supported_scope"),
            );
            c.get_money("us.f5329.taxpayer.l4")
                + c.get_money("us.f5329.spouse.l4")
                + c.get_money("us.f5329.taxpayer.l8")
                + c.get_money("us.f5329.spouse.l8")
                + c.get_money("us.f5329.taxpayer.l63")
                + c.get_money("us.f5329.spouse.l63")
        },
    )?;

    // Schedule 2 Line 18: Parts III–X
    money(
        g,
        "us.f5329.part3_to_10_tax",
        "Form 5329 Parts III through X additional taxes",
        "Sum of Form 5329 lines 17, 25, 33, 41, 49, 51, 55, and 61 for taxpayer and spouse (-> Schedule 2 line 18)",
        CITE_5329,
        &[
            "us.f5329.taxpayer.l17",
            "us.f5329.spouse.l17",
            "us.f5329.taxpayer.l25",
            "us.f5329.spouse.l25",
            "us.f5329.taxpayer.l33",
            "us.f5329.spouse.l33",
            "us.f5329.taxpayer.l41",
            "us.f5329.spouse.l41",
            "us.f5329.taxpayer.l49",
            "us.f5329.spouse.l49",
            "us.f5329.taxpayer.l51",
            "us.f5329.spouse.l51",
            "us.f5329.taxpayer.l55",
            "us.f5329.spouse.l55",
            "us.f5329.taxpayer.l61",
            "us.f5329.spouse.l61",
        ],
        |c| {
            let mut total = Money::ZERO;
            for p in ["taxpayer", "spouse"] {
                for line in [17, 25, 33, 41, 49, 51, 55, 61] {
                    total += c.get_money(&format!("us.f5329.{p}.l{line}"));
                }
            }
            total
        },
    )?;

    sum(
        g,
        "us.f5329.additional_tax",
        "Total Form 5329 additional taxes",
        "Parts I, II, XI (Schedule 2 line 5) + Parts III-X (Schedule 2 line 18)",
        CITE_5329,
        &["us.f5329.part1_2_11_tax", "us.f5329.part3_to_10_tax"],
    )?;

    Ok(())
}

fn register_person(g: &mut Graph, person: &'static str) -> Result<(), GraphError> {
    let q = |s: &str| format!("us.f5329.{person}.{s}");
    let r = |s: &str| format!("us.retirement.{person}.{s}");
    let a = |s: &str| format!("us.able.{person}.{s}");

    let inputs = [
        r("early_taxable"),
        r("simple_early_taxable"),
        r("exception_amount"),
        r("ordinary_exception_amount"),
        r("simple_exception_amount"),
        r("exception_confirmed"),
        r("exception_code"),
        r("disaster_recovery_distributions"),
        r("prior_traditional_excess"),
        r("prior_traditional_excess_tax_paid"),
        r("historical_traditional_excess_returned"),
        r("prior_roth_excess"),
        r("prior_roth_excess_tax_paid"),
        r("prior_hsa_excess"),
        r("prior_hsa_excess_tax_paid"),
        r("unsupported_parts"),
        r("has_unsupported_parts"),
        format!("us.ira.{person}.year_end_value"),
        format!("us.ira.{person}.roth_year_end_value"),
        format!("us.ira.{person}.roth_distributions"),
        format!("us.ira.{person}.roth_full_liquidation_confirmed"),
        format!("us.ira.{person}.timely_returned_traditional"),
        format!("us.ira.{person}.timely_returned_roth"),
        format!("us.documents.{person}.ira_year_end_value"),
        format!("us.documents.{person}.roth_year_end_value"),
        format!("us.documents.{person}.hsa_year_end_value"),
        format!("us.hsa.{person}.excess_contributions"),
        format!("us.hsa.{person}.timely_withdrawn_excess"),
        a("contributions"),
        a("timely_returned"),
        a("year_end_value"),
        a("employed_beneficiary_claimed"),
        a("qtp_rollover_limit_claimed"),
        q("l2_input"),
        q("l5_input"),
        q("l6_input"),
        q("part2_exception_confirmed"),
        q("l9_input"),
        q("l11_input"),
        q("l15_input"),
        q("dec31_trad_fmv"),
        q("l18_input"),
        q("l20_input"),
        q("l23_input"),
        q("dec31_roth_fmv"),
        q("l26"),
        q("l27"),
        q("l28"),
        q("l29"),
        q("l30"),
        q("l31"),
        q("l32"),
        q("l33_input"),
        q("l34"),
        q("l35"),
        q("l36"),
        q("l37"),
        q("l38"),
        q("l39"),
        q("l40"),
        q("l41_input"),
        q("l42_input"),
        q("l47_input"),
        q("dec31_hsa_fmv"),
        q("l50_input"),
        q("dec31_able_fmv"),
        q("l52a"),
        q("l53a"),
        q("l52b"),
        q("l53b"),
        q("rc_waiver_requested"),
        q("waiver_code"),
        q("has_missed_rmd_without_input"),
        q("l56"),
        q("l57"),
        q("l58"),
        q("l59"),
        q("l60"),
        q("l61_input"),
        q("l62"),
        q("l63_input"),
        q("dec31_trump_fmv"),
    ];
    for id in &inputs {
        g.register_input(id, id);
    }

    // --- Part I: Additional Tax on Early Distributions ---
    let p1_deps = [
        "us.filing_status".to_string(),
        "us.1099-r.*.box1".to_string(),
        "us.1099-r.*.box2a".to_string(),
        "us.1099-r.*.box7".to_string(),
        "us.1099-r.*.owner".to_string(),
        "us.1099-r.*.exception_amount".to_string(),
        "us.1099-r.*.exception_code".to_string(),
        "us.1099-r.*.exception_confirmed".to_string(),
        "us.early_distribution.taxable".to_string(),
        r("early_taxable"),
        r("simple_early_taxable"),
        r("disaster_recovery_distributions"),
    ];
    let p1_dep_refs: Vec<&str> = p1_deps.iter().map(String::as_str).collect();

    money(
        g,
        &q("l1"),
        &format!("{person} Form 5329 Line 1: Early distributions"),
        "Code 1/S taxable early distributions (excl. qualified disaster recovery Form 8915-F)",
        CITE_P1,
        &p1_dep_refs,
        move |c| {
            if !person_active(c, person) {
                return Money::ZERO;
            }
            if c.get_money(&format!(
                "us.retirement.{person}.disaster_recovery_distributions"
            )) > Money::ZERO
            {
                unsupported(
                    c,
                    &format!("us.retirement.{person}.disaster_recovery_distributions"),
                    CITE_P1,
                );
            }
            let (ord, simple, _, _, _) = eval_1099r_early_bases(c, person);
            ord + simple
        },
    )?;

    money(
        g,
        &q("l2"),
        &format!("{person} Form 5329 Line 2: Early distribution exceptions"),
        "Confirmed exceptions (codes 03, 10, 12, 15, 18, 21) capped at Line 1",
        CITE_P1,
        &[
            "us.filing_status",
            &q("l1"),
            &q("l2_input"),
            &r("early_taxable"),
            &r("simple_early_taxable"),
            "us.early_distribution.taxable",
            &r("exception_amount"),
            &r("ordinary_exception_amount"),
            &r("simple_exception_amount"),
            &r("exception_confirmed"),
            &r("exception_code"),
            "us.1099-r.*.box1",
            "us.1099-r.*.box2a",
            "us.1099-r.*.box7",
            "us.1099-r.*.owner",
            "us.1099-r.*.exception_amount",
            "us.1099-r.*.exception_code",
            "us.1099-r.*.exception_confirmed",
        ],
        move |c| {
            if !person_active(c, person) {
                return Money::ZERO;
            }
            let (_, _, form_ord_exc, form_simple_exc, _) = eval_1099r_early_bases(c, person);
            let gen_amt = (c.get_money(&format!("us.retirement.{person}.exception_amount"))
                + c.get_money(&format!("us.f5329.{person}.l2_input")))
            .non_negative();
            let bucket_amt = (c
                .get_money(&format!("us.retirement.{person}.ordinary_exception_amount"))
                + c.get_money(&format!("us.retirement.{person}.simple_exception_amount")))
            .non_negative();
            if gen_amt > Money::ZERO || bucket_amt > Money::ZERO {
                let code = code_as_upper(
                    c.get(&format!("us.retirement.{person}.exception_code")),
                    true,
                );
                let confirmed = c.get_bool(&format!("us.retirement.{person}.exception_confirmed"));
                if !confirmed || !SUPPORTED_PART1_EXCEPTIONS.contains(&code.as_str()) {
                    unsupported(
                        c,
                        &format!("us.retirement.{person}.exception_amount"),
                        CITE_P1,
                    );
                    return form_ord_exc + form_simple_exc;
                }
            }
            (form_ord_exc + form_simple_exc + gen_amt + bucket_amt)
                .min(c.get_money(&format!("us.f5329.{person}.l1")))
        },
    )?;

    difference(
        g,
        &q("l3"),
        &format!("{person} Form 5329 Line 3: Early distributions subject to tax"),
        CITE_P1,
        &q("l1"),
        &q("l2"),
    )?;

    money(
        g,
        &q("l4"),
        &format!("{person} Form 5329 Line 4: Additional tax on early distributions"),
        "10% of ordinary remaining + 25% of SIMPLE first-2-year remaining",
        CITE_P1,
        &[
            "us.filing_status",
            &q("l2"),
            &q("l2_input"),
            &q("l3"),
            &r("early_taxable"),
            &r("simple_early_taxable"),
            &r("exception_amount"),
            &r("ordinary_exception_amount"),
            &r("simple_exception_amount"),
            &r("exception_confirmed"),
            &r("exception_code"),
            "us.1099-r.*.box1",
            "us.1099-r.*.box2a",
            "us.1099-r.*.box7",
            "us.1099-r.*.owner",
            "us.1099-r.*.exception_amount",
            "us.1099-r.*.exception_code",
            "us.1099-r.*.exception_confirmed",
            "us.early_distribution.taxable",
        ],
        move |c| {
            if !person_active(c, person) {
                return Money::ZERO;
            }
            let (ord, simple, form_ord_exc, form_simple_exc, _) = eval_1099r_early_bases(c, person);
            let total_exc = c.get_money(&format!("us.f5329.{person}.l2"));
            let explicit_ord_exc = c
                .get_money(&format!("us.retirement.{person}.ordinary_exception_amount"))
                .non_negative()
                + form_ord_exc;
            let explicit_simple_exc = c
                .get_money(&format!("us.retirement.{person}.simple_exception_amount"))
                .non_negative()
                + form_simple_exc;
            let gen_exc = (c.get_money(&format!("us.retirement.{person}.exception_amount"))
                + c.get_money(&format!("us.f5329.{person}.l2_input")))
            .non_negative();

            if ord > Money::ZERO && simple > Money::ZERO && gen_exc > Money::ZERO {
                unsupported(
                    c,
                    &format!("us.retirement.{person}.mixed_rate_exception_allocation"),
                    CITE_P1,
                );
            }

            let p5329 = &Phase3Params::load().f5329;
            Money::from_cents(compute_f5329_early_distribution_tax(
                ord.cents(),
                simple.cents(),
                total_exc.cents(),
                explicit_ord_exc.cents(),
                explicit_simple_exc.cents(),
                exact_rate(p5329.early_rate),
                exact_rate(p5329.simple_early_rate),
            ))
        },
    )?;

    // --- Part II: Coverdell ESA / QTP / ABLE Distributions (10%) ---
    money(
        g,
        &q("l5"),
        &format!("{person} Form 5329 Line 5: ESA/QTP/ABLE taxable distributions"),
        "Taxable distributions not used for qualified expenses",
        CITE_P2,
        &["us.filing_status", &q("l5_input")],
        move |c| {
            if !person_active(c, person) {
                return Money::ZERO;
            }
            c.get_money(&format!("us.f5329.{person}.l5_input"))
                .non_negative()
        },
    )?;
    money(
        g,
        &q("l6"),
        &format!("{person} Form 5329 Line 6: Part II confirmed exclusions"),
        "Death/disability/scholarship/academy/§ 25A coordination exclusions",
        CITE_P2,
        &[
            "us.filing_status",
            &q("l5"),
            &q("l6_input"),
            &q("part2_exception_confirmed"),
        ],
        move |c| {
            if !person_active(c, person) {
                return Money::ZERO;
            }
            let l5 = c.get_money(&format!("us.f5329.{person}.l5"));
            if l5 > Money::ZERO
                && !c.get_bool(&format!("us.f5329.{person}.part2_exception_confirmed"))
            {
                unsupported(c, &format!("us.f5329.{person}.l5"), CITE_P2);
                return Money::ZERO;
            }
            c.get_money(&format!("us.f5329.{person}.l6_input"))
                .non_negative()
                .min(l5)
        },
    )?;
    difference(
        g,
        &q("l7"),
        &format!("{person} Form 5329 Line 7: Part II net taxable"),
        CITE_P2,
        &q("l5"),
        &q("l6"),
    )?;
    money(
        g,
        &q("l8"),
        &format!("{person} Form 5329 Line 8: Part II 10% additional tax"),
        "round(0.10 * Line 7)",
        CITE_P2,
        &[&q("l7")],
        move |c| {
            Money::from_cents(compute_f5329_flat_rate_tax(
                c.get_money(&format!("us.f5329.{person}.l7")).cents(),
                exact_rate(Phase3Params::load().f5329.early_rate),
            ))
        },
    )?;

    // --- Part III: Traditional IRA Excess Contributions (6%) ---
    money(
        g,
        &q("l9"),
        &format!("{person} Form 5329 Line 9: Prior Traditional IRA excess"),
        "2025 Form 5329 line 16 if 2025 line 17 > 0",
        CITE_P3,
        &[
            "us.filing_status",
            &q("l9_input"),
            &r("prior_traditional_excess"),
            &r("prior_traditional_excess_tax_paid"),
        ],
        move |c| {
            if !person_active(c, person) {
                return Money::ZERO;
            }
            let direct = c
                .get_money(&format!("us.f5329.{person}.l9_input"))
                .non_negative();
            if direct > Money::ZERO {
                return direct;
            }
            if c.get_money(&format!(
                "us.retirement.{person}.prior_traditional_excess_tax_paid"
            )) > Money::ZERO
            {
                c.get_money(&format!("us.retirement.{person}.prior_traditional_excess"))
                    .non_negative()
            } else {
                Money::ZERO
            }
        },
    )?;

    money(
        g,
        &q("l10"),
        &format!("{person} Form 5329 Line 10: Unused IRA capacity"),
        "max(0, IRA cap - Traditional - Roth contributions)",
        CITE_P3,
        &[
            "us.filing_status",
            &format!("us.{person}.dob"),
            &format!("us.{person}.date_of_death"),
            "us.taxpayer.spouse_date_of_death",
            "us.documents.wages",
            "us.schc.total_net_profit",
            "us.schse.l13",
            &format!("us.ira.{person}.traditional_contribution"),
            &format!("us.ira.{person}.traditional"),
            &format!("us.ira.{person}.contributions"),
            &format!("us.ira_contributions.{person}"),
            &format!("us.ira.{person}.roth_contribution"),
            &format!("us.ira.{person}.roth"),
            &format!("us.ira.{person}.timely_returned_traditional"),
            &format!("us.ira.{person}.timely_returned_roth"),
        ],
        move |c| {
            if !person_active(c, person) {
                return Money::ZERO;
            }
            let (trad_raw, roth_raw) = ira_contributions_for(c, person);
            let trad = (trad_raw
                - c.get_money(&format!("us.ira.{person}.timely_returned_traditional"))
                    .non_negative())
            .non_negative();
            let roth = (roth_raw
                - c.get_money(&format!("us.ira.{person}.timely_returned_roth"))
                    .non_negative())
            .non_negative();
            let cap = ira_cap_for(c, person);
            let comp = (c.get_money("us.documents.wages")
                + c.get_money("us.schc.total_net_profit")
                - c.get_money("us.schse.l13"))
            .non_negative();
            let contrib_limit = cap.min(comp);
            (contrib_limit - trad - roth).non_negative()
        },
    )?;

    copy(
        g,
        &q("l11"),
        &q("l11_input"),
        "irs.f5329.2026, Line 11; irs.f8606.2025, Line 15c",
    )?;
    money(
        g,
        &q("l12"),
        &format!("{person} Form 5329 Line 12: Historical excess returned"),
        "Unsupported without prior-year contribution limit proof",
        CITE_P3,
        &[&r("historical_traditional_excess_returned")],
        move |c| {
            let val = c.get_money(&format!(
                "us.retirement.{person}.historical_traditional_excess_returned"
            ));
            if !val.is_zero() {
                unsupported(
                    c,
                    &format!("us.retirement.{person}.historical_traditional_excess_returned"),
                    CITE_P3,
                );
            }
            val.non_negative()
        },
    )?;
    sum(
        g,
        &q("l13"),
        &format!("{person} Form 5329 Line 13: Traditional excess offsets"),
        "Lines 10 + 11 + 12",
        CITE_P3,
        &[&q("l10"), &q("l11"), &q("l12")],
    )?;
    difference(
        g,
        &q("l14"),
        &format!("{person} Form 5329 Line 14: Remaining prior Traditional excess"),
        CITE_P3,
        &q("l9"),
        &q("l13"),
    )?;

    money(
        g,
        &q("l15"),
        &format!("{person} Form 5329 Line 15: New 2026 Traditional IRA excess"),
        "2026 Traditional IRA contributions exceeding limit (excl. timely returned)",
        CITE_P3,
        &[
            "us.filing_status",
            &q("l15_input"),
            &format!("us.{person}.dob"),
            &format!("us.{person}.date_of_death"),
            "us.taxpayer.spouse_date_of_death",
            "us.documents.wages",
            "us.schc.total_net_profit",
            "us.schse.l13",
            &format!("us.ira.{person}.traditional_contribution"),
            &format!("us.ira.{person}.traditional"),
            &format!("us.ira.{person}.contributions"),
            &format!("us.ira_contributions.{person}"),
            &format!("us.ira.{person}.roth_contribution"),
            &format!("us.ira.{person}.roth"),
            &format!("us.ira.{person}.timely_returned_traditional"),
            &format!("us.ira.{person}.timely_returned_roth"),
        ],
        move |c| {
            if !person_active(c, person) {
                return Money::ZERO;
            }
            if !c.get(&format!("us.f5329.{person}.l15_input")).is_absent() {
                return c
                    .get_money(&format!("us.f5329.{person}.l15_input"))
                    .non_negative();
            }
            let (trad_raw, roth_raw) = ira_contributions_for(c, person);
            let trad = (trad_raw
                - c.get_money(&format!("us.ira.{person}.timely_returned_traditional"))
                    .non_negative())
            .non_negative();
            let roth = (roth_raw
                - c.get_money(&format!("us.ira.{person}.timely_returned_roth"))
                    .non_negative())
            .non_negative();
            let cap = ira_cap_for(c, person);
            let comp = (c.get_money("us.documents.wages")
                + c.get_money("us.schc.total_net_profit")
                - c.get_money("us.schse.l13"))
            .non_negative();
            let contrib_limit = cap.min(comp);
            if trad > Money::ZERO && roth > Money::ZERO && trad + roth > contrib_limit {
                unsupported(
                    c,
                    &format!("us.ira.{person}.combined_excess_allocation"),
                    CITE_P3,
                );
            }
            let trad_room = (contrib_limit - roth).non_negative();
            (trad - trad_room).non_negative()
        },
    )?;

    sum(
        g,
        &q("l16"),
        &format!("{person} Form 5329 Line 16: Total Traditional IRA excess"),
        "Lines 14 + 15",
        CITE_P3,
        &[&q("l14"), &q("l15")],
    )?;

    money(
        g,
        &q("l17"),
        &format!("{person} Form 5329 Line 17: Traditional IRA 6% excess tax"),
        "round(0.06 * min(Line 16, Dec 31 2026 Traditional IRA FMV))",
        CITE_P3,
        &[
            "us.filing_status",
            &q("l16"),
            &q("dec31_trad_fmv"),
            &format!("us.ira.{person}.year_end_value"),
            &format!("us.documents.{person}.ira_year_end_value"),
        ],
        move |c| {
            if !person_active(c, person) {
                return Money::ZERO;
            }
            let excess = c
                .get_money(&format!("us.f5329.{person}.l16"))
                .non_negative();
            if excess.is_zero() {
                return Money::ZERO;
            }
            let dec31 = format!("us.f5329.{person}.dec31_trad_fmv");
            let yev = format!("us.ira.{person}.year_end_value");
            let doc_yev = format!("us.documents.{person}.ira_year_end_value");
            let (fmv, confirmed) = if !c.get(&dec31).is_absent() {
                (c.get_money(&dec31).non_negative(), true)
            } else if !c.get(&yev).is_absent() {
                (c.get_money(&yev).non_negative(), true)
            } else if !c.get(&doc_yev).is_absent() {
                (c.get_money(&doc_yev).non_negative(), true)
            } else {
                (Money::ZERO, false)
            };
            if !confirmed {
                c.emit_unsupported(
                    "Excess Traditional IRA contributions require Dec 31, 2026 Traditional IRA FMV (us.f5329.*.dec31_trad_fmv / us.ira.*.year_end_value)",
                    vec![format!("us.ira.{person}.traditional_contribution"), dec31],
                    Some(CITE_P3.into()),
                );
                return Money::ZERO;
            }
            Money::from_cents(compute_f5329_excess_contribution_tax(
                excess.cents(),
                fmv.cents(),
                exact_rate(Phase3Params::load().f5329.excess_rate),
            ))
        },
    )?;

    // --- Part IV: Roth IRA Excess Contributions (6%) ---
    money(
        g,
        &q("l18"),
        &format!("{person} Form 5329 Line 18: Prior Roth IRA excess"),
        "2025 Form 5329 line 24 if 2025 line 25 > 0",
        CITE_P4,
        &[
            "us.filing_status",
            &q("l18_input"),
            &r("prior_roth_excess"),
            &r("prior_roth_excess_tax_paid"),
        ],
        move |c| {
            if !person_active(c, person) {
                return Money::ZERO;
            }
            let direct = c
                .get_money(&format!("us.f5329.{person}.l18_input"))
                .non_negative();
            if direct > Money::ZERO {
                return direct;
            }
            if c.get_money(&format!(
                "us.retirement.{person}.prior_roth_excess_tax_paid"
            )) > Money::ZERO
            {
                c.get_money(&format!("us.retirement.{person}.prior_roth_excess"))
                    .non_negative()
            } else {
                Money::ZERO
            }
        },
    )?;

    money(
        g,
        &q("l19"),
        &format!("{person} Form 5329 Line 19: Unused Roth IRA capacity"),
        "max(0, Roth cap - Roth contributions)",
        CITE_P4,
        &[
            "us.filing_status",
            &format!("us.{person}.dob"),
            &format!("us.{person}.date_of_death"),
            "us.taxpayer.spouse_date_of_death",
            "us.spouse.lived_apart_all_year",
            "us.married.lived_apart_all_year",
            "us.f1040.l11b",
            "us.f5329.roth_magi",
            "us.documents.wages",
            "us.schc.total_net_profit",
            "us.schse.l13",
            &format!("us.ira.{person}.traditional_contribution"),
            &format!("us.ira.{person}.traditional"),
            &format!("us.ira.{person}.contributions"),
            &format!("us.ira_contributions.{person}"),
            &format!("us.ira.{person}.roth_contribution"),
            &format!("us.ira.{person}.roth"),
            &format!("us.ira.{person}.timely_returned_traditional"),
            &format!("us.ira.{person}.timely_returned_roth"),
        ],
        move |c| {
            if !person_active(c, person) {
                return Money::ZERO;
            }
            let (trad_raw, roth_raw) = ira_contributions_for(c, person);
            let trad = (trad_raw
                - c.get_money(&format!("us.ira.{person}.timely_returned_traditional"))
                    .non_negative())
            .non_negative();
            let roth = (roth_raw
                - c.get_money(&format!("us.ira.{person}.timely_returned_roth"))
                    .non_negative())
            .non_negative();
            let cap = ira_cap_for(c, person);
            let comp = (c.get_money("us.documents.wages")
                + c.get_money("us.schc.total_net_profit")
                - c.get_money("us.schse.l13"))
            .non_negative();
            let roth_cap = roth_cap_for(c, person, trad, cap.min(comp));
            (roth_cap - roth).non_negative()
        },
    )?;

    money(
        g,
        &q("l20"),
        &format!("{person} Form 5329 Line 20: Roth distributions offsetting prior excess"),
        "Roth distributions (full liquidation >= line 18)",
        CITE_P4,
        &[
            "us.filing_status",
            &q("l18"),
            &q("l20_input"),
            &format!("us.ira.{person}.roth_distributions"),
            &format!("us.ira.{person}.roth_full_liquidation_confirmed"),
        ],
        move |c| {
            if !person_active(c, person) {
                return Money::ZERO;
            }
            let dist = (c.get_money(&format!("us.f5329.{person}.l20_input"))
                + c.get_money(&format!("us.ira.{person}.roth_distributions")))
            .non_negative();
            if c.get_bool(&format!("us.ira.{person}.roth_full_liquidation_confirmed")) {
                dist.max(c.get_money(&format!("us.f5329.{person}.l18")))
            } else {
                dist
            }
        },
    )?;

    sum(
        g,
        &q("l21"),
        &format!("{person} Form 5329 Line 21: Roth excess offsets"),
        "Lines 19 + 20",
        CITE_P4,
        &[&q("l19"), &q("l20")],
    )?;
    difference(
        g,
        &q("l22"),
        &format!("{person} Form 5329 Line 22: Remaining prior Roth excess"),
        CITE_P4,
        &q("l18"),
        &q("l21"),
    )?;

    money(
        g,
        &q("l23"),
        &format!("{person} Form 5329 Line 23: New 2026 Roth IRA excess"),
        "2026 Roth IRA contributions exceeding MAGI/compensation limit",
        CITE_P4,
        &[
            "us.filing_status",
            &q("l23_input"),
            &format!("us.{person}.dob"),
            &format!("us.{person}.date_of_death"),
            "us.taxpayer.spouse_date_of_death",
            "us.spouse.lived_apart_all_year",
            "us.married.lived_apart_all_year",
            "us.f1040.l11b",
            "us.f5329.roth_magi",
            "us.documents.wages",
            "us.schc.total_net_profit",
            "us.schse.l13",
            &format!("us.ira.{person}.traditional_contribution"),
            &format!("us.ira.{person}.traditional"),
            &format!("us.ira.{person}.contributions"),
            &format!("us.ira_contributions.{person}"),
            &format!("us.ira.{person}.roth_contribution"),
            &format!("us.ira.{person}.roth"),
            &format!("us.ira.{person}.timely_returned_traditional"),
            &format!("us.ira.{person}.timely_returned_roth"),
        ],
        move |c| {
            if !person_active(c, person) {
                return Money::ZERO;
            }
            if !c.get(&format!("us.f5329.{person}.l23_input")).is_absent() {
                return c
                    .get_money(&format!("us.f5329.{person}.l23_input"))
                    .non_negative();
            }
            let (trad_raw, roth_raw) = ira_contributions_for(c, person);
            let trad = (trad_raw
                - c.get_money(&format!("us.ira.{person}.timely_returned_traditional"))
                    .non_negative())
            .non_negative();
            let roth = (roth_raw
                - c.get_money(&format!("us.ira.{person}.timely_returned_roth"))
                    .non_negative())
            .non_negative();
            if roth.is_zero() {
                return Money::ZERO;
            }
            let cap = ira_cap_for(c, person);
            let comp = (c.get_money("us.documents.wages")
                + c.get_money("us.schc.total_net_profit")
                - c.get_money("us.schse.l13"))
            .non_negative();
            let roth_cap = roth_cap_for(c, person, trad, cap.min(comp));
            (roth - roth_cap).non_negative()
        },
    )?;

    sum(
        g,
        &q("l24"),
        &format!("{person} Form 5329 Line 24: Total Roth IRA excess"),
        "Lines 22 + 23",
        CITE_P4,
        &[&q("l22"), &q("l23")],
    )?;

    money(
        g,
        &q("l25"),
        &format!("{person} Form 5329 Line 25: Roth IRA 6% excess tax"),
        "round(0.06 * min(Line 24, Dec 31 2026 Roth IRA FMV))",
        CITE_P4,
        &[
            "us.filing_status",
            &q("l24"),
            &q("dec31_roth_fmv"),
            &format!("us.ira.{person}.roth_year_end_value"),
            &format!("us.documents.{person}.roth_year_end_value"),
        ],
        move |c| {
            if !person_active(c, person) {
                return Money::ZERO;
            }
            let excess = c
                .get_money(&format!("us.f5329.{person}.l24"))
                .non_negative();
            if excess.is_zero() {
                return Money::ZERO;
            }
            let dec31 = format!("us.f5329.{person}.dec31_roth_fmv");
            let yev = format!("us.ira.{person}.roth_year_end_value");
            let doc_yev = format!("us.documents.{person}.roth_year_end_value");
            let (fmv, confirmed) = if !c.get(&dec31).is_absent() {
                (c.get_money(&dec31).non_negative(), true)
            } else if !c.get(&yev).is_absent() {
                (c.get_money(&yev).non_negative(), true)
            } else if !c.get(&doc_yev).is_absent() {
                (c.get_money(&doc_yev).non_negative(), true)
            } else {
                (Money::ZERO, false)
            };
            if !confirmed {
                c.emit_unsupported(
                    "Excess Roth IRA contributions require Dec 31, 2026 Roth IRA FMV (us.f5329.*.dec31_roth_fmv / us.ira.*.roth_year_end_value)",
                    vec![format!("us.ira.{person}.roth_contribution"), dec31],
                    Some(CITE_P4.into()),
                );
                return Money::ZERO;
            }
            Money::from_cents(compute_f5329_excess_contribution_tax(
                excess.cents(),
                fmv.cents(),
                exact_rate(Phase3Params::load().f5329.excess_rate),
            ))
        },
    )?;

    // --- Part V (Coverdell ESA) & Part VI (Archer MSA): Explicit Unsupported ---
    let p5_deps = [
        q("l26"),
        q("l27"),
        q("l28"),
        q("l29"),
        q("l30"),
        q("l31"),
        q("l32"),
        q("l33_input"),
    ];
    let p5_refs: Vec<&str> = p5_deps.iter().map(String::as_str).collect();
    money(
        g,
        &q("l33"),
        &format!("{person} Form 5329 Line 33: Coverdell ESA excess tax"),
        "Unsupported when non-zero (contributor MAGI / multi-contributor allocation)",
        CITE_P5,
        &p5_refs,
        move |c| {
            let any_nz = (26..=32)
                .any(|n| !c.get_money(&format!("us.f5329.{person}.l{n}")).is_zero())
                || !c
                    .get_money(&format!("us.f5329.{person}.l33_input"))
                    .is_zero();
            if any_nz {
                unsupported(c, &format!("us.f5329.{person}.l26"), CITE_P5);
            }
            Money::ZERO
        },
    )?;

    let p6_deps = [
        q("l34"),
        q("l35"),
        q("l36"),
        q("l37"),
        q("l38"),
        q("l39"),
        q("l40"),
        q("l41_input"),
    ];
    let p6_refs: Vec<&str> = p6_deps.iter().map(String::as_str).collect();
    money(
        g,
        &q("l41"),
        &format!("{person} Form 5329 Line 41: Archer MSA excess tax"),
        "Unsupported when non-zero (requires Form 8853)",
        CITE_P6,
        &p6_refs,
        move |c| {
            let any_nz = (34..=40)
                .any(|n| !c.get_money(&format!("us.f5329.{person}.l{n}")).is_zero())
                || !c
                    .get_money(&format!("us.f5329.{person}.l41_input"))
                    .is_zero();
            if any_nz {
                unsupported(c, &format!("us.f5329.{person}.l34"), CITE_P6);
            }
            Money::ZERO
        },
    )?;

    // --- Part VII: HSA Excess Contributions (6%) ---
    money(
        g,
        &q("l42"),
        &format!("{person} Form 5329 Line 42: Prior HSA excess"),
        "2025 Form 5329 line 48 if 2025 line 49 > 0",
        CITE_P7,
        &[
            "us.filing_status",
            &q("l42_input"),
            &r("prior_hsa_excess"),
            &r("prior_hsa_excess_tax_paid"),
        ],
        move |c| {
            if !person_active(c, person) {
                return Money::ZERO;
            }
            let direct = c
                .get_money(&format!("us.f5329.{person}.l42_input"))
                .non_negative();
            if direct > Money::ZERO {
                return direct;
            }
            if c.get_money(&format!("us.retirement.{person}.prior_hsa_excess_tax_paid"))
                > Money::ZERO
            {
                c.get_money(&format!("us.retirement.{person}.prior_hsa_excess"))
                    .non_negative()
            } else {
                Money::ZERO
            }
        },
    )?;
    difference(
        g,
        &q("l43"),
        &format!("{person} Form 5329 Line 43: Unused HSA capacity"),
        CITE_P7,
        &format!("us.f8889.{person}.l12"),
        &format!("us.f8889.{person}.l2"),
    )?;
    copy(
        g,
        &q("l44"),
        &format!("us.f8889.{person}.l16"),
        "irs.f5329.2026, Line 44; irs.i8889.2025",
    )?;
    sum(
        g,
        &q("l45"),
        &format!("{person} Form 5329 Line 45: HSA excess offsets"),
        "Lines 43 + 44",
        CITE_P7,
        &[&q("l43"), &q("l44")],
    )?;
    difference(
        g,
        &q("l46"),
        &format!("{person} Form 5329 Line 46: Remaining prior HSA excess"),
        CITE_P7,
        &q("l42"),
        &q("l45"),
    )?;

    money(
        g,
        &q("l47"),
        &format!("{person} Form 5329 Line 47: New 2026 HSA excess contributions"),
        "Excess over annual limit excluding timely withdrawn",
        CITE_P7,
        &[
            "us.filing_status",
            &q("l47_input"),
            &format!("us.hsa.{person}.excess_contributions"),
            &format!("us.hsa.{person}.timely_withdrawn_excess"),
            &format!("us.hsa.{person}.contributions"),
            &format!("us.f8889.{person}.l8"),
            &format!("us.f8889.{person}.l9"),
            "us.f8889.family_allocation_validated",
        ],
        move |c| {
            let _ = c.get("us.f8889.family_allocation_validated");
            if !person_active(c, person) {
                return Money::ZERO;
            }
            if !c.get(&format!("us.f5329.{person}.l47_input")).is_absent() {
                return c
                    .get_money(&format!("us.f5329.{person}.l47_input"))
                    .non_negative();
            }
            if !c
                .get(&format!("us.hsa.{person}.excess_contributions"))
                .is_absent()
            {
                return c
                    .get_money(&format!("us.hsa.{person}.excess_contributions"))
                    .non_negative();
            }
            let direct = c
                .get_money(&format!("us.hsa.{person}.contributions"))
                .non_negative();
            let emp = c.get_money(&format!("us.f8889.{person}.l9")).non_negative();
            let limit = c.get_money(&format!("us.f8889.{person}.l8")).non_negative();
            let timely = c
                .get_money(&format!("us.hsa.{person}.timely_withdrawn_excess"))
                .non_negative();
            (direct + emp - limit - timely).non_negative()
        },
    )?;

    sum(
        g,
        &q("l48"),
        &format!("{person} Form 5329 Line 48: Total HSA excess"),
        "Lines 46 + 47",
        CITE_P7,
        &[&q("l46"), &q("l47")],
    )?;

    money(
        g,
        &q("l49"),
        &format!("{person} Form 5329 Line 49: HSA 6% excess tax"),
        "round(0.06 * min(Line 48, Dec 31 2026 HSA FMV))",
        CITE_P7,
        &[
            "us.filing_status",
            &q("l48"),
            &q("dec31_hsa_fmv"),
            &format!("us.hsa.{person}.year_end_value"),
            &format!("us.documents.{person}.hsa_year_end_value"),
        ],
        move |c| {
            if !person_active(c, person) {
                return Money::ZERO;
            }
            let excess = c
                .get_money(&format!("us.f5329.{person}.l48"))
                .non_negative();
            if excess.is_zero() {
                return Money::ZERO;
            }
            let dec31 = format!("us.f5329.{person}.dec31_hsa_fmv");
            let yev = format!("us.hsa.{person}.year_end_value");
            let doc_yev = format!("us.documents.{person}.hsa_year_end_value");
            let (fmv, confirmed) = if !c.get(&dec31).is_absent() {
                (c.get_money(&dec31).non_negative(), true)
            } else if !c.get(&yev).is_absent() {
                (c.get_money(&yev).non_negative(), true)
            } else if !c.get(&doc_yev).is_absent() {
                (c.get_money(&doc_yev).non_negative(), true)
            } else {
                (Money::ZERO, false)
            };
            if !confirmed {
                c.emit_error(
                    "Dec 31, 2026 HSA account value required for excess contribution excise (Form 5329 Line 49)",
                    vec![yev],
                    Some(CITE_P7.into()),
                );
                return Money::ZERO;
            }
            Money::from_cents(compute_f5329_excess_contribution_tax(
                excess.cents(),
                fmv.cents(),
                exact_rate(Phase3Params::load().f5329.excess_rate),
            ))
        },
    )?;

    // --- Part VIII: ABLE Account Excess Contributions ($20,000 TY2026 limit, 6%) ---
    money(
        g,
        &q("l50"),
        &format!("{person} Form 5329 Line 50: Excess ABLE contributions"),
        "Excess over $20,000 TY2026 base limit (§ 529A(b)(2)(B)(i))",
        CITE_P8,
        &[
            "us.filing_status",
            &q("l50_input"),
            &a("contributions"),
            &a("timely_returned"),
            &a("employed_beneficiary_claimed"),
            &a("qtp_rollover_limit_claimed"),
        ],
        move |c| {
            if !person_active(c, person) {
                return Money::ZERO;
            }
            if c.get_bool(&format!("us.able.{person}.employed_beneficiary_claimed")) {
                unsupported(
                    c,
                    &format!("us.able.{person}.employed_beneficiary_claimed"),
                    CITE_P8,
                );
                return Money::ZERO;
            }
            if c.get_bool(&format!("us.able.{person}.qtp_rollover_limit_claimed")) {
                unsupported(
                    c,
                    &format!("us.able.{person}.qtp_rollover_limit_claimed"),
                    CITE_P8,
                );
                return Money::ZERO;
            }
            if !c.get(&format!("us.f5329.{person}.l50_input")).is_absent() {
                return c
                    .get_money(&format!("us.f5329.{person}.l50_input"))
                    .non_negative();
            }
            let contrib = c
                .get_money(&format!("us.able.{person}.contributions"))
                .non_negative();
            let timely = c
                .get_money(&format!("us.able.{person}.timely_returned"))
                .non_negative();
            let limit = Phase3Params::load().f5329.able_limit;
            (contrib - limit - timely).non_negative()
        },
    )?;

    money(
        g,
        &q("l51"),
        &format!("{person} Form 5329 Line 51: ABLE 6% excess tax"),
        "round(0.06 * min(Line 50, Dec 31 2026 ABLE FMV))",
        CITE_P8,
        &[
            "us.filing_status",
            &q("l50"),
            &q("dec31_able_fmv"),
            &a("year_end_value"),
        ],
        move |c| {
            if !person_active(c, person) {
                return Money::ZERO;
            }
            let excess = c
                .get_money(&format!("us.f5329.{person}.l50"))
                .non_negative();
            if excess.is_zero() {
                return Money::ZERO;
            }
            let dec31 = format!("us.f5329.{person}.dec31_able_fmv");
            let yev = format!("us.able.{person}.year_end_value");
            let (fmv, confirmed) = if !c.get(&dec31).is_absent() {
                (c.get_money(&dec31).non_negative(), true)
            } else if !c.get(&yev).is_absent() {
                (c.get_money(&yev).non_negative(), true)
            } else {
                (Money::ZERO, false)
            };
            if !confirmed {
                c.emit_error(
                    "Dec 31, 2026 ABLE account value required for excess contribution excise (Form 5329 Line 51)",
                    vec![yev],
                    Some(CITE_P8.into()),
                );
                return Money::ZERO;
            }
            Money::from_cents(compute_f5329_excess_contribution_tax(
                excess.cents(),
                fmv.cents(),
                exact_rate(Phase3Params::load().f5329.excess_rate),
            ))
        },
    )?;

    // --- Part IX: Excess Accumulation in Qualified Plans / Missed RMD (10% / 25%) ---
    let p9_deps = [
        "us.filing_status".to_string(),
        q("l52a"),
        q("l53a"),
        q("l52b"),
        q("l53b"),
        q("rc_waiver_requested"),
        q("waiver_code"),
        q("has_missed_rmd_without_input"),
    ];
    let p9_refs: Vec<&str> = p9_deps.iter().map(String::as_str).collect();

    money(
        g,
        &q("l54a"),
        &format!("{person} Form 5329 Line 54a: Corrected missed RMD tax (10%)"),
        "round(0.10 * max(0, l52a - l53a))",
        CITE_P9,
        &p9_refs,
        move |c| {
            if !person_active(c, person) {
                return Money::ZERO;
            }
            let rmd = c
                .get_money(&format!("us.f5329.{person}.l52a"))
                .non_negative();
            let dist = c
                .get_money(&format!("us.f5329.{person}.l53a"))
                .non_negative();
            if dist > Money::ZERO && rmd.is_zero() {
                unsupported(c, &format!("us.f5329.{person}.l52a"), CITE_P9);
                return Money::ZERO;
            }
            Money::from_cents(compute_f5329_rmd_shortfall_tax(
                rmd.cents(),
                dist.cents(),
                exact_rate(Phase3Params::load().f5329.rmd_corrected_rate),
            ))
        },
    )?;

    money(
        g,
        &q("l54b"),
        &format!("{person} Form 5329 Line 54b: Uncorrected missed RMD tax (25%)"),
        "round(0.25 * max(0, l52b - l53b))",
        CITE_P9,
        &p9_refs,
        move |c| {
            if !person_active(c, person) {
                return Money::ZERO;
            }
            let rmd = c
                .get_money(&format!("us.f5329.{person}.l52b"))
                .non_negative();
            let dist = c
                .get_money(&format!("us.f5329.{person}.l53b"))
                .non_negative();
            if dist > Money::ZERO && rmd.is_zero() {
                unsupported(c, &format!("us.f5329.{person}.l52b"), CITE_P9);
                return Money::ZERO;
            }
            Money::from_cents(compute_f5329_rmd_shortfall_tax(
                rmd.cents(),
                dist.cents(),
                exact_rate(Phase3Params::load().f5329.rmd_uncorrected_rate),
            ))
        },
    )?;

    money(
        g,
        &q("l55"),
        &format!("{person} Form 5329 Line 55: Total excess accumulation tax"),
        "Lines 54a + 54b (gates RC waiver requests)",
        CITE_P9,
        &[
            "us.filing_status",
            &q("l54a"),
            &q("l54b"),
            &q("rc_waiver_requested"),
            &q("waiver_code"),
            &q("has_missed_rmd_without_input"),
        ],
        move |c| {
            if !person_active(c, person) {
                return Money::ZERO;
            }
            if c.get_bool(&format!("us.f5329.{person}.rc_waiver_requested"))
                || c.get_str(&format!("us.f5329.{person}.waiver_code"))
                    .is_some_and(|w| w.trim().eq_ignore_ascii_case("RC"))
            {
                unsupported(
                    c,
                    &format!("us.f5329.{person}.rc_waiver_requested"),
                    CITE_P9,
                );
                return Money::ZERO;
            }
            if c.get_bool(&format!("us.f5329.{person}.has_missed_rmd_without_input")) {
                unsupported(
                    c,
                    &format!("us.f5329.{person}.has_missed_rmd_without_input"),
                    CITE_P9,
                );
                return Money::ZERO;
            }
            c.get_money(&format!("us.f5329.{person}.l54a"))
                + c.get_money(&format!("us.f5329.{person}.l54b"))
        },
    )?;

    // --- Parts X & XI: Trump Accounts (§ 530A) — Explicit Unsupported ---
    let p10_deps = [
        q("l56"),
        q("l57"),
        q("l58"),
        q("l59"),
        q("l60"),
        q("l61_input"),
        q("dec31_trump_fmv"),
        "us.trump_account.*".to_string(),
    ];
    let p10_refs: Vec<&str> = p10_deps.iter().map(String::as_str).collect();
    money(
        g,
        &q("l61"),
        &format!("{person} Form 5329 Line 61: Trump account 6% excess tax"),
        "Unsupported when non-zero (Trump account § 530A / Form 4547 out of TY2026 core scope)",
        CITE_P10_11,
        &p10_refs,
        move |c| {
            let any_nz = (56..=60)
                .any(|n| !c.get_money(&format!("us.f5329.{person}.l{n}")).is_zero())
                || !c
                    .get_money(&format!("us.f5329.{person}.l61_input"))
                    .is_zero()
                || !c
                    .get_money(&format!("us.f5329.{person}.dec31_trump_fmv"))
                    .is_zero()
                || c.query("us.trump_account.*")
                    .into_iter()
                    .any(|(_, v)| match v {
                        Value::Bool(b) => *b,
                        Value::Money(m) => *m != Money::ZERO,
                        Value::Integer(n) => *n != 0,
                        Value::Text(s) | Value::Enum(s) => !s.trim().is_empty(),
                        _ => false,
                    });
            if any_nz {
                unsupported(c, &format!("us.f5329.{person}.l57"), CITE_P10_11);
            }
            Money::ZERO
        },
    )?;

    let p11_deps = [
        q("l62"),
        q("l63_input"),
        "us.1099-r.*.box7d".to_string(),
        "us.1099-r.*.owner".to_string(),
    ];
    let p11_refs: Vec<&str> = p11_deps.iter().map(String::as_str).collect();
    money(
        g,
        &q("l63"),
        &format!("{person} Form 5329 Line 63: Trump account 100% excess earnings tax"),
        "Unsupported when non-zero (1099-R box 7d / § 530A)",
        CITE_P10_11,
        &p11_refs,
        move |c| {
            let mut box7d = Money::ZERO;
            for (id, val) in c.query("us.1099-r.*.box7d") {
                let doc_root = id.strip_suffix(".box7d").unwrap_or("");
                if doc_owner_matches(c, doc_root, person) {
                    box7d += val.as_money().unwrap_or_default().non_negative();
                }
            }
            let any_nz = !c.get_money(&format!("us.f5329.{person}.l62")).is_zero()
                || !c
                    .get_money(&format!("us.f5329.{person}.l63_input"))
                    .is_zero()
                || box7d > Money::ZERO;
            if any_nz {
                unsupported(c, &format!("us.f5329.{person}.l62"), CITE_P10_11);
            }
            Money::ZERO
        },
    )?;

    // --- Scope check nodes ---
    let ret_scope_deps = [r("unsupported_parts"), r("has_unsupported_parts")];
    let ret_scope_refs: Vec<&str> = ret_scope_deps.iter().map(String::as_str).collect();
    node(
        g,
        &r("supported_scope"),
        &format!("{person} retirement Form 5329 scope check"),
        "Flags explicit unsupported_parts / has_unsupported_parts",
        CITE_5329,
        &ret_scope_refs,
        move |c| {
            if !c
                .get(&format!("us.retirement.{person}.unsupported_parts"))
                .is_absent()
                || c.get_bool(&format!("us.retirement.{person}.has_unsupported_parts"))
            {
                unsupported(
                    c,
                    &format!("us.retirement.{person}.unsupported_parts"),
                    CITE_5329,
                );
            }
            Value::Bool(true)
        },
    )?;

    // Keep Roth/Trad covered plan helper referenced cleanly (unused import prevention)
    let _ = w2_active_retirement_participant;
    node(
        g,
        &q("supported_scope"),
        &format!("{person} Form 5329 supported scope gate"),
        "Evaluates Parts V, VI, X, XI gates",
        CITE_5329,
        &[&q("l33"), &q("l41"), &q("l61"), &q("l63")],
        |_| Value::Bool(true),
    )?;

    Ok(())
}
