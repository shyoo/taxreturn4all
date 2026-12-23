//! Form 8962 — Premium Tax Credit (PTC) & Form 1095-A — TY2025.
//!
//! Citations: `irs.f8962.2025`, pp. 1–2; `irs.i8962.2025`, pp. 7–11, 17–18, 23;
//! `irs.f1095a.2025`, p. 1; `irs.p974.2025`; `IRC § 36B`.
//!
//! Key TY2025 rules (distinct from TY2026):
//! - Retains ARPA/IRA enhanced Applicable Figures (`0.0000` at `<= 150%` FPL, `0.0850` at
//!   `>= 400%` FPL) from `irs.i8962.2025` Table 2 (`params-f8962.toml`).
//! - Line 6 is "Reserved for future use" (`false`); there is NO 400% FPL eligibility cliff in TY2025.
//! - Uses 2024 HHS FPL guidelines (`irs.i8962.2025` Tables 1-1, 1-2, 1-3).
//! - Part III applies Table 5 repayment limitations (`l28`) under `400%` FPL; households at
//!   `>= 400%` FPL have no repayment limitation (`l29 = l27`).
//! - Explicit `Unsupported` guards for Part IV shared policy allocation, Part V marriage
//!   alternative calculation, SEHI (`us.sch1.l17 > 0`), QSEHRA (`W-2 box 12 code FF`),
//!   non-lawfully-present enrollees, and unaffordable employer MEC exceptions.

use super::documents::has_w2_box12_code;
use super::{money, node, status};
use crate::{F8962Params, FilingStatus};
use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, RepeatGroupDef};
use t4a_money::{Money, Rate};

const CITE: &str =
    "irs.f8962.2025 pp.1-2; irs.i8962.2025 pp.8-11,17-18; irs.f1095a.2025 p.1; IRC §36B";

/// Maximum Form 1095-A policies indexed `0..MAX_1095A`.
pub const MAX_1095A: usize = 5;

const MONTHS: [&str; 12] = [
    "m01", "m02", "m03", "m04", "m05", "m06", "m07", "m08", "m09", "m10", "m11", "m12",
];

const MONTH_NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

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

fn int_node<F>(
    g: &mut Graph,
    id: &str,
    label: &str,
    desc: &str,
    cite: &str,
    deps: &[&str],
    f: F,
) -> Result<(), GraphError>
where
    F: Fn(&EvalContext) -> i64 + Send + Sync + 'static,
{
    node(g, id, label, desc, cite, deps, move |c| {
        Value::Integer(f(c))
    })
}

#[derive(Clone, Copy, Default)]
struct Row {
    a: Money,
    b: Money,
    c: Money,
    d: Money,
    e: Money,
    f: Money,
}

#[derive(Clone)]
struct F8962Eval {
    active: bool,
    eligible: bool,
    l1: i64,
    l2a: Money,
    l3: Money,
    l4: Money,
    l5: i64,
    l6: bool,
    l7: Rate,
    l8a: Money,
    l8b: Money,
    l11: Row,
    months: [Row; 12],
    l24: Money,
    l25: Money,
    l26: Money,
    l27: Money,
    l28: Money,
    l29: Money,
}

impl Default for F8962Eval {
    fn default() -> Self {
        Self {
            active: false,
            eligible: false,
            l1: 0,
            l2a: Money::ZERO,
            l3: Money::ZERO,
            l4: Money::ZERO,
            l5: 0,
            l6: false,
            l7: Rate::ZERO,
            l8a: Money::ZERO,
            l8b: Money::ZERO,
            l11: Row::default(),
            months: [Row::default(); 12],
            l24: Money::ZERO,
            l25: Money::ZERO,
            l26: Money::ZERO,
            l27: Money::ZERO,
            l28: Money::ZERO,
            l29: Money::ZERO,
        }
    }
}

fn resolve_state(c: &EvalContext) -> String {
    for key in ["us.f8962.state", "us.taxpayer.state", "id.taxpayer.state"] {
        if let Some(s) = c.get_str(key) {
            let t = s.trim();
            if !t.is_empty() {
                return t.to_string();
            }
        }
    }
    for i in 0..MAX_1095A {
        if !c.get_bool(&format!("us.1095a.{i}.void"))
            && let Some(s) = c.get_str(&format!("us.1095a.{i}.state"))
        {
            let t = s.trim();
            if !t.is_empty() {
                return t.to_string();
            }
        }
    }
    String::new()
}

fn eval_f8962(c: &EvalContext, emit_diags: bool) -> F8962Eval {
    let p = F8962Params::load();

    let mut ann_a = Money::ZERO;
    let mut ann_b = Money::ZERO;
    let mut ann_c = Money::ZERO;
    let mut mon_a = [Money::ZERO; 12];
    let mut mon_b = [Money::ZERO; 12];
    let mut mon_c = [Money::ZERO; 12];
    let mut mon_b_sources = [0usize; 12];
    let mut has_monthly = false;
    let mut has_annual = false;

    for i in 0..MAX_1095A {
        if c.get_bool(&format!("us.1095a.{i}.void")) {
            continue;
        }
        let pa = c
            .get_money(&format!("us.1095a.{i}.annual.a"))
            .non_negative();
        let pb = c
            .get_money(&format!("us.1095a.{i}.annual.b"))
            .non_negative();
        let pc = c
            .get_money(&format!("us.1095a.{i}.annual.c"))
            .non_negative();
        if pa > Money::ZERO || pb > Money::ZERO || pc > Money::ZERO {
            has_annual = true;
            ann_a += pa;
            ann_b += pb;
            ann_c += pc;
        }
        for (m_idx, m_key) in MONTHS.iter().enumerate() {
            let ma = c
                .get_money(&format!("us.1095a.{i}.{m_key}.a"))
                .non_negative();
            let mb = c
                .get_money(&format!("us.1095a.{i}.{m_key}.b"))
                .non_negative();
            let mc = c
                .get_money(&format!("us.1095a.{i}.{m_key}.c"))
                .non_negative();
            if ma > Money::ZERO || mb > Money::ZERO || mc > Money::ZERO {
                has_monthly = true;
                mon_a[m_idx] += ma;
                mon_b[m_idx] += mb;
                mon_c[m_idx] += mc;
                if mb > Money::ZERO {
                    mon_b_sources[m_idx] += 1;
                }
            }
        }
    }

    let explicit_filed =
        c.get_bool("us.f8962.filed") || c.get_bool("us.f8962.take_ptc_or_reconcile");
    let l2b = c.get_money("us.f8962.l2b").non_negative();
    let active = has_monthly || has_annual || explicit_filed || l2b > Money::ZERO;
    if !active {
        return F8962Eval::default();
    }

    if emit_diags {
        if c.get_bool("us.f8962.shared_policy_allocation") {
            c.emit_unsupported(
                "Form 8962 Part IV (Shared Policy Allocation) is outside TY2025 core Form 8962 scope",
                vec!["us.f8962.shared_policy_allocation".into()],
                Some(CITE.into()),
            );
        }
        if c.get_bool("us.f8962.marriage_alt_calc") {
            c.emit_unsupported(
                "Form 8962 Part V (Alternative Calculation for Year of Marriage) is outside TY2025 core Form 8962 scope",
                vec!["us.f8962.marriage_alt_calc".into()],
                Some(CITE.into()),
            );
        }
        if c.get_money("us.sch1.l17") > Money::ZERO {
            c.emit_unsupported(
                "Self-employed health insurance deduction (Schedule 1 line 17) combined with Form 8962 PTC requires Pub. 974 iterative calculation outside TY2025 core scope",
                vec!["us.sch1.l17".into(), "us.f8962.l24".into()],
                Some("irs.i8962.2025 p.18; irs.p974.2025".into()),
            );
        }
        if has_w2_box12_code(c, "FF") {
            c.emit_unsupported(
                "W-2 Box 12 code FF (QSEHRA) combined with Form 8962 PTC requires Pub. 974 permitted-benefit reduction outside TY2025 core scope",
                vec!["us.f8962.l24".into()],
                Some("irs.i8962.2025 p.17; irs.p974.2025".into()),
            );
        }
        if c.get_bool("us.f8962.non_lawfully_present_enrollee") {
            c.emit_unsupported(
                "Form 8962 non-lawfully-present enrollee APTC allocation (Pub. 974) is outside TY2025 core scope",
                vec!["us.f8962.non_lawfully_present_enrollee".into()],
                Some("irs.i8962.2025 p.18; irs.p974.2025".into()),
            );
        }
        if c.get_bool("us.f8962.employer_mec_offer") {
            c.emit_unsupported(
                "Form 8962 employer-sponsored MEC affordability determination is outside TY2025 core scope",
                vec!["us.f8962.employer_mec_offer".into()],
                Some("irs.i8962.2025 pp.5-6".into()),
            );
        }
        if mon_b_sources.iter().any(|&cnt| cnt > 1) {
            c.emit_info(
                "Multiple non-VOID Forms 1095-A reported SLCSP premiums in the same month; ensure same-state policies do not double-count SLCSP (Column B).",
                vec!["us.f8962.l24".into()],
                Some("irs.i8962.2025 pp.16-18".into()),
            );
        }
    }

    let fs = status(c);
    let tp_dep = c.get_bool("us.taxpayer.can_be_claimed_as_dependent");
    let sp_dep = c.get_bool("us.spouse.can_be_claimed_as_dependent");
    let l1_override = c.get_integer("us.f8962.l1_override");
    let l1 = if l1_override > 0 {
        l1_override
    } else {
        let base_tp = i64::from(!tp_dep);
        let base_sp = i64::from(fs == FilingStatus::Mfj && !sp_dep);
        base_tp + base_sp + c.get_integer("us.dependents.total").max(0)
    };

    let l2a = (c.get_money("us.f1040.l11a")
        + c.get_money("us.f1040.l2a")
        + c.get_money("us.f2555.l45")
        + c.get_money("us.f2555.l50")
        + (c.get_money("us.f1040.l6a") - c.get_money("us.f1040.l6b")).non_negative())
    .round_dollars();
    let l3 = (l2a + l2b).non_negative().round_dollars();

    let state = resolve_state(c);
    let l4 = p.fpl_for(&state, l1);
    let l5 = if l4 <= Money::ZERO || l3 > Money::from_cents(l4.cents() * 4) {
        p.over_400_code
    } else {
        (l3.cents() * 100) / l4.cents()
    };
    // TY2025 Form 8962 Line 6 is "Reserved for future use" — NO 400% FPL eligibility cliff.
    let l6 = false;

    let total_aptc = if has_monthly {
        mon_c.iter().copied().sum::<Money>().round_dollars()
    } else {
        ann_c.round_dollars()
    };

    let claimed_as_dep = tp_dep || (fs == FilingStatus::Mfj && sp_dep);
    let mfs_disallowed = fs == FilingStatus::Mfs && !c.get_bool("us.f8962.mfs_exception");
    let below_100_disallowed = l5 < p.min_fpl_pct
        && !(c.get_bool("us.f8962.estimated_100_fpl_exception") && total_aptc > Money::ZERO);

    let eligible = !claimed_as_dep && !mfs_disallowed && !below_100_disallowed;

    let l7 = if eligible {
        p.applicable_figure(l5)
    } else {
        Rate::ZERO
    };
    let l8a = if eligible {
        l3.mul_rate_dollars(l7)
    } else {
        Money::ZERO
    };
    let l8b = if eligible {
        l8a.mul_rate_dollars(Rate::new(1, 12))
    } else {
        Money::ZERO
    };

    let mut l11 = Row::default();
    let mut months = [Row::default(); 12];
    let mut l24 = Money::ZERO;
    let l25;

    if has_monthly {
        let mut aptc_sum = Money::ZERO;
        for m in 0..12 {
            let a = mon_a[m].round_dollars();
            let b = mon_b[m].round_dollars();
            let f = mon_c[m].round_dollars();
            let active_month = a > Money::ZERO || b > Money::ZERO || f > Money::ZERO;
            let (col_c, col_d, col_e) = if active_month && eligible {
                let contrib = if a == Money::ZERO && b == Money::ZERO {
                    Money::ZERO
                } else {
                    l8b
                };
                let max_ptc = (b - contrib).non_negative();
                let allowed = a.min(max_ptc);
                (contrib, max_ptc, allowed)
            } else {
                (Money::ZERO, Money::ZERO, Money::ZERO)
            };
            months[m] = Row {
                a,
                b,
                c: col_c,
                d: col_d,
                e: col_e,
                f,
            };
            l24 += col_e;
            aptc_sum += f;
        }
        l25 = aptc_sum;
    } else {
        let a = ann_a.round_dollars();
        let b = ann_b.round_dollars();
        let f = ann_c.round_dollars();
        let active_ann = a > Money::ZERO || b > Money::ZERO || f > Money::ZERO;
        let (col_c, col_d, col_e) = if active_ann && eligible {
            let contrib = if a == Money::ZERO && b == Money::ZERO {
                Money::ZERO
            } else {
                l8a
            };
            let max_ptc = (b - contrib).non_negative();
            let allowed = a.min(max_ptc);
            (contrib, max_ptc, allowed)
        } else {
            (Money::ZERO, Money::ZERO, Money::ZERO)
        };
        l11 = Row {
            a,
            b,
            c: col_c,
            d: col_d,
            e: col_e,
            f,
        };
        l24 = col_e;
        l25 = f;
    }

    if !eligible {
        l24 = Money::ZERO;
    }

    let l26 = (l24 - l25).non_negative();
    let l27 = (l25 - l24).non_negative();
    // Table 5 repayment limitation applies strictly below 400% FPL (irs.i8962.2025 p. 18).
    let cap_opt = p.repayment_cap(l5, fs == FilingStatus::Single);
    let l28 = if l27 > Money::ZERO {
        cap_opt.unwrap_or(Money::ZERO)
    } else {
        Money::ZERO
    };
    let l29 = if l27.is_zero() {
        Money::ZERO
    } else if let Some(cap) = cap_opt {
        l27.min(cap)
    } else {
        l27
    };

    F8962Eval {
        active,
        eligible,
        l1,
        l2a,
        l3,
        l4,
        l5,
        l6,
        l7,
        l8a,
        l8b,
        l11,
        months,
        l24,
        l25,
        l26,
        l27,
        l28,
        l29,
    }
}

/// Registers TY2025 Form 1095-A / Form 8962 inputs and Part I–III derived nodes.
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let mut deps: Vec<String> = vec![
        "us.filing_status".into(),
        "us.dependents.total".into(),
        "us.taxpayer.can_be_claimed_as_dependent".into(),
        "us.spouse.can_be_claimed_as_dependent".into(),
        "us.f1040.l11a".into(),
        "us.f1040.l2a".into(),
        "us.f2555.l45".into(),
        "us.f2555.l50".into(),
        "us.f1040.l6a".into(),
        "us.f1040.l6b".into(),
        "us.sch1.l17".into(),
        "us.w2.*.**".into(),
        "us.w2.*.box12a.code".into(),
        "us.w2.*.box12b.code".into(),
        "us.w2.*.box12c.code".into(),
        "us.w2.*.box12d.code".into(),
        "us.w2.*.box12a.amount".into(),
        "us.w2.*.box12b.amount".into(),
        "us.w2.*.box12c.amount".into(),
        "us.w2.*.box12d.amount".into(),
    ];

    let scalar_inputs = [
        (
            "us.taxpayer.state",
            "Taxpayer state of residence (FPL table selection)",
        ),
        ("us.1095a.count", "Count of Form 1095-A policies"),
        (
            "us.f8962.filed",
            "Filing Form 8962 to claim or reconcile PTC",
        ),
        (
            "us.f8962.take_ptc_or_reconcile",
            "Claiming or reconciling Premium Tax Credit on Form 8962",
        ),
        (
            "us.f8962.state",
            "State of residence for Form 8962 FPL lookup (AK, HI, or other)",
        ),
        (
            "us.f8962.l1_override",
            "Form 8962 line 1 tax family size override (0 = compute automatically)",
        ),
        (
            "us.f8962.l2b",
            "Form 8962 line 2b: Dependents' modified AGI (required-to-file dependents)",
        ),
        (
            "us.f8962.mfs_exception",
            "Form 8962 Box A: MFS domestic abuse or spousal abandonment exception",
        ),
        (
            "us.f8962.estimated_100_fpl_exception",
            "Form 8962 estimated household income >= 100% FPL exception (APTC paid)",
        ),
        (
            "us.f8962.use_annual",
            "Form 8962 Part II annual totals indicator",
        ),
        (
            "us.f8962.shared_policy_allocation",
            "Form 8962 Part IV shared policy allocation required",
        ),
        (
            "us.f8962.marriage_alt_calc",
            "Form 8962 Part V alternative calculation for year of marriage",
        ),
        (
            "us.f8962.non_lawfully_present_enrollee",
            "Form 8962 APTC paid for individual not lawfully present",
        ),
        (
            "us.f8962.employer_mec_offer",
            "Form 8962 employer-sponsored coverage affordability check triggered",
        ),
    ];
    for (id, label) in scalar_inputs {
        g.register_input(id, label);
        deps.push(id.into());
    }
    deps.push("id.taxpayer.state".into());

    for i in 0..MAX_1095A {
        for (suffix, label) in [
            ("void", "VOID checkbox (policy sent in error)"),
            ("state", "Marketplace state code"),
            ("annual.a", "Line 33 Col A annual enrollment premiums"),
            ("annual.b", "Line 33 Col B annual SLCSP premium"),
            ("annual.c", "Line 33 Col C annual APTC"),
        ] {
            let id = format!("us.1095a.{i}.{suffix}");
            g.register_input(&id, format!("Form 1095-A #{}: {label}", i + 1));
            deps.push(id);
        }
        for m_key in MONTHS {
            for (col, col_label) in [
                ("a", "monthly enrollment premium"),
                ("b", "monthly SLCSP premium"),
                ("c", "monthly APTC"),
            ] {
                let id = format!("us.1095a.{i}.{m_key}.{col}");
                g.register_input(&id, format!("Form 1095-A #{} {m_key}: {col_label}", i + 1));
                deps.push(id);
            }
        }
    }

    let dep_refs: Vec<&str> = deps.iter().map(String::as_str).collect();

    bool_node(
        g,
        "us.f8962.active",
        "Form 8962 active",
        "True when Form 1095-A coverage or Form 8962 election is present",
        CITE,
        &dep_refs,
        |c| eval_f8962(c, true).active,
    )?;
    bool_node(
        g,
        "us.f8962.eligible",
        "Form 8962 applicable taxpayer eligible",
        "True when eligible for PTC in TY2025 (no 400% FPL cliff)",
        CITE,
        &dep_refs,
        |c| eval_f8962(c, false).eligible,
    )?;
    int_node(
        g,
        "us.f8962.l1",
        "Form 8962 line 1: Tax family size",
        "Count of taxpayer, MFJ spouse (unless claimable as dependent), and claimed dependents",
        CITE,
        &dep_refs,
        |c| eval_f8962(c, false).l1,
    )?;
    money(
        g,
        "us.f8962.l2a",
        "Form 8962 line 2a: Taxpayer modified AGI",
        "AGI (1040 line 11a) + tax-exempt interest (line 2a) + Form 2555 lines 45 & 50 + nontaxable SS benefits",
        CITE,
        &dep_refs,
        |c| eval_f8962(c, false).l2a,
    )?;
    money(
        g,
        "us.f8962.l3",
        "Form 8962 line 3: Household income",
        "Sum of Form 8962 lines 2a and 2b (rounded to whole dollars, >= $0)",
        CITE,
        &dep_refs,
        |c| eval_f8962(c, false).l3,
    )?;
    money(
        g,
        "us.f8962.l4",
        "Form 8962 line 4: Federal poverty line",
        "2024 HHS poverty guideline (Table 1-1 Contiguous, Table 1-2 Alaska, Table 1-3 Hawaii)",
        CITE,
        &dep_refs,
        |c| eval_f8962(c, false).l4,
    )?;
    int_node(
        g,
        "us.f8962.l5",
        "Form 8962 line 5: Household income as a percentage of federal poverty line",
        "Worksheet 2 percentage truncated to whole percent (401 when household income > 400% FPL)",
        CITE,
        &dep_refs,
        |c| eval_f8962(c, false).l5,
    )?;
    bool_node(
        g,
        "us.f8962.l6",
        "Form 8962 line 6: Reserved for future use (TY2025)",
        "Always false in TY2025 — ARPA/IRA extended eligibility above 400% FPL",
        CITE,
        &dep_refs,
        |c| eval_f8962(c, false).l6,
    )?;
    node(
        g,
        "us.f8962.l7",
        "Form 8962 line 7: Applicable figure",
        "TY2025 Table 2 applicable figure (0.00% <= 150% FPL, 8.50% >= 400% FPL)",
        CITE,
        &dep_refs,
        |c| Value::Rate(eval_f8962(c, false).l7),
    )?;
    money(
        g,
        "us.f8962.l8a",
        "Form 8962 line 8a: Annual contribution amount",
        "round_dollars(Line 3 * Line 7)",
        CITE,
        &dep_refs,
        |c| eval_f8962(c, false).l8a,
    )?;
    money(
        g,
        "us.f8962.l8b",
        "Form 8962 line 8b: Monthly contribution amount",
        "round_dollars(Line 8a / 12)",
        CITE,
        &dep_refs,
        |c| eval_f8962(c, false).l8b,
    )?;

    for (col_id, col_name, getter) in [
        (
            "a",
            "Enrollment premiums",
            (|r: &Row| r.a) as fn(&Row) -> Money,
        ),
        (
            "b",
            "Applicable SLCSP premium",
            (|r: &Row| r.b) as fn(&Row) -> Money,
        ),
        (
            "c",
            "Contribution amount",
            (|r: &Row| r.c) as fn(&Row) -> Money,
        ),
        (
            "d",
            "Annual maximum PTC",
            (|r: &Row| r.d) as fn(&Row) -> Money,
        ),
        (
            "e",
            "Annual PTC allowed",
            (|r: &Row| r.e) as fn(&Row) -> Money,
        ),
        ("f", "Annual APTC", (|r: &Row| r.f) as fn(&Row) -> Money),
    ] {
        money(
            g,
            &format!("us.f8962.l11{col_id}"),
            &format!("Form 8962 line 11({col_id}): {col_name}"),
            "Annual Totals row (Form 1095-A Line 33)",
            CITE,
            &dep_refs,
            move |c| getter(&eval_f8962(c, false).l11),
        )?;
    }

    for m in 0..12 {
        let line_num = 12 + m;
        for (col_id, col_name, getter) in [
            (
                "a",
                "Enrollment premiums",
                (|r: &Row| r.a) as fn(&Row) -> Money,
            ),
            (
                "b",
                "Applicable SLCSP premium",
                (|r: &Row| r.b) as fn(&Row) -> Money,
            ),
            (
                "c",
                "Contribution amount",
                (|r: &Row| r.c) as fn(&Row) -> Money,
            ),
            (
                "d",
                "Monthly maximum PTC",
                (|r: &Row| r.d) as fn(&Row) -> Money,
            ),
            (
                "e",
                "Monthly PTC allowed",
                (|r: &Row| r.e) as fn(&Row) -> Money,
            ),
            ("f", "Monthly APTC", (|r: &Row| r.f) as fn(&Row) -> Money),
        ] {
            money(
                g,
                &format!("us.f8962.l{line_num}{col_id}"),
                &format!("Form 8962 line {line_num}({col_id}): {col_name}"),
                "Monthly calculation row",
                CITE,
                &dep_refs,
                move |c| getter(&eval_f8962(c, false).months[m]),
            )?;
        }
    }

    money(
        g,
        "us.f8962.l24",
        "Form 8962 line 24: Total premium tax credit",
        "Line 11(e) or sum of lines 12(e)–23(e); $0 if not an applicable taxpayer",
        CITE,
        &dep_refs,
        |c| eval_f8962(c, false).l24,
    )?;
    money(
        g,
        "us.f8962.l25",
        "Form 8962 line 25: Total advance payment of PTC",
        "Line 11(f) or sum of lines 12(f)–23(f)",
        CITE,
        &dep_refs,
        |c| eval_f8962(c, false).l25,
    )?;
    money(
        g,
        "us.f8962.l26",
        "Form 8962 line 26: Net premium tax credit (-> Schedule 3 line 9)",
        "max(0, Line 24 - Line 25)",
        CITE,
        &dep_refs,
        |c| eval_f8962(c, false).l26,
    )?;
    money(
        g,
        "us.f8962.l27",
        "Form 8962 line 27: Excess advance payment of PTC",
        "max(0, Line 25 - Line 24)",
        CITE,
        &dep_refs,
        |c| eval_f8962(c, false).l27,
    )?;
    money(
        g,
        "us.f8962.l28",
        "Form 8962 line 28: Repayment limitation (Table 5)",
        "TY2025 Table 5 cap for FPL < 400% ($375/$975/$1,625 single; $750/$1,950/$3,250 other); $0 if >= 400% (uncapped)",
        CITE,
        &dep_refs,
        |c| eval_f8962(c, false).l28,
    )?;
    money(
        g,
        "us.f8962.l29",
        "Form 8962 line 29: Excess advance PTC repayment (-> Schedule 2 line 1a)",
        "min(Line 27, Line 28) when FPL < 400%; full Line 27 when FPL >= 400%",
        CITE,
        &dep_refs,
        |c| eval_f8962(c, false).l29,
    )?;

    Ok(())
}

pub(super) fn register_interview(interview: &mut InterviewRegistry) {
    let f_cite = "irs.f8962.2025; irs.i8962.2025; irs.f1095a.2025";
    let scalar_defs: &[(&str, QuestionKind, &str, &str, bool)] = &[
        (
            "us.f8962.filed",
            QuestionKind::Bool,
            "Enrolled in Health Insurance Marketplace coverage (Form 1095-A / Form 8962)",
            "Answer Yes if you or someone in your household received a non-VOID Form 1095-A for 2025 Marketplace insurance.\nExample: Choose Yes if you bought coverage on HealthCare.gov or Covered California.",
            false,
        ),
        (
            "us.f8962.state",
            QuestionKind::Text,
            "State of residence for Form 8962 poverty table (AK, HI, or 2-letter code)",
            "Enter your 2-letter state code; Alaska (AK) and Hawaii (HI) use higher federal poverty guidelines than the other 48 states and DC.\nExample: Enter CA, NY, AK, or HI (leave blank to use your Step 1 address).",
            false,
        ),
        (
            "us.f8962.l2b",
            QuestionKind::Money,
            "Dependents' modified AGI (Form 8962 Line 2b)",
            "Enter the combined modified AGI of any claimed dependents who are required to file their own tax return. Leave blank if none.\nExample: Enter 0.00 if your children had no income or are not required to file.",
            false,
        ),
        (
            "us.f8962.l1_override",
            QuestionKind::Count,
            "Tax family size override (0 = calculate automatically)",
            "Leave at 0 to compute family size automatically from you, your spouse (if MFJ), and dependents.\nExample: Leave at 0 unless an IRS allocation requires a different count.",
            true,
        ),
        (
            "us.f8962.mfs_exception",
            QuestionKind::Bool,
            "MFS domestic abuse or spousal abandonment exception (Box A)",
            "Check Yes only if filing Married Filing Separately and meeting IRS Exception 2 (domestic abuse or spousal abandonment) rules.\nExample: Leave unchecked for standard filing statuses.",
            true,
        ),
        (
            "us.f8962.estimated_100_fpl_exception",
            QuestionKind::Bool,
            "Estimated income >= 100% FPL exception (APTC paid)",
            "Check Yes only if your household income ended below 100% FPL, APTC was paid for at least one month, and the Marketplace estimated >= 100% FPL at enrollment.\nExample: Leave unchecked if your income is 100% FPL or higher.",
            true,
        ),
        (
            "us.f8962.shared_policy_allocation",
            QuestionKind::Bool,
            "Part IV shared policy allocation required",
            "Check Yes if a Form 1095-A policy covered people on more than one tax return (outside core scope).\nExample: Leave unchecked if everyone on the 1095-A is on this return.",
            true,
        ),
        (
            "us.f8962.marriage_alt_calc",
            QuestionKind::Bool,
            "Part V alternative calculation for year of marriage",
            "Check Yes only if electing the optional marriage-year alternative calculation (outside core scope).\nExample: Leave unchecked if you did not marry in 2025 or use the standard calculation.",
            true,
        ),
        (
            "us.f8962.non_lawfully_present_enrollee",
            QuestionKind::Bool,
            "APTC paid for enrollee not lawfully present",
            "Check Yes if advance PTC was paid for someone not lawfully present (requires Pub. 974 allocation).\nExample: Leave unchecked if all covered enrollees were eligible.",
            true,
        ),
        (
            "us.f8962.employer_mec_offer",
            QuestionKind::Bool,
            "Employer-sponsored coverage affordability check triggered",
            "Check Yes if an enrollee had an offer of affordable employer coverage during a Marketplace month.\nExample: Leave unchecked if no affordable employer plan was offered.",
            true,
        ),
    ];

    for (fact, kind, label, help, advanced) in scalar_defs {
        let mut q = QuestionDef::new(*fact, *kind, "federal", *label)
            .with_help(*help)
            .with_citation(f_cite)
            .with_stage("deductions")
            .with_topic("f8962");
        q.advanced = *advanced;
        interview.register_question(q);
    }

    for i in 0..MAX_1095A {
        let slot = i + 1;
        let fields: &[(&str, QuestionKind, &str, &str)] = &[
            (
                "void",
                QuestionKind::Bool,
                "VOID checkbox (policy issued in error)",
                "Check Yes only if the Marketplace marked the VOID box at the top of this Form 1095-A.\nExample: Leave unchecked for a normal active policy.",
            ),
            (
                "state",
                QuestionKind::Text,
                "Marketplace state (2-letter code)",
                "Enter the 2-letter state code for the Marketplace that issued this Form 1095-A.\nExample: Enter CA, NY, or FL.",
            ),
            (
                "annual.a",
                QuestionKind::Money,
                "Line 33 Col A: Annual enrollment premiums",
                "Enter the annual total from Form 1095-A Line 33, Column A (total monthly premiums charged).\nExample: Enter 12000.00 if your annual total premiums were $12,000.",
            ),
            (
                "annual.b",
                QuestionKind::Money,
                "Line 33 Col B: Annual SLCSP premium",
                "Enter the annual total from Form 1095-A Line 33, Column B (second lowest cost silver plan benchmark).\nExample: Enter 11400.00 if Line 33 Column B shows $11,400.",
            ),
            (
                "annual.c",
                QuestionKind::Money,
                "Line 33 Col C: Annual advance PTC (APTC)",
                "Enter the annual total from Form 1095-A Line 33, Column C (advance subsidy paid directly to your insurer).\nExample: Enter 3600.00 if $300/month was paid in advance all year.",
            ),
        ];
        for (suffix, kind, label, help) in fields {
            interview.register_question(
                QuestionDef::new(
                    format!("us.1095a.{i}.{suffix}"),
                    *kind,
                    "federal",
                    format!("Form 1095-A #{slot}: {label}"),
                )
                .with_help(*help)
                .with_citation(f_cite)
                .with_stage("deductions")
                .with_topic("f8962"),
            );
        }
        for (m_key, m_name) in MONTHS.iter().zip(MONTH_NAMES.iter()) {
            for (col, col_label) in [
                ("a", "monthly enrollment premium"),
                ("b", "monthly SLCSP premium"),
                ("c", "monthly APTC"),
            ] {
                let mut q = QuestionDef::new(
                    format!("us.1095a.{i}.{m_key}.{col}"),
                    QuestionKind::Money,
                    "federal",
                    format!("Form 1095-A #{slot} ({m_name}): {col_label}"),
                )
                .with_help("Enter this month's amount from Form 1095-A Part III if coverage or premiums varied month to month.\nExample: Leave blank when using Line 33 annual totals.")
                .with_citation(f_cite)
                .with_stage("deductions")
                .with_topic("f8962");
                q.advanced = true;
                interview.register_question(q);
            }
        }
    }

    interview.register_group(
        RepeatGroupDef::new(
            "us.1095a",
            "us.1095a",
            "federal",
            "Form 1095-A Policy",
            MAX_1095A,
        )
        .owning("us.1095a.{i}.")
        .with_direct_set_compat()
        .with_help("Add each Health Insurance Marketplace Form 1095-A statement (up to 5).")
        .with_citation(f_cite),
    );
}
