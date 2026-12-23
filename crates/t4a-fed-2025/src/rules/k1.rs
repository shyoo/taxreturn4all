//! Schedule K-1 (Forms 1065, 1120-S, and 1041) pass-through intake — TY2025.
//!
//! Citations: `irs.i1065sk1.2025`, `irs.i1120ssk.2025`, `irs.i1041sk1.2025`,
//! `irs.f1040se.2025`, `irs.i8995a.2025`,
//! `IRC §§ 199A, 465, 469, 704(d), 1366(d), 1402, 1411`.

use super::{money, node};
use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_model::{Choice, InterviewRegistry, QuestionDef, QuestionKind, RepeatGroupDef};
use t4a_money::Money;

pub const MAX_K1_FORMS: usize = 5;

const CITE: &str = "irs.i1065sk1.2025; irs.i1120ssk.2025; irs.i1041sk1.2025; irs.f1040se.2025; IRC §§ 199A, 469, 1411";

fn bool_node<F>(
    g: &mut Graph,
    id: &str,
    label: &str,
    desc: &str,
    cite: &str,
    deps: &[&str],
    f: F,
) -> Result<(), GraphError>
where
    F: Fn(&EvalContext) -> bool + Send + Sync + 'static,
{
    node(g, id, label, desc, cite, deps, move |c| Value::Bool(f(c)))
}

const SLOT_FIELDS: &[(&str, &str)] = &[
    ("entity_type", "Entity type (1065, 1120s, or 1041)"),
    ("entity_name", "Partnership / S corp / estate / trust name"),
    ("ein", "Entity EIN"),
    ("owner", "Recipient owner (taxpayer or spouse)"),
    (
        "materially_participated",
        "Materially participated under IRC § 469(h)",
    ),
    (
        "is_passive",
        "Passive activity override (defaults to !materially_participated)",
    ),
    (
        "basis_at_risk_confirmed",
        "Confirmed tax basis and at-risk amount (§§ 704(d), 1366(d), 465)",
    ),
    (
        "ordinary_income",
        "Ordinary business income or (loss) (1065/1120-S Box 1, 1041 Box 6)",
    ),
    (
        "net_rental_real_estate",
        "Net rental real estate income or (loss) (1065/1120-S Box 2, 1041 Box 7)",
    ),
    (
        "other_rental_income",
        "Other net rental income or (loss) (1065/1120-S Box 3, 1041 Box 8)",
    ),
    (
        "guaranteed_payments",
        "Guaranteed payments (1065 Box 4c only)",
    ),
    (
        "royalties",
        "Royalties (1065 Box 7 / 1120-S Box 6) or other portfolio income (1041 Box 5)",
    ),
    (
        "interest",
        "Taxable interest income (1065 Box 5 / 1120-S Box 4 / 1041 Box 1)",
    ),
    (
        "tax_exempt_interest",
        "Tax-exempt interest (1065 Box 18A / 1120-S Box 16A / 1041 Box 14A)",
    ),
    (
        "ordinary_dividends",
        "Ordinary dividends (1065 Box 6a / 1120-S Box 5a / 1041 Box 2a)",
    ),
    (
        "qualified_dividends",
        "Qualified dividends (1065 Box 6b / 1120-S Box 5b / 1041 Box 2b)",
    ),
    (
        "st_cap_gain",
        "Net short-term capital gain or (loss) (1065 Box 8 / 1120-S Box 7 / 1041 Box 3)",
    ),
    (
        "lt_cap_gain",
        "Net long-term capital gain or (loss) (1065 Box 9a / 1120-S Box 8a / 1041 Box 4a)",
    ),
    (
        "se_earnings",
        "Net self-employment earnings or (loss) (1065 Box 14 Code A only)",
    ),
    (
        "qbi_income",
        "Section 199A QBI income or (loss) (1065 Box 20Z / 1120-S Box 17V / 1041 Box 14I)",
    ),
    ("qbi_w2_wages", "Section 199A allocable W-2 wages"),
    (
        "qbi_ubia",
        "Section 199A allocable UBIA of qualified property",
    ),
    (
        "qbi_is_sstb",
        "Section 199A specified service trade or business (SSTB)",
    ),
    (
        "reit_dividends",
        "Section 199A qualified REIT dividends (Schedule K-1 statement)",
    ),
    ("is_ptp", "Publicly traded partnership indicator"),
    (
        "has_foreign_k2_k3_or_ftc",
        "Foreign partnership / Schedules K-2 or K-3 / foreign taxes indicator",
    ),
    (
        "sec_179_deduction",
        "Section 179 deduction (1065 Box 12 / 1120-S Box 11)",
    ),
    (
        "sec_1231_gain_loss",
        "Net section 1231 gain or (loss) (1065 Box 10 / 1120-S Box 9)",
    ),
    (
        "collectibles_or_1250",
        "Collectibles (28%) or unrecaptured section 1250 gain",
    ),
    (
        "amt_items",
        "Alternative minimum tax adjustment items (Box 17/15/12)",
    ),
    (
        "unreimbursed_expenses",
        "Unreimbursed partnership expenses (Schedule E line 27)",
    ),
    (
        "niit_adjustment",
        "Section 1411 NIIT adjustment (1041 Box 14H / 1065 Box 20Y / 1120-S Box 17U)",
    ),
];

#[derive(Clone, Copy, Default)]
pub struct K1QbiSlot {
    pub income: Money,
    pub w2_wages: Money,
    pub ubia: Money,
    pub is_sstb: bool,
    pub is_active: bool,
}

#[derive(Clone, Copy, Default)]
struct K1Eval {
    in_scope: bool,
    part1_royalties: Money,
    part2_passive_income: Money,
    part2_passive_loss: Money,
    part2_nonpassive_income: Money,
    part2_nonpassive_loss: Money,
    part3_passive_income: Money,
    part3_passive_loss: Money,
    part3_nonpassive_income: Money,
    part3_nonpassive_loss: Money,
    part3_royalties_nonpassive: Money,
    total_interest: Money,
    total_tax_exempt_interest: Money,
    total_ordinary_dividends: Money,
    total_qualified_dividends: Money,
    total_st_cap_gain: Money,
    total_lt_cap_gain: Money,
    se_taxpayer: Money,
    se_spouse: Money,
    qbi: [K1QbiSlot; MAX_K1_FORMS],
    total_reit_dividends: Money,
    nii: Money,
    nonpassive_trade_or_business: Money,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EntityKind {
    Partnership1065,
    SCorp1120S,
    TrustEstate1041,
}

impl EntityKind {
    fn from_value(val: &Value) -> Option<Self> {
        match val {
            Value::Enum(s) | Value::Text(s) => match s.trim().to_ascii_lowercase().as_str() {
                "1065" | "f1065" | "partnership_1065" => Some(Self::Partnership1065),
                "1120s" | "1120-s" | "f1120s" | "s_corp_1120s" => Some(Self::SCorp1120S),
                "1041" | "f1041" | "estate_trust_1041" => Some(Self::TrustEstate1041),
                _ => None,
            },
            Value::Integer(1065) => Some(Self::Partnership1065),
            Value::Integer(1041) => Some(Self::TrustEstate1041),
            Value::Money(m) if *m == Money::from_dollars(1065) => Some(Self::Partnership1065),
            Value::Money(m) if *m == Money::from_dollars(1041) => Some(Self::TrustEstate1041),
            _ => None,
        }
    }
}

fn eval_k1(c: &EvalContext, emit_diags: bool) -> K1Eval {
    let mut out = K1Eval {
        in_scope: true,
        ..K1Eval::default()
    };
    let mut total_royalties = Money::ZERO;

    for i in 0..MAX_K1_FORMS {
        let p = format!("us.k1.{i}");
        let raw_entity_val = c.get(&format!("{p}.entity_type"));
        let parsed_entity = EntityKind::from_value(raw_entity_val);
        let has_entity_val = match raw_entity_val {
            Value::Absent => false,
            Value::Enum(s) | Value::Text(s) => !s.trim().is_empty(),
            _ => true,
        };

        let ordinary = c.get_money(&format!("{p}.ordinary_income"));
        let rental_re = c.get_money(&format!("{p}.net_rental_real_estate"));
        let other_rental = c.get_money(&format!("{p}.other_rental_income"));
        let guaranteed = c.get_money(&format!("{p}.guaranteed_payments"));
        let royalties = c.get_money(&format!("{p}.royalties"));
        let interest = c.get_money(&format!("{p}.interest"));
        let tax_exempt = c.get_money(&format!("{p}.tax_exempt_interest"));
        let ord_div = c.get_money(&format!("{p}.ordinary_dividends"));
        let qual_div = c.get_money(&format!("{p}.qualified_dividends"));
        let st_cg = c.get_money(&format!("{p}.st_cap_gain"));
        let lt_cg = c.get_money(&format!("{p}.lt_cap_gain"));
        let se = c.get_money(&format!("{p}.se_earnings"));
        let qbi_inc = c.get_money(&format!("{p}.qbi_income"));
        let qbi_w2 = c.get_money(&format!("{p}.qbi_w2_wages")).non_negative();
        let qbi_ubia = c.get_money(&format!("{p}.qbi_ubia")).non_negative();
        let qbi_sstb = c.get_bool(&format!("{p}.qbi_is_sstb"));
        let reit = c.get_money(&format!("{p}.reit_dividends")).non_negative();

        let is_ptp = c.get_bool(&format!("{p}.is_ptp"));
        let has_foreign = c.get_bool(&format!("{p}.has_foreign_k2_k3_or_ftc"));
        let sec_179 = c.get_money(&format!("{p}.sec_179_deduction"));
        let sec_1231 = c.get_money(&format!("{p}.sec_1231_gain_loss"));
        let collectibles_1250 = c.get_money(&format!("{p}.collectibles_or_1250"));
        let amt = c.get_money(&format!("{p}.amt_items"));
        let unreimb = c.get_money(&format!("{p}.unreimbursed_expenses"));
        let niit_adj = c.get_money(&format!("{p}.niit_adjustment"));

        let any_activity = [
            ordinary,
            rental_re,
            other_rental,
            guaranteed,
            royalties,
            interest,
            tax_exempt,
            ord_div,
            qual_div,
            st_cg,
            lt_cg,
            se,
            qbi_inc,
            qbi_w2,
            qbi_ubia,
            reit,
            sec_179,
            sec_1231,
            collectibles_1250,
            amt,
            unreimb,
            niit_adj,
        ]
        .iter()
        .any(|m| !m.is_zero())
            || is_ptp
            || has_foreign
            || has_entity_val;

        if !any_activity {
            continue;
        }

        let Some(entity) = parsed_entity else {
            out.in_scope = false;
            if emit_diags {
                c.emit_error(
                    "Schedule K-1 entity_type must be \"1065\", \"1120s\", or \"1041\"",
                    vec![format!("{p}.entity_type")],
                    Some(CITE.into()),
                );
            }
            continue;
        };

        if entity != EntityKind::Partnership1065 && (!guaranteed.is_zero() || !se.is_zero()) {
            out.in_scope = false;
            if emit_diags {
                c.emit_error(
                    "Guaranteed payments (Box 4c) and self-employment earnings (Box 14A) apply only to Form 1065 partnerships",
                    vec![
                        format!("{p}.entity_type"),
                        format!("{p}.guaranteed_payments"),
                        format!("{p}.se_earnings"),
                    ],
                    Some("irs.i1065sk1.2025 pp. 15, 21".into()),
                );
            }
        }

        if guaranteed < Money::ZERO
            || (entity != EntityKind::TrustEstate1041 && royalties < Money::ZERO)
            || interest < Money::ZERO
            || tax_exempt < Money::ZERO
            || ord_div < Money::ZERO
            || qual_div < Money::ZERO
            || qual_div > ord_div
        {
            out.in_scope = false;
            if emit_diags {
                c.emit_error(
                    "Schedule K-1 guaranteed payments, portfolio income/royalties (1065/1120-S), interest, and dividends cannot be negative, and qualified dividends cannot exceed ordinary dividends",
                    vec![p.clone()],
                    Some(CITE.into()),
                );
            }
        }

        let mut unsupported_ids = Vec::new();
        if is_ptp {
            unsupported_ids.push(format!("{p}.is_ptp"));
        }
        if has_foreign {
            unsupported_ids.push(format!("{p}.has_foreign_k2_k3_or_ftc"));
        }
        for (val, suffix) in [
            (sec_179, "sec_179_deduction"),
            (sec_1231, "sec_1231_gain_loss"),
            (collectibles_1250, "collectibles_or_1250"),
            (amt, "amt_items"),
            (unreimb, "unreimbursed_expenses"),
            (niit_adj, "niit_adjustment"),
        ] {
            if !val.is_zero() {
                unsupported_ids.push(format!("{p}.{suffix}"));
            }
        }
        if !unsupported_ids.is_empty() {
            out.in_scope = false;
            if emit_diags {
                c.emit_unsupported(
                    "Specialty Schedule K-1 items (PTP, foreign/K-2/K-3, § 179, § 1231, collectibles/§ 1250, AMT, unreimbursed partner expenses, or NIIT adjustments) are outside TY2025 core scope",
                    unsupported_ids,
                    Some(CITE.into()),
                );
            }
        }

        if entity != EntityKind::TrustEstate1041
            && (ordinary < Money::ZERO
                || rental_re < Money::ZERO
                || other_rental < Money::ZERO
                || se < Money::ZERO
                || st_cg < Money::ZERO
                || lt_cg < Money::ZERO)
            && !c.get_bool(&format!("{p}.basis_at_risk_confirmed"))
        {
            out.in_scope = false;
            if emit_diags {
                c.emit_unsupported(
                    "Partnership / S corporation Schedule K-1 loss requires confirmed basis (§§ 704(d)/1366(d)) and at-risk (§ 465) amount",
                    vec![format!("{p}.basis_at_risk_confirmed")],
                    Some("irs.f1040se.2025 p. 2; irs.i1065sk1.2025 p. 14".into()),
                );
            }
        }

        let mat_part = c.get_bool(&format!("{p}.materially_participated"));
        let passive = c
            .get(&format!("{p}.is_passive"))
            .as_bool()
            .unwrap_or(!mat_part);

        match entity {
            EntityKind::Partnership1065 | EntityKind::SCorp1120S => {
                if passive {
                    if ordinary >= Money::ZERO {
                        out.part2_passive_income += ordinary;
                    } else {
                        out.part2_passive_loss += -ordinary;
                    }
                } else if ordinary >= Money::ZERO {
                    out.part2_nonpassive_income += ordinary;
                } else {
                    out.part2_nonpassive_loss += -ordinary;
                }
                for rental in [rental_re, other_rental] {
                    if rental >= Money::ZERO {
                        out.part2_passive_income += rental;
                    } else {
                        out.part2_passive_loss += -rental;
                    }
                }
                if entity == EntityKind::Partnership1065 {
                    out.part2_nonpassive_income += guaranteed.non_negative();
                }
                let roy_pos = royalties.non_negative();
                out.part1_royalties += roy_pos;
                total_royalties += roy_pos;
            }
            EntityKind::TrustEstate1041 => {
                if passive {
                    if ordinary >= Money::ZERO {
                        out.part3_passive_income += ordinary;
                    } else {
                        out.part3_passive_loss += -ordinary;
                    }
                } else if ordinary >= Money::ZERO {
                    out.part3_nonpassive_income += ordinary;
                } else {
                    out.part3_nonpassive_loss += -ordinary;
                }
                for rental in [rental_re, other_rental] {
                    if rental >= Money::ZERO {
                        out.part3_passive_income += rental;
                    } else {
                        out.part3_passive_loss += -rental;
                    }
                }
                if royalties >= Money::ZERO {
                    out.part3_nonpassive_income += royalties;
                    out.part3_royalties_nonpassive += royalties;
                    total_royalties += royalties;
                } else {
                    out.part3_nonpassive_loss += -royalties;
                }
            }
        }

        out.total_interest += interest.non_negative();
        out.total_tax_exempt_interest += tax_exempt.non_negative();
        out.total_ordinary_dividends += ord_div.non_negative();
        out.total_qualified_dividends += qual_div.non_negative();
        out.total_st_cap_gain += st_cg;
        out.total_lt_cap_gain += lt_cg;

        if entity == EntityKind::Partnership1065 && !se.is_zero() {
            let owner = c.get_str(&format!("{p}.owner")).unwrap_or("taxpayer");
            if owner == "spouse" {
                out.se_spouse += se;
            } else {
                out.se_taxpayer += se;
            }
        }

        out.qbi[i] = K1QbiSlot {
            income: qbi_inc,
            w2_wages: qbi_w2,
            ubia: qbi_ubia,
            is_sstb: qbi_sstb,
            is_active: !passive && !qbi_inc.is_zero(),
        };
        out.total_reit_dividends += reit;
    }

    let total_passive_income = out.part2_passive_income + out.part3_passive_income;
    let total_passive_loss = out.part2_passive_loss + out.part3_passive_loss;
    if total_passive_loss > total_passive_income {
        out.in_scope = false;
        if emit_diags {
            c.emit_unsupported(
                "Net Schedule K-1 passive activity loss exceeds K-1 passive income (Form 8582 K-1 allocation out of scope)",
                vec![
                    "us.k1.part2.passive_loss".into(),
                    "us.k1.part3.passive_loss".into(),
                ],
                Some("irs.f1040se.2025; irs.f8582.2025".into()),
            );
        }
    }

    out.nii = (total_passive_income - total_passive_loss).non_negative() + total_royalties;
    // Active nonpassive trade-or-business net income/loss excluded from Form 8960 Line 4a via Line 4b.
    // Portfolio royalties on Form 1041 Box 5 remain in NII (subtracted from part3_nonpassive_income).
    out.nonpassive_trade_or_business = (out.part2_nonpassive_income - out.part2_nonpassive_loss)
        + (out.part3_nonpassive_income
            - out.part3_royalties_nonpassive
            - out.part3_nonpassive_loss);
    out
}

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let mut deps = Vec::with_capacity(MAX_K1_FORMS * SLOT_FIELDS.len());
    for i in 0..MAX_K1_FORMS {
        for (field, label) in SLOT_FIELDS {
            let id = format!("us.k1.{i}.{field}");
            g.register_input(&id, format!("Schedule K-1 #{}: {label}", i + 1));
            deps.push(id);
        }
    }
    let dep_refs: Vec<&str> = deps.iter().map(String::as_str).collect();

    bool_node(
        g,
        "us.k1.scope_check",
        "Schedule K-1 supported scope check",
        "Validates entity types, basis/at-risk confirmation, and unsupported K-1 boundary boxes",
        CITE,
        &dep_refs,
        |c| eval_k1(c, true).in_scope,
    )?;

    macro_rules! k1_money {
        ($id:expr, $label:expr, $desc:expr, $field:ident) => {
            money(g, $id, $label, $desc, CITE, &dep_refs, |c| {
                eval_k1(c, false).$field
            })?;
        };
    }

    k1_money!(
        "us.k1.part1.royalties",
        "Schedule K-1 royalties (-> Schedule E Part I line 4)",
        "Sum of Form 1065 Box 7 and Form 1120-S Box 6 royalties",
        part1_royalties
    );
    k1_money!(
        "us.k1.part2.passive_income",
        "Schedule E Part II K-1 passive income",
        "Form 1065 / 1120-S passive ordinary and rental income",
        part2_passive_income
    );
    k1_money!(
        "us.k1.part2.passive_loss",
        "Schedule E Part II K-1 passive loss magnitude",
        "Form 1065 / 1120-S passive ordinary and rental loss magnitude",
        part2_passive_loss
    );
    k1_money!(
        "us.k1.part2.nonpassive_income",
        "Schedule E Part II K-1 nonpassive income",
        "Form 1065 / 1120-S nonpassive ordinary income plus 1065 Box 4c guaranteed payments",
        part2_nonpassive_income
    );
    k1_money!(
        "us.k1.part2.nonpassive_loss",
        "Schedule E Part II K-1 nonpassive loss magnitude",
        "Form 1065 / 1120-S nonpassive ordinary loss magnitude",
        part2_nonpassive_loss
    );
    k1_money!(
        "us.k1.part3.passive_income",
        "Schedule E Part III K-1 passive income",
        "Form 1041 passive business and rental income",
        part3_passive_income
    );
    k1_money!(
        "us.k1.part3.passive_loss",
        "Schedule E Part III K-1 passive loss magnitude",
        "Form 1041 passive business and rental loss magnitude",
        part3_passive_loss
    );
    k1_money!(
        "us.k1.part3.nonpassive_income",
        "Schedule E Part III K-1 nonpassive income",
        "Form 1041 nonpassive business income and Box 5 portfolio income",
        part3_nonpassive_income
    );
    k1_money!(
        "us.k1.part3.nonpassive_loss",
        "Schedule E Part III K-1 nonpassive loss magnitude",
        "Form 1041 nonpassive business or Box 5 deduction/loss magnitude",
        part3_nonpassive_loss
    );
    k1_money!(
        "us.k1.total_interest",
        "Total Schedule K-1 taxable interest",
        "Sum of K-1 taxable interest across slots (-> Schedule B line 2)",
        total_interest
    );
    k1_money!(
        "us.k1.total_tax_exempt_interest",
        "Total Schedule K-1 tax-exempt interest",
        "Sum of K-1 tax-exempt interest across slots (-> Form 1040 line 2a)",
        total_tax_exempt_interest
    );
    k1_money!(
        "us.k1.total_ordinary_dividends",
        "Total Schedule K-1 ordinary dividends",
        "Sum of K-1 ordinary dividends across slots (-> Schedule B line 5)",
        total_ordinary_dividends
    );
    k1_money!(
        "us.k1.total_qualified_dividends",
        "Total Schedule K-1 qualified dividends",
        "Sum of K-1 qualified dividends across slots (-> Form 1040 line 3a)",
        total_qualified_dividends
    );
    k1_money!(
        "us.k1.total_st_cap_gain",
        "Total Schedule K-1 net short-term capital gain or (loss)",
        "Sum of K-1 short-term capital gain/loss (-> Schedule D line 5)",
        total_st_cap_gain
    );
    k1_money!(
        "us.k1.total_lt_cap_gain",
        "Total Schedule K-1 net long-term capital gain or (loss)",
        "Sum of K-1 long-term capital gain/loss (-> Schedule D line 12)",
        total_lt_cap_gain
    );
    k1_money!(
        "us.k1.se_earnings.taxpayer",
        "Taxpayer Schedule K-1 Form 1065 Box 14A SE earnings",
        "Net self-employment earnings from Form 1065 K-1s owned by taxpayer",
        se_taxpayer
    );
    k1_money!(
        "us.k1.se_earnings.spouse",
        "Spouse Schedule K-1 Form 1065 Box 14A SE earnings",
        "Net self-employment earnings from Form 1065 K-1s owned by spouse",
        se_spouse
    );
    k1_money!(
        "us.k1.total_reit_dividends",
        "Total Schedule K-1 qualified REIT dividends",
        "Sum of K-1 § 199A REIT dividends (-> Form 8995 line 6 / Form 8995-A line 28)",
        total_reit_dividends
    );
    k1_money!(
        "us.k1.nii",
        "Schedule K-1 net investment income for Form 8960 line 12",
        "Net passive K-1 income plus K-1 portfolio royalties",
        nii
    );
    k1_money!(
        "us.k1.nonpassive_trade_or_business",
        "Schedule K-1 nonpassive trade or business net income (Form 8960 line 4b)",
        "Net nonpassive K-1 ordinary and guaranteed income excluded from § 1411 NIIT",
        nonpassive_trade_or_business
    );

    for i in 0..MAX_K1_FORMS {
        let idx = i;
        money(
            g,
            &format!("us.k1.qbi.{i}.income"),
            &format!("Schedule K-1 #{} QBI income", i + 1),
            "Section 199A QBI income from Schedule K-1",
            CITE,
            &dep_refs,
            move |c| eval_k1(c, false).qbi[idx].income,
        )?;
        money(
            g,
            &format!("us.k1.qbi.{i}.w2_wages"),
            &format!("Schedule K-1 #{} QBI W-2 wages", i + 1),
            "Section 199A allocable W-2 wages from Schedule K-1",
            CITE,
            &dep_refs,
            move |c| eval_k1(c, false).qbi[idx].w2_wages,
        )?;
        money(
            g,
            &format!("us.k1.qbi.{i}.ubia"),
            &format!("Schedule K-1 #{} QBI UBIA", i + 1),
            "Section 199A allocable UBIA of qualified property from Schedule K-1",
            CITE,
            &dep_refs,
            move |c| eval_k1(c, false).qbi[idx].ubia,
        )?;
        bool_node(
            g,
            &format!("us.k1.qbi.{i}.is_sstb"),
            &format!("Schedule K-1 #{} is SSTB", i + 1),
            "Specified service trade or business indicator",
            CITE,
            &dep_refs,
            move |c| eval_k1(c, false).qbi[idx].is_sstb,
        )?;
        bool_node(
            g,
            &format!("us.k1.qbi.{i}.is_active"),
            &format!("Schedule K-1 #{} active QBI status", i + 1),
            "True when nonpassive K-1 QBI has material participation",
            CITE,
            &dep_refs,
            move |c| eval_k1(c, false).qbi[idx].is_active,
        )?;
    }

    Ok(())
}

pub(super) fn register_interview(interview: &mut InterviewRegistry) {
    let k1_cite = "irs.i1065sk1.2025; irs.i1120ssk.2025; irs.i1041sk1.2025";
    for k in 0..MAX_K1_FORMS {
        let slot = k + 1;
        interview.register_question(
            QuestionDef::new(
                format!("us.k1.{k}.entity_type"),
                QuestionKind::Choice,
                "federal",
                format!("Schedule K-1 #{slot}: Entity type"),
            )
            .with_choices(vec![
                Choice::new("1065", "Partnership (Form 1065)"),
                Choice::new("1120s", "S Corporation (Form 1120-S)"),
                Choice::new("1041", "Estate or Trust (Form 1041)"),
            ])
            .with_help("Select the form printed at the top of your Schedule K-1: Form 1065 (partnership/LLC), Form 1120-S (S corporation), or Form 1041 (estate or trust).\nExample: Choose Partnership (Form 1065) for a multi-member LLC K-1.")
            .with_citation(k1_cite)
            .with_stage("income")
            .with_topic("rental"),
        );
        interview.register_question(
            QuestionDef::new(
                format!("us.k1.{k}.owner"),
                QuestionKind::Choice,
                "federal",
                format!("Schedule K-1 #{slot}: Recipient owner"),
            )
            .with_choices(vec![
                Choice::new("taxpayer", "Taxpayer"),
                Choice::new("spouse", "Spouse"),
            ])
            .with_help("Choose who is listed as the partner, shareholder, or beneficiary on this Schedule K-1 so any self-employment tax is assigned to the right person.\nExample: Select Spouse if the K-1 shows your spouse's name and SSN.")
            .with_citation(k1_cite)
            .with_stage("income")
            .with_topic("rental"),
        );

        let core_fields: &[(&str, QuestionKind, &str, &str)] = &[
            (
                "entity_name",
                QuestionKind::Text,
                "Partnership / S corp / estate / trust name",
                "Enter the entity name from Part I of Schedule K-1.\nExample: Oak Ridge Partners LP",
            ),
            (
                "ein",
                QuestionKind::Text,
                "Entity EIN",
                "Enter the entity's 9-digit Employer Identification Number from Part I, Box A.\nExample: Format as XX-XXXXXXX (two digits, hyphen, seven digits).",
            ),
            (
                "materially_participated",
                QuestionKind::Bool,
                "Materially participated in this activity",
                "Answer Yes if you were actively involved in day-to-day operations under IRS material participation tests (generally 500+ hours/year). Otherwise answer No (passive).\nExample: Choose No for a passive real estate syndicate or silent investment.",
            ),
            (
                "basis_at_risk_confirmed",
                QuestionKind::Bool,
                "Confirmed tax basis and at-risk amount cover any loss",
                "Required only when reporting a loss from a Form 1065 or 1120-S K-1. Answer Yes to confirm your tax basis and at-risk amount are enough to deduct the loss.\nExample: Check Yes if you have sufficient outside basis shown on your partnership capital account.",
            ),
            (
                "ordinary_income",
                QuestionKind::Money,
                "Ordinary business income or (loss) (Box 1 / 1041 Box 6)",
                "Enter the ordinary business profit or loss (use a minus sign for a loss).\nExample: Enter 25000.00 if Box 1 reports $25,000 of ordinary business income.",
            ),
            (
                "net_rental_real_estate",
                QuestionKind::Money,
                "Net rental real estate income or (loss) (Box 2 / 1041 Box 7)",
                "Enter net rental real estate income or loss passed through on this K-1.\nExample: Enter 4200.00 if Box 2 shows $4,200.",
            ),
            (
                "other_rental_income",
                QuestionKind::Money,
                "Other net rental income or (loss) (Box 3 / 1041 Box 8)",
                "Enter other net rental income or loss not from real estate.\nExample: Leave blank ($0.00) if Box 3 is empty.",
            ),
            (
                "guaranteed_payments",
                QuestionKind::Money,
                "Guaranteed payments (1065 Box 4c)",
                "Enter guaranteed payments received from a partnership (Form 1065 Box 4c only). Leave blank for S corporations and trusts.\nExample: Enter 12000.00 for $12,000 of guaranteed payments.",
            ),
            (
                "royalties",
                QuestionKind::Money,
                "Royalties (1065 Box 7 / 1120-S Box 6 / 1041 Box 5)",
                "Enter royalty or portfolio income shown on your Schedule K-1.\nExample: Enter 1500.00 if Box 7 reports $1,500 in royalties.",
            ),
            (
                "interest",
                QuestionKind::Money,
                "Taxable interest (1065 Box 5 / 1120-S Box 4 / 1041 Box 1)",
                "Enter taxable interest passed through on Schedule K-1; it flows to Schedule B.\nExample: Enter 320.00 if your K-1 lists $320 in taxable interest.",
            ),
            (
                "tax_exempt_interest",
                QuestionKind::Money,
                "Tax-exempt interest (1065 Box 18A / 1120-S Box 16A / 1041 Box 14A)",
                "Enter municipal or other tax-exempt interest reported on your K-1.\nExample: Leave blank ($0.00) if none is shown.",
            ),
            (
                "ordinary_dividends",
                QuestionKind::Money,
                "Ordinary dividends (1065 Box 6a / 1120-S Box 5a / 1041 Box 2a)",
                "Enter total ordinary dividends passed through on Schedule K-1.\nExample: Enter 800.00 if Box 6a shows $800.",
            ),
            (
                "qualified_dividends",
                QuestionKind::Money,
                "Qualified dividends (1065 Box 6b / 1120-S Box 5b / 1041 Box 2b)",
                "Enter the portion of ordinary dividends eligible for lower capital-gain tax rates (cannot exceed ordinary dividends).\nExample: Enter 600.00 if $600 of your $800 ordinary dividends are qualified.",
            ),
            (
                "st_cap_gain",
                QuestionKind::Money,
                "Net short-term capital gain or (loss) (Box 8 / 7 / 3)",
                "Enter short-term capital gain or loss passed through on Schedule K-1.\nExample: Enter -500.00 for a $500 short-term loss.",
            ),
            (
                "lt_cap_gain",
                QuestionKind::Money,
                "Net long-term capital gain or (loss) (Box 9a / 8a / 4a)",
                "Enter long-term capital gain or loss passed through on Schedule K-1.\nExample: Enter 3500.00 for a $3,500 long-term gain.",
            ),
            (
                "se_earnings",
                QuestionKind::Money,
                "Net self-employment earnings (1065 Box 14 Code A)",
                "Enter net earnings from self-employment from a Form 1065 partnership (Code A). Leave blank for S corporations and trusts.\nExample: Enter 25000.00 if Box 14A reports $25,000.",
            ),
            (
                "qbi_income",
                QuestionKind::Money,
                "Section 199A QBI income or (loss) (Box 20Z / 17V / 14I)",
                "Enter qualified business income (QBI) from the K-1 Section 199A statement for the 20% deduction (Form 8995 / 8995-A).\nExample: Enter 25000.00 if Statement A lists $25,000 of QBI.",
            ),
            (
                "qbi_w2_wages",
                QuestionKind::Money,
                "Section 199A allocable W-2 wages",
                "Enter allocable W-2 wages from the K-1 Section 199A statement (used if your income triggers Form 8995-A).\nExample: Enter 10000.00 if Statement A shows $10,000 of W-2 wages.",
            ),
            (
                "qbi_ubia",
                QuestionKind::Money,
                "Section 199A allocable UBIA of qualified property",
                "Enter unadjusted basis immediately after acquisition (UBIA) from the K-1 Section 199A statement.\nExample: Leave blank ($0.00) if your K-1 lists no UBIA.",
            ),
            (
                "qbi_is_sstb",
                QuestionKind::Bool,
                "Section 199A specified service business (SSTB)",
                "Check Yes if Statement A marks this business as a Specified Service Trade or Business (e.g., law, health, accounting, consulting, financial services).\nExample: Choose No for manufacturing, retail, or engineering.",
            ),
            (
                "reit_dividends",
                QuestionKind::Money,
                "Section 199A qualified REIT dividends",
                "Enter qualified REIT dividends passed through on your K-1 Section 199A statement.\nExample: Leave blank ($0.00) if none is shown.",
            ),
        ];
        for (field, kind, label, help) in core_fields {
            interview.register_question(
                QuestionDef::new(
                    format!("us.k1.{k}.{field}"),
                    *kind,
                    "federal",
                    format!("Schedule K-1 #{slot}: {label}"),
                )
                .with_help(*help)
                .with_citation(k1_cite)
                .with_stage("income")
                .with_topic("rental"),
            );
        }

        let advanced_fields: &[(&str, QuestionKind, &str, &str)] = &[
            (
                "is_passive",
                QuestionKind::Bool,
                "Passive activity override",
                "Optional override for passive classification; when left blank it defaults to the opposite of Materially Participated.\nExample: Leave blank unless your entity activity has a special passive classification.",
            ),
            (
                "is_ptp",
                QuestionKind::Bool,
                "Publicly traded partnership (PTP)",
                "Check Yes if Box D or Statement A marks this as a publicly traded partnership (outside core scope).\nExample: Choose No for a private LLC or family partnership.",
            ),
            (
                "has_foreign_k2_k3_or_ftc",
                QuestionKind::Bool,
                "Foreign partnership / Schedules K-2 or K-3 / foreign taxes",
                "Check Yes if this K-1 includes Schedule K-2/K-3 or foreign taxes.\nExample: Choose No for a domestic partnership with no foreign activity.",
            ),
            (
                "sec_179_deduction",
                QuestionKind::Money,
                "Section 179 deduction (Box 12 / 11)",
                "Enter any Section 179 deduction passed through on K-1 (outside core scope; triggers Form 4562 review).\nExample: Leave blank ($0.00) if none.",
            ),
            (
                "sec_1231_gain_loss",
                QuestionKind::Money,
                "Net Section 1231 gain or (loss) (Box 10 / 9)",
                "Enter any Section 1231 gain or loss passed through on K-1 (outside core scope; requires Form 4797).\nExample: Leave blank ($0.00) if none.",
            ),
            (
                "collectibles_or_1250",
                QuestionKind::Money,
                "Collectibles (28%) or unrecaptured § 1250 gain",
                "Enter any collectibles or unrecaptured Section 1250 gain from K-1 (outside core scope).\nExample: Leave blank ($0.00) if none.",
            ),
            (
                "amt_items",
                QuestionKind::Money,
                "AMT adjustment items (Box 17 / 15 / 12)",
                "Enter alternative minimum tax adjustment items from K-1 (outside core scope).\nExample: Leave blank ($0.00) if none.",
            ),
            (
                "unreimbursed_expenses",
                QuestionKind::Money,
                "Unreimbursed partnership expenses",
                "Enter unreimbursed partnership expenses deducted separately on Schedule E line 27 (outside core scope).\nExample: Leave blank ($0.00) if none.",
            ),
            (
                "niit_adjustment",
                QuestionKind::Money,
                "Section 1411 NIIT adjustment",
                "Enter any Section 1411 NIIT adjustment reported on K-1 (outside core scope).\nExample: Leave blank ($0.00) if none.",
            ),
        ];
        for (field, kind, label, help) in advanced_fields {
            let mut q = QuestionDef::new(
                format!("us.k1.{k}.{field}"),
                *kind,
                "federal",
                format!("Schedule K-1 #{slot}: {label}"),
            )
            .with_help(*help)
            .with_citation(k1_cite)
            .with_stage("income")
            .with_topic("rental");
            q.advanced = true;
            interview.register_question(q);
        }
    }

    interview.register_group(
        RepeatGroupDef::new("us.k1", "us.k1", "federal", "Schedule K-1", MAX_K1_FORMS)
            .owning("us.k1.{i}.")
            .with_direct_set_compat()
            .with_help("Add each Schedule K-1 from a Partnership (1065), S Corporation (1120-S), or Estate/Trust (1041) (up to 5).")
            .with_citation(k1_cite),
    );
}
