//! Schedule K-1 (Forms 1065, 1120-S, and 1041) pass-through intake — TY2026.
//!
//! Citations: `irs.dft.i1065sk1.2026`, `irs.dft.i1120ssk.2026`, `irs.dft.i1041sk1.2026`,
//! `irs.dft.f1040se.2026`, `irs.dft.f8995a.2026`, `irs.dft.i8995a.2026`,
//! `congress.usc26.2026 §§ 199A, 465, 469, 704(d), 1366(d), 1402, 1411`.

use super::{bool_node, money};
use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_money::Money;

pub const MAX_K1_FORMS: usize = 5;

const CITE: &str = "irs.dft.i1065sk1.2026; irs.dft.i1120ssk.2026; irs.dft.i1041sk1.2026; irs.dft.f1040se.2026; congress.usc26.2026 §§ 199A, 469, 1411";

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
                    Some("irs.dft.i1065sk1.2026 pp. 15, 21".into()),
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
                    "Specialty Schedule K-1 items (PTP, foreign/K-2/K-3, § 179, § 1231, collectibles/§ 1250, AMT, unreimbursed partner expenses, or NIIT adjustments) are outside TY2026 core scope",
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
                    Some("irs.dft.f1040se.2026 p. 2; irs.dft.i1065sk1.2026 p. 14".into()),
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
                Some("irs.dft.f1040se.2026; irs.dft.f8582.2026".into()),
            );
        }
    }

    out.nii = (total_passive_income - total_passive_loss).non_negative() + total_royalties;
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
        "Net passive K-1 income plus K-1 portfolio royalties (excluding interest/dividends/CG already on 1040 lines 2b/3b/7a)",
        nii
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
