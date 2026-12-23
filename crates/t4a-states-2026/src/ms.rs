//! Mississippi tax year 2026 module (`ms`, Form 80-105 / Form 80-205 / Form 80-160 / Form 80-107 / Form 80-108).
//!
//! Implements Tier 1 full-year resident and Tier 2 PY/NR + OSTC Mississippi individual income tax
//! per `research/specs/2026/ms/resident.md`, `research/specs/2026/ms/phase2.md`, and `params/ms.toml`:
//! - TY2026 step flat rate: `0%` on the first `$10,000` of taxable income and `4.0%` on excess
//!   (`HB 1` (2025RS) § 1 / `Miss. Code Ann. § 27-7-5(1)(b)(ii)(3)`, `Pub. 89-700-25-1` p.1)
//! - Mississippi bottom-up income and adjustments (`Form 80-105` Lines 38-66), including 100%
//!   exemption of Social Security, qualified retirement distributions, and U.S. obligation interest
//! - Standard deduction (`$2,300` Single/MFS, `$3,400` HOH, `$4,600` MFJ/QSS)
//! - Filing status exemptions (`$6,000` Single, `$12,000` MFJ/QSS/MFS pre-halving, `$8,000` HOH)
//!   and `$1,500` additional exemptions for dependents, age 65+, and blindness (halved for MFS)
//! - Form 80-205 (`ms.f80205.*`) part-year / nonresident computation with 8-decimal `Line 13c`
//!   proration ratio (`0.00000000`–`1.00000000`) prorating standard deduction (`Line 14b`) and
//!   exemptions (`Line 15b`)
//! - Form 80-160 (`ms.f80160.*`) legal-resident-only credit for income tax paid to another U.S.
//!   state (`Miss. Code Ann. § 27-7-77`), applying MS's `0%`/`4.0%` rate schedule directly on
//!   `Line 4` with 4-decimal ratio on `Line 5` -> `Form 80-105 Line 18` (`Error` + `$0` for PY/NR)
//! - Explicit `Unsupported` boundaries for MS itemized deductions (`ms.itemized_deductions`,
//!   pending 2026 `Form 80-100`/`80-108` SALT-cap guidance), mixed-spousal residency
//!   (`ms.nr.mixed_spousal_residency`), dual-earner combined-return splitting, MS gaming
//!   withholding, account deductions, Form 80-401 credits, and `ms.unsupported.*`.

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    STATE_1099_WITHHOLDING_DEPS, STATE_W2_WAGES_DEPS, STATE_W2_WITHHOLDING_DEPS,
    deserialize_percent_rate, eval_flat_tax, prorate_by_ratio, register_tier1_resident_interview,
    register_tier2_ostc_interview, sum_state_1099_withholding, sum_state_w2_wages,
    sum_state_w2_withholding,
};

/// The Mississippi TY2026 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/ms.toml");

const MS_RATIO_DECIMAL_PLACES: u32 = 8;

const C_F80105_P1: &str =
    "MS Pub. 89-700-25-1 p.1 (ms-dor.pub89-700.2026); MS Form 80-105/80-100 (2025) baseline";
const C_F80105_P2: &str =
    "MS Form 80-105 p.2 / Form 80-100 pp.10-13 (2025) baseline (ms-dor.f80-105.2025)";
const C_F80107: &str = "MS Form 80-107 / Form 80-100 p.15 (2025) baseline (ms-dor.f80-107.2025)";
const C_F80108: &str =
    "MS Form 80-108 / Form 80-100 pp.15-16 (2025) baseline (ms-dor.f80-108.2025)";
const C_F80205: &str = "MS Form 80-205 / Form 80-100 pp.10-15 (2025) baseline (ms-dor.f80-205.2025); MS HB 1 (2025RS) § 1 (ms-leg.hb1.2025)";
const C_F80160: &str = "MS Form 80-160 / Form 80-100 pp.7-8 (2025) baseline (ms-dor.f80-160.2025); Miss. Code Ann. § 27-7-77; MS HB 1 (2025RS) § 1";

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
    pub tier1_supported: bool,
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

/// Verified TY2026 Mississippi tax parameters from `params/ms.toml`.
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
    match val {
        Value::Absent | Value::Bool(false) => false,
        Value::Money(m) => !m.is_zero(),
        Value::Integer(i) => *i != 0,
        Value::Text(s) | Value::Enum(s) => !s.trim().is_empty() && !s.eq_ignore_ascii_case("false"),
        _ => true,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Residency {
    FullYear,
    PartYear,
    Nonresident,
}

impl Residency {
    fn from_ctx(ctx: &EvalContext) -> Self {
        match ctx.get_str("ms.residency").map(str::trim) {
            Some("part_year_resident") => Self::PartYear,
            Some("nonresident") => Self::Nonresident,
            _ => Self::FullYear,
        }
    }

    fn is_py_or_nr(self) -> bool {
        matches!(self, Self::PartYear | Self::Nonresident)
    }
}

fn has_any_w2_state_code(ctx: &EvalContext) -> bool {
    ctx.query("us.w2.*.box15")
        .into_iter()
        .any(|(_, val)| val.as_str().is_some_and(|s| !s.trim().is_empty()))
}

fn ms_ratio_8(num: Money, den: Money) -> Rate {
    if num <= Money::ZERO {
        Rate::ZERO
    } else if den <= Money::ZERO || num >= den {
        Rate::ONE
    } else {
        num.ratio(den)
            .expect("positive denominator guarded above")
            .round_places(MS_RATIO_DECIMAL_PLACES)
            .clamp_unit()
    }
}

fn ms_effective_wages(ctx: &EvalContext, res: Residency) -> Money {
    if !ctx.get("ms.f80205.ms_wages").is_absent() {
        ctx.get_money("ms.f80205.ms_wages").non_negative()
    } else {
        match res {
            Residency::FullYear => Money::ZERO,
            Residency::Nonresident => sum_state_w2_wages(ctx, "MS").non_negative(),
            Residency::PartYear => {
                if has_any_w2_state_code(ctx) {
                    sum_state_w2_wages(ctx, "MS").non_negative()
                } else {
                    ctx.get_money("us.f1040.l1z").non_negative()
                }
            }
        }
    }
}

fn ms_effective_adjustments(ctx: &EvalContext, ms_gross: Money, all_gross: Money) -> Money {
    if !ctx.get("ms.f80205.ms_adjustments").is_absent() {
        return ctx
            .get_money("ms.f80205.ms_adjustments")
            .non_negative()
            .round_dollars();
    }
    // Form 80-100 pp.12-13: prorate federal-style adjustments (Lines 51-52, 54-55, 59-62);
    // early withdrawal penalty (us.sch1.l18), NG/Reserve exclusion, Archer MSA (us.sch1.l23),
    // and organ donation expense are not auto-prorated unless supplied via ms.f80205.ms_adjustments.
    let proratable = (ctx.get_money("us.sch1.l13")
        + ctx.get_money("us.sch1.l14")
        + ctx.get_money("us.sch1.l15")
        + ctx.get_money("us.sch1.l16")
        + ctx.get_money("us.sch1.l17")
        + ctx.get_money("us.sch1.l19a")
        + ctx.get_money("us.sch1.l20"))
    .non_negative()
    .round_dollars();
    prorate_by_ratio(proratable, ms_ratio_8(ms_gross, all_gross), true)
}

struct OstcEligibility {
    residency: Residency,
    local_or_foreign_flag: bool,
    territory_or_foreign_code: bool,
    no_tax_jurisdiction: bool,
    other_state: String,
}

impl OstcEligibility {
    fn from_ctx(ctx: &EvalContext) -> Self {
        let other_state = ctx
            .get_str("ms.ostc.other_state")
            .unwrap_or("")
            .trim()
            .to_string();
        let other_upper = other_state.to_ascii_uppercase();
        let residency = Residency::from_ctx(ctx);
        let local_or_foreign_flag = ctx.get_bool("ms.ostc.is_local_or_foreign");
        let territory_or_foreign_code = matches!(
            other_upper.as_str(),
            "FOREIGN" | "FOR" | "XX" | "PR" | "GU" | "VI" | "AS" | "MP"
        );
        let no_tax_jurisdiction = matches!(
            other_upper.as_str(),
            "AK" | "FL" | "NV" | "NH" | "SD" | "TN" | "TX" | "WA" | "WY" | "MS"
        );
        Self {
            residency,
            local_or_foreign_flag,
            territory_or_foreign_code,
            no_tax_jurisdiction,
            other_state,
        }
    }

    fn is_blocked(&self) -> bool {
        self.residency.is_py_or_nr()
            || self.local_or_foreign_flag
            || self.territory_or_foreign_code
            || self.no_tax_jurisdiction
    }
}

/// Mississippi TY2026 [`StateModule`] (`Form 80-105` / `Form 80-205` / `Form 80-160`).
#[derive(Debug, Clone, Default)]
pub struct Mississippi2026;

impl StateModule for Mississippi2026 {
    fn state_code(&self) -> &str {
        "ms"
    }

    fn display_name(&self) -> &str {
        "Mississippi"
    }

    fn tax_year(&self) -> u32 {
        2026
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
            StateFormMeta::new(
                "ms.f80205",
                "Form 80-205 — Mississippi Non-Resident / Part-Year Resident Individual Income Tax Return",
            ),
            StateFormMeta::new(
                "ms.f80160",
                "Form 80-160 — Tax Credit for Income Tax Paid to One or More Other States",
            ),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("ms.summary.total_tax".to_string()),
            refund_or_owed_line: Some("ms.summary.refund_or_owed".to_string()),
            agi_line: Some("ms.summary.agi".to_string()),
        }
    }

    fn form_required(&self, _form: &str, _graph: &Graph) -> Option<bool> {
        // Paper PDF export is disabled for TY2026 pending 2026 Form 80-105 / 80-100 release.
        Some(false)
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
        // ms-dor.f80-100.2025 pp.4, 25 carried pending 2026 Form 80-100 / 80-105 release.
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
        let mut attachments = vec![
            "TY2026 paper Form 80-105 PDF export is disabled pending final 2026 Mississippi DOR forms."
                .into(),
            "Retain copies of W-2 and 1099 statements showing Mississippi tax withheld.".into(),
            "Mailing addresses carried from ms-dor.f80-100.2025 pending 2026 Form 80-105."
                .into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "Make check or money order payable to \"Department of Revenue\" with Form 80-106."
                    .into(),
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
                "Federal Form 1040 line 7a capital gain or loss",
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
                        if matches!(code.as_str(), "1" | "2" | "8" | "P") {
                            let amt = if !ctx.get(&format!("{base}.box2a")).is_absent() {
                                ctx.get_money(&format!("{base}.box2a"))
                            } else {
                                ctx.get_money(&format!("{base}.box1"))
                            };
                            taxable += amt.non_negative();
                        } else if !matches!(code.as_str(), "" | "3" | "4" | "7" | "G" | "H") {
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
                "Qualifying dependents claimed (us.dependents.total, fallback us.dependents.count)",
                vec![Citation::new(C_F80105_P1)],
                vec!["us.dependents.total".into(), "us.dependents.count".into()],
                |ctx| {
                    let count = if !ctx.get("us.dependents.total").is_absent() {
                        ctx.get_integer("us.dependents.total")
                    } else {
                        ctx.get_integer("us.dependents.count")
                    };
                    Value::Integer(count.max(0))
                },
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

            // Form 80-108 Part I Itemized Deductions (guarded Unsupported in TY2026 Tier 1)
            g.register_derived(DerivedNodeDef::new(
                "ms.f80108.a.total",
                "Mississippi itemized deductions",
                "$0 in TY2026 Tier 1 (ms.itemized.* triggers Unsupported ms.itemized_deductions pending 2026 Form 80-100/80-108 SALT-cap guidance)",
                vec![Citation::new(&p.itemized_deductions.source)],
                vec!["ms.itemized.*".into()],
                |_ctx| Value::Money(Money::ZERO),
            ))?;

            let std_params = p.standard_deduction.clone();
            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l14a",
                "Standard deduction",
                "Mississippi standard deduction ($2,300 Single/MFS, $3,400 HOH, $4,600 MFJ/QSS)",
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

            // Form 80-205 Non-Resident / Part-Year Resident Computation
            let mut l13a_deps = vec![
                "ms.residency".to_string(),
                "ms.f80105.l66".to_string(),
                "ms.f80105.l49a".to_string(),
                "ms.f80205.ms_wages".to_string(),
                "ms.f80205.ms_other_income".to_string(),
                "ms.f80205.ms_adjustments".to_string(),
                "us.f1040.l1z".to_string(),
                "us.sch1.l13".to_string(),
                "us.sch1.l14".to_string(),
                "us.sch1.l15".to_string(),
                "us.sch1.l16".to_string(),
                "us.sch1.l17".to_string(),
                "us.sch1.l19a".to_string(),
                "us.sch1.l20".to_string(),
            ];
            l13a_deps.extend(STATE_W2_WAGES_DEPS.iter().map(|&s| s.to_string()));
            g.register_derived(DerivedNodeDef::new(
                "ms.f80205.l13a",
                "Mississippi adjusted gross income (Form 80-205 Line 13a)",
                "PY/NR: round_dollars(ms_wages + ms_other_income - ms_adjustments); FY: ms.f80105.l66",
                vec![Citation::new(C_F80205)],
                l13a_deps,
                |ctx| {
                    let res = Residency::from_ctx(ctx);
                    if !res.is_py_or_nr() {
                        return Value::Money(ctx.get_money("ms.f80105.l66"));
                    }
                    let ms_wages = ms_effective_wages(ctx, res);
                    let ms_other = ctx.get_money("ms.f80205.ms_other_income");
                    let ms_gross = ms_wages + ms_other;
                    let all_gross = ctx.get_money("ms.f80105.l49a");
                    let ms_adj = ms_effective_adjustments(ctx, ms_gross, all_gross);
                    Value::Money((ms_gross - ms_adj).round_dollars())
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80205.l13b",
                "Adjusted gross income from all sources (Form 80-205 Line 13b)",
                "ms.f80105.l66",
                vec![Citation::new(C_F80205)],
                vec!["ms.f80105.l66".into()],
                |ctx| Value::Money(ctx.get_money("ms.f80105.l66")),
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80205.l13c",
                "Mississippi proration ratio (Form 80-205 Line 13c)",
                "PY/NR: 0.00000000 if l13a <= 0; 1.00000000 if l13a >= l13b (incl. l13b <= 0 < l13a); else round_8(l13a / l13b); FY: 1.00000000",
                vec![Citation::new(C_F80205)],
                vec![
                    "ms.residency".into(),
                    "ms.f80205.l13a".into(),
                    "ms.f80205.l13b".into(),
                ],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Value::Rate(Rate::ONE);
                    }
                    let l13a = ctx.get_money("ms.f80205.l13a");
                    let l13b = ctx.get_money("ms.f80205.l13b");
                    Value::Rate(ms_ratio_8(l13a, l13b))
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80205.l14b",
                "Prorated Mississippi deductions (Form 80-205 Line 14b)",
                "FY: ms.f80105.l14a; PY/NR: round_dollars(ms.f80105.l14a * ms.f80205.l13c)",
                vec![Citation::new(C_F80205)],
                vec![
                    "ms.residency".into(),
                    "ms.f80105.l14a".into(),
                    "ms.f80205.l13c".into(),
                ],
                |ctx| {
                    let l14a = ctx.get_money("ms.f80105.l14a");
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Value::Money(l14a);
                    }
                    let ratio = ctx.get_rate("ms.f80205.l13c").unwrap_or(Rate::ZERO);
                    Value::Money(prorate_by_ratio(l14a, ratio, true))
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80205.l15b",
                "Prorated Mississippi exemptions (Form 80-205 Line 15b)",
                "FY: ms.f80105.l15a; PY/NR: round_dollars(ms.f80105.l15a * ms.f80205.l13c)",
                vec![Citation::new(C_F80205)],
                vec![
                    "ms.residency".into(),
                    "ms.f80105.l15a".into(),
                    "ms.f80205.l13c".into(),
                ],
                |ctx| {
                    let l15a = ctx.get_money("ms.f80105.l15a");
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Value::Money(l15a);
                    }
                    let ratio = ctx.get_rate("ms.f80205.l13c").unwrap_or(Rate::ZERO);
                    Value::Money(prorate_by_ratio(l15a, ratio, true))
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80205.l19",
                "Mississippi taxable income (Form 80-205 Line 19)",
                "FY: max(0, l13a - l14a - l15a); PY/NR: max(0, ms.f80205.l13a - ms.f80205.l14b - ms.f80205.l15b)",
                vec![Citation::new(C_F80205)],
                vec![
                    "ms.residency".into(),
                    "ms.f80105.l13a".into(),
                    "ms.f80105.l14a".into(),
                    "ms.f80105.l15a".into(),
                    "ms.f80205.l13a".into(),
                    "ms.f80205.l14b".into(),
                    "ms.f80205.l15b".into(),
                ],
                |ctx| {
                    let taxable = if Residency::from_ctx(ctx).is_py_or_nr() {
                        ctx.get_money("ms.f80205.l13a")
                            - ctx.get_money("ms.f80205.l14b")
                            - ctx.get_money("ms.f80205.l15b")
                    } else {
                        ctx.get_money("ms.f80105.l13a")
                            - ctx.get_money("ms.f80105.l14a")
                            - ctx.get_money("ms.f80105.l15a")
                    };
                    Value::Money(taxable.non_negative().round_dollars())
                },
            ))?;

            let flat_over = p.flat_tax.over;
            let flat_rate = p.flat_tax.rate;
            g.register_derived(DerivedNodeDef::new(
                "ms.f80205.l20",
                "Income tax due (Form 80-205 Line 20)",
                "0% on first $10,000 of ms.f80205.l19, 4.0% on excess over $10,000, rounded to nearest dollar",
                vec![Citation::new(C_F80205), Citation::new(&p.flat_tax.source)],
                vec!["ms.f80205.l19".into()],
                move |ctx| {
                    let taxable = ctx.get_money("ms.f80205.l19");
                    let excess = (taxable - flat_over).non_negative();
                    Value::Money(eval_flat_tax(excess, flat_rate).round_dollars())
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l16a",
                "Mississippi taxable income",
                "FY: max(0, Line 13a - Line 14a - Line 15a); PY/NR: ms.f80205.l19",
                vec![Citation::new(C_F80105_P1), Citation::new(C_F80205)],
                vec![
                    "ms.residency".into(),
                    "ms.f80105.l13a".into(),
                    "ms.f80105.l14a".into(),
                    "ms.f80105.l15a".into(),
                    "ms.f80205.l19".into(),
                ],
                |ctx| {
                    if Residency::from_ctx(ctx).is_py_or_nr() {
                        return Value::Money(ctx.get_money("ms.f80205.l19"));
                    }
                    let taxable = ctx.get_money("ms.f80105.l13a")
                        - ctx.get_money("ms.f80105.l14a")
                        - ctx.get_money("ms.f80105.l15a");
                    Value::Money(taxable.non_negative().round_dollars())
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l17",
                "Income tax due",
                "0% on first $10,000 of taxable income, 4.0% on excess over $10,000, rounded to nearest dollar",
                vec![Citation::new(&p.flat_tax.source)],
                vec!["ms.f80105.l16a".into()],
                move |ctx| {
                    let taxable = ctx.get_money("ms.f80105.l16a");
                    let excess = (taxable - flat_over).non_negative();
                    Value::Money(eval_flat_tax(excess, flat_rate).round_dollars())
                },
            ))?;

            // Form 80-160 Credit for Income Tax Paid to Another State (legal residents only)
            g.register_derived(DerivedNodeDef::new(
                "ms.f80160.l1",
                "Out-of-state total income (Form 80-160 Line 1 Col 3)",
                "Eligible FY resident: min(max(0, ms.ostc.qualifying_income), max(0, ms.f80105.l66)); else $0",
                vec![Citation::new(C_F80160)],
                vec![
                    "ms.residency".into(),
                    "ms.other_state_credit_claimed".into(),
                    "ms.ostc.other_state".into(),
                    "ms.ostc.is_local_or_foreign".into(),
                    "ms.ostc.qualifying_income".into(),
                    "ms.f80105.l66".into(),
                ],
                |ctx| {
                    if !ctx.get_bool("ms.other_state_credit_claimed")
                        || OstcEligibility::from_ctx(ctx).is_blocked()
                    {
                        return Value::Money(Money::ZERO);
                    }
                    let ms_agi = ctx.get_money("ms.f80105.l66").non_negative();
                    let qual = ctx
                        .get_money("ms.ostc.qualifying_income")
                        .non_negative()
                        .round_dollars();
                    Value::Money(qual.min(ms_agi))
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80160.l2",
                "Other-state deductions (Form 80-160 Line 2 Col 3)",
                "Eligible FY resident: max(0, ms.ostc.other_state_deductions); else $0",
                vec![Citation::new(C_F80160)],
                vec![
                    "ms.residency".into(),
                    "ms.other_state_credit_claimed".into(),
                    "ms.ostc.other_state".into(),
                    "ms.ostc.is_local_or_foreign".into(),
                    "ms.ostc.other_state_deductions".into(),
                ],
                |ctx| {
                    if !ctx.get_bool("ms.other_state_credit_claimed")
                        || OstcEligibility::from_ctx(ctx).is_blocked()
                    {
                        return Value::Money(Money::ZERO);
                    }
                    Value::Money(
                        ctx.get_money("ms.ostc.other_state_deductions")
                            .non_negative()
                            .round_dollars(),
                    )
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80160.l3",
                "Other-state exemptions (Form 80-160 Line 3 Col 3)",
                "Eligible FY resident: max(0, ms.ostc.other_state_exemptions); else $0",
                vec![Citation::new(C_F80160)],
                vec![
                    "ms.residency".into(),
                    "ms.other_state_credit_claimed".into(),
                    "ms.ostc.other_state".into(),
                    "ms.ostc.is_local_or_foreign".into(),
                    "ms.ostc.other_state_exemptions".into(),
                ],
                |ctx| {
                    if !ctx.get_bool("ms.other_state_credit_claimed")
                        || OstcEligibility::from_ctx(ctx).is_blocked()
                    {
                        return Value::Money(Money::ZERO);
                    }
                    Value::Money(
                        ctx.get_money("ms.ostc.other_state_exemptions")
                            .non_negative()
                            .round_dollars(),
                    )
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80160.l4",
                "Other-state net taxable income (Form 80-160 Line 4 Col 3 & Col 6)",
                "max(0, ms.f80160.l1 - ms.f80160.l2 - ms.f80160.l3)",
                vec![Citation::new(C_F80160)],
                vec![
                    "ms.f80160.l1".into(),
                    "ms.f80160.l2".into(),
                    "ms.f80160.l3".into(),
                ],
                |ctx| {
                    let net = ctx.get_money("ms.f80160.l1")
                        - ctx.get_money("ms.f80160.l2")
                        - ctx.get_money("ms.f80160.l3");
                    Value::Money(net.non_negative())
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80160.l5",
                "Multi-state share ratio (Form 80-160 Line 5 Col 3)",
                "1.0000 when ms.f80160.l4 > 0 for single-state return (round_4(col3 / col6)), else 0.0000",
                vec![Citation::new(C_F80160)],
                vec!["ms.f80160.l4".into()],
                |ctx| {
                    let ratio = if ctx.get_money("ms.f80160.l4") > Money::ZERO {
                        Rate::ONE
                    } else {
                        Rate::ZERO
                    };
                    Value::Rate(ratio)
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80160.l6",
                "Tax on first $10,000 at MS 0% rate (Form 80-160 Line 6)",
                "$0 (min($10,000, ms.f80160.l4) * 0%)",
                vec![Citation::new(C_F80160)],
                vec!["ms.f80160.l4".into()],
                |_ctx| Value::Money(Money::ZERO),
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80160.l7",
                "Tax on excess over $10,000 at TY2026 MS 4.0% rate (Form 80-160 Line 7)",
                "round_dollars(max(0, ms.f80160.l4 - $10,000) * 4.0% * ms.f80160.l5)",
                vec![Citation::new(C_F80160), Citation::new(&p.flat_tax.source)],
                vec!["ms.f80160.l4".into(), "ms.f80160.l5".into()],
                move |ctx| {
                    let excess = (ctx.get_money("ms.f80160.l4") - flat_over).non_negative();
                    let ratio = ctx.get_rate("ms.f80160.l5").unwrap_or(Rate::ZERO);
                    Value::Money(excess.mul_rate_dollars(flat_rate * ratio).non_negative())
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80160.l8",
                "MS tax-rate cap on other-state income (Form 80-160 Line 8)",
                "ms.f80160.l6 + ms.f80160.l7",
                vec![Citation::new(C_F80160)],
                vec!["ms.f80160.l6".into(), "ms.f80160.l7".into()],
                |ctx| {
                    Value::Money(ctx.get_money("ms.f80160.l6") + ctx.get_money("ms.f80160.l7"))
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80160.l10",
                "Lesser of MS-rate cap or other-state tax paid (Form 80-160 Line 10)",
                "min(ms.f80160.l8, max(0, ms.ostc.tax_paid)) ($0 if ineligible)",
                vec![Citation::new(C_F80160)],
                vec![
                    "ms.residency".into(),
                    "ms.other_state_credit_claimed".into(),
                    "ms.ostc.other_state".into(),
                    "ms.ostc.is_local_or_foreign".into(),
                    "ms.f80160.l8".into(),
                    "ms.ostc.tax_paid".into(),
                ],
                |ctx| {
                    if !ctx.get_bool("ms.other_state_credit_claimed")
                        || OstcEligibility::from_ctx(ctx).is_blocked()
                    {
                        return Value::Money(Money::ZERO);
                    }
                    let l8 = ctx.get_money("ms.f80160.l8").non_negative();
                    let paid = ctx
                        .get_money("ms.ostc.tax_paid")
                        .non_negative()
                        .round_dollars();
                    Value::Money(l8.min(paid))
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80160.l12",
                "Allowable credit for tax paid to another state (Form 80-160 Line 12)",
                "min(ms.f80160.l10, ms.f80105.l17) ($0 with Error for PY/NR or ineligible tax)",
                vec![Citation::new(C_F80160)],
                vec![
                    "ms.residency".into(),
                    "ms.other_state_credit_claimed".into(),
                    "ms.ostc.other_state".into(),
                    "ms.ostc.is_local_or_foreign".into(),
                    "ms.f80160.l10".into(),
                    "ms.f80105.l17".into(),
                ],
                |ctx| {
                    if !ctx.get_bool("ms.other_state_credit_claimed") {
                        return Value::Money(Money::ZERO);
                    }
                    let elig = OstcEligibility::from_ctx(ctx);
                    if elig.residency.is_py_or_nr() {
                        ctx.emit_error(
                            "Mississippi Form 80-160 credit for income tax paid to another state is allowed only to legal full-year residents, not part-year residents or nonresidents",
                            vec![
                                "ms.other_state_credit_claimed".into(),
                                "ms.residency".into(),
                            ],
                            Some(C_F80160.into()),
                        );
                    }
                    if elig.local_or_foreign_flag || elig.territory_or_foreign_code {
                        let mut ids = vec!["ms.other_state_credit_claimed".into()];
                        if elig.local_or_foreign_flag {
                            ids.push("ms.ostc.is_local_or_foreign".into());
                        }
                        if elig.territory_or_foreign_code {
                            ids.push("ms.ostc.other_state".into());
                        }
                        ctx.emit_error(
                            "Mississippi Form 80-160 covers income taxes paid to another U.S. state or D.C. only, not local, territory, or foreign taxes",
                            ids,
                            Some(C_F80160.into()),
                        );
                    }
                    if elig.no_tax_jurisdiction {
                        ctx.emit_error(
                            format!(
                                "Mississippi Form 80-160 does not allow a credit for {} because it does not impose a qualifying other-state individual income tax",
                                elig.other_state
                            ),
                            vec![
                                "ms.ostc.other_state".into(),
                                "ms.other_state_credit_claimed".into(),
                            ],
                            Some(C_F80160.into()),
                        );
                    }
                    if elig.is_blocked() {
                        return Value::Money(Money::ZERO);
                    }
                    let l10 = ctx.get_money("ms.f80160.l10").non_negative();
                    let l17 = ctx.get_money("ms.f80105.l17").non_negative();
                    Value::Money(l10.min(l17))
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "ms.f80105.l18",
                "Credit for income tax paid to another state",
                "ms.f80160.l12 (Form 80-160 Line 12 credit; $0 for PY/NR)",
                vec![Citation::new(C_F80105_P1), Citation::new(C_F80160)],
                vec!["ms.f80160.l12".into()],
                |ctx| Value::Money(ctx.get_money("ms.f80160.l12")),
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

            // Summary nodes
            g.register_derived(DerivedNodeDef::new(
                "ms.summary.agi",
                "Mississippi AGI",
                "FY: Form 80-105 Line 66; PY/NR: Form 80-205 Line 13a (Mississippi-only AGI)",
                vec![Citation::new(C_F80105_P2), Citation::new(C_F80205)],
                vec![
                    "ms.residency".into(),
                    "ms.f80105.l66".into(),
                    "ms.f80205.l13a".into(),
                ],
                |ctx| {
                    if Residency::from_ctx(ctx).is_py_or_nr() {
                        Value::Money(ctx.get_money("ms.f80205.l13a"))
                    } else {
                        Value::Money(ctx.get_money("ms.f80105.l66"))
                    }
                },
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
            let item_cite = p.itemized_deductions.source.clone();
            g.register_derived(DerivedNodeDef::new(
                "ms.scope",
                "Mississippi Tier 2 scope guard",
                "Validates residency values and enforces scope boundaries for itemized deductions, mixed spousal residency, combined split, gaming withholding, account deductions, Form 80-401 credits, and ms.unsupported.*",
                vec![Citation::new(C_F80105_P1), Citation::new(C_F80205)],
                vec![
                    "ms.residency".into(),
                    "ms.nr.mixed_spousal_residency".into(),
                    "ms.itemizes_deductions".into(),
                    "ms.itemized.*".into(),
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
                move |ctx| {
                    let mut in_scope = true;

                    if let Some(res) = ctx.get_str("ms.residency")
                        && !res.trim().is_empty()
                        && !matches!(
                            res.trim(),
                            "full_year_resident" | "part_year_resident" | "nonresident"
                        )
                    {
                        ctx.emit_unsupported(
                            format!("Unrecognized Mississippi residency status {res:?} (expected full_year_resident, part_year_resident, or nonresident)"),
                            vec!["ms.residency".into()],
                            Some(C_F80105_P1.into()),
                        );
                        in_scope = false;
                    }

                    if ctx.get_bool("ms.nr.mixed_spousal_residency") {
                        ctx.emit_unsupported(
                            "Mississippi Form 80-205 joint return with mixed-residency spouses (one full-year resident and one nonresident/part-year) is outside Tier 2 scope",
                            vec!["ms.nr.mixed_spousal_residency".into()],
                            Some(C_F80205.into()),
                        );
                        in_scope = false;
                    }

                    if ctx.get_bool("ms.itemizes_deductions")
                        || ctx
                            .query("ms.itemized.*")
                            .into_iter()
                            .any(|(_, val)| is_triggered_unsupported(val))
                    {
                        ctx.emit_unsupported(
                            "Mississippi Form 80-108 Part I itemized deductions are outside TY2026 Tier 2 scope pending 2026 Form 80-100 / 80-108 SALT-cap guidance",
                            vec!["ms.itemized_deductions".into()],
                            Some(item_cite.clone()),
                        );
                        in_scope = false;
                    }

                    if ctx.get_bool("ms.combined_split_claimed") {
                        ctx.emit_unsupported(
                            "Mississippi dual-earner combined return Column A/B splitting is outside Tier 2 scope",
                            vec!["ms.combined_split".into()],
                            Some(C_F80105_P1.into()),
                        );
                        in_scope = false;
                    }

                    if ms_w2g_withholding(ctx) > Money::ZERO {
                        ctx.emit_unsupported(
                            "Mississippi 3% casino gaming withholding (Miss. Code Ann. § 27-7-901) is outside Tier 2 scope",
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
                                format!("Mississippi {desc} is outside Tier 2 scope"),
                                vec![diag_id.into()],
                                Some(C_F80105_P2.into()),
                            );
                            in_scope = false;
                        }
                    }

                    for (key, val) in ctx.query("ms.unsupported.*") {
                        if is_triggered_unsupported(val) {
                            ctx.emit_unsupported(
                                format!("{key} is outside supported Mississippi Tier 2 scope"),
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
        register_tier2_ostc_interview(registry, "ms", "Mississippi", C_F80160);

        fn is_pynr(g: &Graph) -> bool {
            matches!(
                g.get_value("ms.residency").as_str().map(str::trim),
                Some("part_year_resident" | "nonresident")
            )
        }
        fn is_pynr_mfj(g: &Graph) -> bool {
            is_pynr(g) && g.get_value("us.filing_status").as_str() == Some("mfj")
        }
        fn is_ostc_claimed(g: &Graph) -> bool {
            g.get_value("ms.other_state_credit_claimed").as_bool() == Some(true)
        }

        registry.register_question(
            QuestionDef::new(
                "ms.nr.mixed_spousal_residency",
                QuestionKind::Bool,
                "ms",
                "Filing jointly with differing spousal Mississippi residency statuses",
            )
            .with_topic("state_nonresident")
            .with_help("Check if filing Married Filing Jointly where one spouse is a full-year MS resident and the other is a nonresident or part-year resident.")
            .with_condition(is_pynr_mfj)
            .with_citation(C_F80205),
        );

        registry.register_question(
            QuestionDef::new(
                "ms.f80205.ms_wages",
                QuestionKind::Money,
                "ms",
                "Mississippi-sourced wages (Form 80-205 Line 39 Col B)",
            )
            .with_topic("state_nonresident")
            .with_help("Override for Mississippi-sourced W-2 wages; defaults to MS W-2 wages (or total wages for part-year residents when no W-2 state codes are present).")
            .with_condition(is_pynr)
            .with_citation(C_F80205),
        );

        registry.register_question(
            QuestionDef::new(
                "ms.f80205.ms_other_income",
                QuestionKind::Money,
                "ms",
                "Mississippi-sourced non-wage income (Form 80-205 Lines 40-49 Col B)",
            )
            .with_topic("state_nonresident")
            .with_help("Non-wage income earned while a Mississippi resident plus Mississippi-sourced non-wage income during nonresidency.")
            .with_condition(is_pynr)
            .with_citation(C_F80205),
        );

        registry.register_question(
            QuestionDef::new(
                "ms.f80205.ms_adjustments",
                QuestionKind::Money,
                "ms",
                "Mississippi-allocated adjustments to income (Form 80-205 Line 66 Col B)",
            )
            .with_topic("state_nonresident")
            .with_help("Optional override for Mississippi-allocated adjustments; when omitted, proratable adjustments are prorated by MS gross income / all-sources gross income.")
            .with_condition(is_pynr)
            .with_citation(C_F80205),
        );

        registry.register_question(
            QuestionDef::new(
                "ms.ostc.other_state_deductions",
                QuestionKind::Money,
                "ms",
                "Standard or itemized deductions claimed on the other state's return (Form 80-160 Line 2)",
            )
            .with_topic("state_credits")
            .with_help("Deductions claimed on the other state's income tax return (defaults to $0).")
            .with_condition(is_ostc_claimed)
            .with_citation(C_F80160),
        );

        registry.register_question(
            QuestionDef::new(
                "ms.ostc.other_state_exemptions",
                QuestionKind::Money,
                "ms",
                "Exemption amount claimed on the other state's return (Form 80-160 Line 3)",
            )
            .with_topic("state_credits")
            .with_help("Personal and dependent exemptions claimed on the other state's return (defaults to $0).")
            .with_condition(is_ostc_claimed)
            .with_citation(C_F80160),
        );

        registry.register_question(
            QuestionDef::new(
                "ms.ostc.is_local_or_foreign",
                QuestionKind::Bool,
                "ms",
                "Tax was paid to a city/county locality or foreign country/territory",
            )
            .with_topic("state_credits")
            .with_help("Mississippi Form 80-160 applies only to individual income taxes paid to another U.S. state or Washington, D.C.")
            .with_condition(is_ostc_claimed)
            .with_citation(C_F80160),
        );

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
                "ms.itemizes_deductions",
                QuestionKind::Bool,
                "Elect Mississippi Form 80-108 itemized deductions",
                &p.itemized_deductions.source,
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

/// Builds the Mississippi TY2026 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Mississippi2026)
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::Severity;

    #[test]
    fn params_load_and_verify_ty2026_rate() {
        let p = Params::load();
        assert_eq!(p.flat_tax.over, Money::from_dollars(10_000));
        assert_eq!(p.flat_tax.rate, Rate::percent("4.0").unwrap());
        assert_eq!(p.standard_deduction.single, Money::from_dollars(2_300));
        assert_eq!(p.standard_deduction.mfj, Money::from_dollars(4_600));
        assert_eq!(p.standard_deduction.hoh, Money::from_dollars(3_400));
        assert_eq!(p.exemptions.single, Money::from_dollars(6_000));
        assert_eq!(p.exemptions.mfj, Money::from_dollars(12_000));
        assert_eq!(p.exemptions.dependent, Money::from_dollars(1_500));
        assert!(!p.itemized_deductions.tier1_supported);

        let bad = PARAMS_TOML.replace("salt_cap =", "salt_limit =");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn itemized_deductions_trigger_unsupported_in_ty2026() {
        let m = module();
        assert_eq!(m.tax_year(), 2026);
        assert_eq!(m.form_required("ms.f80105", &Graph::new()), Some(false));

        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        g.set_value("ms.residency", Value::Enum("full_year_resident".into()));
        g.set_value(
            "ms.itemized.taxes",
            Value::Money(Money::from_dollars(15_000)),
        );

        assert!(g.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported
                && d.ids.iter().any(|id| id == "ms.itemized_deductions")
        }));
    }

    fn d(dollars: i64) -> Money {
        Money::from_dollars(dollars)
    }

    fn setup_ms_graph() -> Graph {
        let mut g = Graph::new();
        module().register_rules(&mut g).unwrap();
        g.recompute_all();
        g
    }

    #[test]
    fn forms_and_interview_include_tier2_schedules_and_questions() {
        let m = module();
        let form_ids: Vec<String> = m.forms().into_iter().map(|f| f.id).collect();
        for id in [
            "ms.f80105",
            "ms.f80107",
            "ms.f80108",
            "ms.f80205",
            "ms.f80160",
        ] {
            assert!(
                form_ids.contains(&id.to_string()),
                "missing form {id} in {form_ids:?}"
            );
            assert_eq!(m.form_required(id, &Graph::new()), Some(false));
        }

        let mut reg = InterviewRegistry::new();
        m.register_interview(&mut reg);
        for fact in [
            "ms.residency",
            "ms.nr.mixed_spousal_residency",
            "ms.f80205.ms_wages",
            "ms.f80205.ms_other_income",
            "ms.f80205.ms_adjustments",
            "ms.other_state_credit_claimed",
            "ms.ostc.other_state",
            "ms.ostc.qualifying_income",
            "ms.ostc.other_state_deductions",
            "ms.ostc.other_state_exemptions",
            "ms.ostc.tax_paid",
            "ms.ostc.is_local_or_foreign",
        ] {
            assert!(reg.asks(fact), "missing interview question for {fact}");
        }

        let mut g = setup_ms_graph();
        g.set_value("ms.residency", Value::Enum("full_year_resident".into()));
        g.set_value("ms.other_state_credit_claimed", Value::Bool(false));
        let fy_page = reg.get_page(Some("ms"), &g).unwrap();
        let fy_facts: Vec<&str> = fy_page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert!(!fy_facts.contains(&"ms.f80205.ms_wages"));
        assert!(!fy_facts.contains(&"ms.f80205.ms_other_income"));
        assert!(!fy_facts.contains(&"ms.f80205.ms_adjustments"));
        assert!(!fy_facts.contains(&"ms.nr.mixed_spousal_residency"));
        assert!(!fy_facts.contains(&"ms.ostc.other_state_deductions"));
        assert!(!fy_facts.contains(&"ms.ostc.other_state_exemptions"));
        assert!(!fy_facts.contains(&"ms.ostc.is_local_or_foreign"));

        g.set_value("ms.residency", Value::Enum("nonresident".into()));
        g.set_value("us.filing_status", Value::Enum("single".into()));
        let nr_single_page = reg.get_page(Some("ms"), &g).unwrap();
        let nr_single_facts: Vec<&str> = nr_single_page
            .questions
            .iter()
            .map(|q| q.fact.as_str())
            .collect();
        assert!(nr_single_facts.contains(&"ms.f80205.ms_wages"));
        assert!(nr_single_facts.contains(&"ms.f80205.ms_other_income"));
        assert!(nr_single_facts.contains(&"ms.f80205.ms_adjustments"));
        assert!(!nr_single_facts.contains(&"ms.nr.mixed_spousal_residency"));

        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        let nr_mfj_page = reg.get_page(Some("ms"), &g).unwrap();
        let nr_mfj_facts: Vec<&str> = nr_mfj_page
            .questions
            .iter()
            .map(|q| q.fact.as_str())
            .collect();
        assert!(nr_mfj_facts.contains(&"ms.nr.mixed_spousal_residency"));
        for q in &nr_mfj_page.questions {
            if matches!(
                q.fact.as_str(),
                "ms.f80205.ms_wages"
                    | "ms.f80205.ms_other_income"
                    | "ms.f80205.ms_adjustments"
                    | "ms.nr.mixed_spousal_residency"
            ) {
                assert_eq!(q.topic.as_deref(), Some("state_nonresident"));
            }
        }

        g.set_value("ms.residency", Value::Enum("full_year_resident".into()));
        g.set_value("ms.other_state_credit_claimed", Value::Bool(true));
        let ostc_page = reg.get_page(Some("ms"), &g).unwrap();
        let ostc_facts: Vec<&str> = ostc_page
            .questions
            .iter()
            .map(|q| q.fact.as_str())
            .collect();
        assert!(ostc_facts.contains(&"ms.ostc.other_state"));
        assert!(ostc_facts.contains(&"ms.ostc.qualifying_income"));
        assert!(ostc_facts.contains(&"ms.ostc.other_state_deductions"));
        assert!(ostc_facts.contains(&"ms.ostc.other_state_exemptions"));
        assert!(ostc_facts.contains(&"ms.ostc.tax_paid"));
        assert!(ostc_facts.contains(&"ms.ostc.is_local_or_foreign"));
        for q in ostc_page
            .questions
            .iter()
            .filter(|q| q.fact.starts_with("ms.ostc."))
        {
            assert_eq!(q.topic.as_deref(), Some("state_credits"));
        }
    }

    #[test]
    fn phase2_worked_examples_with_exact_rates_and_edge_cases() {
        // Worked Example 1: MS Nonresident (zero MS source)
        let mut g1 = setup_ms_graph();
        g1.set_value("us.filing_status", Value::Enum("single".into()));
        g1.set_value("ms.residency", Value::Enum("nonresident".into()));
        g1.set_value("us.f1040.l1z", Value::Money(d(100_000)));
        g1.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g1.set_value("us.w2.0.box16", Value::Money(d(100_000)));

        assert_eq!(g1.get_value("ms.f80205.l13a").as_money(), Some(Money::ZERO));
        assert_eq!(g1.get_value("ms.f80205.l13b").as_money(), Some(d(100_000)));
        assert_eq!(g1.get_value("ms.f80205.l13c").as_rate(), Some(Rate::ZERO));
        assert_eq!(g1.get_value("ms.f80205.l14b").as_money(), Some(Money::ZERO));
        assert_eq!(g1.get_value("ms.f80205.l15b").as_money(), Some(Money::ZERO));
        assert_eq!(g1.get_value("ms.f80205.l19").as_money(), Some(Money::ZERO));
        assert_eq!(g1.get_value("ms.f80205.l20").as_money(), Some(Money::ZERO));
        assert_eq!(g1.get_value("ms.summary.agi").as_money(), Some(Money::ZERO));
        assert_eq!(
            g1.get_value("ms.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        assert!(
            !g1.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // Worked Example 2: MS Nonresident (mixed TX + MS W-2s)
        let mut g2 = setup_ms_graph();
        g2.set_value("us.filing_status", Value::Enum("single".into()));
        g2.set_value("ms.residency", Value::Enum("nonresident".into()));
        g2.set_value("us.f1040.l1z", Value::Money(d(100_000)));
        g2.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g2.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g2.set_value("us.w2.1.box15", Value::Text("MS".into()));
        g2.set_value("us.w2.1.box16", Value::Money(d(40_000)));
        g2.set_value("us.w2.1.box17", Value::Money(d(1_300)));

        assert_eq!(g2.get_value("ms.f80205.l13a").as_money(), Some(d(40_000)));
        assert_eq!(g2.get_value("ms.f80205.l13b").as_money(), Some(d(100_000)));
        assert_eq!(
            g2.get_value("ms.f80205.l13c").as_rate(),
            Some(Rate::decimal("0.40000000").unwrap())
        );
        assert_eq!(g2.get_value("ms.f80205.l14b").as_money(), Some(d(920)));
        assert_eq!(g2.get_value("ms.f80205.l15b").as_money(), Some(d(2_400)));
        assert_eq!(g2.get_value("ms.f80205.l19").as_money(), Some(d(36_680)));
        assert_eq!(g2.get_value("ms.f80205.l20").as_money(), Some(d(1_067)));
        assert_eq!(g2.get_value("ms.summary.agi").as_money(), Some(d(40_000)));
        assert_eq!(
            g2.get_value("ms.summary.total_tax").as_money(),
            Some(d(1_067))
        );
        assert_eq!(
            g2.get_value("ms.summary.refund_or_owed").as_money(),
            Some(d(233))
        );
        assert!(
            !g2.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // Worked Example 3: MS Part-Year Resident (8-decimal ratio 0.33333333 & proration)
        let mut g3 = setup_ms_graph();
        g3.set_value("us.filing_status", Value::Enum("mfj".into()));
        g3.set_value("ms.residency", Value::Enum("part_year_resident".into()));
        g3.set_value("us.dependents.total", Value::Integer(2));
        g3.set_value("us.f1040.l1z", Value::Money(d(90_000)));
        g3.set_value("us.w2.0.box15", Value::Text("MS".into()));
        g3.set_value("us.w2.0.box16", Value::Money(d(30_000)));
        g3.set_value("us.w2.0.box17", Value::Money(d(500)));
        g3.set_value("us.w2.1.box15", Value::Text("GA".into()));
        g3.set_value("us.w2.1.box16", Value::Money(d(60_000)));

        assert_eq!(g3.get_value("ms.f80205.l13a").as_money(), Some(d(30_000)));
        assert_eq!(g3.get_value("ms.f80205.l13b").as_money(), Some(d(90_000)));
        assert_eq!(
            g3.get_value("ms.f80205.l13c").as_rate(),
            Some(Rate::decimal("0.33333333").unwrap())
        );
        assert_eq!(g3.get_value("ms.f80205.l14b").as_money(), Some(d(1_533)));
        assert_eq!(g3.get_value("ms.f80205.l15b").as_money(), Some(d(5_000)));
        assert_eq!(g3.get_value("ms.f80205.l19").as_money(), Some(d(23_467)));
        assert_eq!(g3.get_value("ms.f80205.l20").as_money(), Some(d(539)));
        assert_eq!(
            g3.get_value("ms.summary.total_tax").as_money(),
            Some(d(539))
        );
        assert_eq!(
            g3.get_value("ms.summary.refund_or_owed").as_money(),
            Some(d(-39))
        );
        assert!(
            !g3.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // Worked Example 4: MS Resident Form 80-160 (LA, MS rate-cap rule & 4-dec Line 5)
        let mut g4 = setup_ms_graph();
        g4.set_value("us.filing_status", Value::Enum("single".into()));
        g4.set_value("ms.residency", Value::Enum("full_year_resident".into()));
        g4.set_value("us.f1040.l1z", Value::Money(d(100_000)));
        g4.set_value("us.w2.0.box15", Value::Text("MS".into()));
        g4.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g4.set_value("us.w2.1.box15", Value::Text("LA".into()));
        g4.set_value("us.w2.1.box16", Value::Money(d(40_000)));
        g4.set_value("ms.other_state_credit_claimed", Value::Bool(true));
        g4.set_value("ms.ostc.other_state", Value::Text("LA".into()));
        g4.set_value("ms.ostc.qualifying_income", Value::Money(d(40_000)));
        g4.set_value("ms.ostc.other_state_deductions", Value::Money(d(12_838)));
        g4.set_value("ms.ostc.tax_paid", Value::Money(d(815)));

        assert_eq!(g4.get_value("ms.f80105.l16a").as_money(), Some(d(91_700)));
        assert_eq!(g4.get_value("ms.f80105.l17").as_money(), Some(d(3_268)));
        assert_eq!(g4.get_value("ms.f80160.l4").as_money(), Some(d(27_162)));
        assert_eq!(
            g4.get_value("ms.f80160.l5").as_rate(),
            Some(Rate::decimal("1.0000").unwrap())
        );
        assert_eq!(g4.get_value("ms.f80160.l6").as_money(), Some(Money::ZERO));
        assert_eq!(g4.get_value("ms.f80160.l7").as_money(), Some(d(686)));
        assert_eq!(g4.get_value("ms.f80160.l12").as_money(), Some(d(686)));
        assert_eq!(g4.get_value("ms.f80105.l18").as_money(), Some(d(686)));
        assert_eq!(g4.get_value("ms.f80105.l20").as_money(), Some(d(2_582)));
        assert_eq!(
            g4.get_value("ms.summary.total_tax").as_money(),
            Some(d(2_582))
        );
        assert!(
            !g4.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // Edge: Form 80-160 Line 4 <= $10,000 yields $0 credit (MS 0% first $10k bracket)
        g4.set_value("ms.ostc.other_state_exemptions", Value::Money(d(17_162)));
        assert_eq!(g4.get_value("ms.f80160.l4").as_money(), Some(d(10_000)));
        assert_eq!(g4.get_value("ms.f80160.l5").as_rate(), Some(Rate::ONE));
        assert_eq!(g4.get_value("ms.f80160.l7").as_money(), Some(Money::ZERO));
        assert_eq!(g4.get_value("ms.f80160.l12").as_money(), Some(Money::ZERO));

        // Edge: Form 80-160 Line 4 == $0 yields Line 5 = 0.0000; DC is allowed
        g4.set_value("ms.ostc.other_state", Value::Text("DC".into()));
        g4.set_value("ms.ostc.other_state_exemptions", Value::Money(d(30_000)));
        assert_eq!(g4.get_value("ms.f80160.l4").as_money(), Some(Money::ZERO));
        assert_eq!(g4.get_value("ms.f80160.l5").as_rate(), Some(Rate::ZERO));
        assert_eq!(g4.get_value("ms.f80160.l12").as_money(), Some(Money::ZERO));

        // Edge: PY fallback to us.f1040.l1z without W-2 state codes; 8-dec ratio caps at 1.0000
        // when l13b <= 0 < l13a and floors at 0.0000 when l13a <= 0
        let mut g_edge = setup_ms_graph();
        g_edge.set_value("us.filing_status", Value::Enum("single".into()));
        g_edge.set_value("ms.residency", Value::Enum("part_year_resident".into()));
        g_edge.set_value("us.f1040.l1z", Value::Money(d(50_000)));
        g_edge.set_value("us.f1040.l7a", Value::Money(d(-55_000)));
        assert_eq!(
            g_edge.get_value("ms.f80205.l13a").as_money(),
            Some(d(50_000))
        );
        assert_eq!(
            g_edge.get_value("ms.f80205.l13b").as_money(),
            Some(d(-5_000))
        );
        assert_eq!(
            g_edge.get_value("ms.f80205.l13c").as_rate(),
            Some(Rate::ONE)
        );

        g_edge.set_value("ms.f80205.ms_other_income", Value::Money(d(-60_000)));
        assert_eq!(
            g_edge.get_value("ms.f80205.l13a").as_money(),
            Some(d(-10_000))
        );
        assert_eq!(
            g_edge.get_value("ms.f80205.l13c").as_rate(),
            Some(Rate::ZERO)
        );
        assert_eq!(
            g_edge.get_value("ms.f80205.l14b").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(
            g_edge.get_value("ms.f80205.l15b").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(
            g_edge.get_value("ms.f80205.l19").as_money(),
            Some(Money::ZERO)
        );

        // Edge: Adjustment proration excludes us.sch1.l18, us.sch1.l23, NG/Reserve, and organ donation
        let mut g_adj = setup_ms_graph();
        g_adj.set_value("us.filing_status", Value::Enum("single".into()));
        g_adj.set_value("ms.residency", Value::Enum("nonresident".into()));
        g_adj.set_value("us.f1040.l1z", Value::Money(d(100_000)));
        g_adj.set_value("us.w2.0.box15", Value::Text("MS".into()));
        g_adj.set_value("us.w2.0.box16", Value::Money(d(40_000)));
        g_adj.set_value("us.w2.1.box15", Value::Text("TX".into()));
        g_adj.set_value("us.w2.1.box16", Value::Money(d(60_000)));
        g_adj.set_value("us.sch1.l20", Value::Money(d(5_000))); // prorated: 5000 * 0.4 = 2000
        g_adj.set_value("us.sch1.l18", Value::Money(d(1_000))); // unprorated
        g_adj.set_value(
            "ms.national_guard_reserve_exclusion",
            Value::Money(d(3_000)),
        ); // unprorated
        assert_eq!(
            g_adj.get_value("ms.f80205.l13a").as_money(),
            Some(d(38_000))
        );
        // Explicit override takes precedence
        g_adj.set_value("ms.f80205.ms_adjustments", Value::Money(d(2_500)));
        assert_eq!(
            g_adj.get_value("ms.f80205.l13a").as_money(),
            Some(d(37_500))
        );
    }

    #[test]
    fn f80160_and_scope_error_and_unsupported_guards() {
        let mut g = setup_ms_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("ms.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.f1040.l1z", Value::Money(d(100_000)));
        g.set_value("ms.other_state_credit_claimed", Value::Bool(true));
        g.set_value("ms.ostc.other_state", Value::Text("LA".into()));
        g.set_value("ms.ostc.qualifying_income", Value::Money(d(40_000)));
        g.set_value("ms.ostc.tax_paid", Value::Money(d(1_500)));

        // Both part_year_resident and nonresident claiming Form 80-160 emit Error + $0
        for res in ["part_year_resident", "nonresident"] {
            g.set_value("ms.residency", Value::Enum(res.into()));
            assert_eq!(g.get_value("ms.f80160.l12").as_money(), Some(Money::ZERO));
            assert_eq!(g.get_value("ms.f80105.l18").as_money(), Some(Money::ZERO));
            assert!(g.get_diagnostics().iter().any(|diag| {
                diag.severity == Severity::Error
                    && diag
                        .ids
                        .iter()
                        .any(|id| id == "ms.other_state_credit_claimed")
            }));
        }

        // Local/foreign flag emits Error + $0
        g.set_value("ms.residency", Value::Enum("full_year_resident".into()));
        g.set_value("ms.ostc.is_local_or_foreign", Value::Bool(true));
        assert_eq!(g.get_value("ms.f80160.l12").as_money(), Some(Money::ZERO));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "ms.ostc.is_local_or_foreign")
        }));

        // Foreign, territory, no-income-tax states, and MS-self emit Error + $0
        g.set_value("ms.ostc.is_local_or_foreign", Value::Bool(false));
        for bad_state in ["FOREIGN", "PR", "TX", "TN", "FL", "MS"] {
            g.set_value("ms.ostc.other_state", Value::Text(bad_state.into()));
            assert_eq!(g.get_value("ms.f80160.l12").as_money(), Some(Money::ZERO));
            assert!(g.get_diagnostics().iter().any(|diag| {
                diag.severity == Severity::Error
                    && diag.ids.iter().any(|id| id == "ms.ostc.other_state")
            }));
        }

        // Clear OSTC back to clean state
        g.set_value("ms.other_state_credit_claimed", Value::Bool(false));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // Mixed spousal residency triggers Unsupported in ms.scope
        g.set_value("ms.nr.mixed_spousal_residency", Value::Bool(true));
        assert_eq!(g.get_value("ms.scope").as_bool(), Some(false));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "ms.nr.mixed_spousal_residency")
        }));
        g.set_value("ms.nr.mixed_spousal_residency", Value::Bool(false));

        // Preserved Tier 1 ms.scope gates
        g.set_value("ms.combined_split_claimed", Value::Bool(true));
        assert_eq!(g.get_value("ms.scope").as_bool(), Some(false));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported
                && diag.ids.iter().any(|id| id == "ms.combined_split")
        }));
        g.set_value("ms.combined_split_claimed", Value::Bool(false));

        for fact_id in [
            "ms.macs_contribution",
            "ms.mpact_contribution",
            "ms.catastrophe_savings",
            "ms.first_time_home_buyer",
            "ms.able_contribution",
            "ms.form_80401_credits",
        ] {
            g.set_value(fact_id, Value::Money(d(100)));
            assert_eq!(g.get_value("ms.scope").as_bool(), Some(false));
            assert!(g.get_diagnostics().iter().any(|diag| {
                diag.severity == Severity::Unsupported && diag.ids.iter().any(|id| id == fact_id)
            }));
            g.set_value(fact_id, Value::Money(Money::ZERO));
        }
    }

    #[test]
    fn tier2_pynr_ostc_invariants_and_incremental_parity() {
        // Mirrors assert_tier2_pynr_and_ostc_invariants_for_year(2026, "ms")
        // 1. Zero-source nonresident
        let mut g_zero = setup_ms_graph();
        g_zero.set_value("us.filing_status", Value::Enum("single".into()));
        g_zero.set_value("ms.residency", Value::Enum("nonresident".into()));
        g_zero.set_value("us.f1040.l1z", Value::Money(d(100_000)));
        g_zero.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g_zero.set_value("us.w2.0.box16", Value::Money(d(100_000)));
        assert_eq!(
            g_zero.get_value("ms.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        assert!(
            !g_zero
                .get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // 2 & 3 & 4. Live incremental graph across residency & OSTC toggles
        let mut live = setup_ms_graph();
        live.set_value("us.filing_status", Value::Enum("single".into()));
        live.set_value("ms.residency", Value::Enum("full_year_resident".into()));
        live.set_value("us.f1040.l1z", Value::Money(d(100_000)));
        live.set_value("us.w2.0.box15", Value::Text("MS".into()));
        live.set_value("us.w2.0.box16", Value::Money(d(100_000)));
        live.set_value("us.w2.0.box17", Value::Money(d(3_500)));

        let resident_tax = live.get_value("ms.summary.total_tax").as_money().unwrap();
        assert!(resident_tax > Money::ZERO);

        // Toggle to full-source nonresident: 0 < nr_tax <= resident_tax
        live.set_value("ms.residency", Value::Enum("nonresident".into()));
        let mut cold = live.clone();
        cold.recompute_all();
        assert_eq!(
            live.get_value("ms.summary.total_tax"),
            cold.get_value("ms.summary.total_tax")
        );
        assert_eq!(
            live.get_value("ms.summary.agi"),
            cold.get_value("ms.summary.agi")
        );
        let nr_tax = live.get_value("ms.summary.total_tax").as_money().unwrap();
        assert!(nr_tax > Money::ZERO && nr_tax <= resident_tax);

        // Toggle to part-year resident
        live.set_value("ms.residency", Value::Enum("part_year_resident".into()));
        let mut cold_py = live.clone();
        cold_py.recompute_all();
        assert_eq!(
            live.get_value("ms.summary.total_tax"),
            cold_py.get_value("ms.summary.total_tax")
        );

        // Toggle back to full-year resident and apply OSTC ($40k NY, $3k tax paid)
        live.set_value("ms.residency", Value::Enum("full_year_resident".into()));
        live.set_value("ms.other_state_credit_claimed", Value::Bool(true));
        live.set_value("ms.ostc.other_state", Value::Text("NY".into()));
        live.set_value("ms.ostc.qualifying_income", Value::Money(d(40_000)));
        live.set_value("ms.ostc.tax_paid", Value::Money(d(3_000)));
        let mut cold_ostc = live.clone();
        cold_ostc.recompute_all();
        assert_eq!(
            live.get_value("ms.summary.total_tax"),
            cold_ostc.get_value("ms.summary.total_tax")
        );
        let net_with_ostc = live.get_value("ms.summary.total_tax").as_money().unwrap();
        assert!(net_with_ostc >= Money::ZERO && net_with_ostc < resident_tax);
        assert!(
            !live
                .get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );

        // Clear OSTC back off
        live.set_value("ms.other_state_credit_claimed", Value::Bool(false));
        let mut cold_clear = live.clone();
        cold_clear.recompute_all();
        assert_eq!(
            live.get_value("ms.summary.total_tax"),
            cold_clear.get_value("ms.summary.total_tax")
        );
        assert_eq!(
            live.get_value("ms.summary.total_tax").as_money(),
            Some(resident_tax)
        );
    }

    #[test]
    fn ms_fixtures_match_expected_outputs_and_boundaries() {
        use std::collections::BTreeSet;
        use std::fs;
        use std::path::Path;
        use t4a_model::Scenario;

        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("fixtures")
            .join("states")
            .join("2026")
            .join("ms");

        let mut files: Vec<_> = fs::read_dir(&dir)
            .expect("ms fixtures dir")
            .filter_map(|e| {
                let p = e.ok()?.path();
                (p.extension().and_then(|ext| ext.to_str()) == Some("toml")).then_some(p)
            })
            .collect();
        files.sort();
        assert!(
            files.len() >= 8,
            "expected >= 8 ms fixtures, found {}",
            files.len()
        );

        let (base_graph, base_interview) = crate::cached_fed_state_graph("ms", module().as_ref());

        for path in files {
            let src = fs::read_to_string(&path).unwrap();
            let scenario = Scenario::from_toml_str(&src)
                .unwrap_or_else(|e| panic!("invalid {}: {e}", path.display()));
            let mut g = base_graph.clone();
            scenario.populate_graph(&mut g);

            let mut diags = g.get_diagnostics();
            let facts = scenario.to_graph_facts();
            diags.extend(base_interview.unread_fact_errors(&g, facts.keys()));

            let errors: Vec<_> = diags
                .iter()
                .filter(|d| d.severity == Severity::Error)
                .collect();
            assert!(
                errors.is_empty(),
                "{}: unexpected Severity::Error: {errors:#?}",
                path.display()
            );

            let actual_unsup: BTreeSet<String> = diags
                .iter()
                .filter(|d| d.severity == Severity::Unsupported)
                .flat_map(|d| d.ids.iter().cloned())
                .collect();
            let expected_unsup: BTreeSet<String> =
                scenario.meta.expected_unsupported.iter().cloned().collect();
            assert_eq!(
                actual_unsup,
                expected_unsup,
                "{}: unsupported mismatch",
                path.display()
            );

            for (line_id, expected_str) in &scenario.expected {
                let actual = match g.get_value(line_id) {
                    Value::Absent => "<absent>".to_string(),
                    Value::Money(m) => {
                        if m.cents() % 100 == 0 {
                            (m.cents() / 100).to_string()
                        } else {
                            m.to_string()
                        }
                    }
                    Value::Integer(i) => i.to_string(),
                    Value::Bool(b) => b.to_string(),
                    Value::Text(s) | Value::Enum(s) => s.clone(),
                    Value::Date(d) => d.to_string(),
                    Value::Rate(r) => format!("{r:?}"),
                };
                assert_eq!(
                    &actual,
                    expected_str,
                    "{}: mismatch at {line_id}",
                    path.display()
                );
            }
        }
    }
}
