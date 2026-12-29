//! Deterministic property-based, metamorphic, differential, and parser/crypto fuzz invariants.
//!
//! Uses a pure-std seeded PRNG (SplitMix64) so the suite has zero external dependencies and runs
//! reproducibly in seconds inside the fast workspace test loop.

use std::sync::OnceLock;

use serde_json::json;
use t4a_graph::{Date, Graph, Severity, Value};
use t4a_model::document::parse_doc_box_value;
use t4a_model::{FilingStatus, InterviewRegistry};
use t4a_money::{Money, Rate};
use t4a_session::{AddDocumentRequest, AmendInputs, NewReturnRequest, Session, SetFactRequest};

const STATUSES: [(&str, FilingStatus); 5] = [
    ("single", FilingStatus::Single),
    ("mfj", FilingStatus::Mfj),
    ("mfs", FilingStatus::Mfs),
    ("hoh", FilingStatus::Hoh),
    ("qss", FilingStatus::Qss),
];

/// Deterministic SplitMix64 PRNG (zero external dependencies).
#[derive(Clone)]
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn range_i64(&mut self, lo: i64, hi_inclusive: i64) -> i64 {
        debug_assert!(lo <= hi_inclusive);
        let span = (hi_inclusive as i128 - lo as i128 + 1) as u64;
        lo + (self.next_u64() % span) as i64
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[(self.next_u64() as usize) % items.len()]
    }

    fn chance(&mut self, num: u64, den: u64) -> bool {
        (self.next_u64() % den) < num
    }
}

fn d(dollars: i64) -> Money {
    Money::from_dollars(dollars)
}

fn fed_2025_graph() -> Graph {
    static BASE: OnceLock<Graph> = OnceLock::new();
    BASE.get_or_init(|| {
        let mut g = Graph::new();
        let mut iv = InterviewRegistry::new();
        g.register_batch(|graph| t4a_fed_2025::register(graph, &mut iv))
            .expect("register TY2025 rules");
        g
    })
    .clone()
}

fn fed_2026_graph() -> Graph {
    static BASE: OnceLock<Graph> = OnceLock::new();
    BASE.get_or_init(|| {
        let mut g = Graph::new();
        let mut iv = InterviewRegistry::new();
        g.register_batch(|graph| t4a_fed_2026::register(graph, &mut iv))
            .expect("register TY2026 rules");
        g
    })
    .clone()
}

fn money_of(g: &Graph, id: &str) -> Money {
    g.get_value(id).as_money().unwrap_or(Money::ZERO)
}

fn has_blocking_diag(g: &Graph) -> Vec<String> {
    g.get_diagnostics()
        .into_iter()
        .filter(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        .map(|diag| format!("{:?}: {}", diag.severity, diag.message))
        .collect()
}

fn set_base_taxpayer(g: &mut Graph, fs_code: &str, tax_year: i32) {
    let marital = if matches!(fs_code, "mfj" | "mfs") {
        "married"
    } else {
        "unmarried"
    };
    g.set_input_deferred("us.filing_status", Value::Enum(fs_code.into()));
    g.set_input_deferred(
        "us.taxpayer.marital_status_dec31",
        Value::Enum(marital.into()),
    );
    g.set_input_deferred(
        "us.taxpayer.dob",
        Value::Date(Date::new(tax_year - 38, 6, 15)),
    );
    g.set_input_deferred("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
    g.set_input_deferred("us.eic.opt_out", Value::Bool(true));
    if fs_code == "mfj" {
        g.set_input_deferred(
            "us.spouse.dob",
            Value::Date(Date::new(tax_year - 36, 3, 20)),
        );
        g.set_input_deferred("us.spouse.ssn_valid_for_employment", Value::Bool(true));
    }
    if fs_code == "qss" {
        g.set_input_deferred(
            "us.taxpayer.spouse_date_of_death",
            Value::Date(Date::new(tax_year - 1, 5, 1)),
        );
        g.set_input_deferred(
            "us.taxpayer.remarried_before_end_of_year",
            Value::Bool(false),
        );
        g.set_input_deferred("us.taxpayer.qualified_mfj_in_death_year", Value::Bool(true));
        g.set_input_deferred("us.taxpayer.paid_over_half_home_costs", Value::Bool(true));
        g.set_input_deferred("us.person.0.relationship", Value::Enum("son".into()));
        g.set_input_deferred(
            "us.person.0.dob",
            Value::Date(Date::new(tax_year - 8, 5, 1)),
        );
        g.set_input_deferred("us.person.0.months_lived_with_taxpayer", Value::Integer(12));
        g.set_input_deferred("us.person.0.citizenship", Value::Enum("us_citizen".into()));
        g.set_input_deferred("us.person.0.has_valid_tin", Value::Bool(true));
        g.set_input_deferred("us.person.0.ssn_valid_for_employment", Value::Bool(true));
        g.set_input_deferred("us.person.0.is_us_citizen", Value::Bool(true));
        g.set_input_deferred("us.person.0.is_resident", Value::Bool(true));
    }
    if fs_code == "hoh" {
        g.set_input_deferred("us.taxpayer.paid_over_half_home_costs", Value::Bool(true));
        g.set_input_deferred("us.person.0.relationship", Value::Enum("daughter".into()));
        g.set_input_deferred(
            "us.person.0.dob",
            Value::Date(Date::new(tax_year - 9, 4, 1)),
        );
        g.set_input_deferred("us.person.0.months_lived_with_taxpayer", Value::Integer(12));
        g.set_input_deferred("us.person.0.citizenship", Value::Enum("us_citizen".into()));
        g.set_input_deferred("us.person.0.has_valid_tin", Value::Bool(true));
        g.set_input_deferred("us.person.0.ssn_valid_for_employment", Value::Bool(true));
        g.set_input_deferred("us.person.0.is_us_citizen", Value::Bool(true));
        g.set_input_deferred("us.person.0.is_resident", Value::Bool(true));
    }
}

fn new_single_w2_session(tax_year: u32, wages: i64, box2: i64, interest: i64) -> Session {
    let mut s = Session::new();
    s.new_return(NewReturnRequest {
        tax_year,
        states: vec![],
    })
    .expect("new return");
    for (id, val) in [
        ("us.filing_status", json!("single")),
        ("us.taxpayer.marital_status_dec31", json!("unmarried")),
        ("us.taxpayer.dob", json!({ "date": "1988-05-15" })),
        ("us.taxpayer.ssn_valid_for_employment", json!(true)),
        ("us.eic.opt_out", json!(true)),
    ] {
        s.set_fact(SetFactRequest {
            id: id.into(),
            value: Some(val),
        })
        .expect("set fact");
    }
    let mut boxes = std::collections::BTreeMap::new();
    boxes.insert("1".into(), format!("{wages}.00"));
    boxes.insert("2".into(), format!("{box2}.00"));
    boxes.insert("5".into(), format!("{wages}.00"));
    let reg_med = d(wages).mul_rate(Rate::new(145, 10_000)).round_dollars();
    boxes.insert(
        "6".into(),
        reg_med.to_string().trim_start_matches('$').replace(',', ""),
    );
    s.add_document(AddDocumentRequest {
        kind: "w2".into(),
        owner: "taxpayer".into(),
        boxes,
    })
    .expect("add w2");
    if interest > 0 {
        s.add_document(AddDocumentRequest {
            kind: "1099-int".into(),
            owner: "taxpayer".into(),
            boxes: [("1".into(), format!("{interest}.00"))]
                .into_iter()
                .collect(),
        })
        .expect("add 1099-int");
    }
    s
}

#[test]
fn ordinary_w2_f8959_rounding_tie_invariance() {
    let mut rng = Rng::new(0xF895_9001);
    let med_rate = Rate::new(145, 10_000);
    // Explicitly include odd-thousand $0.50 rounding ties alongside 200+ random Box 5 values.
    let mut box5_samples = vec![
        1_000, 3_000, 5_000, 17_000, 35_000, 75_000, 99_000, 149_000, 199_000, 200_000,
    ];
    for _ in 0..210 {
        box5_samples.push(rng.range_i64(1, 200_000));
    }

    let mut g = fed_2026_graph();
    set_base_taxpayer(&mut g, "single", 2026);
    g.set_input_deferred("us.w2.0.owner", Value::Enum("taxpayer".into()));

    for (idx, box5_dollars) in box5_samples.into_iter().enumerate() {
        let box5 = d(box5_dollars);
        let box6 = box5.mul_rate(med_rate).round_dollars();
        let box2 = d(rng.range_i64(0, box5_dollars / 3 + 1));

        g.set_input_deferred("us.w2.0.box1", Value::Money(box5));
        g.set_input_deferred("us.w2.0.box2", Value::Money(box2));
        g.set_input_deferred("us.w2.0.box5", Value::Money(box5));
        g.set_input_deferred("us.w2.0.box6", Value::Money(box6));
        g.recompute_all();

        let l24 = money_of(&g, "us.f8959.l24");
        let l25d = money_of(&g, "us.f1040.l25d");
        assert_eq!(
            l24,
            Money::ZERO,
            "sample {idx}: box5={box5}, box6={box6} produced phantom f8959.l24={l24}"
        );
        assert_eq!(
            l25d, box2,
            "sample {idx}: box5={box5}, box6={box6} altered l25d={l25d} vs box2={box2}"
        );
    }
}

#[test]
fn blank_w2_box5_never_creates_phantom_credit() {
    let mut rng = Rng::new(0xB1A4_B055);
    let med_rate = Rate::new(145, 10_000);
    let mut g = fed_2026_graph();
    set_base_taxpayer(&mut g, "single", 2026);
    g.set_input_deferred("us.w2.0.owner", Value::Enum("taxpayer".into()));
    for idx in 0..50 {
        let wages = d(rng.range_i64(1_000, 180_000));
        let box6 = d(rng.range_i64(1, 5_000));
        g.set_input_deferred("us.w2.0.box1", Value::Money(wages));
        // Deliberately leave Box 5 blank/absent while Box 6 is positive.
        g.set_input_deferred("us.w2.0.box6", Value::Money(box6));
        g.recompute_all();

        assert_eq!(
            money_of(&g, "us.f8959.l24"),
            Money::ZERO,
            "sample {idx}: blank Box 5 with Box 6={box6} created phantom f8959.l24"
        );
    }

    // Multi-W-2 regression: ordinary W-2 #0 paired with blank-Box-5 W-2 #1 carrying positive Box 6.
    let mut g_multi = fed_2026_graph();
    set_base_taxpayer(&mut g_multi, "single", 2026);
    g_multi.set_input_deferred("us.w2.0.owner", Value::Enum("taxpayer".into()));
    g_multi.set_input_deferred("us.w2.1.owner", Value::Enum("taxpayer".into()));
    for idx in 0..50 {
        let wages0 = d(rng.range_i64(1_000, 180_000));
        let box6_0 = wages0.mul_rate(med_rate).round_dollars();
        let wages1 = d(rng.range_i64(1_000, 50_000));
        let box6_1 = d(rng.range_i64(1, 5_000));
        g_multi.set_input_deferred("us.w2.0.box1", Value::Money(wages0));
        g_multi.set_input_deferred("us.w2.0.box5", Value::Money(wages0));
        g_multi.set_input_deferred("us.w2.0.box6", Value::Money(box6_0));
        g_multi.set_input_deferred("us.w2.1.box1", Value::Money(wages1));
        // Deliberately leave us.w2.1.box5 blank/absent while Box 6 is positive.
        g_multi.set_input_deferred("us.w2.1.box6", Value::Money(box6_1));
        g_multi.recompute_all();

        assert_eq!(
            money_of(&g_multi, "us.f8959.l24"),
            Money::ZERO,
            "multi sample {idx}: W-2 #1 blank Box 5 with Box 6={box6_1} created phantom f8959.l24"
        );
    }
}

#[test]
fn multi_w2_split_invariance() {
    let mut rng = Rng::new(0x5917_0002);
    let med_rate = Rate::new(145, 10_000);
    let check_lines = [
        "us.f1040.l1a",
        "us.f1040.l11a",
        "us.f1040.l15",
        "us.f1040.l16",
        "us.f1040.l24",
        "us.f1040.l25d",
        "us.f1040.l34",
        "us.f1040.l37",
    ];

    let mut g_one = fed_2026_graph();
    set_base_taxpayer(&mut g_one, "single", 2026);
    g_one.set_input_deferred("us.w2.0.owner", Value::Enum("taxpayer".into()));

    let mut g_two = fed_2026_graph();
    set_base_taxpayer(&mut g_two, "single", 2026);
    g_two.set_input_deferred("us.w2.0.owner", Value::Enum("taxpayer".into()));
    g_two.set_input_deferred("us.w2.1.owner", Value::Enum("taxpayer".into()));

    for idx in 0..50 {
        let total_wages = rng.range_i64(2_000, 200_000);
        let split_a = rng.range_i64(1, total_wages - 1);
        let split_b = total_wages - split_a;

        let total_box2 = rng.range_i64(0, total_wages / 3);
        let box2_a = rng.range_i64(0, total_box2);
        let box2_b = total_box2 - box2_a;

        let box6_total = d(total_wages).mul_rate(med_rate);
        let box6_a = d(split_a).mul_rate(med_rate);
        let box6_b = box6_total - box6_a;

        g_one.set_input_deferred("us.w2.0.box1", Value::Money(d(total_wages)));
        g_one.set_input_deferred("us.w2.0.box2", Value::Money(d(total_box2)));
        g_one.set_input_deferred("us.w2.0.box5", Value::Money(d(total_wages)));
        g_one.set_input_deferred("us.w2.0.box6", Value::Money(box6_total));
        g_one.recompute_all();

        g_two.set_input_deferred("us.w2.0.box1", Value::Money(d(split_a)));
        g_two.set_input_deferred("us.w2.0.box2", Value::Money(d(box2_a)));
        g_two.set_input_deferred("us.w2.0.box5", Value::Money(d(split_a)));
        g_two.set_input_deferred("us.w2.0.box6", Value::Money(box6_a));
        g_two.set_input_deferred("us.w2.1.box1", Value::Money(d(split_b)));
        g_two.set_input_deferred("us.w2.1.box2", Value::Money(d(box2_b)));
        g_two.set_input_deferred("us.w2.1.box5", Value::Money(d(split_b)));
        g_two.set_input_deferred("us.w2.1.box6", Value::Money(box6_b));
        g_two.recompute_all();

        for line in check_lines {
            assert_eq!(
                money_of(&g_one, line),
                money_of(&g_two, line),
                "sample {idx}: split mismatch on {line} (total={total_wages}, a={split_a}, b={split_b})"
            );
        }
        assert_eq!(
            money_of(&g_one, "us.f8959.l24"),
            Money::ZERO,
            "sample {idx}: single W-2 produced nonzero f8959.l24"
        );
        assert_eq!(
            money_of(&g_two, "us.f8959.l24"),
            Money::ZERO,
            "sample {idx}: split W-2 produced nonzero f8959.l24"
        );
    }
}

#[test]
fn accounting_conservation_and_credit_caps() {
    let mut rng = Rng::new(0xACC0_0104);
    let med_rate = Rate::new(145, 10_000);
    let template_2025 = fed_2025_graph();
    let template_2026 = fed_2026_graph();

    for idx in 0..100 {
        let is_2026 = idx % 2 == 0;
        let tax_year = if is_2026 { 2026 } else { 2025 };
        let (fs_code, _) = *rng.pick(&STATUSES);
        let wages = rng.range_i64(0, 350_000);
        let box2 = rng.range_i64(0, wages / 2 + 5_000);
        let interest = rng.range_i64(0, 25_000);
        let qual_div = rng.range_i64(0, 25_000);
        let ord_div = qual_div + rng.range_i64(0, 5_000);
        let extra_withheld = rng.range_i64(100, 15_000);
        let add_child = rng.chance(1, 2);

        let mut g = if is_2026 {
            template_2026.clone()
        } else {
            template_2025.clone()
        };
        set_base_taxpayer(&mut g, fs_code, tax_year);
        g.set_input_deferred("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_input_deferred("us.w2.0.box1", Value::Money(d(wages)));
        g.set_input_deferred("us.w2.0.box2", Value::Money(d(box2)));
        g.set_input_deferred("us.w2.0.box5", Value::Money(d(wages)));
        g.set_input_deferred(
            "us.w2.0.box6",
            Value::Money(d(wages).mul_rate(med_rate).round_dollars()),
        );
        if interest > 0 {
            g.set_input_deferred("us.1099-int.0.owner", Value::Enum("taxpayer".into()));
            g.set_input_deferred("us.1099-int.0.box1", Value::Money(d(interest)));
        }
        if ord_div > 0 {
            g.set_input_deferred("us.1099-div.0.owner", Value::Enum("taxpayer".into()));
            g.set_input_deferred("us.1099-div.0.box1a", Value::Money(d(ord_div)));
            g.set_input_deferred("us.1099-div.0.box1b", Value::Money(d(qual_div)));
        }
        if add_child {
            let child_idx = if matches!(fs_code, "hoh" | "qss") {
                1
            } else {
                0
            };
            g.set_input_deferred(
                format!("us.person.{child_idx}.relationship"),
                Value::Enum("son".into()),
            );
            g.set_input_deferred(
                format!("us.person.{child_idx}.dob"),
                Value::Date(Date::new(tax_year - 7, 3, 1)),
            );
            g.set_input_deferred(
                format!("us.person.{child_idx}.months_lived_with_taxpayer"),
                Value::Integer(12),
            );
            g.set_input_deferred(
                format!("us.person.{child_idx}.ssn_valid_for_employment"),
                Value::Bool(true),
            );
            g.set_input_deferred(
                format!("us.person.{child_idx}.is_us_citizen"),
                Value::Bool(true),
            );
            g.set_input_deferred(
                format!("us.person.{child_idx}.is_resident"),
                Value::Bool(true),
            );
        }
        g.recompute_all();

        let l18 = money_of(&g, "us.f1040.l18");
        let l21 = money_of(&g, "us.f1040.l21");
        let l22 = money_of(&g, "us.f1040.l22");
        let l24 = money_of(&g, "us.f1040.l24");
        let l25d = money_of(&g, "us.f1040.l25d");
        let l33 = money_of(&g, "us.f1040.l33");
        let l34 = money_of(&g, "us.f1040.l34");
        let l37 = money_of(&g, "us.f1040.l37");
        let l38 = money_of(&g, "us.f1040.l38");

        if l38 == Money::ZERO {
            assert_eq!(
                l34 - l37,
                l33 - l24,
                "TY{tax_year} sample {idx} ({fs_code}): balance conservation failed"
            );
        }
        assert!(
            l34 == Money::ZERO || l37 == Money::ZERO,
            "TY{tax_year} sample {idx} ({fs_code}): l34={l34} and l37={l37} both nonzero"
        );
        assert!(
            l21 <= l18,
            "TY{tax_year} sample {idx} ({fs_code}): nonrefundable credits l21={l21} > l18={l18}"
        );
        assert!(
            l22 >= Money::ZERO,
            "TY{tax_year} sample {idx} ({fs_code}): negative l22={l22}"
        );

        // Withholding linearity: adding extra_withheld to W-2 Box 2 increases l25d identically
        // and leaves total tax l24 unchanged.
        g.set_value("us.w2.0.box2", Value::Money(d(box2 + extra_withheld)));
        g.recompute_all();
        assert_eq!(
            money_of(&g, "us.f1040.l25d"),
            l25d + d(extra_withheld),
            "TY{tax_year} sample {idx}: withholding linearity violated"
        );
        assert_eq!(
            money_of(&g, "us.f1040.l24"),
            l24,
            "TY{tax_year} sample {idx}: withholding altered total tax"
        );
    }

    // Form 1040-X reconciliation invariants across both TY2025 and TY2026.
    for tax_year in [2025u32, 2026u32] {
        for _ in 0..5 {
            let orig_wages = rng.range_i64(25_000, 140_000);
            let orig_box2 = rng.range_i64(1_000, orig_wages / 3);
            let delta_wages = rng.range_i64(-10_000, 25_000);
            let amend_wages = (orig_wages + delta_wages).max(10_000);
            let delta_int = rng.range_i64(0, 5_000);

            let orig = new_single_w2_session(tax_year, orig_wages, orig_box2, 0);
            let amend = new_single_w2_session(tax_year, amend_wages, orig_box2, delta_int);
            let view = amend
                .compute_amendment(&orig, &AmendInputs::default())
                .expect("compute 1040-X amendment");

            for line in &view.lines {
                if let (Some(a), Some(b)) = (line.col_a, line.col_b) {
                    assert_eq!(
                        b,
                        line.col_c - a,
                        "TY{tax_year} 1040-X line {} violated col_b == col_c - col_a ({b} != {} - {a})",
                        line.line,
                        line.col_c
                    );
                }
            }
            assert!(
                view.amount_you_owe == Money::ZERO || view.overpayment == Money::ZERO,
                "TY{tax_year} 1040-X owe ({}) and overpayment ({}) both nonzero",
                view.amount_you_owe,
                view.overpayment
            );
        }
    }
}

#[test]
fn preferential_rate_dominance_and_zero_gain_collapse() {
    let mut rng = Rng::new(0x0DC6_7026);
    for idx in 0..200 {
        let (_, fs) = *rng.pick(&STATUSES);
        let ti = d(rng.range_i64(0, 1_200_000));
        let qdiv = d(rng.range_i64(0, 400_000));
        let l15_d = rng.range_i64(0, 400_000);
        let l16_d = rng.range_i64(0, 400_000);
        let l15 = d(l15_d);
        let l16 = d(l16_d);
        let half_cap = l15_d.min(l16_d) / 2 + 1;
        let l18 = d(rng.range_i64(0, half_cap));
        let l19 = d(rng.range_i64(0, half_cap));
        let reg = t4a_fed_2026::tax_computation::regular_tax(fs, ti);

        let ws = t4a_fed_2026::tax_computation::qdcgt_worksheet(fs, ti, qdiv, l15.min(l16));
        assert!(
            ws.l25 >= Money::ZERO && ws.l25 <= reg,
            "sample {idx} ({fs:?}): QDCGT l25={} outside [0, reg={reg}]",
            ws.l25
        );

        let ws_zero =
            t4a_fed_2026::tax_computation::qdcgt_worksheet(fs, ti, Money::ZERO, Money::ZERO);
        assert_eq!(
            ws_zero.l25, reg,
            "sample {idx} ({fs:?}): QDCGT zero-gain collapse {} != reg {reg}",
            ws_zero.l25
        );

        let sd = t4a_fed_2026::tax_computation::schedule_d_tax_worksheet(
            fs,
            ti,
            qdiv,
            Money::ZERO,
            Money::ZERO,
            l15,
            l16,
            l18,
            l19,
        );
        assert!(
            sd.lines[47] >= Money::ZERO && sd.lines[47] <= reg,
            "sample {idx} ({fs:?}): Sch D WS l47={} outside [0, reg={reg}]",
            sd.lines[47]
        );

        let sd_zero = t4a_fed_2026::tax_computation::schedule_d_tax_worksheet(
            fs,
            ti,
            Money::ZERO,
            Money::ZERO,
            Money::ZERO,
            Money::ZERO,
            Money::ZERO,
            Money::ZERO,
            Money::ZERO,
        );
        assert_eq!(
            sd_zero.lines[47], reg,
            "sample {idx} ({fs:?}): Sch D WS zero-gain collapse {} != reg {reg}",
            sd_zero.lines[47]
        );
    }
}

#[test]
fn ty2025_vs_ty2026_structural_differential() {
    let cases: &[(&str, i64, i64)] = &[
        ("single", 0, 0),
        ("single", 25_000, 2_000),
        ("single", 85_000, 12_000),
        ("single", 250_000, 48_000),
        ("mfj", 60_000, 4_500),
        ("mfj", 190_000, 26_000),
        ("mfs", 95_000, 16_000),
        ("hoh", 72_000, 8_000),
        ("qss", 120_000, 18_000),
    ];
    let med_rate = Rate::new(145, 10_000);

    for &(fs_code, wages, box2) in cases {
        let mut g25 = fed_2025_graph();
        set_base_taxpayer(&mut g25, fs_code, 2025);
        g25.set_input_deferred("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g25.set_input_deferred("us.w2.0.box1", Value::Money(d(wages)));
        g25.set_input_deferred("us.w2.0.box2", Value::Money(d(box2)));
        g25.set_input_deferred("us.w2.0.box5", Value::Money(d(wages)));
        g25.set_input_deferred(
            "us.w2.0.box6",
            Value::Money(d(wages).mul_rate(med_rate).round_dollars()),
        );
        g25.recompute_all();

        let mut g26 = fed_2026_graph();
        set_base_taxpayer(&mut g26, fs_code, 2026);
        g26.set_input_deferred("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g26.set_input_deferred("us.w2.0.box1", Value::Money(d(wages)));
        g26.set_input_deferred("us.w2.0.box2", Value::Money(d(box2)));
        g26.set_input_deferred("us.w2.0.box5", Value::Money(d(wages)));
        g26.set_input_deferred(
            "us.w2.0.box6",
            Value::Money(d(wages).mul_rate(med_rate).round_dollars()),
        );
        g26.recompute_all();

        assert!(
            has_blocking_diag(&g25).is_empty(),
            "TY2025 unexpected blocking diags for ({fs_code}, {wages}): {:?}",
            has_blocking_diag(&g25)
        );
        assert!(
            has_blocking_diag(&g26).is_empty(),
            "TY2026 unexpected blocking diags for ({fs_code}, {wages}): {:?}",
            has_blocking_diag(&g26)
        );

        let std25 = money_of(&g25, "us.f1040.l12e");
        let std26 = money_of(&g26, "us.f1040.l12e");
        assert!(
            std26 >= std25,
            "({fs_code}, {wages}): TY2026 std ded {std26} < TY2025 {std25}"
        );
        assert_eq!(
            money_of(&g25, "us.f1040.l1a"),
            money_of(&g26, "us.f1040.l1a")
        );
        assert_eq!(
            money_of(&g25, "us.f1040.l11a"),
            money_of(&g26, "us.f1040.l11a")
        );
        assert!(
            money_of(&g26, "us.f1040.l15") <= money_of(&g25, "us.f1040.l15"),
            "({fs_code}, {wages}): TY2026 taxable income exceeded TY2025"
        );
        assert_eq!(
            money_of(&g26, "us.f8959.l24"),
            Money::ZERO,
            "({fs_code}, {wages}): ordinary W-2 produced nonzero TY2026 f8959.l24"
        );
    }
}

#[test]
fn parsers_and_crypto_headers_never_panic_on_arbitrary_input() {
    let mut rng = Rng::new(0xF022_C470);
    let doc_kinds = [
        "w2", "1099-int", "1099-div", "1099-b", "1099-r", "1098", "unknown",
    ];
    let box_keys = [
        "1",
        "2",
        "5",
        "6",
        "12a.code",
        "12a.amount",
        "13.retirement_plan",
        "15",
        "payer",
        "weird",
    ];
    let sample_tokens = [
        "",
        " ",
        "$",
        "-$0.00",
        "999999999999999999999999.99",
        "NaN",
        "inf",
        "true",
        "false",
        "2026-13-45",
        "12/31/2026",
        "\0\r\n",
        "€100.50",
        "1,234,567.89",
        "(500.25)",
        "abc",
    ];
    let header_prefixes: &[&[u8]] = &[
        b"",
        b"T4A_ENC_01",
        b"T4A_ENC_02",
        b"T4A_ENC_02\x01",
        b"T4A_ENC_02\x02",
        b"T4A_ENC_02\xff",
        b"T4A_ENC_99",
        b"{",
    ];

    for i in 0..500 {
        let kind = *rng.pick(&doc_kinds);
        let box_key = *rng.pick(&box_keys);
        let raw = if i < sample_tokens.len() * 4 {
            sample_tokens[i % sample_tokens.len()].to_string()
        } else {
            let len = rng.range_i64(0, 48) as usize;
            let bytes: Vec<u8> = (0..len).map(|_| rng.range_i64(0x20, 0x7e) as u8).collect();
            String::from_utf8_lossy(&bytes).into_owned()
        };
        let _val = parse_doc_box_value(kind, box_key, &raw);

        let prefix = *rng.pick(header_prefixes);
        let mut payload = prefix.to_vec();
        let extra = rng.range_i64(0, 96) as usize;
        for _ in 0..extra {
            payload.push((rng.next_u64() & 0xff) as u8);
        }
        let pw = if rng.chance(1, 2) {
            Some("synthetic-fuzz-pass")
        } else {
            None
        };
        let mut s = Session::new();
        // Arbitrary / corrupted headers must return a clean Err (never panic).
        let _ = s.open_return_bytes(&payload, pw);
    }
}
