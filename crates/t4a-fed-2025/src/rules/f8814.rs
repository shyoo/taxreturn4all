//! Form 8814 — Parents' Election To Report Child's Interest and Dividends — TY2025
//! (`congress.usc26.2026 § 1(g)(7)`; `irs.rp-24-40.2024 § 2.02, p. 7`;
//! `irs.i1040gi.2025, pp. 8, 26, 33`).
//!
//! Supports up to 3 electing children (`us.f8814.child.{0..2}.*`), enforcing the
//! `< $13,500` gross income ceiling (`$2,700` base, `$1,350` untaxed, `$135` 10% bracket cap),
//! rational `Rate` apportionment for qualified dividends (`l9 -> 1040 l3a / Sch B l6`) and
//! capital gain distributions (`l10 -> Sch D l13 / 1040 l7a`), remainder (`l12 -> Sch 1 l8z`),
//! and Part II tax (`l15 -> 1040 l16`).

use super::{money, node};
use crate::Batch4Params;
use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind};
use t4a_money::{Money, Rate};

const MAX_CHILDREN: usize = 3;
const CITE: &str = "irs.rp-24-40.2024 § 2.02, p. 7; congress.usc26.2026 § 1(g)(7); irs.i1040gi.2025, pp. 8, 26, 33";

fn bool_node(
    g: &mut Graph,
    id: &str,
    label: &str,
    formula: &str,
    cite: &str,
    deps: &[&str],
    f: impl Fn(&EvalContext) -> bool + Send + Sync + 'static,
) -> Result<(), GraphError> {
    node(g, id, label, formula, cite, deps, move |c| {
        Value::Bool(f(c))
    })
}

#[derive(Clone, Copy)]
struct Child8814 {
    active: bool,
    eligible: bool,
    l4: Money,
    l5: Money,
    l6: Money,
    l7: Rate,
    l8: Rate,
    l9: Money,
    l10: Money,
    l11: Money,
    l12: Money,
    l12_nii: Money,
    l13: Money,
    l14: Money,
    l15: Money,
    pab: Money,
}

impl Default for Child8814 {
    fn default() -> Self {
        Self {
            active: false,
            eligible: false,
            l4: Money::ZERO,
            l5: Money::ZERO,
            l6: Money::ZERO,
            l7: Rate::ZERO,
            l8: Rate::ZERO,
            l9: Money::ZERO,
            l10: Money::ZERO,
            l11: Money::ZERO,
            l12: Money::ZERO,
            l12_nii: Money::ZERO,
            l13: Money::ZERO,
            l14: Money::ZERO,
            l15: Money::ZERO,
            pab: Money::ZERO,
        }
    }
}

fn eval_child(c: &EvalContext, idx: usize, emit_diags: bool) -> Child8814 {
    let p = format!("us.f8814.child.{idx}");
    let params = &Batch4Params::load().f8814;

    let l1a = c.get_money(&format!("{p}.l1a")).non_negative();
    let l1b = c.get_money(&format!("{p}.l1b")).non_negative();
    let l2a = c.get_money(&format!("{p}.l2a")).non_negative();
    let l2b = c.get_money(&format!("{p}.l2b")).non_negative();
    let l3 = c.get_money(&format!("{p}.l3")).non_negative();
    let apfd = c.get_money(&format!("{p}.alaska_pfd")).non_negative();
    let pab = c
        .get_money(&format!("{p}.private_activity_bond_amt"))
        .non_negative();
    let special_cg = c.get_money(&format!("{p}.special_cap_gain_dist")) > Money::ZERO
        || c.get_bool(&format!("{p}.has_special_cap_gain_dist"));

    let elected_flag = c.get(&format!("{p}.elected")).as_bool();
    let has_income =
        l1a > Money::ZERO || l1b > Money::ZERO || l2a > Money::ZERO || l3 > Money::ZERO;
    let active = match elected_flag {
        Some(false) => false,
        Some(true) => true,
        None => has_income,
    };
    if !active {
        return Child8814::default();
    }

    if emit_diags && special_cg {
        c.emit_unsupported(
            "Form 8814 child collectibles (28%) / unrecaptured § 1250 / § 1202 capital gain distributions require Schedule D rate-group worksheets (outside TY2025 core scope)",
            vec![format!("{p}.special_cap_gain_dist")],
            Some(CITE.into()),
        );
    }
    if emit_diags && c.get_bool(&format!("{p}.child_has_foreign_account_or_trust")) {
        c.emit_unsupported(
            "Form 8814 child foreign financial account or trust requires Schedule B Part III / Form 8938 attribution (outside TY2025 core scope)",
            vec![format!("{p}.child_has_foreign_account_or_trust")],
            Some(CITE.into()),
        );
    }

    let l4 = l1a + l2a + l3;
    let mut eligible = true;
    if c.get("us.f8814.parent_qualifies").as_bool() == Some(false) {
        eligible = false;
        if emit_diags {
            c.emit_error(
                "Taxpayer does not meet Form 8814 qualifying-parent rules (IRC § 1(g)(7))",
                vec!["us.f8814.parent_qualifies".into()],
                Some(CITE.into()),
            );
        }
    }
    if c.get(&format!("{p}.age_eligible")).as_bool() == Some(false) {
        eligible = false;
        if emit_diags {
            c.emit_error(
                "Child must be under age 19 (or full-time student under age 24) at end of 2025 to use Form 8814",
                vec![format!("{p}.age_eligible")],
                Some(CITE.into()),
            );
        }
    }
    if c.get(&format!("{p}.files_joint_return")).as_bool() == Some(true)
        || c.get(&format!("{p}.not_joint_return")).as_bool() == Some(false)
    {
        eligible = false;
        if emit_diags {
            c.emit_error(
                "Child filing a joint return is ineligible for Form 8814",
                vec![format!("{p}.files_joint_return")],
                Some(CITE.into()),
            );
        }
    }
    if c.get(&format!("{p}.no_withholding_or_est_tax")).as_bool() == Some(false) {
        eligible = false;
        if emit_diags {
            c.emit_error(
                "Child with federal withholding or estimated tax payments is ineligible for Form 8814",
                vec![format!("{p}.no_withholding_or_est_tax")],
                Some(CITE.into()),
            );
        }
    }
    if l2b > l2a {
        eligible = false;
        if emit_diags {
            c.emit_error(
                "Form 8814 line 2b qualified dividends cannot exceed line 2a ordinary dividends",
                vec![format!("{p}.l2b"), format!("{p}.l2a")],
                Some(CITE.into()),
            );
        }
    }
    if l4 >= params.gross_income_ceiling {
        eligible = false;
        if emit_diags {
            c.emit_error(
                "Child gross unearned income is $13,500 or more; Form 8814 cannot be filed and child must file their own return",
                vec![format!("{p}.l1a"), format!("{p}.l2a"), format!("{p}.l3")],
                Some(CITE.into()),
            );
        }
    }
    if !eligible {
        return Child8814 {
            active: true,
            eligible: false,
            l4,
            l5: params.base_amount,
            l13: params.unearned_threshold,
            ..Child8814::default()
        };
    }

    let l5 = params.base_amount;
    let l6 = (l4 - l5).non_negative();
    let (l7, l8, l9, l10, l11, l12) = if l6.is_zero() || (l2b.is_zero() && l3.is_zero()) {
        (
            Rate::ZERO,
            Rate::ZERO,
            Money::ZERO,
            Money::ZERO,
            Money::ZERO,
            l6,
        )
    } else {
        let l7 = l2b
            .ratio(l4)
            .unwrap_or(Rate::ZERO)
            .round_places(4)
            .clamp_unit();
        let l8 = l3
            .ratio(l4)
            .unwrap_or(Rate::ZERO)
            .round_places(4)
            .clamp_unit();
        let l9 = l6.mul_rate_dollars(l7);
        let l10 = l6.mul_rate_dollars(l8);
        let l11 = l9 + l10;
        let l12 = (l6 - l11).non_negative();
        (l7, l8, l9, l10, l11, l12)
    };

    let l12_nii = if l12 <= Money::ZERO || apfd <= Money::ZERO {
        l12
    } else {
        let ord_non_qual = (l2a - l2b).non_negative();
        let non_pref = l1a + ord_non_qual;
        let capped_apfd = apfd.min(ord_non_qual);
        if non_pref <= Money::ZERO || capped_apfd <= Money::ZERO {
            l12
        } else {
            let apfd_ratio = capped_apfd
                .ratio(non_pref)
                .unwrap_or(Rate::ZERO)
                .clamp_unit();
            (l12 - l12.mul_rate_dollars(apfd_ratio)).non_negative()
        }
    };

    let l13 = params.unearned_threshold;
    let l14 = (l4 - l13).non_negative();
    let l15 = if l14 >= params.unearned_threshold {
        params.max_tax_per_child
    } else {
        l14.mul_rate_dollars(params.child_rate)
            .min(params.max_tax_per_child)
    };

    Child8814 {
        active: true,
        eligible: true,
        l4,
        l5,
        l6,
        l7,
        l8,
        l9,
        l10,
        l11,
        l12,
        l12_nii,
        l13,
        l14,
        l15,
        pab,
    }
}

/// Registers TY2025 Form 8814 per-child lines (`child.{0..2}.*`) and aggregate transfers (`total_*`).
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    g.register_input(
        "us.f8814.parent_qualifies",
        "Taxpayer meets Form 8814 qualifying-parent requirements",
    );

    let mut all_child_deps: Vec<String> = vec!["us.f8814.parent_qualifies".to_string()];
    for idx in 0..MAX_CHILDREN {
        let p = format!("us.f8814.child.{idx}");
        let n = idx + 1;
        for (suffix, label) in [
            ("elected", format!("Child {n} Form 8814 election active")),
            (
                "l1a",
                format!("Child {n} Form 8814 line 1a taxable interest"),
            ),
            (
                "l1b",
                format!("Child {n} Form 8814 line 1b tax-exempt interest"),
            ),
            (
                "l2a",
                format!("Child {n} Form 8814 line 2a ordinary dividends"),
            ),
            (
                "l2b",
                format!("Child {n} Form 8814 line 2b qualified dividends"),
            ),
            (
                "l3",
                format!("Child {n} Form 8814 line 3 capital gain distributions"),
            ),
            (
                "alaska_pfd",
                format!("Child {n} Alaska Permanent Fund dividends included in line 2a"),
            ),
            (
                "private_activity_bond_amt",
                format!("Child {n} specified private activity bond interest"),
            ),
            (
                "special_cap_gain_dist",
                format!("Child {n} 28% / § 1250 / § 1202 capital gain distributions"),
            ),
            (
                "has_special_cap_gain_dist",
                format!("Child {n} has special-rate capital gain distributions"),
            ),
            (
                "child_has_foreign_account_or_trust",
                format!("Child {n} had foreign financial account or trust"),
            ),
            (
                "age_eligible",
                format!("Child {n} under age 19 or full-time student under age 24"),
            ),
            (
                "files_joint_return",
                format!("Child {n} files a joint return"),
            ),
            (
                "not_joint_return",
                format!("Child {n} does not file a joint return"),
            ),
            (
                "no_withholding_or_est_tax",
                format!("Child {n} had no withholding or estimated tax payments"),
            ),
        ] {
            let full = format!("{p}.{suffix}");
            g.register_input(full.clone(), label);
            all_child_deps.push(full);
        }
    }

    let child_dep_list = |idx: usize| -> Vec<String> {
        let p = format!("us.f8814.child.{idx}");
        vec![
            "us.f8814.parent_qualifies".to_string(),
            format!("{p}.elected"),
            format!("{p}.l1a"),
            format!("{p}.l1b"),
            format!("{p}.l2a"),
            format!("{p}.l2b"),
            format!("{p}.l3"),
            format!("{p}.alaska_pfd"),
            format!("{p}.private_activity_bond_amt"),
            format!("{p}.special_cap_gain_dist"),
            format!("{p}.has_special_cap_gain_dist"),
            format!("{p}.child_has_foreign_account_or_trust"),
            format!("{p}.age_eligible"),
            format!("{p}.files_joint_return"),
            format!("{p}.not_joint_return"),
            format!("{p}.no_withholding_or_est_tax"),
        ]
    };

    for idx in 0..MAX_CHILDREN {
        let p = format!("us.f8814.child.{idx}");
        let deps = child_dep_list(idx);
        let dep_refs: Vec<&str> = deps.iter().map(String::as_str).collect();

        money(
            g,
            &format!("{p}.l4"),
            &format!(
                "Form 8814 child {} line 4: Total gross unearned income",
                idx + 1
            ),
            "line 1a + line 2a + line 3 (emits eligibility/ceiling diagnostics)",
            CITE,
            &dep_refs,
            move |c| eval_child(c, idx, true).l4,
        )?;
        for (line, title, getter) in [
            (
                "l5",
                "Base amount ($2,700)",
                (|r: Child8814| r.l5) as fn(Child8814) -> Money,
            ),
            (
                "l6",
                "Excess over $2,700 base",
                (|r: Child8814| r.l6) as fn(Child8814) -> Money,
            ),
            (
                "l9",
                "Qualified dividends allocated to parent",
                (|r: Child8814| r.l9) as fn(Child8814) -> Money,
            ),
            (
                "l10",
                "Capital gain distributions allocated to parent",
                (|r: Child8814| r.l10) as fn(Child8814) -> Money,
            ),
            (
                "l11",
                "Sum of lines 9 and 10",
                (|r: Child8814| r.l11) as fn(Child8814) -> Money,
            ),
            (
                "l12",
                "Other child interest/dividends -> Schedule 1 line 8z",
                (|r: Child8814| r.l12) as fn(Child8814) -> Money,
            ),
            (
                "l13",
                "Amount not taxed ($1,350)",
                (|r: Child8814| r.l13) as fn(Child8814) -> Money,
            ),
            (
                "l14",
                "Income over $1,350",
                (|r: Child8814| r.l14) as fn(Child8814) -> Money,
            ),
            (
                "l15",
                "Child 10% bracket tax (max $135) -> Form 1040 line 16",
                (|r: Child8814| r.l15) as fn(Child8814) -> Money,
            ),
        ] {
            let l4_id = format!("{p}.l4");
            let mut mdeps = dep_refs.clone();
            mdeps.push(&l4_id);
            money(
                g,
                &format!("{p}.{line}"),
                &format!("Form 8814 child {} {line}: {title}", idx + 1),
                title,
                CITE,
                &mdeps,
                move |c| getter(eval_child(c, idx, false)),
            )?;
        }

        node(
            g,
            &format!("{p}.l7"),
            &format!(
                "Form 8814 child {} line 7: Qualified dividend ratio",
                idx + 1
            ),
            "round_4(line 2b / line 4)",
            CITE,
            &dep_refs,
            move |c| Value::Rate(eval_child(c, idx, false).l7),
        )?;
        node(
            g,
            &format!("{p}.l8"),
            &format!(
                "Form 8814 child {} line 8: Capital gain distribution ratio",
                idx + 1
            ),
            "round_4(line 3 / line 4)",
            CITE,
            &dep_refs,
            move |c| Value::Rate(eval_child(c, idx, false).l8),
        )?;
    }

    let all_dep_refs: Vec<&str> = all_child_deps.iter().map(String::as_str).collect();
    money(
        g,
        "us.f8814.total_l9",
        "Total Form 8814 line 9 qualified dividends",
        "Sum of child lines 9 (-> 1040 line 3a & Schedule B line 6)",
        CITE,
        &[
            "us.f8814.child.0.l9",
            "us.f8814.child.1.l9",
            "us.f8814.child.2.l9",
        ],
        |c| {
            c.get_money("us.f8814.child.0.l9")
                + c.get_money("us.f8814.child.1.l9")
                + c.get_money("us.f8814.child.2.l9")
        },
    )?;
    money(
        g,
        "us.f8814.total_l10",
        "Total Form 8814 line 10 capital gain distributions",
        "Sum of child lines 10 (-> Schedule D line 13 or 1040 line 7a)",
        CITE,
        &[
            "us.f8814.child.0.l10",
            "us.f8814.child.1.l10",
            "us.f8814.child.2.l10",
        ],
        |c| {
            c.get_money("us.f8814.child.0.l10")
                + c.get_money("us.f8814.child.1.l10")
                + c.get_money("us.f8814.child.2.l10")
        },
    )?;
    money(
        g,
        "us.f8814.total_l12",
        "Total Form 8814 line 12 other child income",
        "Sum of child lines 12 (-> Schedule 1 line 8z & EIC investment income)",
        CITE,
        &[
            "us.f8814.child.0.l12",
            "us.f8814.child.1.l12",
            "us.f8814.child.2.l12",
        ],
        |c| {
            c.get_money("us.f8814.child.0.l12")
                + c.get_money("us.f8814.child.1.l12")
                + c.get_money("us.f8814.child.2.l12")
        },
    )?;
    money(
        g,
        "us.f8814.total_l12_nii",
        "Total Form 8814 line 12 non-Alaska-PFD investment income",
        "Excludes Alaska Permanent Fund dividends per Form 8814 NIIT instructions",
        CITE,
        &all_dep_refs,
        |c| {
            (0..MAX_CHILDREN)
                .map(|i| eval_child(c, i, false).l12_nii)
                .sum()
        },
    )?;
    money(
        g,
        "us.f8814.total_l15",
        "Total Form 8814 line 15 tax",
        "Sum of child lines 15 (-> Form 1040 line 16)",
        CITE,
        &[
            "us.f8814.child.0.l15",
            "us.f8814.child.1.l15",
            "us.f8814.child.2.l15",
        ],
        |c| {
            c.get_money("us.f8814.child.0.l15")
                + c.get_money("us.f8814.child.1.l15")
                + c.get_money("us.f8814.child.2.l15")
        },
    )?;
    money(
        g,
        "us.f8814.total_pab_interest",
        "Total Form 8814 child specified private activity bond interest",
        "Flows into Form 6251 line 2g AMT preference",
        CITE,
        &all_dep_refs,
        |c| {
            (0..MAX_CHILDREN)
                .map(|i| {
                    let r = eval_child(c, i, false);
                    if r.active && r.eligible {
                        r.pab
                    } else {
                        Money::ZERO
                    }
                })
                .sum()
        },
    )?;
    bool_node(
        g,
        "us.f8814.any_elected",
        "Any valid Form 8814 election active",
        "True when at least one eligible child Form 8814 is active",
        CITE,
        &all_dep_refs,
        |c| {
            (0..MAX_CHILDREN).any(|i| {
                let r = eval_child(c, i, false);
                r.active && r.eligible
            })
        },
    )?;
    bool_node(
        g,
        "us.f8814.line_c_multiple",
        "Form 8814 line C: More than one Form 8814 attached",
        "True when 2 or more eligible child Forms 8814 are active",
        CITE,
        &all_dep_refs,
        |c| {
            (0..MAX_CHILDREN)
                .filter(|&i| {
                    let r = eval_child(c, i, false);
                    r.active && r.eligible
                })
                .count()
                > 1
        },
    )?;

    Ok(())
}

pub(super) fn register_interview(interview: &mut InterviewRegistry) {
    let defs: &[(&str, QuestionKind, &str, &str)] = &[
        (
            "us.f8814.parent_qualifies",
            QuestionKind::Bool,
            "Do you qualify to report a child's interest and dividends (Form 8814)?",
            "Answer Yes only if you meet IRC § 1(g)(7) qualifying-parent rules and the child had no earned income or withholding.\nExample: Select No if your child files their own return.",
        ),
        (
            "us.f8814.child.0.l1a",
            QuestionKind::Money,
            "Child 1 taxable interest (Form 8814 line 1a)",
            "Enter child 1's 2025 taxable interest from Form 1099-INT.\nExample: Enter 1500.00 for $1,500 of taxable interest.",
        ),
        (
            "us.f8814.child.0.l2a",
            QuestionKind::Money,
            "Child 1 ordinary dividends (Form 8814 line 2a)",
            "Enter child 1's 2025 total ordinary dividends from Form 1099-DIV box 1a.\nExample: Enter 2000.00 for $2,000 of ordinary dividends.",
        ),
        (
            "us.f8814.child.0.l2b",
            QuestionKind::Money,
            "Child 1 qualified dividends (Form 8814 line 2b)",
            "Enter child 1's 2025 qualified dividends included in line 2a.\nExample: Enter 1200.00 if $1,200 of dividends were qualified.",
        ),
        (
            "us.f8814.child.0.l3",
            QuestionKind::Money,
            "Child 1 capital gain distributions (Form 8814 line 3)",
            "Enter child 1's 2025 total capital gain distributions from Form 1099-DIV box 2a.\nExample: Enter 500.00 if child 1 had $500 of capital gain distributions.",
        ),
    ];
    for (id, kind, label, help) in defs {
        let mut q = QuestionDef::new(*id, *kind, "federal", *label)
            .with_help(*help)
            .with_citation(CITE)
            .with_stage("income")
            .with_topic("investments");
        q.advanced = true;
        interview.register_question(q);
    }
}
