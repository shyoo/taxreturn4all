//! Form 8962 — Premium Tax Credit (PTC) & Form 1095-A (`Rev. Proc. 2025-25 § 3.01`;
//! `irs.dft.f8962.2026`, `irs.dft.i8962.2026`, `irs.f1095a.2025`; `IRC § 36B`).
//!
//! Models Part I (lines 1–8b), Part II Annual (`line 11`) & Monthly (`lines 12–23`,
//! `line 24..26`), and Part III Excess APTC Repayment (`line 27`, uncapped in TY2026 —
//! lines 28–29 are Reserved), with explicit `Unsupported` guards for Part IV shared policy
//! allocation, Part V marriage alternative calculation, SEHI circular calculation, QSEHRA
//! (`W-2 box 12 code FF`), mixed-status enrollees, and unaffordable employer MEC exceptions.

use std::sync::OnceLock;

use super::document_fields::iter_w2_box12_slots;
use super::{bool_node, int_node, money, node, status};
use crate::F8962Params;
use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_model::FilingStatus;
use t4a_money::{ExactRate, Money, Rate};
use t4a_tax_kernel::credits_retirement::{
    compute_f8962_fpl, compute_f8962_fpl_pct, compute_f8962_household_income,
    compute_f8962_reconciliation, lookup_f8962_applicable_figure,
};

static TABLE2_EXACT: OnceLock<Vec<ExactRate>> = OnceLock::new();

fn table2_exact(p: &F8962Params) -> &'static [ExactRate] {
    TABLE2_EXACT.get_or_init(|| {
        p.table2
            .figures
            .iter()
            .map(|r| ExactRate {
                num: r.numerator(),
                den: r.denominator(),
            })
            .collect()
    })
}

fn exact_rate(r: Rate) -> ExactRate {
    ExactRate {
        num: r.numerator(),
        den: r.denominator(),
    }
}

const CITE: &str = "irs.rp-25-25.2025 § 3.01, p. 3; irs.dft.f8962.2026, pp. 1-2; irs.dft.i8962.2026, pp. 2, 9-19; irs.f1095a.2025, p. 1";

/// Maximum Form 1095-A policies indexed `0..MAX_1095A`.
pub const MAX_1095A: usize = 5;

const MONTHS: [&str; 12] = [
    "m01", "m02", "m03", "m04", "m05", "m06", "m07", "m08", "m09", "m10", "m11", "m12",
];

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
    l2b: Money,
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
}

impl Default for F8962Eval {
    fn default() -> Self {
        Self {
            active: false,
            eligible: false,
            l1: 0,
            l2a: Money::ZERO,
            l2b: Money::ZERO,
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
        }
    }
}

fn has_w2_code_ff(c: &EvalContext) -> bool {
    for (_id, _doc_prefix, slot_prefix, code) in iter_w2_box12_slots(c) {
        if code == "FF" {
            let amt_id = format!("{slot_prefix}.amount");
            if c.get_money(&amt_id) > Money::ZERO {
                return true;
            }
        }
    }
    false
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
                "Form 8962 Part IV (Shared Policy Allocation) is outside TY2026 core Form 8962 scope",
                vec!["us.f8962.shared_policy_allocation".into()],
                Some(CITE.into()),
            );
        }
        if c.get_bool("us.f8962.marriage_alt_calc") {
            c.emit_unsupported(
                "Form 8962 Part V (Alternative Calculation for Year of Marriage) is outside TY2026 core Form 8962 scope",
                vec!["us.f8962.marriage_alt_calc".into()],
                Some(CITE.into()),
            );
        }
        if c.get_money("us.f7206.l14") > Money::ZERO {
            c.emit_unsupported(
                "Self-employed health insurance deduction (Form 7206 line 14) combined with Form 8962 PTC requires Pub. 974 iterative calculation outside TY2026 core scope",
                vec!["us.f7206.l14".into(), "us.f8962.l24".into()],
                Some("irs.dft.i8962.2026, p. 19; irs.p974.2025".into()),
            );
        }
        if has_w2_code_ff(c) {
            c.emit_unsupported(
                "W-2 Box 12 code FF (QSEHRA) combined with Form 8962 PTC requires Pub. 974 permitted-benefit reduction outside TY2026 core scope",
                vec!["us.f8962.l24".into()],
                Some("irs.dft.i8962.2026, p. 18; irs.p974.2025".into()),
            );
        }
        if c.get_bool("us.f8962.non_lawfully_present_enrollee") {
            c.emit_unsupported(
                "Form 8962 non-lawfully-present enrollee APTC allocation (Pub. 974) is outside TY2026 core scope",
                vec!["us.f8962.non_lawfully_present_enrollee".into()],
                Some("irs.dft.i8962.2026, p. 19; irs.p974.2025".into()),
            );
        }
        if c.get_bool("us.f8962.employer_mec_offer") {
            c.emit_unsupported(
                "Form 8962 employer-sponsored MEC affordability determination is outside TY2026 core scope",
                vec!["us.f8962.employer_mec_offer".into()],
                Some("irs.dft.i8962.2026, pp. 5-6".into()),
            );
        }
        if mon_b_sources.iter().any(|&cnt| cnt > 1) {
            c.emit_info(
                "Multiple non-VOID Forms 1095-A reported SLCSP premiums in the same month; ensure same-state policies do not double-count SLCSP (Column B).",
                vec!["us.f8962.l24".into()],
                Some("irs.dft.i8962.2026, pp. 16-18".into()),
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

    let (l2a_cents, l3_cents) = compute_f8962_household_income(
        c.get_money("us.f1040.l11a").cents(),
        c.get_money("us.f1040.l2a").cents(),
        c.get_money("us.f2555.excluded_income").cents(),
        c.get_money("us.f1040.l6a").cents(),
        c.get_money("us.f1040.l6b").cents(),
        l2b.cents(),
    );
    let l2a = Money::from_cents(l2a_cents);
    let l3 = Money::from_cents(l3_cents);

    let state = resolve_state(c);
    let fpl_table = match state.trim().to_ascii_uppercase().as_str() {
        "AK" | "ALASKA" => &p.fpl_alaska,
        "HI" | "HAWAII" => &p.fpl_hawaii,
        _ => &p.fpl_contiguous,
    };
    let fpl_base = fpl_table.base.map(Money::cents);
    let l4 = Money::from_cents(compute_f8962_fpl(
        &fpl_base,
        fpl_table.additional_per_person.cents(),
        l1,
    ));
    let l5 = compute_f8962_fpl_pct(l3.cents(), l4.cents(), p.ineligible_cliff_pct);
    let l6 = l5 > p.max_fpl_pct;

    // Total APTC (Line 25) is needed before testing the < 100% FPL estimated-income exception
    // because the exception applies only if APTC was paid for at least 1 month.
    let total_aptc = if has_monthly {
        mon_c.iter().copied().sum::<Money>().round_dollars()
    } else {
        ann_c.round_dollars()
    };

    let claimed_as_dep = tp_dep || (fs == FilingStatus::Mfj && sp_dep);
    let mfs_disallowed = fs == FilingStatus::Mfs && !c.get_bool("us.f8962.mfs_exception");
    let below_100_disallowed = l5 < p.min_fpl_pct
        && !(c.get_bool("us.f8962.estimated_100_fpl_exception") && total_aptc > Money::ZERO);

    let eligible = !claimed_as_dep && !mfs_disallowed && !l6 && !below_100_disallowed;

    let l7_exact = if eligible {
        lookup_f8962_applicable_figure(
            l5,
            p.table2_start_pct,
            p.max_fpl_pct,
            exact_rate(p.below_133_figure),
            exact_rate(p.ceiling_300_to_400_figure),
            table2_exact(p),
        )
    } else {
        ExactRate::ZERO
    };
    let l7 = Rate::new(l7_exact.num, l7_exact.den);

    let mon_a_cents = mon_a.map(Money::cents);
    let mon_b_cents = mon_b.map(Money::cents);
    let mon_c_cents = mon_c.map(Money::cents);
    let rec = compute_f8962_reconciliation(
        l3.cents(),
        l7_exact,
        eligible,
        has_monthly,
        ann_a.cents(),
        ann_b.cents(),
        ann_c.cents(),
        &mon_a_cents,
        &mon_b_cents,
        &mon_c_cents,
    );

    let l8a = Money::from_cents(rec.l8a_cents);
    let l8b = Money::from_cents(rec.l8b_cents);
    let l11 = Row {
        a: Money::from_cents(rec.l11.a_cents),
        b: Money::from_cents(rec.l11.b_cents),
        c: Money::from_cents(rec.l11.c_cents),
        d: Money::from_cents(rec.l11.d_cents),
        e: Money::from_cents(rec.l11.e_cents),
        f: Money::from_cents(rec.l11.f_cents),
    };
    let mut months = [Row::default(); 12];
    for (dst, mr) in months.iter_mut().zip(rec.months.iter()) {
        *dst = Row {
            a: Money::from_cents(mr.a_cents),
            b: Money::from_cents(mr.b_cents),
            c: Money::from_cents(mr.c_cents),
            d: Money::from_cents(mr.d_cents),
            e: Money::from_cents(mr.e_cents),
            f: Money::from_cents(mr.f_cents),
        };
    }
    let l24 = Money::from_cents(rec.l24_cents);
    let l25 = Money::from_cents(rec.l25_cents);
    let l26 = Money::from_cents(rec.l26_cents);
    let l27 = Money::from_cents(rec.l27_cents);

    F8962Eval {
        active,
        eligible,
        l1,
        l2a,
        l2b,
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
    }
}

/// Registers Form 1095-A / Form 8962 inputs and all Form 8962 Part I–III derived nodes.
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let mut deps: Vec<String> = vec![
        "us.filing_status".into(),
        "us.dependents.total".into(),
        "us.taxpayer.can_be_claimed_as_dependent".into(),
        "us.spouse.can_be_claimed_as_dependent".into(),
        "us.f1040.l11a".into(),
        "us.f1040.l2a".into(),
        "us.f2555.excluded_income".into(),
        "us.f1040.l6a".into(),
        "us.f1040.l6b".into(),
        "us.f7206.l14".into(),
        "us.w2.*.*.code".into(),
        "us.w2.*.*.amount".into(),
        "us.w2.*.box12.*.code".into(),
        "us.w2.*.box12.*.amount".into(),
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
        "True when eligible for PTC (not dependent, MFS w/o exception, >400% cliff, or <100% w/o exception)",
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
        "AGI (1040 line 11a) + tax-exempt interest (line 2a) + Form 2555 excluded income + nontaxable SS benefits",
        CITE,
        &dep_refs,
        |c| eval_f8962(c, false).l2a,
    )?;
    money(
        g,
        "us.f8962.l2b",
        "Form 8962 line 2b: Dependents' modified AGI",
        "Modified AGI of claimed dependents required to file a return",
        CITE,
        &dep_refs,
        |c| eval_f8962(c, false).l2b,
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
        "2025 HHS poverty guideline (Table 1-1 Contiguous, Table 1-2 Alaska, Table 1-3 Hawaii)",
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
        "Form 8962 line 6: Household income over 400% FPL",
        "True when Line 5 is 401 (> 400% FPL cliff restored in TY2026); PTC is $0 and APTC must be repaid",
        CITE,
        &dep_refs,
        |c| eval_f8962(c, false).l6,
    )?;
    node(
        g,
        "us.f8962.l7",
        "Form 8962 line 7: Applicable figure",
        "TY2026 applicable figure from Rev. Proc. 2025-25 / Instructions Table 2",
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
        "Form 8962 line 27: Excess advance PTC repayment (-> Schedule 2 line 1a)",
        "max(0, Line 25 - Line 24) — uncapped in TY2026 (Lines 28 and 29 are Reserved)",
        CITE,
        &dep_refs,
        |c| eval_f8962(c, false).l27,
    )?;

    Ok(())
}
