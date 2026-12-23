//! Louisiana tax year 2025 module (Form IT-540 and Schedule E).
//!
//! Implements TY2025 Louisiana resident individual income tax following Act 11
//! of the 2024 Third Extraordinary Session (`La. R.S. 47:32(A)`, `47:294(A)`,
//! `47:44.1(A)`): flat `3%` rate, `$12,500`/`$25,000` standard deduction,
//! repealed `$1,000` personal/dependent/senior/blind exemptions, excess federal
//! medical/dental itemized deduction, Schedule E exemptions (`01E` U.S. government
//! obligations, `02E`–`05E` qualifying public retirement, `06E` `$12,000` age-65+
//! retirement exemption per qualifying person, `07E` 100% Social Security),
//! `5%` Louisiana EIC, and explicit Tier 1 `Unsupported` scope guards.

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    STATE_1099_WITHHOLDING_DEPS, STATE_W2_WITHHOLDING_DEPS, deserialize_percent_rate,
    eval_flat_tax, register_tier1_resident_interview, sum_state_1099_withholding,
    sum_state_w2_withholding,
};

/// The Louisiana TY2025 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/la.toml");

const TAX_YEAR: i32 = 2025;
const CITE_IT540: &str = "la-ldor.it540.2025; la-ldor.it540i.2025";
const CITE_SCH_E: &str =
    "la-ldor.it540.2025 p.8 (Schedule E); la-ldor.it540i.2025 pp.5-9; la-leg.act11-2024-3es.2024";
const CITE_RATE: &str = "la-ldor.it540.2025 p.2, Line 11; la-ldor.it540i.2025 pp.1-2; la-leg.act11-2024-3es.2024 (La. R.S. 47:32(A))";
const CITE_STD_DED: &str = "la-ldor.it540.2025 p.2, Line 8; la-ldor.it540i.2025 pp.1-2; la-leg.act11-2024-3es.2024 (La. R.S. 47:294(A))";
const CITE_MED_EXCESS: &str =
    "la-ldor.it540.2025 p.2, Lines 9A-9D; la-ldor.it540i.2025 p.2, Lines 9A-9D";
const CITE_EIC: &str =
    "la-ldor.it540.2025 p.2, Line 16 & p.15; la-ldor.it540i.2025 p.3, Line 16 (La. R.S. 47:297.8)";
const CITE_PAYMENTS: &str = "la-ldor.it540.2025 pp.3-4, Lines 27-39; la-ldor.it540i.2025 p.3";
const CITE_SCOPE: &str = "la-ldor.it540.2025; la-ldor.it540i.2025; la-ldor.it540b.2025";

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegimeParams {
    pub source: String,
    pub regime: String,
    pub primary_form: String,
    pub filing_due_date: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlatTaxParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ByStatusMoney {
    pub source: String,
    pub single: Money,
    pub mfj: Money,
    pub mfs: Money,
    pub hoh: Money,
    pub qss: Money,
}

impl ByStatusMoney {
    pub fn for_status(&self, status: Option<&str>) -> Money {
        match status.unwrap_or("single") {
            "mfj" => self.mfj,
            "mfs" => self.mfs,
            "hoh" => self.hoh,
            "qss" => self.qss,
            _ => self.single,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExemptionsParams {
    pub source: String,
    pub personal: Money,
    pub dependent: Money,
    pub age_65_plus: Money,
    pub blind: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetirementExemptionParams {
    pub source: String,
    pub age_65_plus_min_age: i32,
    pub age_65_plus_max_per_person: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub social_security_exempt_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub us_gov_obligations_exempt_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreditsParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub la_eic_rate: Rate,
    pub child_care_refundable_agi_cap: Money,
}

/// Verified TY2025 Louisiana tax parameters from `params/la.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub regime: RegimeParams,
    pub flat_tax: FlatTaxParams,
    pub standard_deduction: ByStatusMoney,
    pub exemptions: ExemptionsParams,
    pub medical_excess_itemized: ByStatusMoney,
    pub retirement_exemption: RetirementExemptionParams,
    pub credits: CreditsParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/la.toml"))
    }
}

fn fed_agi(ctx: &EvalContext) -> Money {
    if !ctx.get("us.f1040.l11b").is_absent() {
        ctx.get_money("us.f1040.l11b")
    } else {
        ctx.get_money("us.f1040.l11a")
    }
}

fn doc_bases(ctx: &EvalContext, pattern: &str) -> BTreeSet<String> {
    ctx.query(pattern)
        .into_iter()
        .filter_map(|(id, _)| {
            let index = id.split('.').nth(2)?;
            index.parse::<usize>().ok()?;
            Some(id.split('.').take(3).collect::<Vec<_>>().join("."))
        })
        .collect()
}

fn sum_us_treasury_interest(ctx: &EvalContext) -> Money {
    let mut total = Money::ZERO;
    for base in doc_bases(ctx, "us.1099-int.*.box3") {
        let gross = ctx.get_money(&format!("{base}.box3")).non_negative();
        let premium = ctx.get_money(&format!("{base}.box12")).non_negative();
        let net_of_premium = ctx.get_bool(&format!("{base}.is_interest_net_of_premium"));
        let elected = ctx.get_bool(&format!("{base}.is_amortization_elected"));
        let adjusted = if !premium.is_zero() && !net_of_premium && elected {
            (gross - premium).non_negative()
        } else {
            gross
        };
        let prior = ctx
            .get_money(&format!("{base}.previously_reported_interest"))
            .non_negative();
        total += (adjusted - prior).non_negative();
    }
    total
}

fn taxable_retirement_for_person(ctx: &EvalContext, person: &str) -> Money {
    let r1099_bases = doc_bases(ctx, "us.1099-r.*.**");

    let ira_node = format!("us.ira.{person}.taxable");
    let ira_absent = ctx.get(&ira_node).is_absent();
    let ira_taxable = if !ira_absent {
        ctx.get_money(&ira_node).non_negative()
    } else {
        let mut sum = Money::ZERO;
        for base in &r1099_bases {
            let owner = ctx.get_str(&format!("{base}.owner")).unwrap_or("taxpayer");
            if owner == person && ctx.get_bool(&format!("{base}.box7.ira_sep_simple")) {
                let code = ctx.get_str(&format!("{base}.box7")).unwrap_or("");
                if matches!(code, "1" | "2" | "7" | "S") {
                    sum += ctx.get_money(&format!("{base}.box2a")).non_negative();
                }
            }
        }
        sum
    };

    let mut pension_taxable = Money::ZERO;
    for base in &r1099_bases {
        let owner = ctx.get_str(&format!("{base}.owner")).unwrap_or("taxpayer");
        if owner == person && !ctx.get_bool(&format!("{base}.box7.ira_sep_simple")) {
            let code = ctx.get_str(&format!("{base}.box7")).unwrap_or("");
            if matches!(code, "1" | "2" | "7") {
                pension_taxable += ctx.get_money(&format!("{base}.box2a")).non_negative();
            }
        }
    }

    let standalone_fallback = if person == "taxpayer" && ira_absent && r1099_bases.is_empty() {
        ctx.get_money("us.f1040.l4b").non_negative() + ctx.get_money("us.f1040.l5b").non_negative()
    } else {
        Money::ZERO
    };

    ira_taxable + pension_taxable + standalone_fallback
}

fn is_age_at_least(ctx: &EvalContext, dob_id: &str, min_age: i32) -> bool {
    ctx.get_date(dob_id)
        .is_some_and(|dob| dob.age_on(TAX_YEAR, 12, 31) >= min_age)
}

fn money_node(
    graph: &mut Graph,
    id: &str,
    label: &str,
    formula: &str,
    citation: &str,
    deps: Vec<String>,
    compute: impl Fn(&EvalContext) -> Money + Send + Sync + 'static,
) -> Result<(), GraphError> {
    graph.register_derived(DerivedNodeDef::new(
        id,
        label,
        formula,
        vec![Citation::new(citation)],
        deps,
        move |ctx| Value::Money(compute(ctx)),
    ))
}

/// Louisiana TY2025 [`StateModule`] implementing Form IT-540 and Schedule E.
#[derive(Debug, Default, Clone, Copy)]
pub struct Louisiana2025;

impl StateModule for Louisiana2025 {
    fn state_code(&self) -> &str {
        "la"
    }

    fn display_name(&self) -> &str {
        "Louisiana"
    }

    fn tax_year(&self) -> u32 {
        2025
    }

    fn supported_residency_kinds(&self) -> &[ResidencyKind] {
        &[
            ResidencyKind::FullYearResident,
            ResidencyKind::PartYearResident,
            ResidencyKind::Nonresident,
        ]
    }

    fn tax_regime(&self) -> StateTaxRegime {
        StateTaxRegime::Flat
    }

    fn primary_form(&self) -> Option<&str> {
        Some("la.it540")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "la.it540",
                "Form IT-540 — Louisiana Resident Income Tax Return",
            ),
            StateFormMeta::new(
                "la.sche",
                "Schedule E (Form IT-540) — Adjustments to Income",
            ),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("la.summary.total_tax".to_string()),
            refund_or_owed_line: Some("la.summary.refund_or_owed".to_string()),
            agi_line: Some("la.summary.agi".to_string()),
        }
    }

    fn form_required(&self, form: &str, _graph: &Graph) -> Option<bool> {
        match form {
            "it540" | "la_it540" | "la.it540" => Some(true),
            _ => None,
        }
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("la.it540.l39")
            .as_money()
            .unwrap_or(Money::ZERO);
        // la-ldor.it540i.2025 pp.1, 3-4 (PDF pp.2, 4-5) & la-ldor.it540.2025 p.5
        let mailing_address = if due > Money::ZERO {
            vec![
                "Louisiana Department of Revenue".into(),
                "P.O. Box 3550".into(),
                "Baton Rouge, LA 70821-3550".into(),
            ]
        } else {
            vec![
                "Louisiana Department of Revenue".into(),
                "P.O. Box 3440".into(),
                "Baton Rouge, LA 70821-3440".into(),
            ]
        };
        let mut attachments = vec![
            "Mail all 4 pages of Form IT-540 with completed Louisiana schedules (e.g. Schedule E).".into(),
            "Attach copies of Forms W-2 and 1099 showing Louisiana tax withheld (paperclip only; do not staple).".into(),
            "Do not submit a copy of your federal return unless requested.".into(),
            "Sign and date Form IT-540 page 4 in black ink (both spouses must sign if filing jointly).".into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "Include check or money order payable to \"Louisiana Department of Revenue\" with the last 4 digits of your SSN printed on the payment.".into(),
            );
        }
        Some(StateCover {
            mailing_address,
            attachments,
        })
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        let params = Params::load();

        graph.register_batch(|g| {
            // Schedule E — Adjustments to Income
            money_node(
                g,
                "la.sche.l1",
                "Federal Adjusted Gross Income",
                "us.f1040.l11b (fallback us.f1040.l11a), rounded to whole dollars",
                CITE_SCH_E,
                vec!["us.f1040.l11b".into(), "us.f1040.l11a".into()],
                |ctx| fed_agi(ctx).round_dollars(),
            )?;

            money_node(
                g,
                "la.sche.l2a",
                "Interest & dividend income from other states (post-1980)",
                "la.sche.other_state_muni_interest (Tier 1 default $0)",
                CITE_SCH_E,
                vec!["la.sche.other_state_muni_interest".into()],
                |ctx| {
                    ctx.get_money("la.sche.other_state_muni_interest")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "la.sche.l3",
                "Schedule E Total Income",
                "max(0, la.sche.l1 + la.sche.l2a)",
                CITE_SCH_E,
                vec!["la.sche.l1".into(), "la.sche.l2a".into()],
                |ctx| {
                    (ctx.get_money("la.sche.l1") + ctx.get_money("la.sche.l2a"))
                        .non_negative()
                        .round_dollars()
                },
            )?;

            let us_gov_rate = params.retirement_exemption.us_gov_obligations_exempt_rate;
            money_node(
                g,
                "la.sche.code_01e",
                "Interest and dividends on U.S. government obligations (Code 01E)",
                "100% of U.S. Savings Bonds & Treasury obligation interest included in AGI",
                CITE_SCH_E,
                vec![
                    "us.1099-int.*.box3".into(),
                    "us.1099-int.*.box12".into(),
                    "us.1099-int.*.is_interest_net_of_premium".into(),
                    "us.1099-int.*.is_amortization_elected".into(),
                    "us.1099-int.*.previously_reported_interest".into(),
                ],
                move |ctx| {
                    sum_us_treasury_interest(ctx)
                        .mul_rate(us_gov_rate)
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "la.sche.code_02e_05e",
                "Louisiana public & federal retirement benefits (Codes 02E-05E)",
                "la.sche.exempt_public_retirement_taxpayer + la.sche.exempt_public_retirement_spouse (if MFJ)",
                CITE_SCH_E,
                vec![
                    "us.filing_status".into(),
                    "la.sche.exempt_public_retirement_taxpayer".into(),
                    "la.sche.exempt_public_retirement_spouse".into(),
                ],
                |ctx| {
                    let tp = ctx
                        .get_money("la.sche.exempt_public_retirement_taxpayer")
                        .non_negative();
                    let sp = if ctx.get_str("us.filing_status") == Some("mfj") {
                        ctx.get_money("la.sche.exempt_public_retirement_spouse")
                            .non_negative()
                    } else {
                        Money::ZERO
                    };
                    (tp + sp).round_dollars()
                },
            )?;

            let min_age = params.retirement_exemption.age_65_plus_min_age;
            let max_per_person = params.retirement_exemption.age_65_plus_max_per_person;
            money_node(
                g,
                "la.sche.code_06e",
                "Annual retirement income exemption for taxpayers 65 or older (Code 06E)",
                "Per-person age >= 65: min(max(0, taxable 1099-R IRA/pension - Codes 02E-05E), $12,000)",
                CITE_SCH_E,
                vec![
                    "us.filing_status".into(),
                    "us.taxpayer.dob".into(),
                    "us.spouse.dob".into(),
                    "us.ira.taxpayer.taxable".into(),
                    "us.ira.spouse.taxable".into(),
                    "us.f1040.l4b".into(),
                    "us.f1040.l5b".into(),
                    "us.1099-r.*.**".into(),
                    "la.sche.exempt_public_retirement_taxpayer".into(),
                    "la.sche.exempt_public_retirement_spouse".into(),
                ],
                move |ctx| {
                    let tp_exempt = if is_age_at_least(ctx, "us.taxpayer.dob", min_age) {
                        let tp_ret = taxable_retirement_for_person(ctx, "taxpayer");
                        let tp_pub = ctx
                            .get_money("la.sche.exempt_public_retirement_taxpayer")
                            .non_negative();
                        (tp_ret - tp_pub).non_negative().min(max_per_person)
                    } else {
                        Money::ZERO
                    };

                    let sp_exempt = if ctx.get_str("us.filing_status") == Some("mfj")
                        && is_age_at_least(ctx, "us.spouse.dob", min_age)
                    {
                        let sp_ret = taxable_retirement_for_person(ctx, "spouse");
                        let sp_pub = ctx
                            .get_money("la.sche.exempt_public_retirement_spouse")
                            .non_negative();
                        (sp_ret - sp_pub).non_negative().min(max_per_person)
                    } else {
                        Money::ZERO
                    };

                    (tp_exempt + sp_exempt).round_dollars()
                },
            )?;

            let ss_rate = params.retirement_exemption.social_security_exempt_rate;
            money_node(
                g,
                "la.sche.code_07e",
                "Taxable amount of Social Security (Code 07E)",
                "100% of us.f1040.l6b",
                CITE_SCH_E,
                vec!["us.f1040.l6b".into()],
                move |ctx| {
                    ctx.get_money("us.f1040.l6b")
                        .non_negative()
                        .mul_rate(ss_rate)
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "la.sche.l4h",
                "Schedule E Exempt Income Total",
                "code_01e + code_02e_05e + code_06e + code_07e",
                CITE_SCH_E,
                vec![
                    "la.sche.code_01e".into(),
                    "la.sche.code_02e_05e".into(),
                    "la.sche.code_06e".into(),
                    "la.sche.code_07e".into(),
                ],
                |ctx| {
                    (ctx.get_money("la.sche.code_01e")
                        + ctx.get_money("la.sche.code_02e_05e")
                        + ctx.get_money("la.sche.code_06e")
                        + ctx.get_money("la.sche.code_07e"))
                    .round_dollars()
                },
            )?;

            money_node(
                g,
                "la.sche.l5",
                "Louisiana Adjusted Gross Income (Schedule E)",
                "max(0, la.sche.l3 - la.sche.l4h)",
                CITE_SCH_E,
                vec!["la.sche.l3".into(), "la.sche.l4h".into()],
                |ctx| {
                    (ctx.get_money("la.sche.l3") - ctx.get_money("la.sche.l4h"))
                        .non_negative()
                        .round_dollars()
                },
            )?;

            // Form IT-540 Main Return
            money_node(
                g,
                "la.it540.l7",
                "Federal / Louisiana Adjusted Gross Income",
                "la.sche.l5 if Schedule E adjustments/exemptions non-zero; else max(0, Federal AGI)",
                CITE_IT540,
                vec![
                    "la.sche.l2a".into(),
                    "la.sche.l4h".into(),
                    "la.sche.l5".into(),
                    "us.f1040.l11b".into(),
                    "us.f1040.l11a".into(),
                ],
                |ctx| {
                    if !ctx.get_money("la.sche.l2a").is_zero()
                        || !ctx.get_money("la.sche.l4h").is_zero()
                    {
                        ctx.get_money("la.sche.l5").round_dollars()
                    } else {
                        fed_agi(ctx).non_negative().round_dollars()
                    }
                },
            )?;

            let std_ded = params.standard_deduction.clone();
            money_node(
                g,
                "la.it540.l8",
                "Louisiana Standard Deduction",
                "$12,500 (Single/MFS) or $25,000 (MFJ/HoH/QSS)",
                CITE_STD_DED,
                vec!["us.filing_status".into()],
                move |ctx| std_ded.for_status(ctx.get_str("us.filing_status")),
            )?;

            money_node(
                g,
                "la.it540.l9a",
                "Federal Itemized Deductions",
                "us.scha.l17 if us.f1040.itemizes, else $0",
                CITE_MED_EXCESS,
                vec!["us.f1040.itemizes".into(), "us.scha.l17".into()],
                |ctx| {
                    if ctx.get_bool("us.f1040.itemizes") {
                        ctx.get_money("us.scha.l17").non_negative().round_dollars()
                    } else {
                        Money::ZERO
                    }
                },
            )?;

            money_node(
                g,
                "la.it540.l9b",
                "Federal Itemized Deduction for Medical and Dental Expenses",
                "us.scha.l4 if us.f1040.itemizes, else $0",
                CITE_MED_EXCESS,
                vec!["us.f1040.itemizes".into(), "us.scha.l4".into()],
                |ctx| {
                    if ctx.get_bool("us.f1040.itemizes") {
                        ctx.get_money("us.scha.l4").non_negative().round_dollars()
                    } else {
                        Money::ZERO
                    }
                },
            )?;

            let med_std = params.medical_excess_itemized.clone();
            money_node(
                g,
                "la.it540.l9c",
                "Federal Standard Deduction (Medical Excess Base)",
                "Federal standard deduction ($15,750 Single/MFS; $31,500 MFJ/QSS; $23,625 HoH) if itemizing, else $0",
                CITE_MED_EXCESS,
                vec!["us.f1040.itemizes".into(), "us.filing_status".into()],
                move |ctx| {
                    if ctx.get_bool("us.f1040.itemizes") {
                        med_std.for_status(ctx.get_str("us.filing_status"))
                    } else {
                        Money::ZERO
                    }
                },
            )?;

            money_node(
                g,
                "la.it540.l9d",
                "Excess Federal Itemized Deductions (Medical/Dental)",
                "max(0, la.it540.l9b - la.it540.l9c) if itemizing, else $0",
                CITE_MED_EXCESS,
                vec![
                    "us.f1040.itemizes".into(),
                    "la.it540.l9b".into(),
                    "la.it540.l9c".into(),
                ],
                |ctx| {
                    if ctx.get_bool("us.f1040.itemizes") {
                        (ctx.get_money("la.it540.l9b") - ctx.get_money("la.it540.l9c"))
                            .non_negative()
                            .round_dollars()
                    } else {
                        Money::ZERO
                    }
                },
            )?;

            money_node(
                g,
                "la.it540.l10",
                "Your Louisiana Taxable Income",
                "max(0, la.it540.l7 - la.it540.l8 - la.it540.l9d)",
                CITE_IT540,
                vec![
                    "la.it540.l7".into(),
                    "la.it540.l8".into(),
                    "la.it540.l9d".into(),
                ],
                |ctx| {
                    (ctx.get_money("la.it540.l7")
                        - ctx.get_money("la.it540.l8")
                        - ctx.get_money("la.it540.l9d"))
                    .non_negative()
                    .round_dollars()
                },
            )?;

            let flat_rate = params.flat_tax.rate;
            money_node(
                g,
                "la.it540.l11",
                "Your Louisiana Income Tax",
                "eval_flat_tax(la.it540.l10, 3%).round_dollars()",
                CITE_RATE,
                vec!["la.it540.l10".into()],
                move |ctx| eval_flat_tax(ctx.get_money("la.it540.l10"), flat_rate).round_dollars(),
            )?;

            money_node(
                g,
                "la.it540.l12",
                "Nonrefundable Priority 1 Credits",
                "$0 in Tier 1 (Schedule C Priority 1 credits trigger Unsupported)",
                CITE_IT540,
                vec![],
                |_| Money::ZERO,
            )?;

            money_node(
                g,
                "la.it540.l13",
                "Tax Liability After Nonrefundable Priority 1 Credits",
                "max(0, la.it540.l11 - la.it540.l12)",
                CITE_IT540,
                vec!["la.it540.l11".into(), "la.it540.l12".into()],
                |ctx| {
                    (ctx.get_money("la.it540.l11") - ctx.get_money("la.it540.l12"))
                        .non_negative()
                        .round_dollars()
                },
            )?;

            let eic_rate = params.credits.la_eic_rate;
            money_node(
                g,
                "la.it540.l16",
                "Louisiana Earned Income Credit",
                "5% of Federal EIC (us.f1040.l27a), rounded to whole dollars",
                CITE_EIC,
                vec!["us.f1040.l27a".into()],
                move |ctx| {
                    ctx.get_money("us.f1040.l27a")
                        .non_negative()
                        .mul_rate(eic_rate)
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "la.it540.l18",
                "Total Refundable Priority 2 Credits",
                "la.it540.l16",
                CITE_EIC,
                vec!["la.it540.l16".into()],
                |ctx| ctx.get_money("la.it540.l16").round_dollars(),
            )?;

            money_node(
                g,
                "la.it540.l19",
                "Tax Liability After Refundable Priority 2 Credits",
                "max(0, la.it540.l13 - la.it540.l18)",
                CITE_IT540,
                vec!["la.it540.l13".into(), "la.it540.l18".into()],
                |ctx| {
                    (ctx.get_money("la.it540.l13") - ctx.get_money("la.it540.l18"))
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "la.it540.l20",
                "Overpayment After Refundable Priority 2 Credits",
                "max(0, la.it540.l18 - la.it540.l13)",
                CITE_IT540,
                vec!["la.it540.l13".into(), "la.it540.l18".into()],
                |ctx| {
                    (ctx.get_money("la.it540.l18") - ctx.get_money("la.it540.l13"))
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "la.it540.l21",
                "Nonrefundable Priority 3 Credits",
                "$0 in Tier 1 (Schedule J credits trigger Unsupported)",
                CITE_IT540,
                vec![],
                |_| Money::ZERO,
            )?;

            money_node(
                g,
                "la.it540.l22",
                "Adjusted Louisiana Income Tax",
                "max(0, la.it540.l19 - la.it540.l21)",
                CITE_IT540,
                vec!["la.it540.l19".into(), "la.it540.l21".into()],
                |ctx| {
                    (ctx.get_money("la.it540.l19") - ctx.get_money("la.it540.l21"))
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "la.it540.l24",
                "Total Income Tax, Consumer Use Tax, & EV Road Usage Fee",
                "la.it540.l22",
                CITE_PAYMENTS,
                vec!["la.it540.l22".into()],
                |ctx| ctx.get_money("la.it540.l22").round_dollars(),
            )?;

            money_node(
                g,
                "la.it540.l25",
                "Overpayment of Refundable Priority 2 Credits",
                "la.it540.l20",
                CITE_PAYMENTS,
                vec!["la.it540.l20".into()],
                |ctx| ctx.get_money("la.it540.l20").round_dollars(),
            )?;

            let mut l27_deps = Vec::new();
            l27_deps.extend(STATE_W2_WITHHOLDING_DEPS.iter().map(|&s| s.to_string()));
            l27_deps.extend(STATE_1099_WITHHOLDING_DEPS.iter().map(|&s| s.to_string()));
            money_node(
                g,
                "la.it540.l27",
                "Amount of Louisiana Tax Withheld for 2025",
                "Sum of W-2 Box 17 + 1099/W-2G withholding where state = \"LA\", rounded to whole dollars",
                CITE_PAYMENTS,
                l27_deps,
                |ctx| {
                    (sum_state_w2_withholding(ctx, "LA") + sum_state_1099_withholding(ctx, "LA"))
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "la.it540.l28",
                "Credit Carried Forward from 2024",
                "la.credit_forward_2024",
                CITE_PAYMENTS,
                vec!["la.credit_forward_2024".into()],
                |ctx| {
                    ctx.get_money("la.credit_forward_2024")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "la.it540.l29",
                "Estimated Payments Made for 2025",
                "la.estimated_payments",
                CITE_PAYMENTS,
                vec!["la.estimated_payments".into()],
                |ctx| {
                    ctx.get_money("la.estimated_payments")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "la.it540.l30",
                "Extension Payment",
                "la.extension_payment",
                CITE_PAYMENTS,
                vec!["la.extension_payment".into()],
                |ctx| {
                    ctx.get_money("la.extension_payment")
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "la.it540.l31",
                "Total Refundable Tax Credits and Payments",
                "l25 + l27 + l28 + l29 + l30",
                CITE_PAYMENTS,
                vec![
                    "la.it540.l25".into(),
                    "la.it540.l27".into(),
                    "la.it540.l28".into(),
                    "la.it540.l29".into(),
                    "la.it540.l30".into(),
                ],
                |ctx| {
                    (ctx.get_money("la.it540.l25")
                        + ctx.get_money("la.it540.l27")
                        + ctx.get_money("la.it540.l28")
                        + ctx.get_money("la.it540.l29")
                        + ctx.get_money("la.it540.l30"))
                    .round_dollars()
                },
            )?;

            money_node(
                g,
                "la.it540.l32",
                "Overpayment",
                "max(0, la.it540.l31 - la.it540.l24)",
                CITE_PAYMENTS,
                vec!["la.it540.l31".into(), "la.it540.l24".into()],
                |ctx| {
                    (ctx.get_money("la.it540.l31") - ctx.get_money("la.it540.l24"))
                        .non_negative()
                        .round_dollars()
                },
            )?;

            money_node(
                g,
                "la.it540.l38",
                "Amount to be Refunded",
                "la.it540.l32",
                CITE_PAYMENTS,
                vec!["la.it540.l32".into()],
                |ctx| ctx.get_money("la.it540.l32").round_dollars(),
            )?;

            money_node(
                g,
                "la.it540.l39",
                "Amount You Owe",
                "max(0, la.it540.l24 - la.it540.l31)",
                CITE_PAYMENTS,
                vec!["la.it540.l24".into(), "la.it540.l31".into()],
                |ctx| {
                    (ctx.get_money("la.it540.l24") - ctx.get_money("la.it540.l31"))
                        .non_negative()
                        .round_dollars()
                },
            )?;

            // Summary nodes
            money_node(
                g,
                "la.summary.agi",
                "Louisiana Adjusted Gross Income summary",
                "la.it540.l7",
                CITE_IT540,
                vec!["la.it540.l7".into()],
                |ctx| ctx.get_money("la.it540.l7"),
            )?;

            money_node(
                g,
                "la.summary.total_tax",
                "Louisiana Total Tax summary",
                "la.it540.l24",
                CITE_IT540,
                vec!["la.it540.l24".into()],
                |ctx| ctx.get_money("la.it540.l24"),
            )?;

            money_node(
                g,
                "la.summary.refund_or_owed",
                "Louisiana Refund (+) or Amount Owed (-)",
                "la.it540.l31 - la.it540.l24",
                CITE_PAYMENTS,
                vec!["la.it540.l31".into(), "la.it540.l24".into()],
                |ctx| ctx.get_money("la.it540.l31") - ctx.get_money("la.it540.l24"),
            )?;

            // Printed Form IT-540 header/checkbox/transfer nodes
            g.register_derived(DerivedNodeDef::new(
                "la.it540.l0.filing_status_code",
                "Filing status code (1 Single, 2 MFJ, 3 MFS, 4 HoH, 5 QSS)",
                "1..5 from us.filing_status",
                vec![Citation::new(CITE_IT540)],
                vec!["us.filing_status".into()],
                |ctx| {
                    let code = match ctx.get_str("us.filing_status") {
                        Some("mfj") => "2",
                        Some("mfs") => "3",
                        Some("hoh") => "4",
                        Some("qss") => "5",
                        _ => "1",
                    };
                    Value::Text(code.into())
                },
            ))?;
            g.register_derived(DerivedNodeDef::new(
                "la.it540.l6a.tp",
                "Taxpayer 65 or older checkbox",
                "us.taxpayer.dob age_on(2025-12-31) >= 65",
                vec![Citation::new(CITE_IT540)],
                vec!["us.taxpayer.dob".into()],
                |ctx| Value::Bool(is_age_at_least(ctx, "us.taxpayer.dob", 65)),
            ))?;
            g.register_derived(DerivedNodeDef::new(
                "la.it540.l6a.sp",
                "Spouse 65 or older checkbox",
                "mfj && us.spouse.dob age_on(2025-12-31) >= 65",
                vec![Citation::new(CITE_IT540)],
                vec!["us.filing_status".into(), "us.spouse.dob".into()],
                |ctx| {
                    Value::Bool(
                        ctx.get_str("us.filing_status") == Some("mfj")
                            && is_age_at_least(ctx, "us.spouse.dob", 65),
                    )
                },
            ))?;
            g.register_derived(DerivedNodeDef::new(
                "la.it540.l6b",
                "Number of dependents claimed on Federal Form 1040",
                "us.dependents.count",
                vec![Citation::new(CITE_IT540)],
                vec!["us.dependents.count".into()],
                |ctx| Value::Integer(ctx.get_integer("us.dependents.count").max(0)),
            ))?;
            g.register_derived(DerivedNodeDef::new(
                "la.it540.l7.sch_e",
                "From Louisiana Schedule E, attached checkbox",
                "la.sche.l2a != 0 || la.sche.l4h != 0",
                vec![Citation::new(CITE_IT540)],
                vec!["la.sche.l2a".into(), "la.sche.l4h".into()],
                |ctx| {
                    Value::Bool(
                        !ctx.get_money("la.sche.l2a").is_zero()
                            || !ctx.get_money("la.sche.l4h").is_zero(),
                    )
                },
            ))?;
            money_node(
                g,
                "la.it540.l23a",
                "Consumer Use Tax",
                "$0 in Tier 1",
                CITE_PAYMENTS,
                vec![],
                |_| Money::ZERO,
            )?;
            g.register_derived(DerivedNodeDef::new(
                "la.it540.l23a.no_use_tax",
                "Line 23A No use tax due checkbox",
                "la.use_tax == 0",
                vec![Citation::new(CITE_PAYMENTS)],
                vec!["la.use_tax".into()],
                |ctx| Value::Bool(ctx.get_money("la.use_tax").is_zero()),
            ))?;
            money_node(
                g,
                "la.it540.l23b",
                "Electric and Hybrid Vehicle Road Usage Fee",
                "$0 in Tier 1",
                CITE_PAYMENTS,
                vec![],
                |_| Money::ZERO,
            )?;
            g.register_derived(DerivedNodeDef::new(
                "la.it540.l23b.no_ev_fee",
                "Line 23B No usage fee due checkbox",
                "la.ev_road_usage_fee == 0",
                vec![Citation::new(CITE_PAYMENTS)],
                vec!["la.ev_road_usage_fee".into()],
                |ctx| Value::Bool(ctx.get_money("la.ev_road_usage_fee").is_zero()),
            ))?;
            money_node(
                g,
                "la.it540.l33",
                "Underpayment penalty",
                "$0 in Tier 1",
                CITE_PAYMENTS,
                vec![],
                |_| Money::ZERO,
            )?;
            money_node(
                g,
                "la.it540.l34",
                "Adjusted Overpayment",
                "la.it540.l32",
                CITE_PAYMENTS,
                vec!["la.it540.l32".into()],
                |ctx| ctx.get_money("la.it540.l32"),
            )?;
            money_node(
                g,
                "la.it540.l35",
                "Total Donations (Schedule D)",
                "$0 in Tier 1",
                CITE_PAYMENTS,
                vec![],
                |_| Money::ZERO,
            )?;
            money_node(
                g,
                "la.it540.l36",
                "Subtotal overpayment available for credit or refund",
                "la.it540.l34",
                CITE_PAYMENTS,
                vec!["la.it540.l34".into()],
                |ctx| ctx.get_money("la.it540.l34"),
            )?;
            money_node(
                g,
                "la.it540.l37",
                "Overpayment credited to 2026 income tax",
                "$0 in Tier 1",
                CITE_PAYMENTS,
                vec![],
                |_| Money::ZERO,
            )?;
            money_node(
                g,
                "la.it540.l47",
                "Balance Due Louisiana",
                "la.it540.l39",
                CITE_PAYMENTS,
                vec!["la.it540.l39".into()],
                |ctx| ctx.get_money("la.it540.l39"),
            )?;

            // Scope guard
            g.register_derived(DerivedNodeDef::new(
                "la.scope",
                "Louisiana Tier 1 scope boundary check",
                "Emits Unsupported for non-full-year residency, other-state credit, Child Care/School Readiness credits, use tax/EV fee, non-LA municipal interest, or la.unsupported.*",
                vec![Citation::new(CITE_SCOPE)],
                vec![
                    "la.residency".into(),
                    "la.other_state_credit_claimed".into(),
                    "la.sche.other_state_muni_interest".into(),
                    "la.child_care_claimed".into(),
                    "la.use_tax".into(),
                    "la.ev_road_usage_fee".into(),
                    "la.estimated_payments".into(),
                    "la.credit_forward_2024".into(),
                    "la.extension_payment".into(),
                    "la.sche.exempt_public_retirement_taxpayer".into(),
                    "la.sche.exempt_public_retirement_spouse".into(),
                    "la.unsupported.*".into(),
                ],
                |ctx| {
                    if let Some(res) = ctx.get_str("la.residency")
                        && !res.is_empty()
                        && res != "full_year_resident"
                    {
                        ctx.emit_unsupported(
                            format!("Louisiana residency {res:?} requires Form IT-540B and is outside Tier 1 full-year resident scope"),
                            vec!["la.residency".into()],
                            Some(CITE_SCOPE.into()),
                        );
                    }

                    if ctx.get_bool("la.other_state_credit_claimed") {
                        ctx.emit_unsupported(
                            "Louisiana credit for taxes paid to other states (Schedule C Line 1 / Form R-10606) is outside Tier 1 scope",
                            vec!["la.other_state_credit_claimed".into()],
                            Some("la-ldor.it540i.2025 p.4 (Form R-10606)".into()),
                        );
                    }

                    if !ctx.get_money("la.sche.other_state_muni_interest").is_zero() {
                        ctx.emit_unsupported(
                            "Louisiana Schedule E Line 2A out-of-state municipal bond interest addition is outside Tier 1 scope",
                            vec!["la.sche.other_state_muni_interest".into()],
                            Some(CITE_SCH_E.into()),
                        );
                    }

                    if ctx.get_bool("la.child_care_claimed") {
                        ctx.emit_unsupported(
                            "Louisiana Child Care / School Readiness credits (Lines 14-15, Schedule J) are outside Tier 1 scope",
                            vec!["la.child_care_claimed".into()],
                            Some("la-ldor.it540i.2025 p.15 (La. R.S. 47:297.4)".into()),
                        );
                    }

                    if !ctx.get_money("la.use_tax").is_zero() {
                        ctx.emit_unsupported(
                            "Louisiana Consumer Use Tax (Line 23A) is outside Tier 1 scope",
                            vec!["la.use_tax".into()],
                            Some(CITE_PAYMENTS.into()),
                        );
                    }

                    if !ctx.get_money("la.ev_road_usage_fee").is_zero() {
                        ctx.emit_unsupported(
                            "Louisiana Electric & Hybrid Vehicle Road Usage Fee (Line 23B / Form R-19000A) is outside Tier 1 scope",
                            vec!["la.ev_road_usage_fee".into()],
                            Some(CITE_PAYMENTS.into()),
                        );
                    }

                    for money_id in [
                        "la.estimated_payments",
                        "la.credit_forward_2024",
                        "la.extension_payment",
                        "la.sche.exempt_public_retirement_taxpayer",
                        "la.sche.exempt_public_retirement_spouse",
                        "la.use_tax",
                        "la.ev_road_usage_fee",
                        "la.sche.other_state_muni_interest",
                    ] {
                        if ctx.get_money(money_id).is_negative() {
                            ctx.emit_error(
                                format!("{money_id} cannot be negative"),
                                vec![money_id.into()],
                                Some(CITE_IT540.into()),
                            );
                        }
                    }

                    for (key, val) in ctx.query("la.unsupported.*") {
                        if !matches!(val, Value::Absent | Value::Bool(false)) {
                            ctx.emit_unsupported(
                                format!("{key} is outside supported Louisiana Tier 1 scope"),
                                vec![key.to_string()],
                                Some(CITE_SCOPE.into()),
                            );
                        }
                    }

                    Value::Bool(true)
                },
            ))?;

            Ok(())
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        let params = Params::load();
        register_tier1_resident_interview(
            registry,
            "la",
            "Louisiana",
            &params.regime.source,
            false,
        );

        registry.register_question(
            QuestionDef::new(
                "la.credit_forward_2024",
                QuestionKind::Money,
                "la",
                "2024 Louisiana overpayment credited forward to 2025 (Line 28)",
            )
            .with_citation(CITE_PAYMENTS),
        );

        registry.register_question(
            QuestionDef::new(
                "la.extension_payment",
                QuestionKind::Money,
                "la",
                "2025 Louisiana extension payment made with Form R-2868V (Line 30)",
            )
            .with_citation(CITE_PAYMENTS),
        );

        registry.register_question(
            QuestionDef::new(
                "la.sche.exempt_public_retirement_taxpayer",
                QuestionKind::Money,
                "la",
                "Taxpayer public/federal retirement benefits exempt under Schedule E Codes 02E-05E",
            )
            .with_citation(CITE_SCH_E),
        );

        registry.register_question(
            QuestionDef::new(
                "la.sche.exempt_public_retirement_spouse",
                QuestionKind::Money,
                "la",
                "Spouse public/federal retirement benefits exempt under Schedule E Codes 02E-05E",
            )
            .with_condition(|g| g.get_value("us.filing_status").as_str() == Some("mfj"))
            .with_citation(CITE_SCH_E),
        );

        registry.register_question(
            QuestionDef::new(
                "la.sche.other_state_muni_interest",
                QuestionKind::Money,
                "la",
                "Post-1980 interest/dividends from non-Louisiana municipal obligations (Schedule E Line 2A)",
            )
            .with_citation(CITE_SCH_E),
        );

        registry.register_question(
            QuestionDef::new(
                "la.child_care_claimed",
                QuestionKind::Bool,
                "la",
                "Claiming Louisiana Child Care or School Readiness credits (Lines 14-15, Schedule J)",
            )
            .with_citation(&params.credits.source),
        );

        registry.register_question(
            QuestionDef::new(
                "la.use_tax",
                QuestionKind::Money,
                "la",
                "Louisiana Consumer Use Tax owed (Line 23A)",
            )
            .with_citation(CITE_PAYMENTS),
        );

        registry.register_question(
            QuestionDef::new(
                "la.ev_road_usage_fee",
                QuestionKind::Money,
                "la",
                "Louisiana Electric & Hybrid Vehicle Road Usage Fee (Line 23B)",
            )
            .with_citation(CITE_PAYMENTS),
        );
    }
}

/// Builds the Louisiana TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Louisiana2025)
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::{Date, Diagnostic, Severity};
    use t4a_model::Scenario;

    fn run_fixture(toml_src: &str) -> (Scenario, Graph, Vec<Diagnostic>) {
        let scenario = Scenario::from_toml_str(toml_src).expect("valid fixture");
        let mut graph = Graph::new();
        let mut interview = InterviewRegistry::new();
        t4a_fed_2025::register(&mut graph, &mut interview).expect("fed register");
        let m = module();
        m.register_rules(&mut graph).expect("la register_rules");
        m.register_interview(&mut interview);
        scenario.populate_graph(&mut graph);

        let mut diags = graph.get_diagnostics();
        let behind_boundary = |id: &str| {
            scenario
                .meta
                .expected_unsupported
                .iter()
                .any(|e| id.starts_with(&format!("{e}.")))
        };
        let facts = scenario.to_graph_facts();
        diags.extend(
            interview.unread_fact_errors(&graph, facts.keys().filter(|id| !behind_boundary(id))),
        );
        (scenario, graph, diags)
    }

    fn assert_expected_lines(scenario: &Scenario, graph: &Graph) {
        for (line_id, expected_str) in &scenario.expected {
            let val = graph.get_value(line_id);
            let exp_trimmed = expected_str.trim();
            let matched = val.to_scenario_string().as_deref() == Some(exp_trimmed)
                || val.to_display_string().as_deref() == Some(exp_trimmed)
                || matches!(
                    (val.as_money(), exp_trimmed.parse::<Money>()),
                    (Some(a), Ok(e)) if a == e
                )
                || matches!(
                    (val.as_integer(), exp_trimmed.parse::<i64>()),
                    (Some(a), Ok(e)) if a == e
                );
            assert!(
                matched,
                "line {line_id} mismatch in {}: expected {expected_str:?}, got {val:?}",
                scenario.meta.id
            );
        }
    }

    #[test]
    fn params_load_and_reject_unknown_fields() {
        let p = Params::load();
        assert_eq!(p.regime.regime, "flat_tax");
        assert_eq!(p.regime.primary_form, "IT-540");
        assert_eq!(p.flat_tax.rate, Rate::percent("3").unwrap());
        assert_eq!(p.standard_deduction.single, Money::from_dollars(12_500));
        assert_eq!(p.standard_deduction.mfj, Money::from_dollars(25_000));
        assert_eq!(p.standard_deduction.mfs, Money::from_dollars(12_500));
        assert_eq!(p.standard_deduction.hoh, Money::from_dollars(25_000));
        assert_eq!(p.standard_deduction.qss, Money::from_dollars(25_000));
        assert_eq!(p.exemptions.personal, Money::ZERO);
        assert_eq!(p.exemptions.dependent, Money::ZERO);
        assert_eq!(
            p.retirement_exemption.age_65_plus_max_per_person,
            Money::from_dollars(12_000)
        );
        assert_eq!(p.credits.la_eic_rate, Rate::percent("5").unwrap());

        let bad = PARAMS_TOML.replace("la_eic_rate", "la_eic_ratee");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn module_metadata_and_interview() {
        let m = module();
        assert_eq!(m.state_code(), "la");
        assert_eq!(m.display_name(), "Louisiana");
        assert_eq!(m.tax_year(), 2025);
        assert_eq!(m.tax_regime(), StateTaxRegime::Flat);
        assert_eq!(m.primary_form(), Some("la.it540"));
        assert!(m.forms().iter().any(|f| f.id == "la.it540"));
        let summary = m.summary_config();
        assert_eq!(summary.agi_line.as_deref(), Some("la.summary.agi"));
        assert_eq!(
            summary.total_tax_line.as_deref(),
            Some("la.summary.total_tax")
        );
        assert_eq!(
            summary.refund_or_owed_line.as_deref(),
            Some("la.summary.refund_or_owed")
        );

        let mut interview = InterviewRegistry::new();
        m.register_interview(&mut interview);
        assert!(interview.asks("la.residency"));
        assert!(interview.asks("la.estimated_payments"));
        assert!(interview.asks("la.other_state_credit_claimed"));
    }

    #[test]
    fn fixture_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/la/la-single-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mfj_dependents() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/la/la-mfj-dependents.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_senior_ss_retirement() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/la/la-senior-ss-retirement.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_investor_cg_treasury() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/la/la-investor-cg-treasury.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_high_earner_unsupported() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/la/la-high-earner-unsupported.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(
            unsupported[0].ids,
            vec!["la.other_state_credit_claimed".to_string()]
        );
        assert!(
            !diags.iter().any(|d| d.severity == Severity::Error),
            "unexpected error diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn code_06e_avoids_double_subtraction_and_computes_excess_medical_and_eic() {
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        // Single age 65 on 2025-12-31, $25k AGI, $15k 1099-R with $5k public retirement (02E-05E)
        // Remaining 06E eligible = 15k - 5k = $10k (<= $12k cap), plus $5k 02E-05E = $15k exempt.
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(Date::new(1960, 12, 31)));
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(25_000)));
        g.set_value("us.1099-r.0.owner", Value::Text("taxpayer".into()));
        g.set_value("us.1099-r.0.box7", Value::Text("7".into()));
        g.set_value("us.1099-r.0.box7.ira_sep_simple", Value::Bool(false));
        g.set_value(
            "us.1099-r.0.box2a",
            Value::Money(Money::from_dollars(15_000)),
        );
        g.set_value(
            "la.sche.exempt_public_retirement_taxpayer",
            Value::Money(Money::from_dollars(5_000)),
        );
        // Itemizing with $20,000 medical (single federal std ded = $15,750 -> $4,250 excess)
        g.set_value("us.f1040.itemizes", Value::Bool(true));
        g.set_value("us.scha.l17", Value::Money(Money::from_dollars(30_000)));
        g.set_value("us.scha.l4", Value::Money(Money::from_dollars(20_000)));
        // Federal EIC $2,000 -> LA EIC 5% = $100
        g.set_value("us.f1040.l27a", Value::Money(Money::from_dollars(2_000)));

        assert_eq!(
            g.get_value("la.sche.code_02e_05e").as_money(),
            Some(Money::from_dollars(5_000))
        );
        assert_eq!(
            g.get_value("la.sche.code_06e").as_money(),
            Some(Money::from_dollars(10_000))
        );
        assert_eq!(
            g.get_value("la.it540.l9d").as_money(),
            Some(Money::from_dollars(4_250))
        );
        assert_eq!(
            g.get_value("la.it540.l16").as_money(),
            Some(Money::from_dollars(100))
        );
        // AGI <= $25k without child_care_claimed must not emit Unsupported
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported)
        );

        // Non-full-year residency emits Unsupported("la.residency")
        g.set_value("la.residency", Value::Enum("part_year_resident".into()));
        assert!(g.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported && d.ids.contains(&"la.residency".to_string())
        }));
    }
}
