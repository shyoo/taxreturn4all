use t4a_ca_2025::{FilingStatus, Params, bracket_tax, california_tax};
use t4a_money::Money;

#[test]
fn every_published_table_row_and_filing_status() {
    let text = include_str!("data/tax-table-2025.csv");
    let mut previous = 0;
    let mut count = 0;
    for line in text.lines().filter(|s| !s.starts_with('#')).skip(1) {
        let cells: Vec<i64> = line.split(',').map(|s| s.parse().unwrap()).collect();
        let [low, high, single, mfj, hoh] = cells[..] else {
            panic!("{line}")
        };
        assert_eq!(low, previous + 1);
        for (status, tax) in [
            (FilingStatus::Single, single),
            (FilingStatus::Mfs, single),
            (FilingStatus::Mfj, mfj),
            (FilingStatus::Qss, mfj),
            (FilingStatus::Hoh, hoh),
        ] {
            for dollars in low..=high {
                assert_eq!(
                    california_tax(status, Money::from_dollars(dollars)),
                    Money::from_dollars(tax),
                    "{status:?} {dollars}, source row {line}"
                );
            }
        }
        previous = high;
        count += 1;
    }
    assert_eq!(count, 1001);
    assert_eq!(previous, 100_000);
}

#[test]
fn table_inclusive_ceiling_and_line_rounding() {
    use FilingStatus::*;
    assert_eq!(california_tax(Single, Money::ZERO), Money::ZERO);
    assert_eq!(california_tax(Single, Money::from_dollars(-1)), Money::ZERO);
    assert_eq!(
        california_tax(Single, Money::from_dollars(100_000)),
        Money::from_dollars(5736)
    );
    assert_eq!(
        california_tax(Single, Money::from_cents(10_000_049)),
        Money::from_dollars(5736)
    );
    assert_eq!(
        california_tax(Single, Money::from_cents(10_000_050)),
        bracket_tax(
            Params::load().tax_brackets.get(Single),
            Money::from_dollars(100_001)
        )
        .round_dollars()
    );
}

#[test]
fn ftb_booklet_p75_worked_example_and_p70_lookup() {
    assert_eq!(
        california_tax(FilingStatus::Mfj, Money::from_dollars(125_000)),
        Money::from_dollars(4768)
    );
    assert_eq!(
        california_tax(FilingStatus::Single, Money::from_dollars(35_000)),
        Money::from_dollars(764)
    );
}

#[test]
fn published_rate_schedule_bases_and_boundary_rounding() {
    for status in FilingStatus::ALL {
        let rows = Params::load().tax_brackets.get(status);
        for row in rows {
            assert_eq!(
                bracket_tax(rows, row.over + Money::from_cents(1)),
                row.base + Money::from_cents(1).mul_rate(row.rate)
            );
        }
    }
    // Printed MFJ high-bracket base includes a cent rounding; use the published base.
    assert_eq!(
        bracket_tax(
            Params::load().tax_brackets.get(FilingStatus::Mfj),
            Money::from_dollars(742_959)
        ),
        "61972.47".parse::<Money>().unwrap()
    );
}
