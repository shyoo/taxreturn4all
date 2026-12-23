//! Mississippi tax year 2025 module (`ms`, Form 80-105 / Form 80-107 / Form 80-108).
//!
//! Implements Tier 1 full-year resident Mississippi individual income tax under
//! `ms-dor.f80-100.2025`, `ms-dor.f80-105.2025`, `ms-dor.f80-107.2025`,
//! `ms-dor.f80-108.2025`, and `ms-leg.hb531.2022`:
//! - TY2025 step flat rate: `0%` on the first `$10,000` of taxable income and `4.4%` over `$10,000`
//! - Mississippi bottom-up income and adjustments (`Form 80-105` Lines 38–66), including 100%
//!   exemption of Social Security, qualified retirement distributions, and U.S. obligation interest
//! - Standard deduction (`$2,300` Single/MFS, `$3,400` HOH, `$4,600` MFJ/QSS) or `Form 80-108`
//!   Part I itemized deductions (`7.5%` medical floor, `$40,000`/`$20,000` MFS SALT cap)
//! - Filing status exemptions (`$6,000` Single, `$12,000` MFJ/QSS/MFS pre-halving, `$8,000` HOH)
//!   and `$1,500` additional exemptions for dependents, age 65+, and blindness (halved for MFS)
//! - Explicit `Unsupported` boundaries for part-year/nonresident (`Form 80-205`), credit for tax
//!   paid to another state (`Form 80-160`), `ms.unsupported.*`, MS gaming withholding, and
//!   out-of-scope adjustments/credits.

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

/// The Mississippi TY2025 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/ms.toml");

const C_F80105_P1: &str = "MS Form 80-105 (2025) p.1 (ms-dor.f80-105.2025); MS Form 80-100 (2025) pp.4-7 (ms-dor.f80-100.2025)";
const C_F80105_P2: &str = "MS Form 80-105 (2025) p.2 (ms-dor.f80-105.2025); MS Form 80-100 (2025) pp.10-13 (ms-dor.f80-100.2025)";
const C_F80107: &str =
    "MS Form 80-107 (2025) (ms-dor.f80-107.2025); MS Form 80-100 (2025) p.15 (ms-dor.f80-100.2025)";
const C_F80108: &str = "MS Form 80-108 (2025) p.1 (ms-dor.f80-108.2025); MS Form 80-100 (2025) pp.15-16 (ms-dor.f80-100.2025)";

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlatTaxParams {
    pub source: String,
    pub over: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandardDeductionParams {
    pub source: String,
    pub single: Money,
    pub mfj: Money,
    pub mfs: Money,
    pub hoh: Money,
    pub qss: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExemptionsParams {
    pub source: String,
    pub single: Money,
    pub mfj: Money,
    pub mfs: Money,
    pub hoh: Money,
    pub qss: Money,
    pub dependent: Money,
    pub age_65_or_older: Money,
    pub blind: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemizedDeductionsParams {
    pub source: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub medical_agi_floor_rate: Rate,
    pub salt_cap: Money,
    pub salt_cap_mfs: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdjustmentsParams {
    pub source: String,
    pub national_guard_reserve_exclusion_max: Money,
    pub macs_max_single: Money,
    pub macs_max_mfj: Money,
    pub organ_donation_expense_max: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub social_security_exempt_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub qualified_retirement_exempt_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FilingThresholdsParams {
    pub source: String,
    pub single: Money,
    pub mfj: Money,
    pub per_dependent: Money,
}

/// Verified TY2025 Mississippi tax parameters from `params/ms.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub flat_tax: FlatTaxParams,
    pub standard_deduction: StandardDeductionParams,
    pub exemptions: ExemptionsParams,
    pub itemized_deductions: ItemizedDeductionsParams,
    pub adjustments: AdjustmentsParams,
    pub filing_thresholds: FilingThresholdsParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/ms.toml"))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FilingStatus {
    Single,
    Mfj,
    Mfs,
    Hoh,
    Qss,
}

fn filing_status(ctx: &EvalContext) -> FilingStatus {
    match ctx.get_str("us.filing_status") {
        Some("mfj") => FilingStatus::Mfj,
        Some("mfs") => FilingStatus::Mfs,
        Some("hoh") => FilingStatus::Hoh,
        Some("qss") => FilingStatus::Qss,
        _ => FilingStatus::Single,
    }
}

fn fed_agi(ctx: &EvalContext) -> Money {
    if !ctx.get("us.f1040.l11b").is_absent() {
        ctx.get_money("us.f1040.l11b")
    } else {
        ctx.get_money("us.f1040.l11a")
    }
}

fn doc_bases(ctx: &EvalContext, kind: &str) -> BTreeSet<String> {
    ctx.query(&format!("us.{kind}.*.**"))
        .into_iter()
        .filter_map(|(id, _)| {
            let index = id.split('.').nth(2)?;
            index.parse::<usize>().ok()?;
            Some(id.split('.').take(3).collect::<Vec<_>>().join("."))
        })
        .collect()
}

fn ms_w2g_withholding(ctx: &EvalContext) -> Money {
    let mut total = Money::ZERO;
    for (id, val) in ctx.query("us.w2g.*.box15") {
        let Some(prefix) = id.strip_suffix(".box15") else {
            continue;
        };
        let state_id = format!("{prefix}.box13");
        if ctx
            .get_str(&state_id)
            .is_some_and(|st| st.trim().eq_ignore_ascii_case("MS"))
        {
            total += val.as_money().unwrap_or(Money::ZERO);
        }
    }
    total
}

fn is_triggered_unsupported(val: &Value) -> bool {
    !matches!(val, Value::Absent | Value::Bool(false))
}

/// Mississippi TY2025 [`StateModule`] (`Form 80-105`).
#[derive(Debug, Clone, Default)]
pub struct Mississippi2025;

impl StateModule for Mississippi2025 {
    fn state_code(&self) -> &str {
        "ms"
    }

    fn display_name(&self) -> &str {
        "Mississippi"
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
        Some("ms.f80105")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "ms.f80105",
                "Form 80-105 — Mississippi Resident Individual Income Tax Return",
            ),
            StateFormMeta::new(
                "ms.f80107",
                "Form 80-107 — Income / Withholding Tax Schedule",
            ),
            StateFormMeta::new("ms.f80108", "Form 80-108 — Adjustments and Contributions"),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("ms.summary.total_tax".to_string()),
            refund_or_owed_line: Some("ms.summary.refund_or_owed".to_string()),
            agi_line: Some("ms.summary.agi".to_string()),
        }
    }

    fn form_required(&self, form: &str, _graph: &Graph) -> Option<bool> {
        match form {
            "f80105" | "ms.f80105" => Some(true),
            _ => None,
        }
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let refund = graph
            .get_value("ms.f80105.l34")
            .as_money()
            .unwrap_or(Money::ZERO);
        let due = graph
            .get_value("ms.f80105.l35")
            .as_money()
            .unwrap_or(Money::ZERO);
        // ms-dor.f80-100.2025 pp.4, 25 ("WHEN AND WHERE SHOULD I FILE?") & ms-dor.f80-105.2025 p.3
        let mailing_address = if refund > Money::ZERO {
            vec![
                "Mississippi Department of Revenue".into(),
                "P.O. Box 23058".into(),
                "Jackson, MS 39225-3058".into(),
            ]
        } else {
            vec![
                "Mississippi Department of Revenue".into(),
                "P.O. Box 23050".into(),
                "Jackson, MS 39225-3050".into(),
            ]
        };
        // ms-dor.f80-100.2025 pp.3 ("REMINDERS"), 10 & ms-dor.f80-105.2025 p.3 ("Duplex and Photocopies NOT Acceptable")
        let mut attachments = vec![
            "Attach a copy of your federal return behind Form 80-105.".into(),
            "Staple Forms W-2, 1099 (do not include W-2G gaming forms), Form 80-107, and Form 80-108 (if applicable) to the back of the return; avoid stapling in the barcode area.".into(),
            "Print single-sided only (duplex and photocopies are not accepted); sign and date Form 80-105 page 3 in ink (both spouses if filing jointly).".into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "If paying by check or money order, make payable to Department of Revenue and enclose Form 80-106 payment voucher with your payment.".into(),
            );
        }
        Some(StateCover {
            mailing_address,
            attachments,
        })
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        let p = Params::load();

        graph.register_batch(|g| {
            // Page 2 Income Lines 38a-49a
            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l38a",
                "Wages, salaries, tips, etc.",
                "Federal Form 1040 line 1z total wages and earned compensation",
                vec![Citation::new(C_F80105_P2)],
                vec!["us.f1040.l1z".into()],
                |ctx| Value::Money(ctx.get_money("us.f1040.l1z").round_dollars()),
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l39a",
                "Business income (loss)",
                "Federal Schedule 1 line 3 business income or loss",
                vec![Citation::new(C_F80105_P2)],
                vec!["us.sch1.l3".into()],
                |ctx| Value::Money(ctx.get_money("us.sch1.l3").round_dollars()),
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l40a",
                "Capital gain (loss)",
                "Federal Form 1040 line 7a capital gain or loss (with $3,000/$1,500 loss limit)",
                vec![Citation::new(C_F80105_P2)],
                vec!["us.f1040.l7a".into()],
                |ctx| Value::Money(ctx.get_money("us.f1040.l7a").round_dollars()),
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l41a",
                "Rent, royalties, partnerships, S corps, trusts",
                "Federal Schedule 1 line 5 rental and passthrough income",
                vec![Citation::new(C_F80105_P2)],
                vec!["us.sch1.l5".into()],
                |ctx| Value::Money(ctx.get_money("us.sch1.l5").round_dollars()),
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l42a",
                "Farm income (loss)",
                "Federal Schedule 1 line 6 farm income or loss",
                vec![Citation::new(C_F80105_P2)],
                vec!["us.sch1.l6".into()],
                |ctx| Value::Money(ctx.get_money("us.sch1.l6").round_dollars()),
            ))?;

            // Form 80-108 Part II Interest & Dividends
            g.register_derived(DerivedNodeDef::new(
                "ms.f80108.b.l1",
                "Interest income from all sources",
                "Federal taxable interest plus non-Mississippi municipal bond interest",
                vec![Citation::new(C_F80108)],
                vec!["us.f1040.l2b".into(), "ms.muni_interest_non_ms".into()],
                |ctx| {
                    let total =
                        ctx.get_money("us.f1040.l2b") + ctx.get_money("ms.muni_interest_non_ms");
                    Value::Money(total.non_negative().round_dollars())
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80108.b.l2",
                "Mississippi nontaxable interest",
                "U.S. Government obligations interest (1099-INT box 3)",
                vec![Citation::new(C_F80108)],
                vec!["us.1099-int.*.box3".into()],
                |ctx| Value::Money(ctx.sum_money("us.1099-int.*.box3").round_dollars()),
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l43a",
                "Interest income",
                "Form 80-108 Part II Line 1 minus Line 2",
                vec![Citation::new(C_F80105_P2), Citation::new(C_F80108)],
                vec!["ms.f80108.b.l1".into(), "ms.f80108.b.l2".into()],
                |ctx| {
                    let taxable =
                        ctx.get_money("ms.f80108.b.l1") - ctx.get_money("ms.f80108.b.l2");
                    Value::Money(taxable.non_negative().round_dollars())
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l44a",
                "Dividend income",
                "Federal ordinary dividends minus U.S. obligation exempt dividends",
                vec![Citation::new(C_F80105_P2), Citation::new(C_F80108)],
                vec!["us.f1040.l3b".into(), "ms.nontaxable_dividends".into()],
                |ctx| {
                    let taxable =
                        ctx.get_money("us.f1040.l3b") - ctx.get_money("ms.nontaxable_dividends");
                    Value::Money(taxable.non_negative().round_dollars())
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l45a",
                "Alimony received",
                "Federal Schedule 1 line 2a alimony received",
                vec![Citation::new(C_F80105_P2)],
                vec!["us.sch1.l2a".into()],
                |ctx| Value::Money(ctx.get_money("us.sch1.l2a").round_dollars()),
            ))?;

            // Line 46a: Taxable pensions & annuities (100% exempt for qualified retirement & SS)
            let exempt_ret_rate = p.adjustments.qualified_retirement_exempt_rate;
            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l46a",
                "Taxable pensions and annuities",
                "Early/excess 1099-R distributions (codes 1, 2, 8, P); $0 for qualified retirement (code 7/3/4) and Social Security",
                vec![Citation::new(C_F80105_P2), Citation::new(&p.adjustments.source)],
                vec!["us.1099-r.*.**".into()],
                move |ctx| {
                    let mut taxable = Money::ZERO;
                    for base in doc_bases(ctx, "1099-r") {
                        let code = ctx
                            .get_str(&format!("{base}.box7"))
                            .unwrap_or("")
                            .trim()
                            .to_ascii_uppercase();
                        // Qualified retirement (7), disability/death (3, 4), rollovers (G, H) are 100% exempt.
                        if matches!(code.as_str(), "1" | "2" | "8" | "P") {
                            let amt = if !ctx.get(&format!("{base}.box2a")).is_absent() {
                                ctx.get_money(&format!("{base}.box2a"))
                            } else {
                                ctx.get_money(&format!("{base}.box1"))
                            };
                            taxable += amt.non_negative();
                        } else if !matches!(code.as_str(), "" | "3" | "4" | "7" | "G" | "H") {
                            // Apply configured qualified-retirement exemption rate for any other code
                            let amt = ctx.get_money(&format!("{base}.box2a")).non_negative();
                            let exempt = amt.mul_rate(exempt_ret_rate);
                            taxable += (amt - exempt).non_negative();
                        }
                    }
                    Value::Money(taxable.round_dollars())
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l47a",
                "Unemployment compensation",
                "Federal Schedule 1 line 7 unemployment compensation",
                vec![Citation::new(C_F80105_P2)],
                vec!["us.sch1.l7".into()],
                |ctx| Value::Money(ctx.get_money("us.sch1.l7").round_dollars()),
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l48a",
                "Other income (loss)",
                "Other federal taxable income (Schedule 1 lines 4 and 9) excluding MS casino gambling winnings",
                vec![Citation::new(C_F80105_P2)],
                vec![
                    "us.sch1.l4".into(),
                    "us.sch1.l9".into(),
                    "ms.casino_gambling_winnings".into(),
                ],
                |ctx| {
                    let other = ctx.get_money("us.sch1.l4")
                        + ctx.get_money("us.sch1.l9")
                        - ctx.get_money("ms.casino_gambling_winnings");
                    Value::Money(other.round_dollars())
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l49a",
                "Total income",
                "Sum of Form 80-105 lines 38a through 48a",
                vec![Citation::new(C_F80105_P2)],
                vec![
                    "ms.f80105.l38a".into(),
                    "ms.f80105.l39a".into(),
                    "ms.f80105.l40a".into(),
                    "ms.f80105.l41a".into(),
                    "ms.f80105.l42a".into(),
                    "ms.f80105.l43a".into(),
                    "ms.f80105.l44a".into(),
                    "ms.f80105.l45a".into(),
                    "ms.f80105.l46a".into(),
                    "ms.f80105.l47a".into(),
                    "ms.f80105.l48a".into(),
                ],
                |ctx| {
                    let sum = ctx.get_money("ms.f80105.l38a")
                        + ctx.get_money("ms.f80105.l39a")
                        + ctx.get_money("ms.f80105.l40a")
                        + ctx.get_money("ms.f80105.l41a")
                        + ctx.get_money("ms.f80105.l42a")
                        + ctx.get_money("ms.f80105.l43a")
                        + ctx.get_money("ms.f80105.l44a")
                        + ctx.get_money("ms.f80105.l45a")
                        + ctx.get_money("ms.f80105.l46a")
                        + ctx.get_money("ms.f80105.l47a")
                        + ctx.get_money("ms.f80105.l48a");
                    Value::Money(sum.round_dollars())
                },
            ))?;

            // Adjustments (Line 65a)
            let ng_max = p.adjustments.national_guard_reserve_exclusion_max;
            let organ_max = p.adjustments.organ_donation_expense_max;
            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l65a",
                "Total adjustments to income",
                "Allowable federal and Mississippi above-the-line adjustments (Form 80-105 lines 50-64)",
                vec![Citation::new(C_F80105_P2), Citation::new(&p.adjustments.source)],
                vec![
                    "us.sch1.l13".into(),
                    "us.sch1.l14".into(),
                    "us.sch1.l15".into(),
                    "us.sch1.l16".into(),
                    "us.sch1.l17".into(),
                    "us.sch1.l18".into(),
                    "us.sch1.l19a".into(),
                    "us.sch1.l20".into(),
                    "us.sch1.l23".into(),
                    "ms.national_guard_reserve_exclusion".into(),
                    "ms.organ_donation_expense".into(),
                ],
                move |ctx| {
                    let fed_adj = ctx.get_money("us.sch1.l13")
                        + ctx.get_money("us.sch1.l14")
                        + ctx.get_money("us.sch1.l15")
                        + ctx.get_money("us.sch1.l16")
                        + ctx.get_money("us.sch1.l17")
                        + ctx.get_money("us.sch1.l18")
                        + ctx.get_money("us.sch1.l19a")
                        + ctx.get_money("us.sch1.l20")
                        + ctx.get_money("us.sch1.l23");
                    let ng = ctx
                        .get_money("ms.national_guard_reserve_exclusion")
                        .non_negative()
                        .min(ng_max);
                    let organ = ctx
                        .get_money("ms.organ_donation_expense")
                        .non_negative()
                        .min(organ_max);
                    Value::Money((fed_adj + ng + organ).non_negative().round_dollars())
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l66",
                "Mississippi adjusted gross income",
                "Form 80-105 line 49a minus line 65a",
                vec![Citation::new(C_F80105_P2)],
                vec!["ms.f80105.l49a".into(), "ms.f80105.l65a".into()],
                |ctx| {
                    let agi = ctx.get_money("ms.f80105.l49a") - ctx.get_money("ms.f80105.l65a");
                    Value::Money(agi.round_dollars())
                },
            ))?;

            // Page 1 Exemptions & Deductions
            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l7",
                "Total number of dependents",
                "Qualifying dependents claimed (matches federal return)",
                vec![Citation::new(C_F80105_P1)],
                vec!["us.dependents.count".into()],
                |ctx| Value::Integer(ctx.get_integer("us.dependents.count").max(0)),
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l9",
                "Total dependents plus age 65+ and blind boxes",
                "Dependents plus taxpayer (and MFJ/QSS spouse) age 65+ and blindness boxes",
                vec![Citation::new(C_F80105_P1)],
                vec![
                    "ms.f80105.l7".into(),
                    "us.filing_status".into(),
                    "us.std_ded.taxpayer_65_or_older".into(),
                    "us.std_ded.spouse_65_or_older".into(),
                    "us.taxpayer.is_blind".into(),
                    "us.spouse.is_blind".into(),
                ],
                |ctx| {
                    let fs = filing_status(ctx);
                    let mut count = ctx.get_integer("ms.f80105.l7").max(0);
                    count += i64::from(ctx.get_bool("us.std_ded.taxpayer_65_or_older"));
                    count += i64::from(ctx.get_bool("us.taxpayer.is_blind"));
                    if matches!(fs, FilingStatus::Mfj | FilingStatus::Qss) {
                        count += i64::from(ctx.get_bool("us.std_ded.spouse_65_or_older"));
                        count += i64::from(ctx.get_bool("us.spouse.is_blind"));
                    }
                    Value::Integer(count)
                },
            ))?;

            let dep_ex = p.exemptions.dependent;
            let age_ex = p.exemptions.age_65_or_older;
            let blind_ex = p.exemptions.blind;
            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l10",
                "Additional exemption amount",
                "Line 9 count multiplied by $1,500 per dependent / age 65+ / blind condition",
                vec![Citation::new(&p.exemptions.source)],
                vec![
                    "ms.f80105.l7".into(),
                    "us.filing_status".into(),
                    "us.std_ded.taxpayer_65_or_older".into(),
                    "us.std_ded.spouse_65_or_older".into(),
                    "us.taxpayer.is_blind".into(),
                    "us.spouse.is_blind".into(),
                ],
                move |ctx| {
                    let fs = filing_status(ctx);
                    let deps = ctx.get_integer("ms.f80105.l7").max(0);
                    let mut aged = i64::from(ctx.get_bool("us.std_ded.taxpayer_65_or_older"));
                    let mut blind = i64::from(ctx.get_bool("us.taxpayer.is_blind"));
                    if matches!(fs, FilingStatus::Mfj | FilingStatus::Qss) {
                        aged += i64::from(ctx.get_bool("us.std_ded.spouse_65_or_older"));
                        blind += i64::from(ctx.get_bool("us.spouse.is_blind"));
                    }
                    let total = Money::from_cents(
                        deps * dep_ex.cents() + aged * age_ex.cents() + blind * blind_ex.cents(),
                    );
                    Value::Money(total)
                },
            ))?;

            let ex_params = p.exemptions.clone();
            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l11",
                "Filing status exemption",
                "Mississippi filing status exemption ($6,000 Single, $12,000 MFJ/QSS/MFS pre-halving, $8,000 HOH)",
                vec![Citation::new(&p.exemptions.source)],
                vec!["us.filing_status".into()],
                move |ctx| {
                    let amt = match filing_status(ctx) {
                        FilingStatus::Single => ex_params.single,
                        FilingStatus::Mfj => ex_params.mfj,
                        FilingStatus::Qss => ex_params.qss,
                        FilingStatus::Hoh => ex_params.hoh,
                        // Form 80-105 prints $12,000 on Line 11 for MFS and halves Line 12 on Line 15.
                        FilingStatus::Mfs => Money::from_cents(ex_params.mfs.cents() * 2),
                    };
                    Value::Money(amt)
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l12",
                "Total exemptions",
                "Line 10 plus Line 11",
                vec![Citation::new(C_F80105_P1)],
                vec!["ms.f80105.l10".into(), "ms.f80105.l11".into()],
                |ctx| {
                    Value::Money(ctx.get_money("ms.f80105.l10") + ctx.get_money("ms.f80105.l11"))
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l13a",
                "Mississippi adjusted gross income",
                "Page 2 Line 66 carried forward",
                vec![Citation::new(C_F80105_P1)],
                vec!["ms.f80105.l66".into()],
                |ctx| Value::Money(ctx.get_money("ms.f80105.l66")),
            ))?;

            // Form 80-108 Part I Itemized Deductions
            let item_params = p.itemized_deductions.clone();
            g.register_derived(DerivedNodeDef::new(
                "ms.f80108.a.total",
                "Mississippi itemized deductions",
                "Form 80-108 Part I itemized deductions (7.5% FAGI medical floor, $40k/$20k SALT cap excluding state income and gaming tax)",
                vec![Citation::new(&p.itemized_deductions.source)],
                vec![
                    "us.filing_status".into(),
                    "us.f1040.l11b".into(),
                    "us.f1040.l11a".into(),
                    "ms.itemized.medical_expenses".into(),
                    "ms.itemized.taxes".into(),
                    "ms.itemized.interest".into(),
                    "ms.itemized.charity".into(),
                    "ms.itemized.casualty_theft".into(),
                    "ms.itemized.misc".into(),
                ],
                move |ctx| {
                    let fs = filing_status(ctx);
                    let fagi = fed_agi(ctx).non_negative();
                    let med_floor = fagi.mul_rate(item_params.medical_agi_floor_rate);
                    let medical = (ctx.get_money("ms.itemized.medical_expenses").non_negative()
                        - med_floor)
                        .non_negative();
                    let salt_cap = if fs == FilingStatus::Mfs {
                        item_params.salt_cap_mfs
                    } else {
                        item_params.salt_cap
                    };
                    let taxes = ctx
                        .get_money("ms.itemized.taxes")
                        .non_negative()
                        .min(salt_cap);
                    let interest = ctx.get_money("ms.itemized.interest").non_negative();
                    let charity = ctx.get_money("ms.itemized.charity").non_negative();
                    let casualty = ctx.get_money("ms.itemized.casualty_theft").non_negative();
                    let misc = ctx.get_money("ms.itemized.misc").non_negative();
                    Value::Money(
                        (medical + taxes + interest + charity + casualty + misc).round_dollars(),
                    )
                },
            ))?;

            let std_params = p.standard_deduction.clone();
            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l14a",
                "Standard or itemized deductions",
                "Larger of MS standard deduction or Form 80-108 itemized deductions (must itemize if MFS spouse itemizes)",
                vec![Citation::new(&p.standard_deduction.source)],
                vec![
                    "us.filing_status".into(),
                    "us.spouse.itemizes_separate".into(),
                    "ms.mfs_spouse_itemizes".into(),
                    "ms.f80108.a.total".into(),
                ],
                move |ctx| {
                    let fs = filing_status(ctx);
                    let itemized = ctx.get_money("ms.f80108.a.total");
                    if fs == FilingStatus::Mfs
                        && (ctx.get_bool("ms.mfs_spouse_itemizes")
                            || ctx.get_bool("us.spouse.itemizes_separate"))
                    {
                        return Value::Money(itemized);
                    }
                    let std_ded = match fs {
                        FilingStatus::Single => std_params.single,
                        FilingStatus::Mfj => std_params.mfj,
                        FilingStatus::Mfs => std_params.mfs,
                        FilingStatus::Hoh => std_params.hoh,
                        FilingStatus::Qss => std_params.qss,
                    };
                    Value::Money(std_ded.max(itemized))
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l15a",
                "Exemptions",
                "Total exemptions (Line 12, or half of Line 12 for Married Filing Separately)",
                vec![Citation::new(C_F80105_P1)],
                vec!["us.filing_status".into(), "ms.f80105.l12".into()],
                |ctx| {
                    let l12 = ctx.get_money("ms.f80105.l12");
                    let amt = if filing_status(ctx) == FilingStatus::Mfs {
                        Money::from_cents(l12.cents() / 2).round_dollars()
                    } else {
                        l12
                    };
                    Value::Money(amt)
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l16a",
                "Mississippi taxable income",
                "Line 13a minus Line 14a minus Line 15a, floored at $0",
                vec![Citation::new(C_F80105_P1)],
                vec![
                    "ms.f80105.l13a".into(),
                    "ms.f80105.l14a".into(),
                    "ms.f80105.l15a".into(),
                ],
                |ctx| {
                    let taxable = ctx.get_money("ms.f80105.l13a")
                        - ctx.get_money("ms.f80105.l14a")
                        - ctx.get_money("ms.f80105.l15a");
                    Value::Money(taxable.non_negative().round_dollars())
                },
            ))?;

            let flat_over = p.flat_tax.over;
            let flat_rate = p.flat_tax.rate;
            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l17",
                "Income tax due",
                "0% on first $10,000 of taxable income, 4.4% on amount over $10,000, rounded to nearest dollar",
                vec![Citation::new(&p.flat_tax.source)],
                vec!["ms.f80105.l16a".into()],
                move |ctx| {
                    let taxable = ctx.get_money("ms.f80105.l16a");
                    let excess = (taxable - flat_over).non_negative();
                    Value::Money(eval_flat_tax(excess, flat_rate).round_dollars())
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l18",
                "Credit for income tax paid to another state",
                "Form 80-160 credit ($0 in Tier 1; claiming triggers Unsupported)",
                vec![Citation::new(C_F80105_P1)],
                vec![],
                |_ctx| Value::Money(Money::ZERO),
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l19",
                "Other credits",
                "Form 80-401 tax credits ($0 in Tier 1)",
                vec![Citation::new(C_F80105_P1)],
                vec![],
                |_ctx| Value::Money(Money::ZERO),
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l20",
                "Net income tax due",
                "Line 17 minus Line 18 minus Line 19, floored at $0",
                vec![Citation::new(C_F80105_P1)],
                vec![
                    "ms.f80105.l17".into(),
                    "ms.f80105.l18".into(),
                    "ms.f80105.l19".into(),
                ],
                |ctx| {
                    let net = ctx.get_money("ms.f80105.l17")
                        - ctx.get_money("ms.f80105.l18")
                        - ctx.get_money("ms.f80105.l19");
                    Value::Money(net.non_negative())
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l21",
                "Consumer use tax",
                "Mississippi consumer use tax (defaults to $0)",
                vec![Citation::new(C_F80105_P1)],
                vec!["ms.use_tax".into()],
                |ctx| Value::Money(ctx.get_money("ms.use_tax").non_negative().round_dollars()),
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l22",
                "Catastrophe savings tax",
                "Catastrophe savings distribution penalty tax ($0 in Tier 1)",
                vec![Citation::new(C_F80105_P1)],
                vec![],
                |_ctx| Value::Money(Money::ZERO),
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l23",
                "Total Mississippi income tax due",
                "Line 20 plus Line 21 plus Line 22",
                vec![Citation::new(C_F80105_P1)],
                vec![
                    "ms.f80105.l20".into(),
                    "ms.f80105.l21".into(),
                    "ms.f80105.l22".into(),
                ],
                |ctx| {
                    Value::Money(
                        ctx.get_money("ms.f80105.l20")
                            + ctx.get_money("ms.f80105.l21")
                            + ctx.get_money("ms.f80105.l22"),
                    )
                },
            ))?;

            let mut wh_deps: Vec<String> = Vec::new();
            wh_deps.extend(STATE_W2_WITHHOLDING_DEPS.iter().map(|&s| s.to_string()));
            wh_deps.extend(STATE_1099_WITHHOLDING_DEPS.iter().map(|&s| s.to_string()));
            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l24",
                "Mississippi income tax withheld",
                "Sum of MS-tagged W-2 and 1099 income tax withholding (excluding non-refundable MS casino W-2G tax)",
                vec![Citation::new(C_F80107), Citation::new(C_F80105_P1)],
                wh_deps,
                |ctx| {
                    let raw = sum_state_w2_withholding(ctx, "MS")
                        + sum_state_1099_withholding(ctx, "MS")
                        - ms_w2g_withholding(ctx);
                    Value::Money(raw.non_negative().round_dollars())
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l25",
                "Estimated tax payments and credits",
                "Mississippi estimated tax payments, extension payments, and prior-year credit",
                vec![Citation::new(C_F80105_P1)],
                vec!["ms.estimated_payments".into()],
                |ctx| {
                    Value::Money(
                        ctx.get_money("ms.estimated_payments")
                            .non_negative()
                            .round_dollars(),
                    )
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l28",
                "Total payments",
                "Line 24 withholding plus Line 25 estimated payments",
                vec![Citation::new(C_F80105_P1)],
                vec!["ms.f80105.l24".into(), "ms.f80105.l25".into()],
                |ctx| {
                    Value::Money(ctx.get_money("ms.f80105.l24") + ctx.get_money("ms.f80105.l25"))
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l29",
                "Overpayment",
                "max(0, Line 28 - Line 23)",
                vec![Citation::new(C_F80105_P1)],
                vec!["ms.f80105.l28".into(), "ms.f80105.l23".into()],
                |ctx| {
                    Value::Money(
                        (ctx.get_money("ms.f80105.l28") - ctx.get_money("ms.f80105.l23"))
                            .non_negative(),
                    )
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l34",
                "Overpayment refund",
                "Line 29 overpayment to be refunded",
                vec![Citation::new(C_F80105_P1)],
                vec!["ms.f80105.l29".into()],
                |ctx| Value::Money(ctx.get_money("ms.f80105.l29")),
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l35",
                "Balance due",
                "max(0, Line 23 - Line 28)",
                vec![Citation::new(C_F80105_P1)],
                vec!["ms.f80105.l23".into(), "ms.f80105.l28".into()],
                |ctx| {
                    Value::Money(
                        (ctx.get_money("ms.f80105.l23") - ctx.get_money("ms.f80105.l28"))
                            .non_negative(),
                    )
                },
            ))?;

            // Page 1 Filing Status & Line 8 Checkboxes
            for (suffix, status, label) in [
                ("mfj", FilingStatus::Mfj, "Married - Combined or Joint Return"),
                ("qss", FilingStatus::Qss, "Married - Spouse Died in Tax Year"),
                ("mfs", FilingStatus::Mfs, "Married - Filing Separate Returns"),
                ("hoh", FilingStatus::Hoh, "Head of Family"),
                ("single", FilingStatus::Single, "Single"),
            ] {
                g.register_derived(DerivedNodeDef::new(
                    format!("ms.f80105.l0.filing.{suffix}"),
                    format!("Form 80-105 filing status checkbox: {label}"),
                    "Matches federal filing status per Form 80-100 pp.5-6",
                    vec![Citation::new(C_F80105_P1)],
                    vec!["us.filing_status".into()],
                    move |ctx| Value::Bool(filing_status(ctx) == status),
                ))?;
            }

            for (suffix, dep, spouse_box, label) in [
                ("taxpayer_65", "us.std_ded.taxpayer_65_or_older", false, "Taxpayer Age 65 or Over"),
                ("taxpayer_blind", "us.taxpayer.is_blind", false, "Taxpayer Blind"),
                ("spouse_65", "us.std_ded.spouse_65_or_older", true, "Spouse Age 65 or Over"),
                ("spouse_blind", "us.spouse.is_blind", true, "Spouse Blind"),
            ] {
                g.register_derived(DerivedNodeDef::new(
                    format!("ms.f80105.l8.{suffix}"),
                    format!("Form 80-105 Line 8 checkbox: {label}"),
                    "Checked when taxpayer (or MFJ/QSS spouse) is 65+ or blind",
                    vec![Citation::new(C_F80105_P1)],
                    vec!["us.filing_status".into(), dep.into()],
                    move |ctx| {
                        let eligible =
                            !spouse_box || matches!(filing_status(ctx), FilingStatus::Mfj | FilingStatus::Qss);
                        Value::Bool(eligible && ctx.get_bool(dep))
                    },
                ))?;
            }

            // Summary nodes
            g.register_derived(DerivedNodeDef::new(
                "ms.summary.agi",
                "Mississippi AGI",
                "Form 80-105 Line 66 Mississippi adjusted gross income",
                vec![Citation::new(C_F80105_P2)],
                vec!["ms.f80105.l66".into()],
                |ctx| Value::Money(ctx.get_money("ms.f80105.l66")),
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.summary.total_tax",
                "Mississippi total tax",
                "Form 80-105 Line 23 total Mississippi tax due",
                vec![Citation::new(C_F80105_P1)],
                vec!["ms.f80105.l23".into()],
                |ctx| Value::Money(ctx.get_money("ms.f80105.l23")),
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.summary.refund_or_owed",
                "Mississippi refund or amount owed",
                "Line 28 total payments minus Line 23 total tax",
                vec![Citation::new(C_F80105_P1)],
                vec!["ms.f80105.l28".into(), "ms.f80105.l23".into()],
                |ctx| {
                    Value::Money(ctx.get_money("ms.f80105.l28") - ctx.get_money("ms.f80105.l23"))
                },
            ))?;

            // Scope guard
            g.register_derived(DerivedNodeDef::new(
                "ms.scope",
                "Mississippi Tier 1 scope guard",
                "Enforces full-year resident scope and emits Unsupported diagnostics for out-of-scope schedules, credits, and flags",
                vec![Citation::new(C_F80105_P1)],
                vec![
                    "ms.residency".into(),
                    "ms.other_state_credit_claimed".into(),
                    "ms.unsupported.*".into(),
                    "ms.combined_split_claimed".into(),
                    "ms.macs_contribution".into(),
                    "ms.mpact_contribution".into(),
                    "ms.catastrophe_savings".into(),
                    "ms.first_time_home_buyer".into(),
                    "ms.able_contribution".into(),
                    "ms.form_80401_credits".into(),
                    "us.w2g.*.box13".into(),
                    "us.w2g.*.box15".into(),
                ],
                |ctx| {
                    let mut in_scope = true;

                    if let Some(res) = ctx.get_str("ms.residency")
                        && res != "full_year_resident"
                    {
                        ctx.emit_unsupported(
                            format!("Mississippi residency status {res:?} requires Form 80-205, which is outside Tier 1 full-year resident scope"),
                            vec!["ms.residency".into()],
                            Some(C_F80105_P1.into()),
                        );
                        in_scope = false;
                    }

                    if ctx.get_bool("ms.other_state_credit_claimed") {
                        ctx.emit_unsupported(
                            "Credit for income tax paid to another state (Form 80-160) is outside Tier 1 Mississippi scope",
                            vec!["ms.other_state_credit".into()],
                            Some(C_F80105_P1.into()),
                        );
                        in_scope = false;
                    }

                    if ctx.get_bool("ms.combined_split_claimed") {
                        ctx.emit_unsupported(
                            "Mississippi dual-earner combined return Column A/B splitting is outside Tier 1 scope",
                            vec!["ms.combined_split".into()],
                            Some(C_F80105_P1.into()),
                        );
                        in_scope = false;
                    }

                    if ms_w2g_withholding(ctx) > Money::ZERO {
                        ctx.emit_unsupported(
                            "Mississippi 3% casino gaming withholding (Miss. Code Ann. § 27-7-901) is outside Tier 1 scope",
                            vec!["ms.gaming_withholding".into()],
                            Some(C_F80107.into()),
                        );
                        in_scope = false;
                    }

                    for (fact_id, diag_id, desc) in [
                        ("ms.macs_contribution", "ms.macs_contribution", "MACS contribution deduction"),
                        ("ms.mpact_contribution", "ms.mpact_contribution", "MPACT contribution deduction"),
                        ("ms.catastrophe_savings", "ms.catastrophe_savings", "Catastrophe savings account deduction"),
                        ("ms.first_time_home_buyer", "ms.first_time_home_buyer", "First-time home buyer savings deduction"),
                        ("ms.able_contribution", "ms.able_contribution", "Mississippi ABLE contribution deduction"),
                        ("ms.form_80401_credits", "ms.form_80401_credits", "Form 80-401 tax credits"),
                    ] {
                        if ctx.get_money(fact_id) > Money::ZERO {
                            ctx.emit_unsupported(
                                format!("Mississippi {desc} is outside Tier 1 scope"),
                                vec![diag_id.into()],
                                Some(C_F80105_P2.into()),
                            );
                            in_scope = false;
                        }
                    }

                    for (key, val) in ctx.query("ms.unsupported.*") {
                        if is_triggered_unsupported(val) {
                            ctx.emit_unsupported(
                                format!("{key} is outside supported Mississippi Tier 1 scope"),
                                vec![key.to_string()],
                                Some(C_F80105_P1.into()),
                            );
                            in_scope = false;
                        }
                    }

                    Value::Bool(in_scope)
                },
            ))?;

            Ok(())
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        let p = Params::load();
        register_tier1_resident_interview(registry, "ms", "Mississippi", C_F80105_P1, false);

        for (fact, kind, label, cite) in [
            (
                "ms.muni_interest_non_ms",
                QuestionKind::Money,
                "Interest from non-Mississippi state or municipal obligations",
                C_F80108,
            ),
            (
                "ms.nontaxable_dividends",
                QuestionKind::Money,
                "Mississippi-exempt U.S. government obligation dividends",
                C_F80108,
            ),
            (
                "ms.casino_gambling_winnings",
                QuestionKind::Money,
                "Mississippi casino gaming winnings included in federal other income",
                C_F80105_P2,
            ),
            (
                "ms.national_guard_reserve_exclusion",
                QuestionKind::Money,
                "Mississippi National Guard / Reserve active-duty pay exclusion (up to $15,000)",
                &p.adjustments.source,
            ),
            (
                "ms.organ_donation_expense",
                QuestionKind::Money,
                "Unreimbursed organ donation expenses (up to $10,000)",
                &p.adjustments.source,
            ),
            (
                "ms.mfs_spouse_itemizes",
                QuestionKind::Bool,
                "Spouse itemizes deductions on a separate Mississippi return",
                &p.standard_deduction.source,
            ),
            (
                "ms.use_tax",
                QuestionKind::Money,
                "Mississippi consumer use tax due",
                C_F80105_P1,
            ),
            (
                "ms.itemized.medical_expenses",
                QuestionKind::Money,
                "Mississippi Form 80-108 unreimbursed medical and dental expenses",
                &p.itemized_deductions.source,
            ),
            (
                "ms.itemized.taxes",
                QuestionKind::Money,
                "Mississippi Form 80-108 property and other deductible taxes (excluding state income tax)",
                &p.itemized_deductions.source,
            ),
            (
                "ms.itemized.interest",
                QuestionKind::Money,
                "Mississippi Form 80-108 deductible mortgage and investment interest",
                &p.itemized_deductions.source,
            ),
            (
                "ms.itemized.charity",
                QuestionKind::Money,
                "Mississippi Form 80-108 charitable contributions",
                &p.itemized_deductions.source,
            ),
            (
                "ms.itemized.casualty_theft",
                QuestionKind::Money,
                "Mississippi Form 80-108 federally declared casualty and theft losses",
                &p.itemized_deductions.source,
            ),
            (
                "ms.itemized.misc",
                QuestionKind::Money,
                "Mississippi Form 80-108 other allowable miscellaneous deductions",
                &p.itemized_deductions.source,
            ),
        ] {
            registry
                .register_question(QuestionDef::new(fact, kind, "ms", label).with_citation(cite));
        }
    }
}

/// Builds the Mississippi TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Mississippi2025)
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::{Diagnostic, Severity};
    use t4a_model::Scenario;

    fn run_fixture(toml_src: &str) -> (Scenario, Graph, Vec<Diagnostic>) {
        let scenario = Scenario::from_toml_str(toml_src).expect("valid fixture");
        let mut graph = Graph::new();
        let mut interview = InterviewRegistry::new();
        t4a_fed_2025::register(&mut graph, &mut interview).expect("fed register");
        let m = module();
        m.register_rules(&mut graph).expect("ms register_rules");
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
            let matched = val.to_display_string().as_deref() == Some(expected_str.trim())
                || val.to_scenario_string().as_deref() == Some(expected_str.trim())
                || expected_str
                    .parse::<Money>()
                    .ok()
                    .is_some_and(|m| val.as_money() == Some(m))
                || expected_str
                    .parse::<i64>()
                    .ok()
                    .is_some_and(|i| val.as_integer() == Some(i));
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
        assert_eq!(p.flat_tax.over, Money::from_dollars(10_000));
        assert_eq!(p.flat_tax.rate, Rate::percent("4.4").unwrap());
        assert_eq!(p.standard_deduction.single, Money::from_dollars(2_300));
        assert_eq!(p.standard_deduction.mfj, Money::from_dollars(4_600));
        assert_eq!(p.standard_deduction.hoh, Money::from_dollars(3_400));
        assert_eq!(p.exemptions.single, Money::from_dollars(6_000));
        assert_eq!(p.exemptions.mfj, Money::from_dollars(12_000));
        assert_eq!(p.exemptions.mfs, Money::from_dollars(6_000));
        assert_eq!(p.exemptions.hoh, Money::from_dollars(8_000));
        assert_eq!(p.exemptions.dependent, Money::from_dollars(1_500));
        assert_eq!(p.itemized_deductions.salt_cap, Money::from_dollars(40_000));
        assert_eq!(
            p.itemized_deductions.salt_cap_mfs,
            Money::from_dollars(20_000)
        );
        assert_eq!(p.filing_thresholds.single, Money::from_dollars(8_300));

        let bad = PARAMS_TOML.replace("salt_cap =", "salt_limit =");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn module_metadata_and_interview() {
        let m = module();
        assert_eq!(m.state_code(), "ms");
        assert_eq!(m.display_name(), "Mississippi");
        assert_eq!(m.tax_year(), 2025);
        assert_eq!(m.tax_regime(), StateTaxRegime::Flat);
        assert_eq!(m.primary_form(), Some("ms.f80105"));
        assert_eq!(m.forms().len(), 3);
        let summary = m.summary_config();
        assert_eq!(summary.agi_line.as_deref(), Some("ms.summary.agi"));
        assert_eq!(
            summary.total_tax_line.as_deref(),
            Some("ms.summary.total_tax")
        );
        assert_eq!(
            summary.refund_or_owed_line.as_deref(),
            Some("ms.summary.refund_or_owed")
        );

        let mut interview = InterviewRegistry::new();
        m.register_interview(&mut interview);
        assert!(interview.asks("ms.residency"));
        assert!(interview.asks("ms.estimated_payments"));
        assert!(interview.asks("ms.other_state_credit_claimed"));
        assert!(interview.asks("ms.muni_interest_non_ms"));
        assert!(interview.asks("ms.itemized.taxes"));
    }

    #[test]
    fn mfs_halves_exemptions_and_caps_salt_at_20000() {
        let m = module();
        let mut g = Graph::new();
        let mut iv = InterviewRegistry::new();
        t4a_fed_2025::register(&mut g, &mut iv).unwrap();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        g.set_value("us.filing_status", Value::Enum("mfs".into()));
        g.set_value(
            "us.taxpayer.marital_status_dec31",
            Value::Enum("married".into()),
        );
        g.set_value("us.taxpayer.is_blind", Value::Bool(true));
        g.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(100_000)));
        g.set_value(
            "ms.itemized.taxes",
            Value::Money(Money::from_dollars(35_000)),
        );

        // Pre-halving exemptions: $12,000 + $1,500 blind = $13,500; MFS Line 15a = $6,750
        assert_eq!(
            g.get_value("ms.f80105.l12").as_money(),
            Some(Money::from_dollars(13_500))
        );
        assert_eq!(
            g.get_value("ms.f80105.l15a").as_money(),
            Some(Money::from_dollars(6_750))
        );
        // SALT capped at $20,000 for MFS
        assert_eq!(
            g.get_value("ms.f80105.l14a").as_money(),
            Some(Money::from_dollars(20_000))
        );
    }

    #[test]
    fn early_distribution_code_1_is_taxable_and_code_7_is_exempt() {
        let m = module();
        let mut g = Graph::new();
        let mut iv = InterviewRegistry::new();
        t4a_fed_2025::register(&mut g, &mut iv).unwrap();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        g.set_value(
            "us.1099-r.0.box1",
            Value::Money(Money::from_dollars(15_000)),
        );
        g.set_value(
            "us.1099-r.0.box2a",
            Value::Money(Money::from_dollars(15_000)),
        );
        g.set_value("us.1099-r.0.box7", Value::Enum("1".into()));

        g.set_value(
            "us.1099-r.1.box1",
            Value::Money(Money::from_dollars(40_000)),
        );
        g.set_value(
            "us.1099-r.1.box2a",
            Value::Money(Money::from_dollars(40_000)),
        );
        g.set_value("us.1099-r.1.box7", Value::Enum("7".into()));

        assert_eq!(
            g.get_value("ms.f80105.l46a").as_money(),
            Some(Money::from_dollars(15_000))
        );
    }

    #[test]
    fn fixture_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ms/ms-single-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mfj_dependents() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ms/ms-mfj-dependents.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_senior_retirement() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ms/ms-senior-retirement.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_investor_treasury() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ms/ms-investor-treasury.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_high_earner_unsupported() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/ms/ms-high-earner-unsupported.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(
            unsupported[0].ids,
            vec!["ms.other_state_credit".to_string()]
        );
        assert!(
            !diags.iter().any(|d| d.severity == Severity::Error),
            "unexpected error diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn form_required_and_export_cover_match_f80100_instructions() {
        let m = module();
        let mut graph = Graph::new();
        m.register_rules(&mut graph).unwrap();
        graph.recompute_all();

        assert_eq!(m.form_required("f80105", &graph), Some(true));
        assert_eq!(m.form_required("ms.f80105", &graph), Some(true));

        let cover_other = m.export_cover(&graph).unwrap();
        assert_eq!(
            cover_other.mailing_address,
            vec![
                "Mississippi Department of Revenue",
                "P.O. Box 23050",
                "Jackson, MS 39225-3050",
            ]
        );

        let mut refund_graph = Graph::new();
        m.register_rules(&mut refund_graph).unwrap();
        refund_graph.set_value(
            "ms.estimated_payments",
            Value::Money(Money::from_dollars(400)),
        );
        refund_graph.recompute_all();
        let cover_refund = m.export_cover(&refund_graph).unwrap();
        assert_eq!(
            cover_refund.mailing_address,
            vec![
                "Mississippi Department of Revenue",
                "P.O. Box 23058",
                "Jackson, MS 39225-3058",
            ]
        );
        assert!(
            !cover_refund
                .attachments
                .iter()
                .any(|a| a.contains("Form 80-106"))
        );

        let mut due_graph = Graph::new();
        m.register_rules(&mut due_graph).unwrap();
        due_graph.set_value("us.filing_status", Value::Enum("single".into()));
        due_graph.set_value("us.f1040.l1z", Value::Money(Money::from_dollars(40_000)));
        due_graph.recompute_all();
        let cover_due = m.export_cover(&due_graph).unwrap();
        assert_eq!(cover_due.mailing_address, cover_other.mailing_address);
        assert!(
            cover_due
                .attachments
                .iter()
                .any(|a| a.contains("Form 80-106"))
        );
    }
}
