//! North Carolina tax year 2026 module (`nc`, Form D-400 / Schedule S / Schedule PN / D-400TC).
//!
//! Implements Tier 1 & Tier 2 North Carolina individual income tax under
//! `nc-dor.nc30.2026`, `nc-dor.std-itemized.2026`, `nc-leg.gs105-153-7.2026`,
//! `nc-leg.gs105-153-5.2026`, and 2025 D-400/Schedule PN/D-400TC/D-401 structural references:
//! - TY2026 flat `3.99%` tax (`N.C.G.S. § 105-153.7(a)`)
//! - Federal AGI starting point (`D-400` Line 6)
//! - Schedule S core additions (non-NC municipal interest) and deductions (state tax refund,
//!   100% U.S. government obligations interest, 100% Social Security / RR benefits)
//! - North Carolina Child Deduction Table (`N.C.G.S. § 105-153.5(a1)`)
//! - NC Standard Deduction (`$12,750` Single/MFS, `$19,125` HOH, `$25,500` MFJ/QSS, `$0` MFS
//!   spouse itemizing; no extra 65+/blind deduction)
//! - Form D-400 Schedule PN part-year/nonresident income allocation and 4-decimal uncapped
//!   taxable percentage (`D-400` Line 13)
//! - Form D-400TC Part 1 credit for income taxes paid to another state or country (full-year
//!   and part-year residents; 4-decimal capped ratio; nonresident and local-tax exclusions; no
//!   wage reciprocity agreements)
//! - Explicit `Unsupported` boundaries for NC Schedule A itemized deductions (`nc.itemized_deductions`,
//!   pending `D-401 (2026)` SALT cap guidance), `nc.unsupported.*`, Bailey / Uniformed Services
//!   retirement deductions, and IRC nonconformity items.

use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use t4a_graph::{Citation, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, ResidencyKind};
use t4a_money::{Money, Rate};
use t4a_state::{StateFormMeta, StateModule, StateSummaryConfig, StateTaxRegime};
use t4a_states_common::{
    ApportionmentRatioConfig, OstcRatioConfig, STATE_1099_WITHHOLDING_DEPS, STATE_W2_WAGES_DEPS,
    STATE_W2_WITHHOLDING_DEPS, compute_apportionment_ratio, deserialize_percent_rate,
    eval_flat_tax, eval_proportional_ostc, prorate_by_ratio, register_tier1_resident_interview,
    register_tier2_ostc_interview, sum_state_1099_withholding, sum_state_w2_wages,
    sum_state_w2_withholding,
};

/// The North Carolina TY2026 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/nc.toml");

const C_D400: &str = "NC Form NC-30 (2026) p.1 (nc-dor.nc30.2026); N.C.G.S. § 105-153.7(a) (nc-leg.gs105-153-7.2026); NC Form D-400/D-401 (2025) baseline";
const C_SCHS: &str = "N.C.G.S. § 105-153.5(b), (c) (nc-leg.gs105-153-5.2026); NC D-400 Schedule S (2025) baseline (nc-dor.d400-schs.2025)";
const C_SCHA: &str = "NCDOR Standard Deduction or Itemized Deductions (nc-dor.std-itemized.2026); N.C.G.S. § 105-153.5(a)(2) (nc-leg.gs105-153-5.2026)";
const C_SCHPN: &str = "NC Form D-400 Schedule PN (2025) baseline (nc-dor.d400-schpn.2025); NC Form D-401 (2025) pp.14, 21";
const C_D400TC: &str =
    "NC Form D-400TC (2025) baseline (nc-dor.d400tc.2025); NC Form D-401 (2025) pp.14, 22-24";

const OWNER_WITHHOLDING_SPECS: &[(&str, &str, &str, &str)] = &[
    ("us.w2.*.box17", ".box17", ".box15", ".owner"),
    ("us.w2g.*.box15", ".box15", ".box13", ".owner"),
    ("us.1099-r.*.box14", ".box14", ".box15", ".owner"),
    ("us.1099-int.*.box17", ".box17", ".box15", ".owner"),
    ("us.1099-div.*.box16", ".box16", ".box14", ".owner"),
    ("us.1099-misc.*.box16", ".box16", ".box17", ".owner"),
    ("us.1099-nec.*.box5", ".box5", ".box6", ".owner"),
    ("us.1099-oid.*.box14", ".box14", ".box12", ".owner"),
    ("us.1099-k.*.box8", ".box8", ".box6", ".owner"),
];

const OWNER_DEPS: &[&str] = &[
    "us.w2.*.owner",
    "us.w2g.*.owner",
    "us.1099-r.*.owner",
    "us.1099-int.*.owner",
    "us.1099-div.*.owner",
    "us.1099-misc.*.owner",
    "us.1099-nec.*.owner",
    "us.1099-oid.*.owner",
    "us.1099-k.*.owner",
];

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
    pub mfs_spouse_not_itemizing: Money,
    pub mfs_spouse_itemizing: Money,
    pub hoh: Money,
    pub qss: Money,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChildDeductionTier {
    pub up_to: Money,
    pub amount: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChildDeductionParams {
    pub source: String,
    pub mfj: Vec<ChildDeductionTier>,
    pub qss: Vec<ChildDeductionTier>,
    pub hoh: Vec<ChildDeductionTier>,
    pub single: Vec<ChildDeductionTier>,
    pub mfs: Vec<ChildDeductionTier>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemizedDeductionsParams {
    pub source: String,
    pub tier1_supported: bool,
    pub real_estate_tax_cap: Money,
    pub real_estate_tax_cap_mfs: Money,
    pub mortgage_interest_and_property_tax_cap: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub medical_agi_floor_rate: Rate,
    pub claim_of_right_threshold: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub claim_of_right_floor_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConformityParams {
    pub source: String,
    pub irc_conformity_date: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub social_security_exempt_rate: Rate,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub us_obligations_interest_exempt_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tier2Params {
    pub source: String,
    pub note: String,
    pub pn_ratio_decimal_places: u32,
    pub pn_ratio_cap_at_one: bool,
    pub ostc_ratio_decimal_places: u32,
    pub ostc_ratio_cap_at_one: bool,
}

/// Verified TY2026 North Carolina tax parameters from `params/nc.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub flat_tax: FlatTaxParams,
    pub standard_deduction: StandardDeductionParams,
    pub child_deduction: ChildDeductionParams,
    pub itemized_deductions: ItemizedDeductionsParams,
    pub conformity: ConformityParams,
    pub tier2: Tier2Params,
}

impl Params {
    pub fn parse(src: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(src)
    }

    pub fn load() -> &'static Params {
        static CACHE: OnceLock<Params> = OnceLock::new();
        CACHE.get_or_init(|| Self::parse(PARAMS_TOML).expect("valid params/nc.toml"))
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
        match ctx.get_str("nc.residency") {
            Some("part_year_resident") => Self::PartYear,
            Some("nonresident") => Self::Nonresident,
            _ => Self::FullYear,
        }
    }

    fn is_py_or_nr(self) -> bool {
        matches!(self, Self::PartYear | Self::Nonresident)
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

fn child_deduction_per_child(
    params: &ChildDeductionParams,
    status: FilingStatus,
    fagi: Money,
) -> Money {
    let tiers = match status {
        FilingStatus::Mfj => &params.mfj,
        FilingStatus::Qss => &params.qss,
        FilingStatus::Hoh => &params.hoh,
        FilingStatus::Single => &params.single,
        FilingStatus::Mfs => &params.mfs,
    };
    tiers
        .iter()
        .find(|t| fagi <= t.up_to)
        .map_or(Money::ZERO, |t| t.amount)
}

fn sum_owner_nc_withholding(ctx: &EvalContext, target_owner: &str) -> Money {
    let mut total = Money::ZERO;
    for &(pattern, tax_box, state_box, owner_box) in OWNER_WITHHOLDING_SPECS {
        for (id, value) in ctx.query(pattern) {
            let Some(prefix) = id.strip_suffix(tax_box) else {
                continue;
            };
            let state_ok = ctx
                .get_str(&format!("{prefix}{state_box}"))
                .is_some_and(|st| st.trim().eq_ignore_ascii_case("NC"));
            if !state_ok {
                continue;
            }
            let owner = ctx
                .get_str(&format!("{prefix}{owner_box}"))
                .unwrap_or("taxpayer");
            if owner.eq_ignore_ascii_case(target_owner) {
                total += value.as_money().unwrap_or(Money::ZERO);
            }
        }
    }
    total
}

fn is_triggered_unsupported(val: &Value) -> bool {
    match val {
        Value::Absent | Value::Bool(false) => false,
        Value::Money(m) => !m.is_zero(),
        Value::Integer(i) => *i != 0,
        _ => true,
    }
}

/// North Carolina TY2026 [`StateModule`] (`Form D-400`).
#[derive(Debug, Clone, Default)]
pub struct NorthCarolina2026;

impl StateModule for NorthCarolina2026 {
    fn state_code(&self) -> &str {
        "nc"
    }

    fn display_name(&self) -> &str {
        "North Carolina"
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
        Some("nc.d400")
    }

    fn forms(&self) -> Vec<StateFormMeta> {
        vec![
            StateFormMeta::new(
                "nc.d400",
                "Form D-400 — North Carolina Individual Income Tax Return",
            ),
            StateFormMeta::new(
                "nc.d400schs",
                "Form D-400 Schedule S — North Carolina Supplemental Schedule",
            ),
            StateFormMeta::new(
                "nc.d400scha",
                "Form D-400 Schedule A — North Carolina Itemized Deductions",
            ),
            StateFormMeta::new(
                "nc.d400schpn",
                "Form D-400 Schedule PN — Part-Year Resident and Nonresident Schedule",
            ),
            StateFormMeta::new("nc.d400tc", "Form D-400TC — Individual Income Tax Credits"),
        ]
    }

    fn summary_config(&self) -> StateSummaryConfig {
        StateSummaryConfig {
            total_tax_line: Some("nc.summary.total_tax".to_string()),
            refund_or_owed_line: Some("nc.summary.refund_or_owed".to_string()),
            agi_line: Some("nc.summary.agi".to_string()),
        }
    }

    fn form_required(&self, form: &str, _graph: &Graph) -> Option<bool> {
        // Paper PDF export is disabled for TY2026 pending 2026 Form D-400 / Schedule PN / D-400TC / D-401 release.
        match form {
            "nc.d400" | "d400" | "nc.d400schs" | "d400schs" | "schs" | "nc.d400scha"
            | "d400scha" | "scha" | "nc.d400schpn" | "d400schpn" | "schpn" | "nc.d400tc"
            | "d400tc" => Some(false),
            _ => Some(false),
        }
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
        let p = Params::load();

        graph.register_batch(|g| {
            // D-400 Line 6: Federal AGI
            g.register_derived(DerivedNodeDef::new(
                "nc.d400.l6",
                "Federal adjusted gross income",
                "Form 1040 line 11b (or line 11a fallback), rounded to whole dollars",
                vec![Citation::new(C_D400)],
                vec!["us.f1040.l11b".into(), "us.f1040.l11a".into()],
                |ctx| {
                    let agi = if !ctx.get("us.f1040.l11b").is_absent() {
                        ctx.get_money("us.f1040.l11b")
                    } else {
                        ctx.get_money("us.f1040.l11a")
                    };
                    Value::Money(agi.round_dollars())
                },
            ))?;

            // Schedule S Additions
            g.register_derived(DerivedNodeDef::new(
                "nc.d400schs.l1",
                "Interest income from obligations of states other than North Carolina",
                "Non-North Carolina state/municipal bond interest tax-exempt federally",
                vec![Citation::new(C_SCHS)],
                vec!["nc.muni_interest_non_nc".into()],
                |ctx| {
                    Value::Money(
                        ctx.get_money("nc.muni_interest_non_nc")
                            .non_negative()
                            .round_dollars(),
                    )
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "nc.d400schs.l16",
                "Total additions to federal AGI",
                "Schedule S Part A total additions",
                vec![Citation::new(C_SCHS)],
                vec!["nc.d400schs.l1".into()],
                |ctx| Value::Money(ctx.get_money("nc.d400schs.l1")),
            ))?;

            // Schedule S Deductions
            g.register_derived(DerivedNodeDef::new(
                "nc.d400schs.l17",
                "State or local income tax refund",
                "Federal Schedule 1 line 1 state/local tax refund included in FAGI",
                vec![Citation::new(C_SCHS)],
                vec!["us.sch1.l1".into()],
                |ctx| Value::Money(ctx.get_money("us.sch1.l1").non_negative().round_dollars()),
            ))?;

            let us_int_rate = p.conformity.us_obligations_interest_exempt_rate;
            g.register_derived(DerivedNodeDef::new(
                "nc.d400schs.l18",
                "Interest from United States obligations",
                "100% of U.S. government obligations interest (1099-INT box 3)",
                vec![Citation::new(C_SCHS), Citation::new(&p.conformity.source)],
                vec!["us.1099-int.*.box3".into()],
                move |ctx| {
                    let us_int = ctx.sum_money("us.1099-int.*.box3").non_negative();
                    Value::Money(us_int.mul_rate(us_int_rate).round_dollars())
                },
            ))?;

            let ss_rate = p.conformity.social_security_exempt_rate;
            g.register_derived(DerivedNodeDef::new(
                "nc.d400schs.l19",
                "Taxable Social Security and Railroad Retirement benefits",
                "100% of federally taxable Social Security benefits (Form 1040 line 6b)",
                vec![Citation::new(C_SCHS), Citation::new(&p.conformity.source)],
                vec!["us.f1040.l6b".into()],
                move |ctx| {
                    let ss = ctx.get_money("us.f1040.l6b").non_negative();
                    Value::Money(ss.mul_rate(ss_rate).round_dollars())
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "nc.d400schs.l41",
                "Total deductions from federal AGI",
                "Schedule S Part B lines 17 + 18 + 19",
                vec![Citation::new(C_SCHS)],
                vec![
                    "nc.d400schs.l17".into(),
                    "nc.d400schs.l18".into(),
                    "nc.d400schs.l19".into(),
                ],
                |ctx| {
                    Value::Money(
                        ctx.get_money("nc.d400schs.l17")
                            + ctx.get_money("nc.d400schs.l18")
                            + ctx.get_money("nc.d400schs.l19"),
                    )
                },
            ))?;

            // Schedule A Itemized Deductions (guarded Unsupported in TY2026 Tier 1 pending D-401 (2026))
            g.register_derived(DerivedNodeDef::new(
                "nc.d400scha.l10",
                "Total North Carolina itemized deductions",
                "$0 in TY2026 Tier 1 (nc.itemized.* triggers Unsupported nc.itemized_deductions)",
                vec![Citation::new(C_SCHA), Citation::new(&p.itemized_deductions.source)],
                vec!["nc.itemized.*".into()],
                |_ctx| Value::Money(Money::ZERO),
            ))?;

            // D-400 Lines 7-19
            g.register_derived(DerivedNodeDef::new(
                "nc.d400.l7",
                "Additions to federal AGI",
                "Form D-400 Schedule S Line 16",
                vec![Citation::new(C_D400)],
                vec!["nc.d400schs.l16".into()],
                |ctx| Value::Money(ctx.get_money("nc.d400schs.l16")),
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "nc.d400.l8",
                "Add Lines 6 and 7",
                "Federal AGI plus Schedule S additions",
                vec![Citation::new(C_D400)],
                vec!["nc.d400.l6".into(), "nc.d400.l7".into()],
                |ctx| Value::Money(ctx.get_money("nc.d400.l6") + ctx.get_money("nc.d400.l7")),
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "nc.d400.l9",
                "Deductions from federal AGI",
                "Form D-400 Schedule S Line 41",
                vec![Citation::new(C_D400)],
                vec!["nc.d400schs.l41".into()],
                |ctx| Value::Money(ctx.get_money("nc.d400schs.l41")),
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "nc.d400.l10a",
                "Number of qualifying children",
                "Qualifying children allowed a federal child tax credit under IRC § 24",
                vec![Citation::new(C_D400)],
                vec!["us.dependents.ctc_count".into()],
                |ctx| Value::Integer(ctx.get_integer("us.dependents.ctc_count").max(0)),
            ))?;

            let child_params = p.child_deduction.clone();
            g.register_derived(DerivedNodeDef::new(
                "nc.d400.l10b",
                "Child deduction",
                "Number of qualifying children multiplied by NC Child Deduction Table amount for filing status and FAGI",
                vec![Citation::new(&p.child_deduction.source)],
                vec![
                    "nc.d400.l10a".into(),
                    "nc.d400.l6".into(),
                    "us.filing_status".into(),
                ],
                move |ctx| {
                    let count = ctx.get_integer("nc.d400.l10a").max(0);
                    let fagi = ctx.get_money("nc.d400.l6");
                    let per_child = child_deduction_per_child(&child_params, filing_status(ctx), fagi);
                    Value::Money(Money::from_cents(count * per_child.cents()))
                },
            ))?;

            let std_p = p.standard_deduction.clone();
            g.register_derived(DerivedNodeDef::new(
                "nc.d400.l11",
                "North Carolina standard deduction",
                "NC standard deduction ($12,750/$19,125/$25,500, or $0 if MFS spouse itemizes)",
                vec![Citation::new(&p.standard_deduction.source)],
                vec![
                    "us.filing_status".into(),
                    "us.spouse.itemizes_separate".into(),
                    "nc.mfs_spouse_itemizes".into(),
                    "nc.d400scha.l10".into(),
                ],
                move |ctx| {
                    let fs = filing_status(ctx);
                    let itemized = ctx.get_money("nc.d400scha.l10");
                    if fs == FilingStatus::Mfs
                        && (ctx.get_bool("nc.mfs_spouse_itemizes")
                            || ctx.get_bool("us.spouse.itemizes_separate"))
                    {
                        return Value::Money(std_p.mfs_spouse_itemizing.max(itemized));
                    }
                    let std_ded = match fs {
                        FilingStatus::Single => std_p.single,
                        FilingStatus::Mfj => std_p.mfj,
                        FilingStatus::Mfs => std_p.mfs_spouse_not_itemizing,
                        FilingStatus::Hoh => std_p.hoh,
                        FilingStatus::Qss => std_p.qss,
                    };
                    Value::Money(std_ded.max(itemized))
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "nc.d400.l12a",
                "Add Lines 9, 10b, and 11",
                "Schedule S deductions plus child deduction plus standard deduction",
                vec![Citation::new(C_D400)],
                vec![
                    "nc.d400.l9".into(),
                    "nc.d400.l10b".into(),
                    "nc.d400.l11".into(),
                ],
                |ctx| {
                    Value::Money(
                        ctx.get_money("nc.d400.l9")
                            + ctx.get_money("nc.d400.l10b")
                            + ctx.get_money("nc.d400.l11"),
                    )
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "nc.d400.l12b",
                "Subtract Line 12a from Line 8",
                "Line 8 minus Line 12a, floored at $0",
                vec![Citation::new(C_D400)],
                vec!["nc.d400.l8".into(), "nc.d400.l12a".into()],
                |ctx| {
                    Value::Money(
                        (ctx.get_money("nc.d400.l8") - ctx.get_money("nc.d400.l12a"))
                            .non_negative(),
                    )
                },
            ))?;

            // Form D-400 Schedule PN (Part-Year / Nonresident Income Allocation)
            g.register_derived(DerivedNodeDef::new(
                "nc.schpn.l16_a",
                "Schedule PN Total Income (Column A)",
                "Total federal adjusted gross income from Form D-400 Line 6",
                vec![Citation::new(C_SCHPN)],
                vec!["nc.d400.l6".into()],
                |ctx| Value::Money(ctx.get_money("nc.d400.l6")),
            ))?;

            let mut l16_b_deps = vec![
                "nc.residency".to_string(),
                "nc.pn.nc_wages".to_string(),
                "nc.pn.nc_other_income".to_string(),
            ];
            l16_b_deps.extend(STATE_W2_WAGES_DEPS.iter().map(|&s| s.to_string()));
            g.register_derived(DerivedNodeDef::new(
                "nc.schpn.l16_b",
                "Schedule PN North Carolina Income (Column B)",
                "NC-sourced / NC-resident-period wages plus other NC gross income ($0 for full-year residents)",
                vec![Citation::new(C_SCHPN)],
                l16_b_deps,
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Value::Money(Money::ZERO);
                    }
                    let nc_wages = if !ctx.get("nc.pn.nc_wages").is_absent() {
                        ctx.get_money("nc.pn.nc_wages")
                            .non_negative()
                            .round_dollars()
                    } else {
                        sum_state_w2_wages(ctx, "NC").non_negative().round_dollars()
                    };
                    let other_income = ctx.get_money("nc.pn.nc_other_income").round_dollars();
                    Value::Money((nc_wages + other_income).round_dollars())
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "nc.schpn.l18_a",
                "Schedule PN Total Additions (Column A)",
                "Schedule S total additions from Form D-400 Line 7",
                vec![Citation::new(C_SCHPN)],
                vec!["nc.d400.l7".into()],
                |ctx| Value::Money(ctx.get_money("nc.d400.l7")),
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "nc.schpn.l18_b",
                "Schedule PN North Carolina Additions (Column B)",
                "North Carolina portion of Schedule S additions ($0 for full-year residents)",
                vec![Citation::new(C_SCHPN)],
                vec!["nc.residency".into(), "nc.pn.nc_additions".into()],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Value::Money(Money::ZERO);
                    }
                    Value::Money(
                        ctx.get_money("nc.pn.nc_additions")
                            .non_negative()
                            .round_dollars(),
                    )
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "nc.schpn.l20_a",
                "Schedule PN Total Deductions (Column A)",
                "Schedule S total deductions from Form D-400 Line 9",
                vec![Citation::new(C_SCHPN)],
                vec!["nc.d400.l9".into()],
                |ctx| Value::Money(ctx.get_money("nc.d400.l9")),
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "nc.schpn.l20_b",
                "Schedule PN North Carolina Deductions (Column B)",
                "North Carolina portion of Schedule S deductions ($0 for full-year residents)",
                vec![Citation::new(C_SCHPN)],
                vec!["nc.residency".into(), "nc.pn.nc_deductions".into()],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Value::Money(Money::ZERO);
                    }
                    Value::Money(
                        ctx.get_money("nc.pn.nc_deductions")
                            .non_negative()
                            .round_dollars(),
                    )
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "nc.schpn.l21_a",
                "Schedule PN Total Income Modified by NC Adjustments (Column A)",
                "Schedule PN Line 16 Col A + Line 18 Col A - Line 20 Col A",
                vec![Citation::new(C_SCHPN)],
                vec![
                    "nc.schpn.l16_a".into(),
                    "nc.schpn.l18_a".into(),
                    "nc.schpn.l20_a".into(),
                ],
                |ctx| {
                    Value::Money(
                        (ctx.get_money("nc.schpn.l16_a")
                            + ctx.get_money("nc.schpn.l18_a")
                            - ctx.get_money("nc.schpn.l20_a"))
                        .round_dollars(),
                    )
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "nc.schpn.l23",
                "Schedule PN Total Modified Income",
                "Copy Schedule PN Line 21 Column A",
                vec![Citation::new(C_SCHPN)],
                vec!["nc.schpn.l21_a".into()],
                |ctx| Value::Money(ctx.get_money("nc.schpn.l21_a")),
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "nc.schpn.l21_b",
                "Schedule PN North Carolina Income Modified by NC Adjustments (Column B)",
                "Schedule PN Line 16 Col B + Line 18 Col B - Line 20 Col B ($0 for full-year residents)",
                vec![Citation::new(C_SCHPN)],
                vec![
                    "nc.residency".into(),
                    "nc.schpn.l16_b".into(),
                    "nc.schpn.l18_b".into(),
                    "nc.schpn.l20_b".into(),
                ],
                |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Value::Money(Money::ZERO);
                    }
                    Value::Money(
                        (ctx.get_money("nc.schpn.l16_b")
                            + ctx.get_money("nc.schpn.l18_b")
                            - ctx.get_money("nc.schpn.l20_b"))
                        .round_dollars(),
                    )
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "nc.schpn.l22",
                "Schedule PN North Carolina Modified Income",
                "Copy Schedule PN Line 21 Column B ($0 for full-year residents)",
                vec![Citation::new(C_SCHPN)],
                vec!["nc.schpn.l21_b".into()],
                |ctx| Value::Money(ctx.get_money("nc.schpn.l21_b")),
            ))?;

            let pn_decimal_places = p.tier2.pn_ratio_decimal_places;
            let pn_cap_at_one = p.tier2.pn_ratio_cap_at_one;
            g.register_derived(DerivedNodeDef::new(
                "nc.schpn.l24",
                "Schedule PN Taxable Percentage",
                "1.0000 for full-year residents; round_places(Line 22 / Line 23, 4) uncapped above 1.0000 (0.0000 if Line 22 <= 0 or Line 23 <= 0)",
                vec![Citation::new(C_SCHPN), Citation::new(&p.tier2.source)],
                vec![
                    "nc.residency".into(),
                    "nc.schpn.l22".into(),
                    "nc.schpn.l23".into(),
                ],
                move |ctx| {
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        return Value::Rate(Rate::ONE);
                    }
                    let ratio = compute_apportionment_ratio(
                        ctx.get_money("nc.schpn.l22"),
                        ctx.get_money("nc.schpn.l23"),
                        ApportionmentRatioConfig {
                            decimal_places: pn_decimal_places,
                            cap_at_one: pn_cap_at_one,
                        },
                    );
                    Value::Rate(ratio)
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "nc.d400.l13",
                "Taxable percentage",
                "1.0000 for full-year residents; Schedule PN Line 24 (4 decimals, uncapped) for part-year/nonresidents",
                vec![Citation::new(C_SCHPN)],
                vec!["nc.schpn.l24".into()],
                |ctx| Value::Rate(ctx.get_rate("nc.schpn.l24").unwrap_or(Rate::ONE)),
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "nc.d400.l14",
                "North Carolina taxable income",
                "Line 12b for full-year residents; round_dollars(Line 12b * Line 13) for part-year/nonresidents",
                vec![Citation::new(C_D400), Citation::new(C_SCHPN)],
                vec![
                    "nc.residency".into(),
                    "nc.d400.l12b".into(),
                    "nc.d400.l13".into(),
                ],
                |ctx| {
                    let l12b = ctx.get_money("nc.d400.l12b");
                    if !Residency::from_ctx(ctx).is_py_or_nr() {
                        Value::Money(l12b)
                    } else {
                        let ratio = ctx.get_rate("nc.d400.l13").unwrap_or(Rate::ZERO);
                        Value::Money(prorate_by_ratio(l12b, ratio, true))
                    }
                },
            ))?;

            let flat_over = p.flat_tax.over;
            let flat_rate = p.flat_tax.rate;
            g.register_derived(DerivedNodeDef::new(
                "nc.d400.l15",
                "North Carolina income tax",
                "3.99% flat tax on North Carolina taxable income, rounded to nearest dollar",
                vec![Citation::new(&p.flat_tax.source)],
                vec!["nc.d400.l14".into()],
                move |ctx| {
                    let taxable = (ctx.get_money("nc.d400.l14") - flat_over).non_negative();
                    Value::Money(eval_flat_tax(taxable, flat_rate).round_dollars())
                },
            ))?;

            // Form D-400TC Part 1 (Credit for Income Tax Paid to Another State or Country)
            g.register_derived(DerivedNodeDef::new(
                "nc.d400tc.l1",
                "D-400TC NC resident modified income",
                "D-400 Line 8 - Line 9 (full-year), resident modified income override or Schedule PN Line 22 (part-year), or $0 (nonresident)",
                vec![Citation::new(C_D400TC)],
                vec![
                    "nc.residency".into(),
                    "nc.d400.l8".into(),
                    "nc.d400.l9".into(),
                    "nc.schpn.l22".into(),
                    "nc.ostc.resident_modified_income".into(),
                ],
                |ctx| match Residency::from_ctx(ctx) {
                    Residency::FullYear => {
                        Value::Money((ctx.get_money("nc.d400.l8") - ctx.get_money("nc.d400.l9")).round_dollars())
                    }
                    Residency::PartYear => {
                        let inc = if !ctx.get("nc.ostc.resident_modified_income").is_absent() {
                            ctx.get_money("nc.ostc.resident_modified_income")
                                .round_dollars()
                        } else {
                            ctx.get_money("nc.schpn.l22")
                        };
                        Value::Money(inc)
                    }
                    Residency::Nonresident => Value::Money(Money::ZERO),
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "nc.d400tc.l2",
                "D-400TC portion of Line 1 taxed by other state or country",
                "min(Line 1, max(0, qualifying_income)); $0 if unclaimed, nonresident, or local tax",
                vec![Citation::new(C_D400TC)],
                vec![
                    "nc.residency".into(),
                    "nc.other_state_credit_claimed".into(),
                    "nc.ostc.is_local_tax".into(),
                    "nc.ostc.qualifying_income".into(),
                    "nc.d400tc.l1".into(),
                ],
                |ctx| {
                    if !ctx.get_bool("nc.other_state_credit_claimed")
                        || Residency::from_ctx(ctx) == Residency::Nonresident
                        || ctx.get_bool("nc.ostc.is_local_tax")
                    {
                        return Value::Money(Money::ZERO);
                    }
                    let l1 = ctx.get_money("nc.d400tc.l1").non_negative();
                    let qual = ctx
                        .get_money("nc.ostc.qualifying_income")
                        .non_negative()
                        .round_dollars();
                    Value::Money(l1.min(qual))
                },
            ))?;

            let ostc_decimal_places = p.tier2.ostc_ratio_decimal_places;
            let ostc_cap_at_one = p.tier2.ostc_ratio_cap_at_one;
            g.register_derived(DerivedNodeDef::new(
                "nc.d400tc.l3",
                "D-400TC out-of-state credit ratio",
                "clamp_unit(round_places(Line 2 / Line 1, 4)) (0.0000 if Line 1 <= 0 or Line 2 <= 0)",
                vec![Citation::new(C_D400TC), Citation::new(&p.tier2.source)],
                vec!["nc.d400tc.l1".into(), "nc.d400tc.l2".into()],
                move |ctx| {
                    let ratio = compute_apportionment_ratio(
                        ctx.get_money("nc.d400tc.l2"),
                        ctx.get_money("nc.d400tc.l1"),
                        ApportionmentRatioConfig {
                            decimal_places: ostc_decimal_places,
                            cap_at_one: ostc_cap_at_one,
                        },
                    );
                    Value::Rate(ratio)
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "nc.d400tc.l4",
                "D-400TC total North Carolina income tax",
                "Copy Form D-400 Line 15",
                vec![Citation::new(C_D400TC)],
                vec!["nc.d400.l15".into()],
                |ctx| Value::Money(ctx.get_money("nc.d400.l15")),
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "nc.d400tc.l5",
                "D-400TC tax limit",
                "round_dollars(Line 4 * Line 3)",
                vec![Citation::new(C_D400TC)],
                vec!["nc.d400tc.l4".into(), "nc.d400tc.l3".into()],
                |ctx| {
                    let ratio = ctx.get_rate("nc.d400tc.l3").unwrap_or(Rate::ZERO);
                    Value::Money(prorate_by_ratio(
                        ctx.get_money("nc.d400tc.l4"),
                        ratio,
                        true,
                    ))
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "nc.d400tc.l6",
                "D-400TC net tax paid to other state or country",
                "max(0, nc.ostc.tax_paid); $0 if unclaimed, nonresident, or local tax",
                vec![Citation::new(C_D400TC)],
                vec![
                    "nc.residency".into(),
                    "nc.other_state_credit_claimed".into(),
                    "nc.ostc.is_local_tax".into(),
                    "nc.ostc.tax_paid".into(),
                ],
                |ctx| {
                    if !ctx.get_bool("nc.other_state_credit_claimed")
                        || Residency::from_ctx(ctx) == Residency::Nonresident
                        || ctx.get_bool("nc.ostc.is_local_tax")
                    {
                        return Value::Money(Money::ZERO);
                    }
                    Value::Money(ctx.get_money("nc.ostc.tax_paid").non_negative().round_dollars())
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "nc.d400tc.l7a",
                "Credit for income tax paid to another state or country",
                "min(Line 5, Line 6, D-400 Line 15); $0 with Error for nonresidents or local/political subdivision taxes",
                vec![Citation::new(C_D400TC)],
                vec![
                    "nc.residency".into(),
                    "nc.other_state_credit_claimed".into(),
                    "nc.ostc.is_local_tax".into(),
                    "nc.ostc.other_state".into(),
                    "nc.ostc.qualifying_income".into(),
                    "nc.ostc.tax_paid".into(),
                    "nc.d400tc.l1".into(),
                    "nc.d400tc.l2".into(),
                    "nc.d400tc.l3".into(),
                    "nc.d400tc.l4".into(),
                    "nc.d400tc.l5".into(),
                    "nc.d400tc.l6".into(),
                ],
                move |ctx| {
                    if !ctx.get_bool("nc.other_state_credit_claimed") {
                        return Value::Money(Money::ZERO);
                    }
                    if Residency::from_ctx(ctx) == Residency::Nonresident {
                        ctx.emit_error(
                            "North Carolina Form D-400TC credit for income tax paid to another state or country (D-400 Line 16) is only available to full-year and part-year residents, not nonresidents",
                            vec!["nc.other_state_credit_claimed".into(), "nc.residency".into()],
                            Some(C_D400TC.into()),
                        );
                        return Value::Money(Money::ZERO);
                    }
                    if ctx.get_bool("nc.ostc.is_local_tax") {
                        ctx.emit_error(
                            "North Carolina Form D-400TC does not allow a credit for income taxes paid to a city, county, or other political subdivision",
                            vec!["nc.ostc.is_local_tax".into(), "nc.other_state_credit_claimed".into()],
                            Some(C_D400TC.into()),
                        );
                        return Value::Money(Money::ZERO);
                    }
                    let ostc = eval_proportional_ostc(
                        ctx.get_money("nc.d400tc.l2"),
                        ctx.get_money("nc.d400tc.l1"),
                        ctx.get_money("nc.d400tc.l4"),
                        ctx.get_money("nc.d400tc.l6"),
                        OstcRatioConfig {
                            decimal_places: ostc_decimal_places,
                            round_credit_to_dollars: true,
                        },
                    );
                    Value::Money(ostc.credit.min(ctx.get_money("nc.d400tc.l5")).round_dollars())
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "nc.d400.l16",
                "Tax credits",
                "Form D-400TC Line 7a credit for income tax paid to another state or country",
                vec![Citation::new(C_D400TC)],
                vec!["nc.d400tc.l7a".into()],
                |ctx| Value::Money(ctx.get_money("nc.d400tc.l7a")),
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "nc.d400.l17",
                "Net tax after credits",
                "max(0, Line 15 - Line 16)",
                vec![Citation::new(C_D400)],
                vec!["nc.d400.l15".into(), "nc.d400.l16".into()],
                |ctx| {
                    Value::Money(
                        (ctx.get_money("nc.d400.l15") - ctx.get_money("nc.d400.l16"))
                            .non_negative(),
                    )
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "nc.d400.l18",
                "Consumer use tax",
                "North Carolina consumer use tax (defaults to $0)",
                vec![Citation::new(C_D400)],
                vec!["nc.use_tax".into()],
                |ctx| Value::Money(ctx.get_money("nc.use_tax").non_negative().round_dollars()),
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "nc.d400.l19",
                "Total tax",
                "Line 17 plus Line 18",
                vec![Citation::new(C_D400)],
                vec!["nc.d400.l17".into(), "nc.d400.l18".into()],
                |ctx| {
                    Value::Money(ctx.get_money("nc.d400.l17") + ctx.get_money("nc.d400.l18"))
                },
            ))?;

            // Withholding & Payments (Lines 20a-34)
            let mut l20b_deps: Vec<String> = vec!["us.filing_status".into()];
            l20b_deps.extend(STATE_W2_WITHHOLDING_DEPS.iter().map(|&s| s.to_string()));
            l20b_deps.extend(STATE_1099_WITHHOLDING_DEPS.iter().map(|&s| s.to_string()));
            l20b_deps.extend(OWNER_DEPS.iter().map(|&s| s.to_string()));
            g.register_derived(DerivedNodeDef::new(
                "nc.d400.l20b",
                "Spouse North Carolina income tax withheld",
                "Spouse W-2 / 1099 NC income tax withholding on MFJ returns",
                vec![Citation::new(C_D400)],
                l20b_deps,
                |ctx| {
                    let wh = if filing_status(ctx) == FilingStatus::Mfj {
                        sum_owner_nc_withholding(ctx, "spouse").round_dollars()
                    } else {
                        Money::ZERO
                    };
                    Value::Money(wh)
                },
            ))?;

            let mut l20a_deps: Vec<String> = vec!["nc.d400.l20b".into()];
            l20a_deps.extend(STATE_W2_WITHHOLDING_DEPS.iter().map(|&s| s.to_string()));
            l20a_deps.extend(STATE_1099_WITHHOLDING_DEPS.iter().map(|&s| s.to_string()));
            g.register_derived(DerivedNodeDef::new(
                "nc.d400.l20a",
                "Taxpayer North Carolina income tax withheld",
                "Taxpayer W-2 / 1099 NC withholding (total NC withholding minus spouse Line 20b)",
                vec![Citation::new(C_D400)],
                l20a_deps,
                |ctx| {
                    let total = (sum_state_w2_withholding(ctx, "NC")
                        + sum_state_1099_withholding(ctx, "NC"))
                    .round_dollars();
                    let spouse = ctx.get_money("nc.d400.l20b");
                    Value::Money((total - spouse).non_negative())
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "nc.d400.l21a",
                "2026 estimated tax payments",
                "North Carolina estimated tax and extension payments",
                vec![Citation::new(C_D400)],
                vec!["nc.estimated_payments".into()],
                |ctx| {
                    Value::Money(
                        ctx.get_money("nc.estimated_payments")
                            .non_negative()
                            .round_dollars(),
                    )
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "nc.d400.l23",
                "Total payments",
                "Line 20a + Line 20b + Line 21a",
                vec![Citation::new(C_D400)],
                vec![
                    "nc.d400.l20a".into(),
                    "nc.d400.l20b".into(),
                    "nc.d400.l21a".into(),
                ],
                |ctx| {
                    Value::Money(
                        ctx.get_money("nc.d400.l20a")
                            + ctx.get_money("nc.d400.l20b")
                            + ctx.get_money("nc.d400.l21a"),
                    )
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "nc.d400.l25",
                "Net payments",
                "Line 23 total payments",
                vec![Citation::new(C_D400)],
                vec!["nc.d400.l23".into()],
                |ctx| Value::Money(ctx.get_money("nc.d400.l23")),
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "nc.d400.l26a",
                "Tax due",
                "max(0, Line 19 - Line 25)",
                vec![Citation::new(C_D400)],
                vec!["nc.d400.l19".into(), "nc.d400.l25".into()],
                |ctx| {
                    Value::Money(
                        (ctx.get_money("nc.d400.l19") - ctx.get_money("nc.d400.l25"))
                            .non_negative(),
                    )
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "nc.d400.l28",
                "Overpayment",
                "max(0, Line 25 - Line 19)",
                vec![Citation::new(C_D400)],
                vec!["nc.d400.l25".into(), "nc.d400.l19".into()],
                |ctx| {
                    Value::Money(
                        (ctx.get_money("nc.d400.l25") - ctx.get_money("nc.d400.l19"))
                            .non_negative(),
                    )
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "nc.d400.l34",
                "Amount to be refunded",
                "Line 28 overpayment to be refunded",
                vec![Citation::new(C_D400)],
                vec!["nc.d400.l28".into()],
                |ctx| Value::Money(ctx.get_money("nc.d400.l28")),
            ))?;

            // Summary nodes
            g.register_derived(DerivedNodeDef::new(
                "nc.summary.agi",
                "North Carolina AGI reference (Federal AGI)",
                "Form D-400 Line 6 Federal Adjusted Gross Income",
                vec![Citation::new(C_D400)],
                vec!["nc.d400.l6".into()],
                |ctx| Value::Money(ctx.get_money("nc.d400.l6")),
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "nc.summary.total_tax",
                "North Carolina total tax",
                "Form D-400 Line 19 total tax",
                vec![Citation::new(C_D400)],
                vec!["nc.d400.l19".into()],
                |ctx| Value::Money(ctx.get_money("nc.d400.l19")),
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "nc.summary.refund_or_owed",
                "North Carolina refund or amount owed",
                "Line 25 net payments minus Line 19 total tax",
                vec![Citation::new(C_D400)],
                vec!["nc.d400.l25".into(), "nc.d400.l19".into()],
                |ctx| Value::Money(ctx.get_money("nc.d400.l25") - ctx.get_money("nc.d400.l19")),
            ))?;

            // Scope guard
            let conformity_cite = p.conformity.source.clone();
            g.register_derived(DerivedNodeDef::new(
                "nc.scope",
                "North Carolina Tier 2 scope guard",
                "Enforces supported residency values and emits Unsupported diagnostics for Schedule A itemized deductions, Bailey/Uniformed retirement, IRC nonconformity, and nc.unsupported.*",
                vec![Citation::new(C_D400), Citation::new(&p.conformity.source)],
                vec![
                    "nc.residency".into(),
                    "nc.itemized.*".into(),
                    "nc.unsupported.*".into(),
                    "nc.bailey_retirement_deduction".into(),
                    "nc.uniformed_services_retirement_deduction".into(),
                    "nc.bonus_depreciation_addback".into(),
                    "nc.section_179_addback".into(),
                    "nc.nol_deduction".into(),
                    "nc.taxed_pte_adjustment".into(),
                ],
                move |ctx| {
                    let mut in_scope = true;

                    if let Some(res) = ctx.get_str("nc.residency")
                        && !res.trim().is_empty()
                        && !matches!(
                            res,
                            "full_year_resident" | "part_year_resident" | "nonresident"
                        )
                    {
                        ctx.emit_unsupported(
                            format!("Unrecognized North Carolina residency status {res:?} (expected full_year_resident, part_year_resident, or nonresident)"),
                            vec!["nc.residency".into()],
                            Some(C_D400.into()),
                        );
                        in_scope = false;
                    }

                    if ctx
                        .query("nc.itemized.*")
                        .into_iter()
                        .any(|(_, val)| is_triggered_unsupported(val))
                    {
                        ctx.emit_unsupported(
                            "North Carolina Schedule A itemized deductions are outside TY2026 scope pending D-401 (2026) guidance on IRC § 164 SALT cap conformity",
                            vec!["nc.itemized_deductions".into()],
                            Some(C_SCHA.into()),
                        );
                        in_scope = false;
                    }

                    for (fact_id, diag_id, desc, cite) in [
                        (
                            "nc.bailey_retirement_deduction",
                            "nc.bailey_retirement",
                            "Bailey Settlement vested government retirement deduction (Schedule S Line 20)",
                            C_SCHS,
                        ),
                        (
                            "nc.uniformed_services_retirement_deduction",
                            "nc.uniformed_services_retirement",
                            "Uniformed Services retirement deduction (Schedule S Line 21)",
                            C_SCHS,
                        ),
                        (
                            "nc.bonus_depreciation_addback",
                            "nc.bonus_depreciation",
                            "North Carolina bonus depreciation nonconformity adjustment",
                            conformity_cite.as_str(),
                        ),
                        (
                            "nc.section_179_addback",
                            "nc.section_179",
                            "North Carolina IRC § 179 nonconformity adjustment",
                            conformity_cite.as_str(),
                        ),
                        (
                            "nc.nol_deduction",
                            "nc.nol_deduction",
                            "North Carolina net operating loss (Form NC-NOL)",
                            C_SCHS,
                        ),
                        (
                            "nc.taxed_pte_adjustment",
                            "nc.taxed_pte",
                            "North Carolina taxed pass-through entity adjustment",
                            C_SCHS,
                        ),
                    ] {
                        if !ctx.get_money(fact_id).is_zero() {
                            ctx.emit_unsupported(
                                format!("{desc} is outside supported North Carolina scope"),
                                vec![diag_id.into()],
                                Some(cite.into()),
                            );
                            in_scope = false;
                        }
                    }

                    for (key, val) in ctx.query("nc.unsupported.*") {
                        if is_triggered_unsupported(val) {
                            ctx.emit_unsupported(
                                format!("{key} is outside supported North Carolina scope"),
                                vec![key.to_string()],
                                Some(C_D400.into()),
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
        register_tier1_resident_interview(registry, "nc", "North Carolina", C_D400, false);
        register_tier2_ostc_interview(registry, "nc", "North Carolina", C_D400TC);

        for (fact, kind, label, help, cite) in [
            (
                "nc.pn.nc_wages",
                QuestionKind::Money,
                "North Carolina-source / resident-period W-2 wages (Schedule PN Line 1 Col B)",
                "Override for NC-portion wages; defaults to W-2s with Box 15 = NC.",
                C_SCHPN,
            ),
            (
                "nc.pn.nc_other_income",
                QuestionKind::Money,
                "Other North Carolina-source / resident-period gross income (Schedule PN Lines 2-15 Col B)",
                "Non-wage gross income sourced to NC or received while a resident of NC (defaults to $0).",
                C_SCHPN,
            ),
            (
                "nc.pn.nc_additions",
                QuestionKind::Money,
                "North Carolina portion of Schedule S additions (Schedule PN Lines 17a-17e Col B)",
                "Portion of Schedule S additions attributable to NC or NC residency period (defaults to $0).",
                C_SCHPN,
            ),
            (
                "nc.pn.nc_deductions",
                QuestionKind::Money,
                "North Carolina portion of Schedule S deductions (Schedule PN Lines 19a-19h Col B)",
                "Portion of Schedule S deductions attributable to NC or NC residency period (defaults to $0).",
                C_SCHPN,
            ),
        ] {
            registry.register_question(
                QuestionDef::new(fact, kind, "nc", label)
                    .with_help(help)
                    .with_condition(|g| {
                        matches!(
                            g.get_value("nc.residency").as_str(),
                            Some("part_year_resident" | "nonresident")
                        )
                    })
                    .with_citation(cite),
            );
        }

        registry.register_question(
            QuestionDef::new(
                "nc.ostc.resident_modified_income",
                QuestionKind::Money,
                "nc",
                "Total income from all sources while a North Carolina resident, modified by NC adjustments (D-400TC Line 1)",
            )
            .with_help("Part-year resident override for Form D-400TC Line 1; defaults to Schedule PN Line 22.")
            .with_condition(|g| {
                g.get_value("nc.other_state_credit_claimed").as_bool() == Some(true)
                    && g.get_value("nc.residency").as_str() == Some("part_year_resident")
            })
            .with_citation(C_D400TC),
        );

        registry.register_question(
            QuestionDef::new(
                "nc.ostc.is_local_tax",
                QuestionKind::Bool,
                "nc",
                "Other-state tax was paid to a city, county, or political subdivision",
            )
            .with_help("Form D-400TC allows credit only for state or national income taxes, not city, county, or local taxes.")
            .with_condition(|g| g.get_value("nc.other_state_credit_claimed").as_bool() == Some(true))
            .with_citation(C_D400TC),
        );

        for (fact, kind, label, cite) in [
            (
                "nc.muni_interest_non_nc",
                QuestionKind::Money,
                "Interest from obligations of states other than North Carolina",
                C_SCHS,
            ),
            (
                "nc.mfs_spouse_itemizes",
                QuestionKind::Bool,
                "Spouse itemizes deductions on a separate North Carolina return",
                &p.standard_deduction.source,
            ),
            (
                "nc.use_tax",
                QuestionKind::Money,
                "North Carolina consumer use tax due",
                C_D400,
            ),
            (
                "nc.itemized.mortgage_interest",
                QuestionKind::Money,
                "North Carolina Schedule A qualified home mortgage interest",
                &p.itemized_deductions.source,
            ),
            (
                "nc.itemized.property_taxes",
                QuestionKind::Money,
                "North Carolina Schedule A real estate property taxes",
                &p.itemized_deductions.source,
            ),
            (
                "nc.itemized.charity",
                QuestionKind::Money,
                "North Carolina Schedule A charitable contributions",
                &p.itemized_deductions.source,
            ),
            (
                "nc.itemized.medical_expenses",
                QuestionKind::Money,
                "North Carolina Schedule A unreimbursed medical and dental expenses",
                &p.itemized_deductions.source,
            ),
            (
                "nc.itemized.claim_of_right",
                QuestionKind::Money,
                "North Carolina Schedule A repayment of income under claim of right",
                &p.itemized_deductions.source,
            ),
        ] {
            registry
                .register_question(QuestionDef::new(fact, kind, "nc", label).with_citation(cite));
        }
    }
}

/// Builds the North Carolina TY2026 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(NorthCarolina2026)
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::Severity;

    fn d(dollars: i64) -> Money {
        Money::from_dollars(dollars)
    }

    fn setup_nc_graph() -> Graph {
        let m = module();
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();
        g
    }

    #[test]
    fn params_load_and_verify_ty2026_rate() {
        let p = Params::load();
        assert_eq!(p.flat_tax.over, Money::ZERO);
        assert_eq!(p.flat_tax.rate, Rate::percent("3.99").unwrap());
        assert_eq!(p.standard_deduction.single, d(12_750));
        assert_eq!(p.standard_deduction.mfj, d(25_500));
        assert_eq!(p.standard_deduction.hoh, d(19_125));
        assert!(!p.itemized_deductions.tier1_supported);
        assert_eq!(p.tier2.pn_ratio_decimal_places, 4);
        assert!(!p.tier2.pn_ratio_cap_at_one);
        assert_eq!(p.tier2.ostc_ratio_decimal_places, 4);
        assert!(p.tier2.ostc_ratio_cap_at_one);

        let bad = PARAMS_TOML.replace("real_estate_tax_cap =", "property_cap =");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn forms_and_interview_include_tier2_schedules_and_questions() {
        let m = module();
        let form_ids: Vec<String> = m.forms().into_iter().map(|f| f.id).collect();
        assert!(form_ids.contains(&"nc.d400schpn".to_string()));
        assert!(form_ids.contains(&"nc.d400tc".to_string()));
        for id in &form_ids {
            assert_eq!(m.form_required(id, &Graph::new()), Some(false));
        }

        let mut reg = InterviewRegistry::new();
        m.register_interview(&mut reg);
        for fact in [
            "nc.residency",
            "nc.pn.nc_wages",
            "nc.pn.nc_other_income",
            "nc.pn.nc_additions",
            "nc.pn.nc_deductions",
            "nc.other_state_credit_claimed",
            "nc.ostc.other_state",
            "nc.ostc.qualifying_income",
            "nc.ostc.tax_paid",
            "nc.ostc.resident_modified_income",
            "nc.ostc.is_local_tax",
        ] {
            assert!(reg.asks(fact), "missing interview question for {fact}");
        }
    }

    #[test]
    fn itemized_deductions_trigger_unsupported_in_ty2026() {
        let m = module();
        assert_eq!(m.tax_year(), 2026);
        assert_eq!(m.form_required("nc.d400", &Graph::new()), Some(false));

        let mut g = setup_nc_graph();
        g.set_value("nc.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("nc.itemized.property_taxes", Value::Money(d(12_000)));

        let diags = g.get_diagnostics();
        assert!(diags.iter().any(|diag| {
            diag.severity == Severity::Unsupported
                && diag.ids.iter().any(|id| id == "nc.itemized_deductions")
        }));
    }

    #[test]
    fn unrecognized_residency_emits_unsupported() {
        let mut g = setup_nc_graph();
        g.set_value("nc.residency", Value::Enum("visitor".into()));
        assert!(g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported && diag.ids.iter().any(|id| id == "nc.residency")
        }));
    }

    #[test]
    fn worked_example_1_nonresident_zero_nc_source() {
        let mut g = setup_nc_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("nc.residency", Value::Enum("nonresident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(80_000)));
        g.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(80_000)));

        assert_eq!(g.get_value("nc.schpn.l22").as_money(), Some(Money::ZERO));
        assert_eq!(
            g.get_value("nc.d400.l13").as_rate(),
            Some(Rate::decimal("0.0000").unwrap())
        );
        assert_eq!(g.get_value("nc.d400.l14").as_money(), Some(Money::ZERO));
        assert_eq!(g.get_value("nc.d400.l15").as_money(), Some(Money::ZERO));
        assert_eq!(
            g.get_value("nc.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );
    }

    #[test]
    fn worked_example_2_nonresident_mixed_tx_and_nc_w2() {
        let mut g = setup_nc_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("nc.residency", Value::Enum("nonresident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("us.w2.0.box15", Value::Text("TX".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(60_000)));
        g.set_value("us.w2.1.box15", Value::Text("NC".into()));
        g.set_value("us.w2.1.box16", Value::Money(d(40_000)));

        assert_eq!(g.get_value("nc.d400.l12b").as_money(), Some(d(87_250)));
        assert_eq!(g.get_value("nc.schpn.l22").as_money(), Some(d(40_000)));
        assert_eq!(g.get_value("nc.schpn.l23").as_money(), Some(d(100_000)));
        assert_eq!(
            g.get_value("nc.d400.l13").as_rate(),
            Some(Rate::decimal("0.4000").unwrap())
        );
        assert_eq!(g.get_value("nc.d400.l14").as_money(), Some(d(34_900)));
        assert_eq!(g.get_value("nc.d400.l15").as_money(), Some(d(1_393)));
        assert_eq!(
            g.get_value("nc.summary.total_tax").as_money(),
            Some(d(1_393))
        );
    }

    #[test]
    fn worked_example_3_part_year_resident_60pct_split() {
        let mut g = setup_nc_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("nc.residency", Value::Enum("part_year_resident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(75_000)));
        g.set_value("nc.pn.nc_wages", Value::Money(d(45_000)));

        assert_eq!(g.get_value("nc.d400.l12b").as_money(), Some(d(62_250)));
        assert_eq!(
            g.get_value("nc.d400.l13").as_rate(),
            Some(Rate::decimal("0.6000").unwrap())
        );
        assert_eq!(g.get_value("nc.d400.l14").as_money(), Some(d(37_350)));
        assert_eq!(g.get_value("nc.d400.l15").as_money(), Some(d(1_490)));
        assert_eq!(
            g.get_value("nc.summary.total_tax").as_money(),
            Some(d(1_490))
        );
    }

    #[test]
    fn worked_example_4_nonresident_over_100pct_uncapped_ratio() {
        let mut g = setup_nc_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("nc.residency", Value::Enum("nonresident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(40_000)));
        g.set_value("nc.pn.nc_wages", Value::Money(d(50_000)));

        assert_eq!(g.get_value("nc.d400.l12b").as_money(), Some(d(27_250)));
        assert_eq!(g.get_value("nc.schpn.l22").as_money(), Some(d(50_000)));
        assert_eq!(g.get_value("nc.schpn.l23").as_money(), Some(d(40_000)));
        assert_eq!(
            g.get_value("nc.d400.l13").as_rate(),
            Some(Rate::decimal("1.2500").unwrap())
        );
        assert_eq!(g.get_value("nc.d400.l14").as_money(), Some(d(34_063)));
        assert_eq!(g.get_value("nc.d400.l15").as_money(), Some(d(1_359)));
        assert_eq!(
            g.get_value("nc.summary.total_tax").as_money(),
            Some(d(1_359))
        );
    }

    #[test]
    fn worked_example_5_resident_d400tc_va_and_no_reciprocity_block() {
        let mut g = setup_nc_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("nc.residency", Value::Enum("full_year_resident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("us.w2.0.box15", Value::Text("NC".into()));
        g.set_value("us.w2.0.box16", Value::Money(d(70_000)));
        g.set_value("us.w2.1.box15", Value::Text("VA".into()));
        g.set_value("us.w2.1.box16", Value::Money(d(30_000)));
        g.set_value("nc.other_state_credit_claimed", Value::Bool(true));
        g.set_value("nc.ostc.other_state", Value::Text("VA".into()));
        g.set_value("nc.ostc.qualifying_income", Value::Money(d(30_000)));
        g.set_value("nc.ostc.tax_paid", Value::Money(d(1_500)));

        assert_eq!(
            g.get_value("nc.d400.l13").as_rate(),
            Some(Rate::decimal("1.0000").unwrap())
        );
        assert_eq!(g.get_value("nc.d400.l14").as_money(), Some(d(87_250)));
        assert_eq!(g.get_value("nc.d400.l15").as_money(), Some(d(3_481)));
        assert_eq!(
            g.get_value("nc.d400tc.l3").as_rate(),
            Some(Rate::decimal("0.3000").unwrap())
        );
        assert_eq!(g.get_value("nc.d400tc.l5").as_money(), Some(d(1_044)));
        assert_eq!(g.get_value("nc.d400tc.l7a").as_money(), Some(d(1_044)));
        assert_eq!(g.get_value("nc.d400.l16").as_money(), Some(d(1_044)));
        assert_eq!(g.get_value("nc.d400.l17").as_money(), Some(d(2_437)));
        assert_eq!(
            g.get_value("nc.summary.total_tax").as_money(),
            Some(d(2_437))
        );
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        );
    }

    #[test]
    fn part_year_resident_d400tc_fallback_and_override() {
        let mut g = setup_nc_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("nc.residency", Value::Enum("part_year_resident".into()));
        g.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        g.set_value("nc.pn.nc_wages", Value::Money(d(60_000)));
        g.set_value("nc.other_state_credit_claimed", Value::Bool(true));
        g.set_value("nc.ostc.other_state", Value::Text("VA".into()));
        g.set_value("nc.ostc.qualifying_income", Value::Money(d(15_000)));
        g.set_value("nc.ostc.tax_paid", Value::Money(d(800)));

        // Without override, l1 falls back to nc.schpn.l22 ($60,000); l3 = 15000/60000 = 0.2500.
        assert_eq!(g.get_value("nc.d400tc.l1").as_money(), Some(d(60_000)));
        assert_eq!(
            g.get_value("nc.d400tc.l3").as_rate(),
            Some(Rate::decimal("0.2500").unwrap())
        );
        // l12b = 87250 * 0.6000 = 52350; l15 = 52350 * 3.99% = 2088.765 -> 2089; l5 = 2089 * 0.25 = 522.25 -> 522
        assert_eq!(g.get_value("nc.d400.l15").as_money(), Some(d(2_089)));
        assert_eq!(g.get_value("nc.d400.l16").as_money(), Some(d(522)));

        // With explicit override nc.ostc.resident_modified_income = $50,000 -> ratio 0.3000 -> limit 627
        g.set_value("nc.ostc.resident_modified_income", Value::Money(d(50_000)));
        assert_eq!(g.get_value("nc.d400tc.l1").as_money(), Some(d(50_000)));
        assert_eq!(
            g.get_value("nc.d400tc.l3").as_rate(),
            Some(Rate::decimal("0.3000").unwrap())
        );
        assert_eq!(g.get_value("nc.d400.l16").as_money(), Some(d(627)));
    }

    #[test]
    fn ostc_nonresident_and_local_tax_emit_error_and_zero() {
        // Nonresident claiming D-400TC emits Error and returns $0
        let mut nr = setup_nc_graph();
        nr.set_value("us.filing_status", Value::Enum("single".into()));
        nr.set_value("nc.residency", Value::Enum("nonresident".into()));
        nr.set_value("us.f1040.l11b", Value::Money(d(80_000)));
        nr.set_value("nc.pn.nc_wages", Value::Money(d(80_000)));
        nr.set_value("nc.other_state_credit_claimed", Value::Bool(true));
        nr.set_value("nc.ostc.other_state", Value::Text("VA".into()));
        nr.set_value("nc.ostc.qualifying_income", Value::Money(d(20_000)));
        nr.set_value("nc.ostc.tax_paid", Value::Money(d(1_000)));

        assert_eq!(nr.get_value("nc.d400.l16").as_money(), Some(Money::ZERO));
        assert!(nr.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag
                    .ids
                    .iter()
                    .any(|id| id == "nc.other_state_credit_claimed")
        }));

        // Resident claiming local/city/county tax emits Error and returns $0
        let mut local = setup_nc_graph();
        local.set_value("us.filing_status", Value::Enum("single".into()));
        local.set_value("nc.residency", Value::Enum("full_year_resident".into()));
        local.set_value("us.f1040.l11b", Value::Money(d(100_000)));
        local.set_value("nc.other_state_credit_claimed", Value::Bool(true));
        local.set_value("nc.ostc.other_state", Value::Text("OH".into()));
        local.set_value("nc.ostc.qualifying_income", Value::Money(d(25_000)));
        local.set_value("nc.ostc.tax_paid", Value::Money(d(500)));
        local.set_value("nc.ostc.is_local_tax", Value::Bool(true));

        assert_eq!(local.get_value("nc.d400.l16").as_money(), Some(Money::ZERO));
        assert!(local.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                && diag.ids.iter().any(|id| id == "nc.ostc.is_local_tax")
        }));
    }

    #[test]
    fn schedule_pn_and_d400tc_zero_and_negative_guards() {
        // Negative/zero NC modified income (l22 <= 0) -> ratio 0.0000, tax $0
        let mut neg_nc = setup_nc_graph();
        neg_nc.set_value("us.filing_status", Value::Enum("single".into()));
        neg_nc.set_value("nc.residency", Value::Enum("nonresident".into()));
        neg_nc.set_value("us.f1040.l11b", Value::Money(d(50_000)));
        neg_nc.set_value("nc.pn.nc_wages", Value::Money(d(10_000)));
        neg_nc.set_value("nc.pn.nc_other_income", Value::Money(d(-15_000)));
        assert_eq!(neg_nc.get_value("nc.schpn.l22").as_money(), Some(d(-5_000)));
        assert_eq!(neg_nc.get_value("nc.d400.l13").as_rate(), Some(Rate::ZERO));
        assert_eq!(
            neg_nc.get_value("nc.d400.l14").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(
            neg_nc.get_value("nc.d400.l15").as_money(),
            Some(Money::ZERO)
        );

        // Negative/zero total modified income (l23 <= 0) -> ratio 0.0000, tax $0
        let mut neg_tot = setup_nc_graph();
        neg_tot.set_value("us.filing_status", Value::Enum("single".into()));
        neg_tot.set_value("nc.residency", Value::Enum("nonresident".into()));
        neg_tot.set_value("us.f1040.l11b", Value::Money(d(-20_000)));
        neg_tot.set_value("nc.pn.nc_wages", Value::Money(d(10_000)));
        assert_eq!(
            neg_tot.get_value("nc.schpn.l23").as_money(),
            Some(d(-20_000))
        );
        assert_eq!(neg_tot.get_value("nc.d400.l13").as_rate(), Some(Rate::ZERO));
        assert_eq!(
            neg_tot.get_value("nc.d400.l14").as_money(),
            Some(Money::ZERO)
        );
        assert_eq!(
            neg_tot.get_value("nc.d400.l15").as_money(),
            Some(Money::ZERO)
        );

        // Zero/negative OSTC base or qualifying income -> ratio 0.0000, credit $0
        let mut ostc_zero = setup_nc_graph();
        ostc_zero.set_value("us.filing_status", Value::Enum("single".into()));
        ostc_zero.set_value("nc.residency", Value::Enum("full_year_resident".into()));
        ostc_zero.set_value("us.f1040.l11b", Value::Money(d(-5_000)));
        ostc_zero.set_value("nc.other_state_credit_claimed", Value::Bool(true));
        ostc_zero.set_value("nc.ostc.other_state", Value::Text("VA".into()));
        ostc_zero.set_value("nc.ostc.qualifying_income", Value::Money(d(-1_000)));
        ostc_zero.set_value("nc.ostc.tax_paid", Value::Money(d(500)));
        assert_eq!(
            ostc_zero.get_value("nc.d400tc.l3").as_rate(),
            Some(Rate::ZERO)
        );
        assert_eq!(
            ostc_zero.get_value("nc.d400.l16").as_money(),
            Some(Money::ZERO)
        );

        // Qualifying income exceeding resident modified income caps ratio at 1.0000
        let mut ostc_cap = setup_nc_graph();
        ostc_cap.set_value("us.filing_status", Value::Enum("single".into()));
        ostc_cap.set_value("nc.residency", Value::Enum("full_year_resident".into()));
        ostc_cap.set_value("us.f1040.l11b", Value::Money(d(50_000)));
        ostc_cap.set_value("nc.other_state_credit_claimed", Value::Bool(true));
        ostc_cap.set_value("nc.ostc.other_state", Value::Text("VA".into()));
        ostc_cap.set_value("nc.ostc.qualifying_income", Value::Money(d(75_000)));
        ostc_cap.set_value("nc.ostc.tax_paid", Value::Money(d(2_000)));
        assert_eq!(
            ostc_cap.get_value("nc.d400tc.l3").as_rate(),
            Some(Rate::decimal("1.0000").unwrap())
        );
        // l12b = 50000 - 12750 = 37250; l15 = 37250 * 3.99% = 1486.275 -> 1486; credit capped at l15 = 1486
        assert_eq!(ostc_cap.get_value("nc.d400.l15").as_money(), Some(d(1_486)));
        assert_eq!(ostc_cap.get_value("nc.d400.l16").as_money(), Some(d(1_486)));
        assert_eq!(
            ostc_cap.get_value("nc.summary.total_tax").as_money(),
            Some(Money::ZERO)
        );
    }
}
