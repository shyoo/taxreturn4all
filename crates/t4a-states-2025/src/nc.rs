//! North Carolina tax year 2025 module (`nc`, Form D-400 / Schedule S / Schedule A / D-400TC).
//!
//! Implements Tier 1 full-year resident North Carolina individual income tax under
//! `nc-dor.d401.2025`, `nc-dor.d400.2025`, `nc-dor.d400-schs.2025`, `nc-dor.d400-scha.2025`,
//! `nc-dor.d400tc.2025`, `nc-leg.gs105-153-7.2025`, and `nc-leg.gs105-153-5.2025`:
//! - TY2025 flat `4.25%` tax (`N.C.G.S. § 105-153.7(a)`)
//! - Federal AGI starting point (`D-400` Line 6)
//! - Schedule S core additions (non-NC municipal interest) and deductions (state tax refund,
//!   100% U.S. government obligations interest, 100% Social Security / RR benefits)
//! - North Carolina Child Deduction Table (`D-401` p.13) based on filing status and FAGI
//! - NC Standard Deduction (`$12,750` Single/MFS, `$19,125` HOH, `$25,500` MFJ/QSS, `$0` MFS
//!   spouse itemizing; no extra 65+/blind deduction) or NC Schedule A Itemized Deductions
//!   (`$10,000`/`$5,000` MFS real estate tax sub-cap, `$20,000` mortgage + property tax cap,
//!   `7.5%` medical floor, `$3,000` Claim of Right threshold / `2%` floor)
//! - Explicit `Unsupported` boundaries for part-year/nonresident (`Schedule PN`), credit for
//!   taxes paid to another state (`Form D-400TC`), `nc.unsupported.*`, Bailey / Uniformed Services
//!   retirement deductions, and post-2023-01-01 IRC nonconformity items.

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

/// The North Carolina TY2025 parameter file, verbatim.
pub const PARAMS_TOML: &str = include_str!("../params/nc.toml");

const C_D400: &str = "NC Form D-400 (2025) pp.2-3 (nc-dor.d400.2025); NC Form D-401 (2025) pp.4, 13-14 (nc-dor.d401.2025)";
const C_SCHS: &str = "NC D-400 Schedule S (2025) p.2 (nc-dor.d400-schs.2025); NC Form D-401 (2025) pp.17-20 (nc-dor.d401.2025)";
const C_SCHA: &str = "NC D-400 Schedule A (2025) p.2 (nc-dor.d400-scha.2025); NC Form D-401 (2025) p.20 (nc-dor.d401.2025)";
const C_D400TC: &str = "NC Form D-400TC (2025) (nc-dor.d400tc.2025); NC Form D-401 (2025) pp.14, 22-24 (nc-dor.d401.2025)";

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

/// Verified TY2025 North Carolina tax parameters from `params/nc.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub flat_tax: FlatTaxParams,
    pub standard_deduction: StandardDeductionParams,
    pub child_deduction: ChildDeductionParams,
    pub itemized_deductions: ItemizedDeductionsParams,
    pub conformity: ConformityParams,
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
    !matches!(val, Value::Absent | Value::Bool(false))
}

/// North Carolina TY2025 [`StateModule`] (`Form D-400`).
#[derive(Debug, Clone, Default)]
pub struct NorthCarolina2025;

impl StateModule for NorthCarolina2025 {
    fn state_code(&self) -> &str {
        "nc"
    }

    fn display_name(&self) -> &str {
        "North Carolina"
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

    fn form_required(&self, form: &str, graph: &Graph) -> Option<bool> {
        let m = |id: &str| graph.get_value(id).as_money().unwrap_or(Money::ZERO);
        match form {
            "d400" | "nc.d400" => Some(true),
            "d400schs" | "schs" | "nc.d400schs" => {
                Some(m("nc.d400.l7") > Money::ZERO || m("nc.d400.l9") > Money::ZERO)
            }
            "d400scha" | "scha" | "nc.d400scha" => {
                let p = Params::load();
                let fs = graph.get_value("us.filing_status");
                let fs_str = fs.as_str().unwrap_or("single");
                let mfs_spouse_itemizes = fs_str == "mfs"
                    && (graph.get_value("nc.mfs_spouse_itemizes").as_bool() == Some(true)
                        || graph.get_value("us.spouse.itemizes_separate").as_bool() == Some(true));
                let std_ded = match fs_str {
                    "mfj" => p.standard_deduction.mfj,
                    "qss" => p.standard_deduction.qss,
                    "hoh" => p.standard_deduction.hoh,
                    "mfs" if mfs_spouse_itemizes => p.standard_deduction.mfs_spouse_itemizing,
                    "mfs" => p.standard_deduction.mfs_spouse_not_itemizing,
                    _ => p.standard_deduction.single,
                };
                let itemized = m("nc.d400scha.l10");
                Some(itemized > std_ded || (mfs_spouse_itemizes && itemized > Money::ZERO))
            }
            "d400tc" | "nc.d400tc" => Some(m("nc.d400.l16") > Money::ZERO),
            _ => None,
        }
    }

    fn export_cover(&self, graph: &Graph) -> Option<StateCover> {
        let due = graph
            .get_value("nc.d400.l26a")
            .as_money()
            .unwrap_or(Money::ZERO);
        let refund = graph
            .get_value("nc.d400.l34")
            .as_money()
            .unwrap_or(Money::ZERO);
        // nc-dor.d401.2025 pp.3, 8, 26 ("What You Should Send Us...", "Where Do I File?", "How Can I Pay?")
        let mailing_address = if refund > Money::ZERO && due == Money::ZERO {
            vec![
                "NC Department of Revenue".into(),
                "PO Box R".into(),
                "Raleigh, NC 27634-0001".into(),
            ]
        } else {
            vec![
                "NC Department of Revenue".into(),
                "PO Box 25000".into(),
                "Raleigh, NC 27640-0640".into(),
            ]
        };
        let mut attachments = vec![
            "Attach federal Forms W-2 and 1099 showing North Carolina income tax withheld.".into(),
            "Include Form D-400 Schedule S or Schedule A if required (attach federal Form 1040 only if non-NC address)."
                .into(),
            "Sign and date Form D-400 page 2 (both spouses must sign if filing a joint return)."
                .into(),
        ];
        if due > Money::ZERO {
            attachments.push(
                "Make check or money order payable to \"NC Department of Revenue\" (US funds) with \"2025 D-400\" and last 4 of SSN."
                    .into(),
            );
            attachments.push(
                "Enclose personalized Form D-400V payment voucher with your return and payment."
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

            // Schedule A Itemized Deductions
            let item_p = p.itemized_deductions.clone();
            g.register_derived(DerivedNodeDef::new(
                "nc.d400scha.l5",
                "Home mortgage interest and real estate property taxes (capped)",
                "min(mortgage_interest + min(property_taxes, $10,000/$5,000 MFS), $20,000)",
                vec![Citation::new(C_SCHA), Citation::new(&p.itemized_deductions.source)],
                vec![
                    "us.filing_status".into(),
                    "nc.itemized.mortgage_interest".into(),
                    "nc.itemized.property_taxes".into(),
                ],
                move |ctx| {
                    let prop_cap = if filing_status(ctx) == FilingStatus::Mfs {
                        item_p.real_estate_tax_cap_mfs
                    } else {
                        item_p.real_estate_tax_cap
                    };
                    let prop = ctx
                        .get_money("nc.itemized.property_taxes")
                        .non_negative()
                        .min(prop_cap);
                    let mortgage = ctx
                        .get_money("nc.itemized.mortgage_interest")
                        .non_negative();
                    let capped = (mortgage + prop).min(item_p.mortgage_interest_and_property_tax_cap);
                    Value::Money(capped.round_dollars())
                },
            ))?;

            let item_p2 = p.itemized_deductions.clone();
            g.register_derived(DerivedNodeDef::new(
                "nc.d400scha.l10",
                "Total North Carolina itemized deductions",
                "Schedule A Line 5 + charity + medical (>7.5% FAGI) + claim of right (> $3,000 or >2% FAGI)",
                vec![Citation::new(C_SCHA), Citation::new(&p.itemized_deductions.source)],
                vec![
                    "nc.d400scha.l5".into(),
                    "nc.d400.l6".into(),
                    "nc.itemized.charity".into(),
                    "nc.itemized.medical_expenses".into(),
                    "nc.itemized.claim_of_right".into(),
                ],
                move |ctx| {
                    let l5 = ctx.get_money("nc.d400scha.l5");
                    let fagi = ctx.get_money("nc.d400.l6").non_negative();
                    let charity = ctx.get_money("nc.itemized.charity").non_negative();
                    let med_floor = fagi.mul_rate(item_p2.medical_agi_floor_rate);
                    let medical = (ctx.get_money("nc.itemized.medical_expenses").non_negative()
                        - med_floor)
                        .non_negative();
                    let cor_raw = ctx.get_money("nc.itemized.claim_of_right").non_negative();
                    let claim_of_right = if cor_raw > item_p2.claim_of_right_threshold {
                        cor_raw
                    } else {
                        (cor_raw - fagi.mul_rate(item_p2.claim_of_right_floor_rate)).non_negative()
                    };
                    Value::Money((l5 + charity + medical + claim_of_right).round_dollars())
                },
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
                "North Carolina standard or itemized deductions",
                "Larger of NC standard deduction ($12,750/$19,125/$25,500, or $0 if MFS spouse itemizes) or NC Schedule A",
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
                        let _ = std_p.mfs_spouse_itemizing;
                        return Value::Money(itemized);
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
                "Schedule S deductions plus child deduction plus standard/itemized deduction",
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

            g.register_derived(DerivedNodeDef::new(
                "nc.d400.l14",
                "North Carolina taxable income",
                "Line 12b for full-year North Carolina residents",
                vec![Citation::new(C_D400)],
                vec!["nc.d400.l12b".into()],
                |ctx| Value::Money(ctx.get_money("nc.d400.l12b")),
            ))?;

            let flat_over = p.flat_tax.over;
            let flat_rate = p.flat_tax.rate;
            g.register_derived(DerivedNodeDef::new(
                "nc.d400.l15",
                "North Carolina income tax",
                "4.25% flat tax on North Carolina taxable income, rounded to nearest dollar",
                vec![Citation::new(&p.flat_tax.source)],
                vec!["nc.d400.l14".into()],
                move |ctx| {
                    let taxable = (ctx.get_money("nc.d400.l14") - flat_over).non_negative();
                    Value::Money(eval_flat_tax(taxable, flat_rate).round_dollars())
                },
            ))?;

            g.register_derived(DerivedNodeDef::new(
                "nc.d400.l16",
                "Tax credits",
                "Form D-400TC tax credits ($0 in Tier 1; claiming triggers Unsupported)",
                vec![Citation::new(C_D400TC)],
                vec![],
                |_ctx| Value::Money(Money::ZERO),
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
                "2025 estimated tax payments",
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
                "North Carolina Tier 1 scope guard",
                "Enforces full-year resident scope and emits Unsupported diagnostics for Schedule PN, D-400TC, Bailey/Uniformed retirement, IRC nonconformity, and nc.unsupported.*",
                vec![Citation::new(C_D400), Citation::new(&p.conformity.source)],
                vec![
                    "nc.residency".into(),
                    "nc.other_state_credit_claimed".into(),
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
                        && res != "full_year_resident"
                    {
                        ctx.emit_unsupported(
                            format!("North Carolina residency status {res:?} requires Schedule PN, which is outside Tier 1 full-year resident scope"),
                            vec!["nc.residency".into()],
                            Some(C_D400.into()),
                        );
                        in_scope = false;
                    }

                    if ctx.get_bool("nc.other_state_credit_claimed") {
                        ctx.emit_unsupported(
                            "Credit for income taxes paid to another state (Form D-400TC) is outside Tier 1 North Carolina scope",
                            vec!["nc.other_state_credit".into()],
                            Some(C_D400TC.into()),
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
                                format!("{desc} is outside Tier 1 North Carolina scope"),
                                vec![diag_id.into()],
                                Some(cite.into()),
                            );
                            in_scope = false;
                        }
                    }

                    for (key, val) in ctx.query("nc.unsupported.*") {
                        if is_triggered_unsupported(val) {
                            ctx.emit_unsupported(
                                format!("{key} is outside supported North Carolina Tier 1 scope"),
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

/// Builds the North Carolina TY2025 [`StateModule`].
pub fn module() -> Arc<dyn StateModule> {
    Arc::new(NorthCarolina2025)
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
        m.register_rules(&mut graph).expect("nc register_rules");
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
        assert_eq!(p.flat_tax.over, Money::ZERO);
        assert_eq!(p.flat_tax.rate, Rate::percent("4.25").unwrap());
        assert_eq!(p.standard_deduction.single, Money::from_dollars(12_750));
        assert_eq!(p.standard_deduction.mfj, Money::from_dollars(25_500));
        assert_eq!(p.standard_deduction.hoh, Money::from_dollars(19_125));
        assert_eq!(p.standard_deduction.mfs_spouse_itemizing, Money::ZERO);
        assert_eq!(
            p.itemized_deductions.real_estate_tax_cap,
            Money::from_dollars(10_000)
        );
        assert_eq!(
            p.itemized_deductions.real_estate_tax_cap_mfs,
            Money::from_dollars(5_000)
        );
        assert_eq!(
            p.itemized_deductions.mortgage_interest_and_property_tax_cap,
            Money::from_dollars(20_000)
        );
        assert_eq!(
            p.itemized_deductions.claim_of_right_threshold,
            Money::from_dollars(3_000)
        );
        assert_eq!(p.conformity.irc_conformity_date, "2023-01-01");

        let bad = PARAMS_TOML.replace("real_estate_tax_cap =", "property_cap =");
        assert!(Params::parse(&bad).is_err());
    }

    #[test]
    fn module_metadata_and_interview() {
        let m = module();
        assert_eq!(m.state_code(), "nc");
        assert_eq!(m.display_name(), "North Carolina");
        assert_eq!(m.tax_year(), 2025);
        assert_eq!(m.tax_regime(), StateTaxRegime::Flat);
        assert_eq!(m.primary_form(), Some("nc.d400"));
        assert_eq!(m.forms().len(), 4);
        let summary = m.summary_config();
        assert_eq!(summary.agi_line.as_deref(), Some("nc.summary.agi"));
        assert_eq!(
            summary.total_tax_line.as_deref(),
            Some("nc.summary.total_tax")
        );
        assert_eq!(
            summary.refund_or_owed_line.as_deref(),
            Some("nc.summary.refund_or_owed")
        );

        let mut interview = InterviewRegistry::new();
        m.register_interview(&mut interview);
        assert!(interview.asks("nc.residency"));
        assert!(interview.asks("nc.estimated_payments"));
        assert!(interview.asks("nc.other_state_credit_claimed"));
        assert!(interview.asks("nc.muni_interest_non_nc"));
        assert!(interview.asks("nc.itemized.mortgage_interest"));
    }

    #[test]
    fn schedule_a_caps_and_claim_of_right_threshold() {
        let m = module();
        let mut g = Graph::new();
        let mut iv = InterviewRegistry::new();
        t4a_fed_2025::register(&mut g, &mut iv).unwrap();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(100_000)));
        g.set_value(
            "nc.itemized.property_taxes",
            Value::Money(Money::from_dollars(14_000)),
        );
        g.set_value(
            "nc.itemized.mortgage_interest",
            Value::Money(Money::from_dollars(15_000)),
        );
        g.set_value(
            "nc.itemized.charity",
            Value::Money(Money::from_dollars(4_000)),
        );
        g.set_value(
            "nc.itemized.claim_of_right",
            Value::Money(Money::from_dollars(3_500)),
        );

        // Property tax capped at $10,000; $15,000 + $10,000 = $25,000 capped at $20,000 on Line 5
        assert_eq!(
            g.get_value("nc.d400scha.l5").as_money(),
            Some(Money::from_dollars(20_000))
        );
        // Claim of right > $3,000 is allowed in full ($3,500) -> Line 10 = $20,000 + $4,000 + $3,500 = $27,500
        assert_eq!(
            g.get_value("nc.d400scha.l10").as_money(),
            Some(Money::from_dollars(27_500))
        );
        assert_eq!(
            g.get_value("nc.d400.l11").as_money(),
            Some(Money::from_dollars(27_500))
        );

        // Claim of right <= $3,000 is subject to 2% FAGI floor ($2,000): $2,500 - $2,000 = $500
        g.set_value(
            "nc.itemized.claim_of_right",
            Value::Money(Money::from_dollars(2_500)),
        );
        assert_eq!(
            g.get_value("nc.d400scha.l10").as_money(),
            Some(Money::from_dollars(24_500))
        );
    }

    #[test]
    fn mfj_splits_taxpayer_and_spouse_withholding() {
        let m = module();
        let mut g = Graph::new();
        let mut iv = InterviewRegistry::new();
        t4a_fed_2025::register(&mut g, &mut iv).unwrap();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box15", Value::Text("NC".into()));
        g.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(1_800)));

        g.set_value("us.w2.1.owner", Value::Enum("spouse".into()));
        g.set_value("us.w2.1.box15", Value::Text("NC".into()));
        g.set_value("us.w2.1.box17", Value::Money(Money::from_dollars(1_200)));

        assert_eq!(
            g.get_value("nc.d400.l20a").as_money(),
            Some(Money::from_dollars(1_800))
        );
        assert_eq!(
            g.get_value("nc.d400.l20b").as_money(),
            Some(Money::from_dollars(1_200))
        );
    }

    #[test]
    fn fixture_single_w2() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/nc/nc-single-w2.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_mfj_dependents() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/nc/nc-mfj-dependents.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_senior_retirement() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/nc/nc-senior-retirement.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_investor_treasury() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/nc/nc-investor-treasury.toml"
        ));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn fixture_high_earner_unsupported() {
        let (scenario, graph, diags) = run_fixture(include_str!(
            "../../../fixtures/states/2025/nc/nc-high-earner-unsupported.toml"
        ));
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert_eq!(unsupported.len(), 1, "expected 1 unsupported: {diags:?}");
        assert_eq!(
            unsupported[0].ids,
            vec!["nc.other_state_credit".to_string()]
        );
        assert!(
            !diags.iter().any(|d| d.severity == Severity::Error),
            "unexpected error diagnostics: {diags:?}"
        );
        assert_expected_lines(&scenario, &graph);
    }

    #[test]
    fn form_required_and_export_cover_refund_and_balance_due() {
        let m = NorthCarolina2025;
        let mut g = Graph::new();
        m.register_rules(&mut g).unwrap();
        g.recompute_all();

        assert_eq!(m.form_required("d400", &g), Some(true));
        assert_eq!(m.form_required("nc.d400", &g), Some(true));
        assert_eq!(m.form_required("d400schs", &g), Some(false));
        assert_eq!(m.form_required("d400scha", &g), Some(false));
        assert_eq!(m.form_required("d400tc", &g), Some(false));
        assert_eq!(m.form_required("other", &g), None);

        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("nc.d400.l7", Value::Money(Money::from_dollars(500)));
        assert_eq!(m.form_required("d400schs", &g), Some(true));

        g.set_value("nc.d400scha.l10", Value::Money(Money::from_dollars(20_000)));
        assert_eq!(m.form_required("d400scha", &g), Some(true));

        g.set_value("nc.d400.l26a", Value::Money(Money::ZERO));
        g.set_value("nc.d400.l34", Value::Money(Money::from_dollars(200)));
        let cover_ref = m.export_cover(&g).expect("export cover refund");
        assert!(
            cover_ref
                .mailing_address
                .iter()
                .any(|s| s.contains("PO Box R")),
            "expected refund PO Box R: {:?}",
            cover_ref.mailing_address
        );
        assert!(cover_ref.attachments.iter().all(|s| s.len() < 160));

        g.set_value("nc.d400.l34", Value::Money(Money::ZERO));
        g.set_value("nc.d400.l26a", Value::Money(Money::from_dollars(350)));
        let cover_due = m.export_cover(&g).expect("export cover due");
        assert!(
            cover_due
                .mailing_address
                .iter()
                .any(|s| s.contains("PO Box 25000")),
            "expected balance-due PO Box 25000: {:?}",
            cover_due.mailing_address
        );
        assert!(
            cover_due
                .attachments
                .iter()
                .any(|s| s.contains("NC Department of Revenue"))
        );
        assert!(cover_due.attachments.iter().all(|s| s.len() < 160));
    }
}
