//! Missouri TY2025 individual income tax module (`mo` — Form MO-1040, Form MO-A, Form MO-WFTC).
//!
//! Implements Tier 1 full-year resident core for Missouri Form MO-1040
//! (`StateTaxRegime::Progressive` via `eval_brackets`) per
//! `research/specs/2025/mo/resident.md` and `params/mo.toml`:
//! - Federal AGI starting point (`us.f1040.l11a`) with `12 CSR 10-2.710` `$0` floor and
//!   Married Filing Combined (`Y`/`S`) income split + percentage proration (`l7y`/`l7s`)
//! - Form MO-A Part 1 additions (non-MO municipal bond interest `l1`) and subtractions (U.S. govt
//!   obligations `l8`, state tax refund `l9`, military retirement `l10`, railroad retirement `l11`,
//!   MOST 529 `l12`, ABLE `l15`, and TY2025 100% Capital Gain subtraction `l18`)
//! - Form MO-A Part 2 Missouri itemized deductions (FICA SS/RRTA/Medicare/SE taxes added, net
//!   state/local income taxes subtracted)
//! - Form MO-A Part 3 pension and Social Security exemptions (100% Social Security age 62+ / SSDI,
//!   `$47,633` public pension minus SS exemption, `$6,000` private pension phased out above
//!   `$25k/$32k/$16k` MAGI)
//! - Federal Income Tax Deduction (`35%/25%/15%/5%/0%` capped at `$5,000` / `$10,000`),
//!   Missouri Standard Deduction (`$15,750/$23,625/$31,500` + age/blind), `$1,400` HoH/QW
//!   additional exemption (`l15`)
//! - TY2025 progressive tax brackets (`0%` up to `$1,313`, `2.0%`–`4.7%` over `$9,191`) applied
//!   separately to `l29y` and `l29s`
//! - Form MO-WFTC Missouri Working Family Tax Credit (`20%` of federal EIC, nonrefundable,
//!   `$4,400` investment income limit)
//! - Missouri W-2 / 1099 / W-2G withholding (`Box 15 == "MO"`), estimated/extension payments, and
//!   explicit `Unsupported` scope gates (`mo.scope`).

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateCover, StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    Bracket, STATE_1099_WITHHOLDING_DEPS, STATE_W2_WITHHOLDING_DEPS, deserialize_percent_rate,
    eval_brackets, register_tier1_resident_interview, sum_state_1099_withholding,
    sum_state_w2_withholding,
};

/// Verbatim Missouri TY2025 parameter file.
pub const PARAMS_TOML: &str = include_str!("../params/mo.toml");

const C_MO1040: &str = "modor.f1040.2025 pp.1-5; modor.i1040.2025 pp.3-11";
const C_MOA: &str = "modor.moa.2025 pp.1-3; modor.i1040.2025 pp.12-17";
const C_FED_DED: &str = "modor.f1040.2025 p.2 Lines 9-13; modor.i1040.2025 pp.7-8; RSMo § 143.171";
const C_TAX: &str = "modor.taxchart.2025 p.1; modor.i1040.2025 p.21; RSMo § 143.011";
const C_PAYMENTS: &str = "modor.f1040.2025 pp.3-5 Lines 37-56; modor.i1040.2025 pp.10-11";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FilingStatus {
    Single,
    Mfj,
    Mfs,
    Hoh,
    Qss,
}

impl FilingStatus {
    fn from_ctx(ctx: &EvalContext) -> Self {
        match ctx.get_str("us.filing_status") {
            Some("mfj") => Self::Mfj,
            Some("mfs") => Self::Mfs,
            Some("hoh") => Self::Hoh,
            Some("qss") => Self::Qss,
            _ => Self::Single,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ByStatus<T> {
    pub single: T,
    pub mfj: T,
    pub mfs: T,
    pub hoh: T,
    pub qss: T,
}

impl<T> ByStatus<T> {
    fn get(&self, status: FilingStatus) -> &T {
        match status {
            FilingStatus::Single => &self.single,
            FilingStatus::Mfj => &self.mfj,
            FilingStatus::Mfs => &self.mfs,
            FilingStatus::Hoh => &self.hoh,
            FilingStatus::Qss => &self.qss,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaxBracketsParams {
    pub source: String,
    pub note: String,
    pub single: Vec<Bracket>,
    pub mfj: Vec<Bracket>,
    pub mfs: Vec<Bracket>,
    pub hoh: Vec<Bracket>,
    pub qss: Vec<Bracket>,
}

impl TaxBracketsParams {
    fn for_status(&self, status: FilingStatus) -> &[Bracket] {
        match status {
            FilingStatus::Single => &self.single,
            FilingStatus::Mfj => &self.mfj,
            FilingStatus::Mfs => &self.mfs,
            FilingStatus::Hoh => &self.hoh,
            FilingStatus::Qss => &self.qss,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandardDeductionParams {
    pub source: String,
    pub note: String,
    pub basic: ByStatus<Money>,
    pub additional_unmarried: Money,
    pub additional_married: Money,
    pub aged_born_before: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdditionalExemptionParams {
    pub source: String,
    pub note: String,
    pub hoh_qss: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FederalTaxDedTier {
    pub max_agi: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FederalTaxDeductionParams {
    pub source: String,
    pub note: String,
    pub cap: ByStatus<Money>,
    pub tiers: Vec<FederalTaxDedTier>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetirementExemptionParams {
    pub source: String,
    pub note: String,
    pub public_pension_max_ss_benefit: Money,
    pub private_pension_max_per_spouse: Money,
    pub private_pension_magi_threshold: ByStatus<Money>,
    pub social_security_min_age: i32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapitalGainsParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub exclusion_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemizedDeductionParams {
    pub source: String,
    pub note: String,
    pub ss_tax_cap_per_spouse: Money,
    pub rr_tier1_cap_per_spouse: Money,
    pub rr_tier2_cap_per_spouse: Money,
    pub salt_worksheet_trigger: ByStatus<Money>,
    pub salt_agi_worksheet_trigger: ByStatus<Money>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkingFamilyTaxCreditParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
    pub investment_income_limit: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FilingRequirementsParams {
    pub source: String,
    pub resident_min_agi: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EducationAndAbleParams {
    pub source: String,
    pub most_529_limit: ByStatus<Money>,
    pub able_limit: ByStatus<Money>,
}

/// Verified TY2025 Missouri tax parameters from `params/mo.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub tax_brackets: TaxBracketsParams,
    pub standard_deduction: StandardDeductionParams,
    pub additional_exemption: AdditionalExemptionParams,
    pub federal_tax_deduction: FederalTaxDeductionParams,
    pub retirement_exemption: RetirementExemptionParams,
    pub capital_gains: CapitalGainsParams,
    pub itemized_deduction: ItemizedDeductionParams,
    pub working_family_tax_credit: WorkingFamilyTaxCreditParams,
    pub filing_requirements: FilingRequirementsParams,
    pub education_and_able: EducationAndAbleParams,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/mo.toml"))
    }
}

fn node(
    g: &mut Graph,
    id: impl Into<String>,
    label: impl Into<String>,
    formula: impl Into<String>,
    citation: impl Into<String>,
    deps: &[&str],
    compute: impl Fn(&EvalContext) -> Value + Send + Sync + 'static,
) -> Result<(), GraphError> {
    g.register_derived(DerivedNodeDef::new(
        id,
        label,
        formula,
        vec![Citation::new(citation)],
        deps.iter().map(|&s| s.to_string()).collect(),
        compute,
    ))
}

fn money_node(
    g: &mut Graph,
    id: impl Into<String>,
    label: impl Into<String>,
    formula: impl Into<String>,
    citation: impl Into<String>,
    deps: &[&str],
    compute: impl Fn(&EvalContext) -> Money + Send + Sync + 'static,
) -> Result<(), GraphError> {
    node(g, id, label, formula, citation, deps, move |ctx| {
        Value::Money(compute(ctx))
    })
}

fn doc_bases(ctx: &EvalContext, kind: &str) -> BTreeSet<String> {
    ctx.query(&format!("us.{kind}.*.**"))
        .into_iter()
        .filter_map(|(id, _)| {
            let idx = id.split('.').nth(2)?;
            idx.parse::<usize>().ok()?;
            Some(id.split('.').take(3).collect::<Vec<_>>().join("."))
        })
        .collect()
}

fn doc_owner_is_spouse(ctx: &EvalContext, base: &str) -> bool {
    ctx.get_str(&format!("{base}.owner")) == Some("spouse")
}

fn sum_owner_box_pair(ctx: &EvalContext, kind: &str, box_field: &str) -> (Money, Money) {
    let mut y = Money::ZERO;
    let mut s = Money::ZERO;
    for base in doc_bases(ctx, kind) {
        let amt = ctx.get_money(&format!("{base}.{box_field}")).non_negative();
        if doc_owner_is_spouse(ctx, &base) {
            s += amt;
        } else {
            y += amt;
        }
    }
    (y, s)
}

fn allocate_mfc_fagi(ctx: &EvalContext) -> (Money, Money) {
    let fagi = ctx
        .get_money("us.f1040.l11a")
        .non_negative()
        .round_dollars();
    if FilingStatus::from_ctx(ctx) != FilingStatus::Mfj {
        return (fagi, Money::ZERO);
    }

    let y_present = !ctx.get("mo.f1040.l1y.input").is_absent();
    let s_present = !ctx.get("mo.f1040.l1s.input").is_absent();
    if y_present && s_present {
        return (
            ctx.get_money("mo.f1040.l1y.input")
                .non_negative()
                .round_dollars(),
            ctx.get_money("mo.f1040.l1s.input")
                .non_negative()
                .round_dollars(),
        );
    }
    if y_present {
        let y = ctx
            .get_money("mo.f1040.l1y.input")
            .non_negative()
            .round_dollars();
        return (y, (fagi - y).non_negative());
    }
    if s_present {
        let s = ctx
            .get_money("mo.f1040.l1s.input")
            .non_negative()
            .round_dollars();
        return ((fagi - s).non_negative(), s);
    }

    if fagi.is_zero() {
        return (Money::ZERO, Money::ZERO);
    }

    let (w2_y, w2_s) = sum_owner_box_pair(ctx, "w2", "box1");
    let (int_y, int_s) = sum_owner_box_pair(ctx, "1099-int", "box1");
    let (div_y, div_s) = sum_owner_box_pair(ctx, "1099-div", "box1a");
    let (nec_y, nec_s) = sum_owner_box_pair(ctx, "1099-nec", "box1");
    let (g_y, g_s) = sum_owner_box_pair(ctx, "1099-g", "box1");
    let (ssa_y, ssa_s) = sum_owner_box_pair(ctx, "ssa-1099", "box5");

    let mut r_y = Money::ZERO;
    let mut r_s = Money::ZERO;
    for base in doc_bases(ctx, "1099-r") {
        let amt = if !ctx.get(&format!("{base}.box2a")).is_absent() {
            ctx.get_money(&format!("{base}.box2a"))
        } else {
            ctx.get_money(&format!("{base}.box1"))
        }
        .non_negative();
        if doc_owner_is_spouse(ctx, &base) {
            r_s += amt;
        } else {
            r_y += amt;
        }
    }

    let mut misc_y = Money::ZERO;
    let mut misc_s = Money::ZERO;
    for base in doc_bases(ctx, "1099-misc") {
        let amt = (ctx.get_money(&format!("{base}.box1"))
            + ctx.get_money(&format!("{base}.box2"))
            + ctx.get_money(&format!("{base}.box3")))
        .non_negative();
        if doc_owner_is_spouse(ctx, &base) {
            misc_s += amt;
        } else {
            misc_y += amt;
        }
    }

    let cg_pos = ctx.get_money("us.f1040.l7a").non_negative();
    let doc_y = w2_y + int_y + div_y + nec_y + g_y + ssa_y + r_y + misc_y + cg_pos;
    let doc_s = w2_s + int_s + div_s + nec_s + g_s + ssa_s + r_s + misc_s;
    let doc_total = doc_y + doc_s;

    if doc_total.is_zero() || doc_s.is_zero() {
        (fagi, Money::ZERO)
    } else if doc_y.is_zero() {
        (Money::ZERO, fagi)
    } else {
        let ratio = doc_y.ratio(doc_total).unwrap_or(Rate::ONE);
        let y = fagi.mul_rate(ratio).round_dollars().min(fagi);
        (y, (fagi - y).non_negative())
    }
}

fn allocate_ss_taxable_ys(ctx: &EvalContext) -> (Money, Money) {
    let taxable_ss = ctx.get_money("us.f1040.l6b").non_negative().round_dollars();
    if taxable_ss.is_zero() {
        return (Money::ZERO, Money::ZERO);
    }
    if FilingStatus::from_ctx(ctx) != FilingStatus::Mfj {
        return (taxable_ss, Money::ZERO);
    }
    let (ssa_y, ssa_s) = sum_owner_box_pair(ctx, "ssa-1099", "box5");
    let total_ssa = ssa_y + ssa_s;
    if total_ssa.is_zero() || ssa_s.is_zero() {
        (taxable_ss, Money::ZERO)
    } else if ssa_y.is_zero() {
        (Money::ZERO, taxable_ss)
    } else {
        let ratio = ssa_y.ratio(total_ssa).unwrap_or(Rate::ONE);
        let y = taxable_ss.mul_rate(ratio).round_dollars().min(taxable_ss);
        (y, (taxable_ss - y).non_negative())
    }
}

fn is_age_at_least(ctx: &EvalContext, person: &str, min_age: i32) -> bool {
    ctx.get_date(&format!("us.{person}.dob"))
        .is_some_and(|dob| dob.age_on(2025, 12, 31) >= min_age)
}

fn mfc_pct_y_int(l5y: Money, l5s: Money, l6: Money) -> i128 {
    if l6 <= Money::ZERO || (l5s <= Money::ZERO && l5y > Money::ZERO) {
        return 100;
    }
    if l5y <= Money::ZERO && l5s > Money::ZERO {
        return 0;
    }
    let num = i128::from(l5y.cents()) * 100;
    let den = i128::from(l6.cents());
    ((2 * num + den) / (2 * den)).clamp(0, 100)
}

fn is_active_unsupported_value(val: &Value) -> bool {
    if val.is_absent() {
        return false;
    }
    if let Some(b) = val.as_bool() {
        return b;
    }
    if let Some(m) = val.as_money() {
        return m > Money::ZERO;
    }
    if let Some(i) = val.as_integer() {
        return i != 0;
    }
    if let Some(s) = val.as_str() {
        let trimmed = s.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("false") {
            return false;
        }
        if let Ok(m) = trimmed.parse::<Money>() {
            return m > Money::ZERO;
        }
        return true;
    }
    true
}

fn has_missing_state_withholding(ctx: &EvalContext) -> bool {
    let doc_checks: &[(&str, &str, &str)] = &[
        ("us.w2.*.box17", ".box17", ".box15"),
        ("us.w2g.*.box15", ".box15", ".box13"),
        ("us.1099-r.*.box14", ".box14", ".box15"),
        ("us.1099-int.*.box17", ".box17", ".box15"),
        ("us.1099-div.*.box16", ".box16", ".box14"),
        ("us.1099-misc.*.box16", ".box16", ".box17"),
        ("us.1099-nec.*.box5", ".box5", ".box6"),
        ("us.1099-oid.*.box14", ".box14", ".box12"),
        ("us.1099-k.*.box8", ".box8", ".box6"),
    ];
    for &(pattern, amt_suffix, state_suffix) in doc_checks {
        for (id, val) in ctx.query(pattern) {
            if val.as_money().unwrap_or(Money::ZERO) > Money::ZERO
                && let Some(prefix) = id.strip_suffix(amt_suffix)
            {
                let st_id = format!("{prefix}{state_suffix}");
                if ctx.get_str(&st_id).is_none_or(|s| s.trim().is_empty()) {
                    return true;
                }
            }
        }
    }
    false
}

fn has_mo_local_w2_withholding(ctx: &EvalContext) -> bool {
    for (id, val) in ctx.query("us.w2.*.box19") {
        if val.as_money().unwrap_or(Money::ZERO) > Money::ZERO
            && let Some(prefix) = id.strip_suffix(".box19")
        {
            let st_is_mo = ctx
                .get_str(&format!("{prefix}.box15"))
                .is_some_and(|s| s.trim().eq_ignore_ascii_case("MO"));
            let locality = ctx
                .get_str(&format!("{prefix}.box20"))
                .unwrap_or("")
                .trim()
                .to_ascii_uppercase();
            if st_is_mo || matches!(locality.as_str(), "STL" | "ST LOUIS" | "KC" | "KANSAS CITY") {
                return true;
            }
        }
    }
    false
}

fn register_mo_moa_part1(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    let edu_cite = p.education_and_able.source.clone();
    let cg_cite = p.capital_gains.source.clone();

    money_node(
        g,
        "mo.moa.p1.l1.y",
        "Non-Missouri state and local bond interest (Yourself)",
        "mo.moa.l1.input",
        C_MOA,
        &["mo.moa.l1.input"],
        |ctx| {
            ctx.get_money("mo.moa.l1.input")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "mo.moa.p1.l1.s",
        "Non-Missouri state and local bond interest (Spouse)",
        "mo.moa.l1.spouse if mfj, else $0",
        C_MOA,
        &["us.filing_status", "mo.moa.l1.spouse"],
        |ctx| {
            if FilingStatus::from_ctx(ctx) == FilingStatus::Mfj {
                ctx.get_money("mo.moa.l1.spouse")
                    .non_negative()
                    .round_dollars()
            } else {
                Money::ZERO
            }
        },
    )?;

    for (line, label, input) in [
        (
            "l2",
            "Partnership/fiduciary/S-corp additions",
            "mo.moa.l2.input",
        ),
        (
            "l3",
            "Nonqualified 529 (MOST) distributions",
            "mo.moa.l3.input",
        ),
        ("l4", "Nonqualified ABLE distributions", "mo.moa.l4.input"),
        (
            "l5",
            "Food pantry tax credit deduction addback",
            "mo.moa.l5.input",
        ),
        ("l6", "Nonresident property tax addback", "mo.moa.l6.input"),
    ] {
        for col in ["y", "s"] {
            let inp = input.to_string();
            money_node(
                g,
                format!("mo.moa.p1.{line}.{col}"),
                label,
                "$0 in Tier 1 (unsupported if supplied > 0)",
                C_MOA,
                &[input],
                move |ctx| {
                    let _ = ctx.get_money(&inp);
                    Money::ZERO
                },
            )?;
        }
    }

    for col in ["y", "s"] {
        let l1 = format!("mo.moa.p1.l1.{col}");
        let l2 = format!("mo.moa.p1.l2.{col}");
        let l3 = format!("mo.moa.p1.l3.{col}");
        let l4 = format!("mo.moa.p1.l4.{col}");
        let l5 = format!("mo.moa.p1.l5.{col}");
        let l6 = format!("mo.moa.p1.l6.{col}");
        let (l1c, l2c, l3c, l4c, l5c, l6c) = (
            l1.clone(),
            l2.clone(),
            l3.clone(),
            l4.clone(),
            l5.clone(),
            l6.clone(),
        );
        money_node(
            g,
            format!("mo.moa.p1.l7.{col}"),
            format!("Total Missouri additions ({})", col.to_uppercase()),
            format!("sum(mo.moa.p1.l1..l6.{col})"),
            C_MOA,
            &[&l1, &l2, &l3, &l4, &l5, &l6],
            move |ctx| {
                ctx.get_money(&l1c)
                    + ctx.get_money(&l2c)
                    + ctx.get_money(&l3c)
                    + ctx.get_money(&l4c)
                    + ctx.get_money(&l5c)
                    + ctx.get_money(&l6c)
            },
        )?;
    }

    money_node(
        g,
        "mo.moa.p1.l8.y",
        "Exempt U.S. government obligations interest (Yourself)",
        "max(0, sum(1099-int.*.box3 + 1099-oid.*.box8 for taxpayer) - mo.moa.l8.excluded)",
        C_MOA,
        &[
            "us.filing_status",
            "us.1099-int.*.**",
            "us.1099-oid.*.**",
            "mo.moa.l8.excluded",
        ],
        |ctx| {
            let is_mfj = FilingStatus::from_ctx(ctx) == FilingStatus::Mfj;
            let (int_y, int_s) = sum_owner_box_pair(ctx, "1099-int", "box3");
            let (oid_y, oid_s) = sum_owner_box_pair(ctx, "1099-oid", "box8");
            let gross = if is_mfj {
                int_y + oid_y
            } else {
                int_y + int_s + oid_y + oid_s
            };
            let excl = ctx.get_money("mo.moa.l8.excluded").non_negative();
            (gross - excl).non_negative().round_dollars()
        },
    )?;

    money_node(
        g,
        "mo.moa.p1.l8.s",
        "Exempt U.S. government obligations interest (Spouse)",
        "sum(1099-int.*.box3 + 1099-oid.*.box8 for spouse) if mfj",
        C_MOA,
        &["us.filing_status", "us.1099-int.*.**", "us.1099-oid.*.**"],
        |ctx| {
            if FilingStatus::from_ctx(ctx) != FilingStatus::Mfj {
                return Money::ZERO;
            }
            let (_, int_s) = sum_owner_box_pair(ctx, "1099-int", "box3");
            let (_, oid_s) = sum_owner_box_pair(ctx, "1099-oid", "box8");
            (int_s + oid_s).non_negative().round_dollars()
        },
    )?;

    money_node(
        g,
        "mo.moa.p1.l9.y",
        "State income tax refund subtraction (Yourself)",
        "us.sch1.l1",
        C_MOA,
        &["us.sch1.l1"],
        |ctx| ctx.get_money("us.sch1.l1").non_negative().round_dollars(),
    )?;

    money_node(
        g,
        "mo.moa.p1.l9.s",
        "State income tax refund subtraction (Spouse)",
        "$0",
        C_MOA,
        &[],
        |_| Money::ZERO,
    )?;

    money_node(
        g,
        "mo.moa.p1.l10.y",
        "Military retirement benefits (Yourself)",
        "mo.moa.l10.input",
        C_MOA,
        &["mo.moa.l10.input"],
        |ctx| {
            ctx.get_money("mo.moa.l10.input")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "mo.moa.p1.l10.s",
        "Military retirement benefits (Spouse)",
        "mo.moa.l10.spouse if mfj",
        C_MOA,
        &["us.filing_status", "mo.moa.l10.spouse"],
        |ctx| {
            if FilingStatus::from_ctx(ctx) == FilingStatus::Mfj {
                ctx.get_money("mo.moa.l10.spouse")
                    .non_negative()
                    .round_dollars()
            } else {
                Money::ZERO
            }
        },
    )?;

    money_node(
        g,
        "mo.moa.p1.l11.y",
        "Railroad retirement benefits (Yourself)",
        "mo.moa.l11.rrb",
        C_MOA,
        &["mo.moa.l11.rrb"],
        |ctx| {
            ctx.get_money("mo.moa.l11.rrb")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "mo.moa.p1.l11.s",
        "Railroad retirement benefits (Spouse)",
        "mo.moa.l11.rrb.spouse if mfj",
        C_MOA,
        &["us.filing_status", "mo.moa.l11.rrb.spouse"],
        |ctx| {
            if FilingStatus::from_ctx(ctx) == FilingStatus::Mfj {
                ctx.get_money("mo.moa.l11.rrb.spouse")
                    .non_negative()
                    .round_dollars()
            } else {
                Money::ZERO
            }
        },
    )?;

    let edu_529 = p.education_and_able.clone();
    money_node(
        g,
        "mo.moa.p1.l12.y",
        "Qualified 529 (MOST) contributions (Yourself)",
        "min(mo.moa.l12.input, $8,000/$16,000)",
        edu_cite.clone(),
        &["us.filing_status", "mo.moa.l12.input"],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let limit = *edu_529.most_529_limit.get(status);
            ctx.get_money("mo.moa.l12.input")
                .non_negative()
                .min(limit)
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "mo.moa.p1.l12.s",
        "Qualified 529 (MOST) contributions (Spouse)",
        "$0 (combined cap applied on Yourself column)",
        edu_cite.clone(),
        &[],
        |_| Money::ZERO,
    )?;

    for (line, label, input) in [
        (
            "l13",
            "Qualified health insurance deduction (Form 5695)",
            "mo.moa.l13.input",
        ),
        (
            "l14",
            "Missouri depreciation adjustment",
            "mo.moa.l14.input",
        ),
        (
            "l16",
            "Agricultural disaster relief subtraction",
            "mo.moa.l16.input",
        ),
        (
            "l17",
            "20% Missouri business income deduction",
            "mo.moa.l17.input",
        ),
    ] {
        for col in ["y", "s"] {
            let inp = input.to_string();
            money_node(
                g,
                format!("mo.moa.p1.{line}.{col}"),
                label,
                "$0 in Tier 1 (unsupported if supplied > 0)",
                C_MOA,
                &[input],
                move |ctx| {
                    let _ = ctx.get_money(&inp);
                    Money::ZERO
                },
            )?;
        }
    }

    let edu_able = p.education_and_able.clone();
    money_node(
        g,
        "mo.moa.p1.l15.y",
        "Qualified ABLE account contributions (Yourself)",
        "min(mo.moa.l15.input, $8,000/$16,000)",
        edu_cite,
        &["us.filing_status", "mo.moa.l15.input"],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let limit = *edu_able.able_limit.get(status);
            ctx.get_money("mo.moa.l15.input")
                .non_negative()
                .min(limit)
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "mo.moa.p1.l15.s",
        "Qualified ABLE account contributions (Spouse)",
        "$0 (combined cap applied on Yourself column)",
        C_MOA,
        &[],
        |_| Money::ZERO,
    )?;

    let cg_rate = p.capital_gains.exclusion_rate;
    money_node(
        g,
        "mo.moa.p1.l18.y",
        "Capital gain subtraction (Yourself, TY2025)",
        "max(0, us.f1040.l7a) * 100%",
        cg_cite,
        &["us.f1040.l7a"],
        move |ctx| {
            ctx.get_money("us.f1040.l7a")
                .non_negative()
                .mul_rate(cg_rate)
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "mo.moa.p1.l18.s",
        "Capital gain subtraction (Spouse, TY2025)",
        "$0 (allocated on Yourself column matching capital gain attribution)",
        C_MOA,
        &[],
        |_| Money::ZERO,
    )?;

    for col in ["y", "s"] {
        let deps: Vec<String> = (8..=18).map(|n| format!("mo.moa.p1.l{n}.{col}")).collect();
        let dep_refs: Vec<&str> = deps.iter().map(String::as_str).collect();
        let captured = deps.clone();
        money_node(
            g,
            format!("mo.moa.p1.l19.{col}"),
            format!("Total Missouri subtractions ({})", col.to_uppercase()),
            format!("sum(mo.moa.p1.l8..l18.{col})"),
            C_MOA,
            &dep_refs,
            move |ctx| captured.iter().map(|id| ctx.get_money(id)).sum(),
        )?;
    }

    Ok(())
}

fn register_mo_moa_part2_and_part3(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    let ret = p.retirement_exemption.clone();
    let ret_cite = ret.source.clone();
    let item = p.itemized_deduction.clone();
    let item_cite = item.source.clone();

    // Form MO-A Part 2: Missouri Itemized Deductions
    money_node(
        g,
        "mo.moa.p2.total",
        "Missouri itemized deductions (Form MO-A Part 2)",
        "us.scha.l17 + capped FICA/RRTA/SE taxes - net state/local income taxes",
        item_cite,
        &[
            "us.filing_status",
            "us.scha.l17",
            "us.scha.l5a",
            "us.scha.l5d",
            "us.scha.l5e",
            "us.w2.*.**",
            "us.sch1.l15",
            "mo.moa.p2.rr_tier1",
            "mo.moa.p2.rr_tier2",
        ],
        move |ctx| {
            let base = ctx.get_money("us.scha.l17").non_negative();
            if base.is_zero() {
                return Money::ZERO;
            }
            let is_mfj = FilingStatus::from_ctx(ctx) == FilingStatus::Mfj;
            let (ss_y, ss_s) = sum_owner_box_pair(ctx, "w2", "box4");
            let ss_tax = if is_mfj {
                ss_y.min(item.ss_tax_cap_per_spouse) + ss_s.min(item.ss_tax_cap_per_spouse)
            } else {
                (ss_y + ss_s).min(item.ss_tax_cap_per_spouse)
            };
            let (med_y, med_s) = sum_owner_box_pair(ctx, "w2", "box6");
            let medicare = med_y + med_s;
            let se_tax = ctx.get_money("us.sch1.l15").non_negative();
            let rr_cap1 = if is_mfj {
                Money::from_cents(item.rr_tier1_cap_per_spouse.cents() * 2)
            } else {
                item.rr_tier1_cap_per_spouse
            };
            let rr_cap2 = if is_mfj {
                Money::from_cents(item.rr_tier2_cap_per_spouse.cents() * 2)
            } else {
                item.rr_tier2_cap_per_spouse
            };
            let rrta = ctx
                .get_money("mo.moa.p2.rr_tier1")
                .non_negative()
                .min(rr_cap1)
                + ctx
                    .get_money("mo.moa.p2.rr_tier2")
                    .non_negative()
                    .min(rr_cap2);

            let l5a = ctx.get_money("us.scha.l5a").non_negative();
            let l5d = ctx.get_money("us.scha.l5d").non_negative();
            let l5e = ctx.get_money("us.scha.l5e").non_negative();
            let net_state_tax = if l5a.is_zero() || l5d.is_zero() {
                Money::ZERO
            } else if l5e < l5d {
                let ratio = l5a.ratio(l5d).unwrap_or(Rate::ZERO);
                l5e.mul_rate(ratio).round_dollars()
            } else {
                l5a
            };

            (base + ss_tax + medicare + se_tax + rrta - net_state_tax)
                .non_negative()
                .round_dollars()
        },
    )?;

    // Form MO-A Part 3 Section C: Social Security / SSDI Exemption
    let min_age = ret.social_security_min_age;
    money_node(
        g,
        "mo.moa.p3.c.l3y",
        "Social Security / SSDI exemption (Yourself)",
        "100% of taxable SS if age 62+ by Dec 31, else SSDI",
        ret_cite.clone(),
        &[
            "us.filing_status",
            "us.taxpayer.dob",
            "us.f1040.l6b",
            "us.ssa-1099.*.**",
            "mo.moa.p3.ss_disability.taxpayer",
        ],
        move |ctx| {
            let (ss_y, _) = allocate_ss_taxable_ys(ctx);
            if ss_y.is_zero() {
                return Money::ZERO;
            }
            if is_age_at_least(ctx, "taxpayer", min_age) {
                ss_y
            } else {
                ss_y.min(
                    ctx.get_money("mo.moa.p3.ss_disability.taxpayer")
                        .non_negative()
                        .round_dollars(),
                )
            }
        },
    )?;

    money_node(
        g,
        "mo.moa.p3.c.l3s",
        "Social Security / SSDI exemption (Spouse)",
        "100% of spouse taxable SS if age 62+ by Dec 31, else SSDI",
        ret_cite.clone(),
        &[
            "us.filing_status",
            "us.spouse.dob",
            "us.f1040.l6b",
            "us.ssa-1099.*.**",
            "mo.moa.p3.ss_disability.spouse",
        ],
        move |ctx| {
            if FilingStatus::from_ctx(ctx) != FilingStatus::Mfj {
                return Money::ZERO;
            }
            let (_, ss_s) = allocate_ss_taxable_ys(ctx);
            if ss_s.is_zero() {
                return Money::ZERO;
            }
            if is_age_at_least(ctx, "spouse", min_age) {
                ss_s
            } else {
                ss_s.min(
                    ctx.get_money("mo.moa.p3.ss_disability.spouse")
                        .non_negative()
                        .round_dollars(),
                )
            }
        },
    )?;

    money_node(
        g,
        "mo.moa.p3.c.l4",
        "Total Social Security / SSDI exemption",
        "mo.moa.p3.c.l3y + mo.moa.p3.c.l3s",
        ret_cite.clone(),
        &["mo.moa.p3.c.l3y", "mo.moa.p3.c.l3s"],
        |ctx| ctx.get_money("mo.moa.p3.c.l3y") + ctx.get_money("mo.moa.p3.c.l3s"),
    )?;

    // Section A: Public Pension Exemption
    let pub_cap = ret.public_pension_max_ss_benefit;
    money_node(
        g,
        "mo.moa.p3.a.l4y",
        "Public pension exemption (Yourself)",
        "max(0, min(public_pension, $47,633) - mo.moa.p3.c.l3y)",
        ret_cite.clone(),
        &["mo.moa.p3.public_pension.taxpayer", "mo.moa.p3.c.l3y"],
        move |ctx| {
            let pub_y = ctx
                .get_money("mo.moa.p3.public_pension.taxpayer")
                .non_negative()
                .round_dollars();
            (pub_y.min(pub_cap) - ctx.get_money("mo.moa.p3.c.l3y")).non_negative()
        },
    )?;

    money_node(
        g,
        "mo.moa.p3.a.l4s",
        "Public pension exemption (Spouse)",
        "max(0, min(spouse_public_pension, $47,633) - mo.moa.p3.c.l3s)",
        ret_cite.clone(),
        &[
            "us.filing_status",
            "mo.moa.p3.public_pension.spouse",
            "mo.moa.p3.c.l3s",
        ],
        move |ctx| {
            if FilingStatus::from_ctx(ctx) != FilingStatus::Mfj {
                return Money::ZERO;
            }
            let pub_s = ctx
                .get_money("mo.moa.p3.public_pension.spouse")
                .non_negative()
                .round_dollars();
            (pub_s.min(pub_cap) - ctx.get_money("mo.moa.p3.c.l3s")).non_negative()
        },
    )?;

    money_node(
        g,
        "mo.moa.p3.a.l5",
        "Total public pension exemption",
        "mo.moa.p3.a.l4y + mo.moa.p3.a.l4s",
        ret_cite.clone(),
        &["mo.moa.p3.a.l4y", "mo.moa.p3.a.l4s"],
        |ctx| ctx.get_money("mo.moa.p3.a.l4y") + ctx.get_money("mo.moa.p3.a.l4s"),
    )?;

    // Section B: Private Pension Exemption
    money_node(
        g,
        "mo.moa.p3.b.l3",
        "MAGI for private pension phaseout",
        "max(0, mo.f1040.l6 - us.f1040.l6b)",
        ret_cite.clone(),
        &["mo.f1040.l6", "us.f1040.l6b"],
        |ctx| (ctx.get_money("mo.f1040.l6") - ctx.get_money("us.f1040.l6b")).non_negative(),
    )?;

    let ret_b5 = ret.clone();
    money_node(
        g,
        "mo.moa.p3.b.l5",
        "MAGI excess over private pension threshold",
        "max(0, mo.moa.p3.b.l3 - threshold)",
        ret_cite.clone(),
        &["us.filing_status", "mo.moa.p3.b.l3"],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let thresh = *ret_b5.private_pension_magi_threshold.get(status);
            (ctx.get_money("mo.moa.p3.b.l3") - thresh).non_negative()
        },
    )?;

    let priv_cap = ret.private_pension_max_per_spouse;
    money_node(
        g,
        "mo.moa.p3.b.l8",
        "Private pension base exemption",
        "min(private_y, $6,000) + min(private_s, $6,000)",
        ret_cite.clone(),
        &[
            "us.filing_status",
            "mo.moa.p3.private_pension.taxpayer",
            "mo.moa.p3.private_pension.spouse",
        ],
        move |ctx| {
            let y = ctx
                .get_money("mo.moa.p3.private_pension.taxpayer")
                .non_negative()
                .round_dollars()
                .min(priv_cap);
            let s = if FilingStatus::from_ctx(ctx) == FilingStatus::Mfj {
                ctx.get_money("mo.moa.p3.private_pension.spouse")
                    .non_negative()
                    .round_dollars()
                    .min(priv_cap)
            } else {
                Money::ZERO
            };
            y + s
        },
    )?;

    money_node(
        g,
        "mo.moa.p3.b.l9",
        "Total private pension exemption",
        "max(0, mo.moa.p3.b.l8 - mo.moa.p3.b.l5)",
        ret_cite.clone(),
        &["mo.moa.p3.b.l8", "mo.moa.p3.b.l5"],
        |ctx| (ctx.get_money("mo.moa.p3.b.l8") - ctx.get_money("mo.moa.p3.b.l5")).non_negative(),
    )?;

    money_node(
        g,
        "mo.moa.p3.d",
        "Total pension and Social Security exemption",
        "mo.moa.p3.a.l5 + mo.moa.p3.b.l9 + mo.moa.p3.c.l4",
        ret_cite,
        &["mo.moa.p3.a.l5", "mo.moa.p3.b.l9", "mo.moa.p3.c.l4"],
        |ctx| {
            ctx.get_money("mo.moa.p3.a.l5")
                + ctx.get_money("mo.moa.p3.b.l9")
                + ctx.get_money("mo.moa.p3.c.l4")
        },
    )
}

fn register_mo_f1040_income_and_deductions(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    let fagi_split_deps: &[&str] = &[
        "us.filing_status",
        "us.f1040.l11a",
        "us.f1040.l7a",
        "mo.f1040.l1y.input",
        "mo.f1040.l1s.input",
        "us.w2.*.**",
        "us.1099-int.*.**",
        "us.1099-div.*.**",
        "us.1099-r.*.**",
        "us.1099-nec.*.**",
        "us.1099-misc.*.**",
        "us.1099-g.*.**",
        "us.ssa-1099.*.**",
    ];

    money_node(
        g,
        "mo.f1040.l1y",
        "Federal adjusted gross income (Yourself)",
        "12 CSR 10-2.710 $0-floored federal AGI allocated to Yourself",
        C_MO1040,
        fagi_split_deps,
        |ctx| allocate_mfc_fagi(ctx).0,
    )?;

    money_node(
        g,
        "mo.f1040.l1s",
        "Federal adjusted gross income (Spouse)",
        "12 CSR 10-2.710 $0-floored federal AGI allocated to Spouse (MFC)",
        C_MO1040,
        fagi_split_deps,
        |ctx| allocate_mfc_fagi(ctx).1,
    )?;

    for col in ["y", "s"] {
        let p1_add = format!("mo.moa.p1.l7.{col}");
        let p1_add_c = p1_add.clone();
        money_node(
            g,
            format!("mo.f1040.l2{col}"),
            format!("Total additions ({})", col.to_uppercase()),
            p1_add.clone(),
            C_MO1040,
            &[&p1_add],
            move |ctx| ctx.get_money(&p1_add_c),
        )?;

        let l1 = format!("mo.f1040.l1{col}");
        let l2 = format!("mo.f1040.l2{col}");
        let (l1c, l2c) = (l1.clone(), l2.clone());
        money_node(
            g,
            format!("mo.f1040.l3{col}"),
            format!("Total income ({})", col.to_uppercase()),
            format!("{l1} + {l2}"),
            C_MO1040,
            &[&l1, &l2],
            move |ctx| ctx.get_money(&l1c) + ctx.get_money(&l2c),
        )?;

        let p1_sub = format!("mo.moa.p1.l19.{col}");
        let p1_sub_c = p1_sub.clone();
        money_node(
            g,
            format!("mo.f1040.l4{col}"),
            format!("Total subtractions ({})", col.to_uppercase()),
            p1_sub.clone(),
            C_MO1040,
            &[&p1_sub],
            move |ctx| ctx.get_money(&p1_sub_c),
        )?;

        let l3 = format!("mo.f1040.l3{col}");
        let l4 = format!("mo.f1040.l4{col}");
        let (l3c, l4c) = (l3.clone(), l4.clone());
        money_node(
            g,
            format!("mo.f1040.l5{col}"),
            format!("Missouri adjusted gross income ({})", col.to_uppercase()),
            format!("{l3} - {l4}"),
            C_MO1040,
            &[&l3, &l4],
            move |ctx| ctx.get_money(&l3c) - ctx.get_money(&l4c),
        )?;
    }

    money_node(
        g,
        "mo.f1040.l6",
        "Total Missouri adjusted gross income",
        "mo.f1040.l5y + mo.f1040.l5s",
        C_MO1040,
        &["mo.f1040.l5y", "mo.f1040.l5s"],
        |ctx| ctx.get_money("mo.f1040.l5y") + ctx.get_money("mo.f1040.l5s"),
    )?;

    node(
        g,
        "mo.f1040.l7y",
        "Missouri income percentage (Yourself)",
        "100% if non-MFC or l6 <= 0; else rounded l5y / l6",
        C_MO1040,
        &[
            "us.filing_status",
            "mo.f1040.l5y",
            "mo.f1040.l5s",
            "mo.f1040.l6",
        ],
        |ctx| {
            if FilingStatus::from_ctx(ctx) != FilingStatus::Mfj {
                return Value::Rate(Rate::ONE);
            }
            let pct = mfc_pct_y_int(
                ctx.get_money("mo.f1040.l5y"),
                ctx.get_money("mo.f1040.l5s"),
                ctx.get_money("mo.f1040.l6"),
            );
            Value::Rate(Rate::new(pct, 100))
        },
    )?;

    node(
        g,
        "mo.f1040.l7s",
        "Missouri income percentage (Spouse)",
        "0% if non-MFC or l6 <= 0; else 100% - mo.f1040.l7y",
        C_MO1040,
        &[
            "us.filing_status",
            "mo.f1040.l5y",
            "mo.f1040.l5s",
            "mo.f1040.l6",
        ],
        |ctx| {
            if FilingStatus::from_ctx(ctx) != FilingStatus::Mfj {
                return Value::Rate(Rate::ZERO);
            }
            let pct = mfc_pct_y_int(
                ctx.get_money("mo.f1040.l5y"),
                ctx.get_money("mo.f1040.l5s"),
                ctx.get_money("mo.f1040.l6"),
            );
            Value::Rate(Rate::new(100 - pct, 100))
        },
    )?;

    money_node(
        g,
        "mo.f1040.l8",
        "Pension and Social Security / SSDI exemption",
        "mo.moa.p3.d",
        C_MO1040,
        &["mo.moa.p3.d"],
        |ctx| ctx.get_money("mo.moa.p3.d"),
    )?;

    // Lines 9-13: Federal Income Tax Deduction
    money_node(
        g,
        "mo.f1040.l9",
        "Tax from federal return",
        "max(0, us.f1040.l22 - us.f1040.l27a - us.f1040.l29 - us.sch2.l3 - us.sch3.l9)",
        C_FED_DED,
        &[
            "us.f1040.l22",
            "us.f1040.l27a",
            "us.f1040.l29",
            "us.sch2.l3",
            "us.sch3.l9",
        ],
        |ctx| {
            (ctx.get_money("us.f1040.l22")
                - ctx.get_money("us.f1040.l27a")
                - ctx.get_money("us.f1040.l29")
                - ctx.get_money("us.sch2.l3")
                - ctx.get_money("us.sch3.l9"))
            .non_negative()
            .round_dollars()
        },
    )?;

    money_node(
        g,
        "mo.f1040.l10",
        "Other tax from federal return",
        "us.sch2.l3 + us.sch2.l8 + us.sch2.l14 + us.sch2.l15 + us.sch2.l16 + us.sch2.l17a + us.sch2.l17b + us.sch3.l1",
        C_FED_DED,
        &[
            "us.sch2.l3",
            "us.sch2.l8",
            "us.sch2.l14",
            "us.sch2.l15",
            "us.sch2.l16",
            "us.sch2.l17a",
            "us.sch2.l17b",
            "us.sch3.l1",
        ],
        |ctx| {
            (ctx.get_money("us.sch2.l3")
                + ctx.get_money("us.sch2.l8")
                + ctx.get_money("us.sch2.l14")
                + ctx.get_money("us.sch2.l15")
                + ctx.get_money("us.sch2.l16")
                + ctx.get_money("us.sch2.l17a")
                + ctx.get_money("us.sch2.l17b")
                + ctx.get_money("us.sch3.l1"))
            .non_negative()
            .round_dollars()
        },
    )?;

    money_node(
        g,
        "mo.f1040.l11",
        "Total tax from federal return",
        "mo.f1040.l9 + mo.f1040.l10",
        C_FED_DED,
        &["mo.f1040.l9", "mo.f1040.l10"],
        |ctx| ctx.get_money("mo.f1040.l9") + ctx.get_money("mo.f1040.l10"),
    )?;

    let fed_tiers = p.federal_tax_deduction.tiers.clone();
    node(
        g,
        "mo.f1040.l12",
        "Federal tax deduction percentage",
        "35%/25%/15%/5%/0% based on Total Missouri AGI (mo.f1040.l6)",
        C_FED_DED,
        &["mo.f1040.l6"],
        move |ctx| {
            let agi = ctx.get_money("mo.f1040.l6");
            let rate = fed_tiers
                .iter()
                .find(|t| agi <= t.max_agi)
                .map_or(Rate::ZERO, |t| t.rate);
            Value::Rate(rate)
        },
    )?;

    let fed_cap = p.federal_tax_deduction.cap.clone();
    money_node(
        g,
        "mo.f1040.l13",
        "Federal income tax deduction",
        "min(round(mo.f1040.l11 * mo.f1040.l12), $5,000/$10,000)",
        C_FED_DED,
        &["us.filing_status", "mo.f1040.l11", "mo.f1040.l12"],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            let cap = *fed_cap.get(status);
            let rate = ctx.get_rate("mo.f1040.l12").unwrap_or(Rate::ZERO);
            ctx.get_money("mo.f1040.l11")
                .mul_rate(rate)
                .round_dollars()
                .min(cap)
        },
    )?;

    let std_cite = p.standard_deduction.source.clone();
    money_node(
        g,
        "mo.f1040.l14",
        "Missouri standard or itemized deductions",
        "us.f1040.l12e when not itemizing; else max(us.std_deduction.total, mo.moa.p2.total)",
        std_cite,
        &[
            "us.filing_status",
            "us.f1040.itemizes",
            "us.f1040.l12e",
            "us.std_deduction.total",
            "us.spouse.itemizes_separate",
            "us.taxpayer.is_dual_status",
            "mo.moa.p2.total",
        ],
        |ctx| {
            if !ctx.get_bool("us.f1040.itemizes") {
                return ctx
                    .get_money("us.f1040.l12e")
                    .non_negative()
                    .round_dollars();
            }
            let status = FilingStatus::from_ctx(ctx);
            let mandatory_itemizer = (status == FilingStatus::Mfs
                && ctx.get_bool("us.spouse.itemizes_separate"))
                || ctx.get_bool("us.taxpayer.is_dual_status");
            let mo_item = ctx.get_money("mo.moa.p2.total");
            if mandatory_itemizer {
                mo_item
            } else {
                ctx.get_money("us.std_deduction.total")
                    .round_dollars()
                    .max(mo_item)
            }
        },
    )?;

    let hoh_qss_ex = p.additional_exemption.hoh_qss;
    money_node(
        g,
        "mo.f1040.l15",
        "Additional Head of Household / Qualifying Widow(er) exemption",
        "$1,400 if us.filing_status is hoh or qss, else $0",
        p.additional_exemption.source.clone(),
        &["us.filing_status"],
        move |ctx| {
            if matches!(
                FilingStatus::from_ctx(ctx),
                FilingStatus::Hoh | FilingStatus::Qss
            ) {
                hoh_qss_ex
            } else {
                Money::ZERO
            }
        },
    )?;

    for (line, label, input) in [
        (
            "l16",
            "Long-term care insurance deduction",
            "mo.f1040.l16.input",
        ),
        (
            "l17",
            "Health care sharing ministry deduction",
            "mo.f1040.l17.input",
        ),
        (
            "l18",
            "Active duty military income deduction",
            "mo.f1040.l18.input",
        ),
        (
            "l19",
            "Inactive duty military income deduction",
            "mo.f1040.l19.input",
        ),
        ("l20", "Reserved deduction line 20", "mo.f1040.l20.input"),
        ("l21", "Beginning farmer deduction", "mo.f1040.l21.input"),
        (
            "l22",
            "First-time home buyer savings deduction",
            "mo.f1040.l22.input",
        ),
        ("l23", "Reserved deduction line 23", "mo.f1040.l23.input"),
        ("l24", "Foster parent deduction", "mo.f1040.l24.input"),
    ] {
        let inp = input.to_string();
        money_node(
            g,
            format!("mo.f1040.{line}"),
            label,
            "$0 in Tier 1 (unsupported if supplied > 0)",
            C_MO1040,
            &[input],
            move |ctx| {
                let _ = ctx.get_money(&inp);
                Money::ZERO
            },
        )?;
    }

    money_node(
        g,
        "mo.f1040.l25",
        "Total deductions",
        "l8 + sum(l13..l24)",
        C_MO1040,
        &[
            "mo.f1040.l8",
            "mo.f1040.l13",
            "mo.f1040.l14",
            "mo.f1040.l15",
            "mo.f1040.l16",
            "mo.f1040.l17",
            "mo.f1040.l18",
            "mo.f1040.l19",
            "mo.f1040.l20",
            "mo.f1040.l21",
            "mo.f1040.l22",
            "mo.f1040.l23",
            "mo.f1040.l24",
        ],
        |ctx| {
            [
                "mo.f1040.l8",
                "mo.f1040.l13",
                "mo.f1040.l14",
                "mo.f1040.l15",
                "mo.f1040.l16",
                "mo.f1040.l17",
                "mo.f1040.l18",
                "mo.f1040.l19",
                "mo.f1040.l20",
                "mo.f1040.l21",
                "mo.f1040.l22",
                "mo.f1040.l23",
                "mo.f1040.l24",
            ]
            .iter()
            .map(|id| ctx.get_money(id))
            .sum()
        },
    )?;

    money_node(
        g,
        "mo.f1040.l26",
        "Subtotal",
        "max(0, mo.f1040.l6 - mo.f1040.l25)",
        C_MO1040,
        &["mo.f1040.l6", "mo.f1040.l25"],
        |ctx| (ctx.get_money("mo.f1040.l6") - ctx.get_money("mo.f1040.l25")).non_negative(),
    )?;

    money_node(
        g,
        "mo.f1040.l27y",
        "Allocated subtotal (Yourself)",
        "round(mo.f1040.l26 * mo.f1040.l7y)",
        C_MO1040,
        &["us.filing_status", "mo.f1040.l26", "mo.f1040.l7y"],
        |ctx| {
            let sub = ctx.get_money("mo.f1040.l26");
            if FilingStatus::from_ctx(ctx) != FilingStatus::Mfj {
                return sub;
            }
            let rate = ctx.get_rate("mo.f1040.l7y").unwrap_or(Rate::ONE);
            sub.mul_rate(rate).round_dollars().min(sub)
        },
    )?;

    money_node(
        g,
        "mo.f1040.l27s",
        "Allocated subtotal (Spouse)",
        "mo.f1040.l26 - mo.f1040.l27y if mfj, else $0",
        C_MO1040,
        &["us.filing_status", "mo.f1040.l26", "mo.f1040.l27y"],
        |ctx| {
            if FilingStatus::from_ctx(ctx) != FilingStatus::Mfj {
                return Money::ZERO;
            }
            (ctx.get_money("mo.f1040.l26") - ctx.get_money("mo.f1040.l27y")).non_negative()
        },
    )?;

    for col in ["y", "s"] {
        let inp = format!("mo.f1040.l28{col}.input");
        let inp_c = inp.clone();
        money_node(
            g,
            format!("mo.f1040.l28{col}"),
            format!(
                "Enterprise / rural empowerment zone ({})",
                col.to_uppercase()
            ),
            "$0 in Tier 1 (unsupported if supplied > 0)",
            C_MO1040,
            &[&inp],
            move |ctx| {
                let _ = ctx.get_money(&inp_c);
                Money::ZERO
            },
        )?;

        let l27 = format!("mo.f1040.l27{col}");
        let l28 = format!("mo.f1040.l28{col}");
        let (l27c, l28c) = (l27.clone(), l28.clone());
        money_node(
            g,
            format!("mo.f1040.l29{col}"),
            format!("Missouri taxable income ({})", col.to_uppercase()),
            format!("max(0, {l27} - {l28})"),
            C_MO1040,
            &[&l27, &l28],
            move |ctx| (ctx.get_money(&l27c) - ctx.get_money(&l28c)).non_negative(),
        )?;
    }

    Ok(())
}

fn register_mo_tax_payments_and_summary(g: &mut Graph, p: &Params) -> Result<(), GraphError> {
    let wftc_cfg = p.working_family_tax_credit.clone();
    let wftc_cite = wftc_cfg.source.clone();

    for col in ["y", "s"] {
        let l29 = format!("mo.f1040.l29{col}");
        let l29c = l29.clone();
        money_node(
            g,
            format!("mo.f1040.l30{col}"),
            format!("Missouri tax ({})", col.to_uppercase()),
            format!("round(eval_brackets({l29}, params.tax_brackets))"),
            C_TAX,
            &["us.filing_status", &l29],
            move |ctx| {
                let status = FilingStatus::from_ctx(ctx);
                let taxable = ctx.get_money(&l29c);
                eval_brackets(taxable, Params::load().tax_brackets.for_status(status))
                    .round_dollars()
            },
        )?;

        money_node(
            g,
            format!("mo.f1040.l31{col}"),
            format!("Resident credit (Form MO-CR, {})", col.to_uppercase()),
            "$0 in Tier 1 (mo.other_state_credit_claimed unsupported)",
            C_MO1040,
            &["mo.other_state_credit_claimed"],
            |ctx| {
                let _ = ctx.get_bool("mo.other_state_credit_claimed");
                Money::ZERO
            },
        )?;

        node(
            g,
            format!("mo.f1040.l32{col}"),
            format!(
                "Missouri income percentage (Form MO-NRI, {})",
                col.to_uppercase()
            ),
            "100% in Tier 1 full-year resident",
            C_MO1040,
            &["mo.residency"],
            |ctx| {
                let _ = ctx.get_str("mo.residency");
                Value::Rate(Rate::ONE)
            },
        )?;

        let l30 = format!("mo.f1040.l30{col}");
        let l31 = format!("mo.f1040.l31{col}");
        let (l30c, l31c) = (l30.clone(), l31.clone());
        money_node(
            g,
            format!("mo.f1040.l33{col}"),
            format!("Balance ({})", col.to_uppercase()),
            format!("max(0, {l30} - {l31})"),
            C_MO1040,
            &[&l30, &l31],
            move |ctx| (ctx.get_money(&l30c) - ctx.get_money(&l31c)).non_negative(),
        )?;

        let l34_in = format!("mo.f1040.l34{col}.input");
        let l34_in_c = l34_in.clone();
        money_node(
            g,
            format!("mo.f1040.l34{col}"),
            format!("Lump sum / LIHC recapture tax ({})", col.to_uppercase()),
            "$0 in Tier 1 (unsupported if supplied > 0)",
            C_MO1040,
            &[&l34_in],
            move |ctx| {
                let _ = ctx.get_money(&l34_in_c);
                Money::ZERO
            },
        )?;

        let l33 = format!("mo.f1040.l33{col}");
        let l34 = format!("mo.f1040.l34{col}");
        let (l33c, l34c) = (l33.clone(), l34.clone());
        money_node(
            g,
            format!("mo.f1040.l35{col}"),
            format!("Subtotal tax ({})", col.to_uppercase()),
            format!("{l33} + {l34}"),
            C_MO1040,
            &[&l33, &l34],
            move |ctx| ctx.get_money(&l33c) + ctx.get_money(&l34c),
        )?;
    }

    money_node(
        g,
        "mo.f1040.l36",
        "Total Missouri tax",
        "mo.f1040.l35y + mo.f1040.l35s",
        C_MO1040,
        &["mo.f1040.l35y", "mo.f1040.l35s"],
        |ctx| ctx.get_money("mo.f1040.l35y") + ctx.get_money("mo.f1040.l35s"),
    )?;

    let mut wh_deps: Vec<&str> = Vec::new();
    wh_deps.extend(STATE_W2_WITHHOLDING_DEPS);
    wh_deps.extend(STATE_1099_WITHHOLDING_DEPS);
    money_node(
        g,
        "mo.f1040.l37",
        "Missouri income tax withheld",
        "sum_state_w2_withholding(MO) + sum_state_1099_withholding(MO)",
        C_PAYMENTS,
        &wh_deps,
        |ctx| {
            (sum_state_w2_withholding(ctx, "MO") + sum_state_1099_withholding(ctx, "MO"))
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "mo.f1040.l38",
        "2025 Missouri estimated tax payments",
        "mo.estimated_payments",
        C_PAYMENTS,
        &["mo.estimated_payments"],
        |ctx| {
            ctx.get_money("mo.estimated_payments")
                .non_negative()
                .round_dollars()
        },
    )?;

    for (line, label, input) in [
        (
            "l39",
            "Nonresident partner/S-corp withholding",
            "mo.f1040.l39.input",
        ),
        (
            "l40",
            "Nonresident entertainer withholding",
            "mo.f1040.l40.input",
        ),
        (
            "l42",
            "Miscellaneous tax credits (Form MO-TC)",
            "mo.f1040.l42.input",
        ),
        (
            "l43",
            "Property tax credit (Form MO-PTC / MO-PTS)",
            "mo.f1040.l43.input",
        ),
    ] {
        let inp = input.to_string();
        money_node(
            g,
            format!("mo.f1040.{line}"),
            label,
            "$0 in Tier 1 (unsupported if supplied > 0)",
            C_PAYMENTS,
            &[input],
            move |ctx| {
                let _ = ctx.get_money(&inp);
                Money::ZERO
            },
        )?;
    }

    money_node(
        g,
        "mo.f1040.l41",
        "Payment with Form MO-60 extension",
        "mo.extension_payment",
        C_PAYMENTS,
        &["mo.extension_payment"],
        |ctx| {
            ctx.get_money("mo.extension_payment")
                .non_negative()
                .round_dollars()
        },
    )?;

    money_node(
        g,
        "mo.f1040.l44",
        "Missouri Working Family Tax Credit (Form MO-WFTC)",
        "min(round(20% * us.f1040.l27a), max(0, l36 - l42 - l43)) if eligible",
        wftc_cite,
        &[
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.spouse.can_be_claimed_as_dependent",
            "us.eic.investment_income",
            "us.f1040.l27a",
            "mo.f1040.l36",
            "mo.f1040.l42",
            "mo.f1040.l43",
        ],
        move |ctx| {
            let status = FilingStatus::from_ctx(ctx);
            if status == FilingStatus::Mfs {
                return Money::ZERO;
            }
            if ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")
                || (status == FilingStatus::Mfj
                    && ctx.get_bool("us.spouse.can_be_claimed_as_dependent"))
            {
                return Money::ZERO;
            }
            if ctx.get_money("us.eic.investment_income") > wftc_cfg.investment_income_limit {
                return Money::ZERO;
            }
            let fed_eic = ctx
                .get_money("us.f1040.l27a")
                .non_negative()
                .round_dollars();
            if fed_eic.is_zero() {
                return Money::ZERO;
            }
            let tentative = fed_eic.mul_rate(wftc_cfg.rate).round_dollars();
            let remaining = (ctx.get_money("mo.f1040.l36")
                - ctx.get_money("mo.f1040.l42")
                - ctx.get_money("mo.f1040.l43"))
            .non_negative();
            tentative.min(remaining)
        },
    )?;

    money_node(
        g,
        "mo.f1040.l45",
        "Total payments and credits",
        "sum(mo.f1040.l37..l44)",
        C_PAYMENTS,
        &[
            "mo.f1040.l37",
            "mo.f1040.l38",
            "mo.f1040.l39",
            "mo.f1040.l40",
            "mo.f1040.l41",
            "mo.f1040.l42",
            "mo.f1040.l43",
            "mo.f1040.l44",
        ],
        |ctx| {
            [
                "mo.f1040.l37",
                "mo.f1040.l38",
                "mo.f1040.l39",
                "mo.f1040.l40",
                "mo.f1040.l41",
                "mo.f1040.l42",
                "mo.f1040.l43",
                "mo.f1040.l44",
            ]
            .iter()
            .map(|id| ctx.get_money(id))
            .sum()
        },
    )?;

    money_node(
        g,
        "mo.f1040.l49",
        "Overpayment",
        "max(0, mo.f1040.l45 - mo.f1040.l36)",
        C_PAYMENTS,
        &["mo.f1040.l45", "mo.f1040.l36"],
        |ctx| (ctx.get_money("mo.f1040.l45") - ctx.get_money("mo.f1040.l36")).non_negative(),
    )?;

    money_node(
        g,
        "mo.f1040.l50",
        "Overpayment applied to 2026 estimated tax",
        "min(mo.f1040.l49, max(0, mo.refund.apply_to_estimated_tax))",
        C_PAYMENTS,
        &["mo.f1040.l49", "mo.refund.apply_to_estimated_tax"],
        |ctx| {
            ctx.get_money("mo.refund.apply_to_estimated_tax")
                .non_negative()
                .round_dollars()
                .min(ctx.get_money("mo.f1040.l49"))
        },
    )?;

    money_node(
        g,
        "mo.f1040.l51",
        "Missouri trust fund donations",
        "min(mo.f1040.l49 - mo.f1040.l50, sum(mo.donations.*))",
        C_PAYMENTS,
        &["mo.f1040.l49", "mo.f1040.l50", "mo.donations.*"],
        |ctx| {
            let avail =
                (ctx.get_money("mo.f1040.l49") - ctx.get_money("mo.f1040.l50")).non_negative();
            ctx.sum_money("mo.donations.*")
                .non_negative()
                .round_dollars()
                .min(avail)
        },
    )?;

    money_node(
        g,
        "mo.f1040.l52",
        "MOST 529 refund deposit",
        "$0 in Tier 1 (unsupported if supplied > 0)",
        C_PAYMENTS,
        &["mo.f1040.l52.input"],
        |ctx| {
            let _ = ctx.get_money("mo.f1040.l52.input");
            Money::ZERO
        },
    )?;

    money_node(
        g,
        "mo.f1040.l53",
        "Missouri refund",
        "max(0, mo.f1040.l49 - mo.f1040.l50 - mo.f1040.l51 - mo.f1040.l52)",
        C_PAYMENTS,
        &[
            "mo.f1040.l49",
            "mo.f1040.l50",
            "mo.f1040.l51",
            "mo.f1040.l52",
        ],
        |ctx| {
            (ctx.get_money("mo.f1040.l49")
                - ctx.get_money("mo.f1040.l50")
                - ctx.get_money("mo.f1040.l51")
                - ctx.get_money("mo.f1040.l52"))
            .non_negative()
        },
    )?;

    money_node(
        g,
        "mo.f1040.l54",
        "Underpayment (Tax due)",
        "max(0, mo.f1040.l36 - mo.f1040.l45)",
        C_PAYMENTS,
        &["mo.f1040.l36", "mo.f1040.l45"],
        |ctx| (ctx.get_money("mo.f1040.l36") - ctx.get_money("mo.f1040.l45")).non_negative(),
    )?;

    money_node(
        g,
        "mo.f1040.l55",
        "Underpayment of estimated tax penalty (Form MO-2210)",
        "$0 in Tier 1 (unsupported if supplied > 0)",
        C_PAYMENTS,
        &["mo.f1040.l55.input"],
        |ctx| {
            let _ = ctx.get_money("mo.f1040.l55.input");
            Money::ZERO
        },
    )?;

    money_node(
        g,
        "mo.f1040.l56",
        "Total amount due",
        "mo.f1040.l54 + mo.f1040.l55",
        C_PAYMENTS,
        &["mo.f1040.l54", "mo.f1040.l55"],
        |ctx| ctx.get_money("mo.f1040.l54") + ctx.get_money("mo.f1040.l55"),
    )?;

    money_node(
        g,
        "mo.summary.agi",
        "Missouri adjusted gross income",
        "mo.f1040.l6",
        C_MO1040,
        &["mo.f1040.l6"],
        |ctx| ctx.get_money("mo.f1040.l6"),
    )?;

    money_node(
        g,
        "mo.summary.total_tax",
        "Missouri total tax",
        "mo.f1040.l36",
        C_MO1040,
        &["mo.f1040.l36"],
        |ctx| ctx.get_money("mo.f1040.l36"),
    )?;

    money_node(
        g,
        "mo.summary.refund_or_owed",
        "Missouri refund or amount owed",
        "mo.f1040.l45 - mo.f1040.l36",
        C_PAYMENTS,
        &["mo.f1040.l45", "mo.f1040.l36"],
        |ctx| ctx.get_money("mo.f1040.l45") - ctx.get_money("mo.f1040.l36"),
    )?;

    // Printed Form MO-1040 header checkboxes and percentage boxes
    for (suffix, status) in [
        ("single", FilingStatus::Single),
        ("mfc", FilingStatus::Mfj),
        ("mfs", FilingStatus::Mfs),
        ("hoh", FilingStatus::Hoh),
        ("qss", FilingStatus::Qss),
    ] {
        node(
            g,
            format!("mo.f1040.l0.filing.{suffix}"),
            format!("Filing status checkbox: {suffix}"),
            "us.filing_status",
            C_MO1040,
            &["us.filing_status"],
            move |ctx| Value::Bool(FilingStatus::from_ctx(ctx) == status),
        )?;
    }

    node(
        g,
        "mo.f1040.l0.claimed_as_dependent",
        "Claimed as a dependent checkbox",
        "us.taxpayer.can_be_claimed_as_dependent",
        C_MO1040,
        &["us.taxpayer.can_be_claimed_as_dependent"],
        |ctx| Value::Bool(ctx.get_bool("us.taxpayer.can_be_claimed_as_dependent")),
    )?;
    node(
        g,
        "mo.f1040.l0.age_62_64.y",
        "Age 62 through 64 checkbox (Yourself)",
        "62 <= us.taxpayer.dob age_on(2025-12-31) <= 64",
        C_MO1040,
        &["us.taxpayer.dob"],
        |ctx| {
            Value::Bool(
                ctx.get_date("us.taxpayer.dob")
                    .is_some_and(|dob| (62..=64).contains(&dob.age_on(2025, 12, 31))),
            )
        },
    )?;
    node(
        g,
        "mo.f1040.l0.age_62_64.s",
        "Age 62 through 64 checkbox (Spouse)",
        "mfj && 62 <= us.spouse.dob age_on(2025-12-31) <= 64",
        C_MO1040,
        &["us.filing_status", "us.spouse.dob"],
        |ctx| {
            Value::Bool(
                FilingStatus::from_ctx(ctx) == FilingStatus::Mfj
                    && ctx
                        .get_date("us.spouse.dob")
                        .is_some_and(|dob| (62..=64).contains(&dob.age_on(2025, 12, 31))),
            )
        },
    )?;
    node(
        g,
        "mo.f1040.l0.age_65_plus.y",
        "Age 65 or older checkbox (Yourself)",
        "us.taxpayer.dob age_on(2025-12-31) >= 65",
        C_MO1040,
        &["us.taxpayer.dob"],
        |ctx| Value::Bool(is_age_at_least(ctx, "taxpayer", 65)),
    )?;
    node(
        g,
        "mo.f1040.l0.age_65_plus.s",
        "Age 65 or older checkbox (Spouse)",
        "mfj && us.spouse.dob age_on(2025-12-31) >= 65",
        C_MO1040,
        &["us.filing_status", "us.spouse.dob"],
        |ctx| {
            Value::Bool(
                FilingStatus::from_ctx(ctx) == FilingStatus::Mfj
                    && is_age_at_least(ctx, "spouse", 65),
            )
        },
    )?;
    node(
        g,
        "mo.f1040.l0.blind.y",
        "Blind checkbox (Yourself)",
        "us.taxpayer.is_blind",
        C_MO1040,
        &["us.taxpayer.is_blind"],
        |ctx| Value::Bool(ctx.get_bool("us.taxpayer.is_blind")),
    )?;
    node(
        g,
        "mo.f1040.l0.blind.s",
        "Blind checkbox (Spouse)",
        "mfj && us.spouse.is_blind",
        C_MO1040,
        &["us.filing_status", "us.spouse.is_blind"],
        |ctx| {
            Value::Bool(
                FilingStatus::from_ctx(ctx) == FilingStatus::Mfj
                    && ctx.get_bool("us.spouse.is_blind"),
            )
        },
    )?;

    for (rate_id, pct_id, label) in [
        (
            "mo.f1040.l7y",
            "mo.f1040.l7y.pct",
            "Line 7Y percentage integer",
        ),
        (
            "mo.f1040.l7s",
            "mo.f1040.l7s.pct",
            "Line 7S percentage integer",
        ),
        (
            "mo.f1040.l12",
            "mo.f1040.l12.pct",
            "Line 12 federal tax deduction percentage integer",
        ),
        (
            "mo.f1040.l32y",
            "mo.f1040.l32y.pct",
            "Line 32Y Missouri income percentage integer",
        ),
        (
            "mo.f1040.l32s",
            "mo.f1040.l32s.pct",
            "Line 32S Missouri income percentage integer",
        ),
    ] {
        node(
            g,
            pct_id,
            label,
            format!("whole percent integer of {rate_id}"),
            C_MO1040,
            &[rate_id],
            move |ctx| {
                let r = ctx.get_rate(rate_id).unwrap_or(Rate::ZERO);
                let pct = (r.numerator() * 100 + r.denominator() / 2) / r.denominator();
                Value::Integer(pct as i64)
            },
        )?;
    }

    Ok(())
}

fn register_mo_scope(g: &mut Graph) -> Result<(), GraphError> {
    let mut deps: Vec<&str> = vec![
        "mo.residency",
        "mo.other_state_credit_claimed",
        "mo.local_tax_applicable",
        "mo.unsupported.*",
        "us.w2.*.box15",
        "us.w2.*.box19",
        "us.w2.*.box20",
        "mo.moa.l2.input",
        "mo.moa.l3.input",
        "mo.moa.l4.input",
        "mo.moa.l5.input",
        "mo.moa.l6.input",
        "mo.moa.l13.input",
        "mo.moa.l14.input",
        "mo.moa.l16.input",
        "mo.moa.l17.input",
        "mo.f1040.l16.input",
        "mo.f1040.l17.input",
        "mo.f1040.l18.input",
        "mo.f1040.l19.input",
        "mo.f1040.l20.input",
        "mo.f1040.l21.input",
        "mo.f1040.l22.input",
        "mo.f1040.l23.input",
        "mo.f1040.l24.input",
        "mo.f1040.l28y.input",
        "mo.f1040.l28s.input",
        "mo.f1040.l34y.input",
        "mo.f1040.l34s.input",
        "mo.f1040.l39.input",
        "mo.f1040.l40.input",
        "mo.f1040.l42.input",
        "mo.f1040.l43.input",
        "mo.f1040.l52.input",
        "mo.f1040.l55.input",
    ];
    deps.extend(STATE_W2_WITHHOLDING_DEPS);
    deps.extend(STATE_1099_WITHHOLDING_DEPS);

    node(
        g,
        "mo.scope",
        "Missouri Tier 1 full-year resident scope gate",
        "Validates full-year residency, Form MO-CR other-state credit, St. Louis/KC local earnings tax, complex MO-1040/MO-A items, and mo.unsupported.* flags",
        C_MO1040,
        &deps,
        |ctx| {
            let mut in_scope = true;
            let mut emitted: BTreeSet<String> = BTreeSet::new();

            if let Some(res) = ctx.get_str("mo.residency")
                && res != "full_year_resident"
            {
                in_scope = false;
                emitted.insert("mo.residency".into());
                ctx.emit_unsupported(
                    "Part-year and nonresident Missouri returns (Form MO-NRI) are outside Tier 1 scope",
                    vec!["mo.residency".into()],
                    Some("modor.monri.2025; modor.i1040.2025 pp.4-5, 9".into()),
                );
            }

            if ctx.get_bool("mo.other_state_credit_claimed") {
                in_scope = false;
                emitted.insert("mo.other_state_credit_claimed".into());
                ctx.emit_unsupported(
                    "Missouri resident credit for income taxes paid to other states (Form MO-CR, Line 31) is outside Tier 1 scope",
                    vec!["mo.other_state_credit_claimed".into()],
                    Some("modor.mocr.2025; modor.f1040.2025 p.3 Line 31".into()),
                );
            }

            if ctx.get_bool("mo.local_tax_applicable") || has_mo_local_w2_withholding(ctx) {
                in_scope = false;
                emitted.insert("mo.local_tax_applicable".into());
                ctx.emit_unsupported(
                    "St. Louis and Kansas City municipal earnings taxes (Form E-1 / RD-109) are outside Tier 1 state scope",
                    vec!["mo.local_tax_applicable".into()],
                    Some("modor.i1040.2025 pp.10, 16, 21 Earnings Tax".into()),
                );
            }

            for input in [
                "mo.moa.l2.input",
                "mo.moa.l3.input",
                "mo.moa.l4.input",
                "mo.moa.l5.input",
                "mo.moa.l6.input",
                "mo.moa.l13.input",
                "mo.moa.l14.input",
                "mo.moa.l16.input",
                "mo.moa.l17.input",
                "mo.f1040.l16.input",
                "mo.f1040.l17.input",
                "mo.f1040.l18.input",
                "mo.f1040.l19.input",
                "mo.f1040.l20.input",
                "mo.f1040.l21.input",
                "mo.f1040.l22.input",
                "mo.f1040.l23.input",
                "mo.f1040.l24.input",
                "mo.f1040.l28y.input",
                "mo.f1040.l28s.input",
                "mo.f1040.l34y.input",
                "mo.f1040.l34s.input",
                "mo.f1040.l39.input",
                "mo.f1040.l40.input",
                "mo.f1040.l42.input",
                "mo.f1040.l43.input",
                "mo.f1040.l52.input",
                "mo.f1040.l55.input",
            ] {
                if ctx.get_money(input) > Money::ZERO {
                    in_scope = false;
                    emitted.insert(input.into());
                    ctx.emit_unsupported(
                        format!("Missouri complex adjustment or credit ({input}) is outside Tier 1 scope"),
                        vec![input.into()],
                        Some(C_MO1040.into()),
                    );
                }
            }

            if has_missing_state_withholding(ctx) {
                in_scope = false;
                emitted.insert("mo.f1040.l37".into());
                ctx.emit_unsupported(
                    "Non-zero state income tax withholding on a W-2/1099/W-2G with missing state code is outside Tier 1 scope",
                    vec!["mo.f1040.l37".into()],
                    Some(C_PAYMENTS.into()),
                );
            }

            for (key, val) in ctx.query("mo.unsupported.*") {
                if is_active_unsupported_value(val) {
                    in_scope = false;
                    if emitted.insert(key.to_string()) {
                        ctx.emit_unsupported(
                            format!("{key} is outside supported Missouri Tier 1 scope"),
                            vec![key.to_string()],
                            Some(C_MO1040.into()),
                        );
                    }
                }
            }

            Value::Bool(in_scope)
        },
    )
}

/// Missouri TY2025 [`StateModule`] (`Form MO-1040`).
#[derive(Debug, Clone, Copy, Default)]
pub struct Missouri2025;

impl StateModule for Missouri2025 {
    fn state_code(&self) -> &str {
        "mo"
    }

    fn display_name(&self) -> &str {
        "Missouri"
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
        StateTaxRegime::Progressive
    }

    fn primary_form(&self) -> Option<&str> {
        Some("mo.f1040")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "mo.f1040",
                "Form MO-1040 — Missouri Individual Income Tax Return",
            ),
            StateFormMeta::new(
                "mo.moa",
                "Form MO-A — Missouri Adjustments to Personal Income",
            ),
            StateFormMeta::new(
                "mo.mowftc",
                "Form MO-WFTC — Missouri Working Family Tax Credit",
            ),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("mo.summary.total_tax".into()),
            refund_or_owed_line: Some("mo.summary.refund_or_owed".into()),
            agi_line: Some("mo.summary.agi".into()),
        }
    }

    fn form_required(&self, form: &str, graph: &Graph) -> Option<bool> {
        let m = |id: &str| graph.get_value(id).as_money().unwrap_or(Money::ZERO);
        match form {
            "f1040" | "mo1040" | "mo.f1040" => Some(true),
            "moa" | "mo.moa" => Some(
                m("mo.f1040.l2y")
                    + m("mo.f1040.l2s")
                    + m("mo.f1040.l4y")
                    + m("mo.f1040.l4s")
                    + m("mo.f1040.l8")
                    > Money::ZERO
                    || graph
                        .get_value("us.f1040.itemizes")
                        .as_bool()
                        .unwrap_or(false),
            ),
            "mowftc" | "mo.mowftc" => Some(m("mo.f1040.l44") > Money::ZERO),
            _ => None,
        }
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("mo.f1040.l56")
            .as_money()
            .unwrap_or(Money::ZERO);
        // modor.i1040.2025 pp.4, 10, 12 ("Where to Mail Your Return", non-2D barcode) & modor.f1040.2025 pp.1, 5
        let mailing_address = if due > Money::ZERO {
            vec![
                "Missouri Department of Revenue".into(),
                "P.O. Box 329".into(),
                "Jefferson City, MO 65105-0329".into(),
            ]
        } else {
            vec![
                "Missouri Department of Revenue".into(),
                "P.O. Box 500".into(),
                "Jefferson City, MO 65105-0500".into(),
            ]
        };
        let mut attachments = vec![
            "Attach copies of Forms W-2, 1099, and 1099-R showing Missouri income tax withheld; do not staple.".into(),
            "Attach Form MO-A if required and Form MO-WFTC plus your federal return if claiming the Missouri Working Family Tax Credit.".into(),
            "Sign and date Form MO-1040 page 5 in ink (both spouses must sign on a Married Filing Combined return).".into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "Include check or money order payable to \"Missouri Department of Revenue\" (U.S. funds only).".into(),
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
            register_mo_moa_part1(g, p)?;
            register_mo_moa_part2_and_part3(g, p)?;
            register_mo_f1040_income_and_deductions(g, p)?;
            register_mo_tax_payments_and_summary(g, p)?;
            register_mo_scope(g)
        })
    }

    fn register_interview(&self, registry: &mut InterviewRegistry) {
        register_tier1_resident_interview(registry, "mo", "Missouri", C_MO1040, true);

        for (fact, kind, label, help, cite) in [
            (
                "mo.f1040.l1y.input",
                QuestionKind::Money,
                "Federal AGI override for Yourself (Married Filing Combined)",
                "Optional explicit Yourself share of federal AGI on a Married Filing Combined return; leave blank for automatic allocation by document owner.",
                C_MO1040,
            ),
            (
                "mo.f1040.l1s.input",
                QuestionKind::Money,
                "Federal AGI override for Spouse (Married Filing Combined)",
                "Optional explicit Spouse share of federal AGI on a Married Filing Combined return; leave blank for automatic allocation by document owner.",
                C_MO1040,
            ),
            (
                "mo.moa.l1.input",
                QuestionKind::Money,
                "Non-Missouri state and local bond interest",
                "Tax-exempt interest from obligations of states or political subdivisions outside Missouri (Form MO-A Part 1 Line 1).",
                C_MOA,
            ),
            (
                "mo.moa.l8.excluded",
                QuestionKind::Money,
                "Non-exempt portion of U.S. obligation interest",
                "Portion of 1099-INT Box 3 not exempt from Missouri tax or related expenses > $500 (Form MO-A Part 1 Line 8).",
                C_MOA,
            ),
            (
                "mo.moa.l10.input",
                QuestionKind::Money,
                "Military retirement benefits included in federal AGI",
                "100% exempt U.S. military retirement benefits included on Form 1040 Line 5b (Form MO-A Part 1 Line 10).",
                C_MOA,
            ),
            (
                "mo.moa.l11.rrb",
                QuestionKind::Money,
                "Railroad retirement benefits in federal AGI",
                "Tier I and Tier II railroad retirement benefits included in federal AGI (Form MO-A Part 1 Line 11).",
                C_MOA,
            ),
            (
                "mo.moa.l12.input",
                QuestionKind::Money,
                "MOST 529 education savings contributions",
                "Qualified 529 contributions up to $8,000 individual / $16,000 Married Filing Combined (Form MO-A Part 1 Line 12).",
                C_MOA,
            ),
            (
                "mo.moa.l15.input",
                QuestionKind::Money,
                "Missouri ABLE account contributions",
                "Qualified ABLE contributions up to $8,000 individual / $16,000 Married Filing Combined (Form MO-A Part 1 Line 15).",
                C_MOA,
            ),
            (
                "mo.moa.p3.public_pension.taxpayer",
                QuestionKind::Money,
                "Taxpayer public pension included in federal AGI",
                "Qualifying federal, state, or local government pension (excluding military and RRB) for Form MO-A Part 3 Section A ($47,633 cap).",
                C_MOA,
            ),
            (
                "mo.moa.p3.public_pension.spouse",
                QuestionKind::Money,
                "Spouse public pension included in federal AGI",
                "Spouse qualifying public pension for Form MO-A Part 3 Section A ($47,633 cap).",
                C_MOA,
            ),
            (
                "mo.moa.p3.private_pension.taxpayer",
                QuestionKind::Money,
                "Taxpayer private pension / annuity / IRA income",
                "Qualifying private pension, annuity, 401(k), or IRA distributions for Form MO-A Part 3 Section B ($6,000 max before phaseout).",
                C_MOA,
            ),
            (
                "mo.moa.p3.private_pension.spouse",
                QuestionKind::Money,
                "Spouse private pension / annuity / IRA income",
                "Spouse qualifying private pension, annuity, 401(k), or IRA distributions for Form MO-A Part 3 Section B ($6,000 max before phaseout).",
                C_MOA,
            ),
            (
                "mo.moa.p3.ss_disability.taxpayer",
                QuestionKind::Money,
                "Taxpayer taxable SSDI benefits (if under age 62)",
                "Taxable Social Security Disability Insurance benefits included in Form 1040 Line 6b if under age 62 (Form MO-A Part 3 Section C).",
                C_MOA,
            ),
            (
                "mo.moa.p3.ss_disability.spouse",
                QuestionKind::Money,
                "Spouse taxable SSDI benefits (if under age 62)",
                "Spouse taxable Social Security Disability Insurance benefits if under age 62 (Form MO-A Part 3 Section C).",
                C_MOA,
            ),
            (
                "mo.extension_payment",
                QuestionKind::Money,
                "Payment made with Form MO-60 extension",
                "Extension payment made with Form MO-60 (Form MO-1040 Line 41).",
                C_PAYMENTS,
            ),
            (
                "mo.refund.apply_to_estimated_tax",
                QuestionKind::Money,
                "Overpayment applied to 2026 Missouri estimated tax",
                "Amount of overpayment applied to 2026 Missouri estimated tax (Form MO-1040 Line 50).",
                C_PAYMENTS,
            ),
        ] {
            registry.register_question(
                QuestionDef::new(fact, kind, "mo", label)
                    .with_help(help)
                    .with_citation(cite),
            );
        }
    }
}

/// Builds the Missouri TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(Missouri2025)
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
        m.register_rules(&mut graph).expect("mo register_rules");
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
            let expected_money: Money = expected_str
                .parse()
                .unwrap_or_else(|e| panic!("bad money {expected_str:?} for {line_id}: {e}"));
            assert_eq!(
                graph.get_value(line_id).as_money(),
                Some(expected_money),
                "line {line_id} mismatch in {}",
                scenario.meta.id
            );
        }
    }

    #[test]
    fn params_load_and_reject_unknown_fields() {
        let p = Params::load();
        assert_eq!(p.tax_brackets.single.len(), 8);
        assert_eq!(
            p.retirement_exemption.public_pension_max_ss_benefit,
            Money::from_dollars(47_633)
        );
        assert_eq!(
            p.retirement_exemption.private_pension_max_per_spouse,
            Money::from_dollars(6_000)
        );
        assert_eq!(p.additional_exemption.hoh_qss, Money::from_dollars(1_400));
        assert_eq!(
            p.working_family_tax_credit.rate,
            Rate::percent("20").unwrap()
        );
        let bad = PARAMS_TOML.replace("hoh_qss", "hoh_qw");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn fixture_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/mo/mo-single-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mfc_dependents_wftc() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/mo/mo-mfc-dependents-wftc.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_senior_retirement_ss() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/mo/mo-senior-retirement-ss.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_investor_treasury_cg() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/mo/mo-investor-treasury-cg.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_high_earner() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/mo/mo-high-earner.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_part_year_unsupported() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/mo/mo-part-year-unsupported.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(unsupported[0].ids, vec!["mo.residency".to_string()]);
        assert!(!diags.iter().any(|d| d.severity == Severity::Error));
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_local_earnings_unsupported() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/mo/mo-local-earnings-unsupported.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(
            unsupported[0].ids,
            vec!["mo.local_tax_applicable".to_string()]
        );
        assert!(!diags.iter().any(|d| d.severity == Severity::Error));
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn mfc_percentage_split_hoh_exemption_and_floors() {
        // Line 7Y/7S edge cases (no divide by zero)
        assert_eq!(mfc_pct_y_int(Money::ZERO, Money::ZERO, Money::ZERO), 100);
        assert_eq!(
            mfc_pct_y_int(
                Money::ZERO,
                Money::from_dollars(25_000),
                Money::from_dollars(25_000)
            ),
            0
        );
        assert_eq!(
            mfc_pct_y_int(
                Money::from_dollars(25_000),
                Money::ZERO,
                Money::from_dollars(25_000)
            ),
            100
        );

        let m = module();
        let mut g = Graph::new();
        let mut interview = InterviewRegistry::new();
        t4a_fed_2025::register(&mut g, &mut interview).unwrap();
        m.register_rules(&mut g).unwrap();
        m.register_interview(&mut interview);
        g.recompute_all();
        g.set_value("us.filing_status", Value::Enum("hoh".into()));
        g.set_value("mo.residency", Value::Enum("full_year_resident".into()));
        assert_eq!(
            g.get_value("mo.f1040.l15").as_money(),
            Some(Money::from_dollars(1_400))
        );
        // Capital loss produces $0 subtraction on MO-A Part 1 Line 18
        g.set_value(
            "us.capital_sales.0.proceeds",
            Value::Money(Money::from_dollars(5_000)),
        );
        g.set_value(
            "us.capital_sales.0.basis",
            Value::Money(Money::from_dollars(10_000)),
        );
        g.set_value("us.capital_sales.0.term", Value::Enum("long".into()));
        assert_eq!(g.get_value("mo.moa.p1.l18.y").as_money(), Some(Money::ZERO));
        // Negative FAGI floored at $0 per 12 CSR 10-2.710
        assert_eq!(g.get_value("mo.f1040.l1y").as_money(), Some(Money::ZERO));
    }
}
