//! Bounded Kani model-checking harnesses for `t4a-graph`.

use t4a_money::Money;

use crate::graph::{TopoScratch, topo_sort_dense_buf};
use crate::node::{matches_pattern, pattern_literal_prefix};
use crate::value::{Date, Value, days_in_month};

#[kani::proof]
#[kani::unwind(14)]
fn topo_sort_dense_sound_and_complete_for_all_3_node_graphs() {
    let e01: bool = kani::any();
    let e02: bool = kani::any();
    let e10: bool = kani::any();
    let e12: bool = kani::any();
    let e20: bool = kani::any();
    let e21: bool = kani::any();

    let mut adj_buf = [[0usize; 2]; 3];
    let mut len0 = 0usize;
    if e01 {
        adj_buf[0][len0] = 1;
        len0 += 1;
    }
    if e02 {
        adj_buf[0][len0] = 2;
        len0 += 1;
    }

    let mut len1 = 0usize;
    if e10 {
        adj_buf[1][len1] = 0;
        len1 += 1;
    }
    if e12 {
        adj_buf[1][len1] = 2;
        len1 += 1;
    }

    let mut len2 = 0usize;
    if e20 {
        adj_buf[2][len2] = 0;
        len2 += 1;
    }
    if e21 {
        adj_buf[2][len2] = 1;
        len2 += 1;
    }

    let adj: [&[usize]; 3] = [
        &adj_buf[0][..len0],
        &adj_buf[1][..len1],
        &adj_buf[2][..len2],
    ];

    let mut marks = [0u8; 3];
    let mut order = [0usize; 3];
    let mut path = [0usize; 3];
    let mut stack = [(0usize, 0usize); 3];
    let mut cycle = [0usize; 4];
    let mut scratch = TopoScratch {
        marks: &mut marks,
        order: &mut order,
        path: &mut path,
        stack: &mut stack,
        cycle: &mut cycle,
    };

    let has_cycle =
        (e01 && e10) || (e02 && e20) || (e12 && e21) || (e01 && e12 && e20) || (e02 && e21 && e10);

    match topo_sort_dense_buf(3, &adj, &mut scratch) {
        Err(cycle_len) => {
            assert!(has_cycle);
            assert!((2..=4).contains(&cycle_len));
            assert_eq!(cycle[0], cycle[cycle_len - 1]);
        }
        Ok(order_len) => {
            assert!(!has_cycle);
            assert_eq!(order_len, 3);
            let mut pos = [3usize; 3];
            for (p, &node) in order.iter().enumerate() {
                assert!(node < 3);
                assert_eq!(pos[node], 3);
                pos[node] = p;
            }
            if e01 {
                assert!(pos[1] < pos[0]);
            }
            if e02 {
                assert!(pos[2] < pos[0]);
            }
            if e10 {
                assert!(pos[0] < pos[1]);
            }
            if e12 {
                assert!(pos[2] < pos[1]);
            }
            if e20 {
                assert!(pos[0] < pos[2]);
            }
            if e21 {
                assert!(pos[1] < pos[2]);
            }
        }
    }
}

#[kani::proof]
#[kani::unwind(12)]
fn pattern_literal_prefix_sound_for_wildcards() {
    let c: u8 = kani::any();
    kani::assume(c.is_ascii_graphic());

    let buf = [b'a', b'.', c, b'.', b'b'];
    let id = std::str::from_utf8(&buf).expect("ASCII graphic bytes");

    let pat = "a.*.b";
    let matched = matches_pattern(pat, id);
    assert_eq!(matched, c != b'.');
    if matched {
        assert!(id.starts_with(pattern_literal_prefix(pat)));
    }

    let multi_pat = "a.**";
    assert_eq!(pattern_literal_prefix(multi_pat), "a");
    assert!(matches_pattern(multi_pat, id));
    assert!(id.starts_with(pattern_literal_prefix(multi_pat)));

    let lead_pat = "*.b";
    assert_eq!(pattern_literal_prefix(lead_pat), "");
    assert!("x.b".starts_with(pattern_literal_prefix(lead_pat)));
}

#[kani::proof]
fn days_in_month_and_age_on_calendar_invariants() {
    let year: i16 = kani::any();
    let month: u8 = kani::any();
    let day: u8 = kani::any();
    kani::assume((1900..=2100).contains(&year));
    kani::assume(month <= 14);
    kani::assume((1..=28).contains(&day));

    let y = year as i32;
    let dim = days_in_month(y, month);
    if !(1..=12).contains(&month) {
        assert_eq!(dim, None);
    } else if month == 2 {
        let leap = (y % 4 == 0 && y % 100 != 0) || (y % 400 == 0);
        assert_eq!(dim, Some(if leap { 29 } else { 28 }));
    } else if matches!(month, 4 | 6 | 9 | 11) {
        assert_eq!(dim, Some(30));
    } else {
        assert_eq!(dim, Some(31));
    }

    if (1..=12).contains(&month) {
        let birth = Date::new(y, month, day);
        assert_eq!(birth.age_on(y, month, day), 0);
        assert_eq!(birth.age_on(y + 1, month, day), 1);
        if day > 1 {
            assert_eq!(birth.age_on(y + 1, month, day - 1), 0);
        }
    }
}

#[kani::proof]
fn date_ord_is_total_and_matches_age_sign() {
    let y1: i16 = kani::any();
    let y2: i16 = kani::any();
    let m1: u8 = kani::any();
    let m2: u8 = kani::any();
    let d1: u8 = kani::any();
    let d2: u8 = kani::any();
    kani::assume((1900..=2100).contains(&y1) && (1900..=2100).contains(&y2));
    kani::assume((1..=12).contains(&m1) && (1..=12).contains(&m2));
    kani::assume((1..=28).contains(&d1) && (1..=28).contains(&d2));

    let birth = Date::new(y1 as i32, m1, d1);
    let on_date = Date::new(y2 as i32, m2, d2);

    assert_eq!(birth <= on_date || on_date < birth, true);
    assert!(!(birth < on_date && on_date < birth));

    let age = birth.age_on(on_date.year, on_date.month, on_date.day);
    if birth <= on_date {
        assert!(age >= 0);
    } else {
        assert!(age < 0);
    }

    let cents = y1 as i64;
    assert_eq!(
        Value::Money(Money::from_cents(cents)).as_money(),
        Some(Money::from_cents(cents))
    );
    assert!(Value::Absent.is_absent());
    assert_eq!(Value::Absent.as_money(), None);
}
