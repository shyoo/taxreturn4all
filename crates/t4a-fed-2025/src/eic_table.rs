//! Published EIC Table, IRS i1040gi (2025), printed pp.49–60.
//!
//! Values are extracted from the hash-pinned official PDF by
//! `research/extract_eic_table_2025.py`; no rate approximation replaces the table.
use std::sync::OnceLock;

use crate::FilingStatus;
use t4a_money::Money;

const DATA: &str = include_str!("data/eic-table-2025.csv");

#[derive(Debug)]
struct Row {
    low: Money,
    high: Money,
    credits: [Money; 8],
}

fn rows() -> &'static [Row] {
    static ROWS: OnceLock<Vec<Row>> = OnceLock::new();
    ROWS.get_or_init(|| {
        DATA.lines()
            .filter(|line| !line.starts_with('#'))
            .skip(1)
            .map(|line| {
                let cells: Vec<Money> = line
                    .split(',')
                    .map(|cell| cell.parse().expect("embedded IRS EIC table amount"))
                    .collect();
                assert_eq!(cells.len(), 10);
                Row {
                    low: cells[0],
                    high: cells[1],
                    credits: cells[2..].try_into().expect("eight EIC table columns"),
                }
            })
            .collect()
    })
}

/// Look up the published amount for an income and zero, one, two, or three-plus children.
///
/// IRS i1040gi (2025) pp.49–60, including the special terminal-band footnotes.
/// Only MFJ uses the married-joint columns. MFS eligibility under the separated-spouse
/// rule must be checked by the caller, as must every other eligibility condition.
/// Nonpositive income and income beyond the published table return zero.
pub fn lookup(income: Money, status: FilingStatus, children: usize) -> Money {
    if income <= Money::ZERO {
        return Money::ZERO;
    }
    let rows = rows();
    let index = rows.partition_point(|row| row.high <= income);
    let Some(row) = rows.get(index).filter(|row| row.low <= income) else {
        return Money::ZERO;
    };
    let column = usize::from(status == FilingStatus::Mfj) * 4 + children.min(3);
    row.credits[column]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn published_example_and_all_eight_terminal_footnotes() {
        // p.49 example, followed by pp.52,53,57,58,59,60 footnotes.
        let dollars = |amount: i64| Money::from_cents(amount * 100);
        assert_eq!(lookup(dollars(2455), FilingStatus::Single, 1), dollars(842));
        for (status, children, low, cutoff, credit) in [
            (FilingStatus::Single, 0, 19100, 19104, 0),
            (FilingStatus::Mfj, 0, 26200, 26214, 1),
            (FilingStatus::Single, 1, 50400, 50434, 3),
            (FilingStatus::Single, 2, 57300, 57310, 1),
            (FilingStatus::Mfj, 1, 57550, 57554, 0),
            (FilingStatus::Single, 3, 61550, 61555, 1),
            (FilingStatus::Mfj, 2, 64400, 64430, 3),
            (FilingStatus::Mfj, 3, 68650, 68675, 3),
        ] {
            for income in [dollars(low), dollars(cutoff) - Money::from_cents(1)] {
                assert_eq!(lookup(income, status, children), dollars(credit));
            }
            assert_eq!(lookup(dollars(cutoff), status, children), Money::ZERO);
        }
    }

    #[test]
    fn every_published_cell_at_both_edges() {
        // Expected amounts are the public-domain published cells, not a second
        // implementation of the tax formula. Exercise every status/child column.
        assert_eq!(rows().len(), 1382);
        let mut previous = Money::from_cents(100);
        for row in rows() {
            assert_eq!(row.low, previous);
            assert!(row.high > row.low);
            for status in FilingStatus::ALL {
                for children in 0..=4 {
                    let column = usize::from(status == FilingStatus::Mfj) * 4 + children.min(3);
                    for income in [row.low, row.high - Money::from_cents(1)] {
                        assert_eq!(
                            lookup(income, status, children),
                            row.credits[column],
                            "income={income}, status={status:?}, children={children}"
                        );
                    }
                }
            }
            previous = row.high;
        }
        assert_eq!(lookup(previous, FilingStatus::Mfj, 3), Money::ZERO);
        assert_eq!(lookup(Money::ZERO, FilingStatus::Single, 1), Money::ZERO);
        assert_eq!(
            lookup(Money::from_cents(-100), FilingStatus::Single, 1),
            Money::ZERO
        );
    }
}
