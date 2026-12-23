//! Invented assets only. Expected dollars are hand-derived in the independently verified spec.
use t4a_fed_2025::rental_depreciation::{
    Asset, DepreciationError as Error, Eligibility, ScopeCondition,
    foreign_residential_ads_2025 as calculate,
};
use t4a_money::{Money, Rate};

fn d(dollars: i64) -> Money {
    Money::from_dollars(dollars)
}

fn eligible_asset(year: i32, month: u8) -> Asset {
    Asset {
        building_basis_usd: d(360_000),
        prior_allowed_or_allowable_usd: Money::ZERO,
        placed_in_service_year: year,
        placed_in_service_month: month,
        // Synthetic assumptions, not assertions about any actual property.
        eligibility: Eligibility {
            owned_residential_building: Some(true),
            rental_only_from_placement: Some(true),
            mandatory_foreign_ads_from_placement: Some(true),
            no_tax_exempt_use: Some(true),
            no_tax_exempt_bond_financing: Some(true),
            no_lease_based_minimum: Some(true),
            unchanged_separate_building_cost_basis: Some(true),
            full_calendar_years_without_disposition: Some(true),
            non_table_sl_from_placement: Some(true),
            reconciled_allowed_or_allowable_history: Some(true),
        },
    }
}

#[test]
fn synthetic_first_year_months_have_independently_derived_deductions() {
    // Full year = 12,000. Jan = 11.5 months, then 1,000 less per month through Dec.
    for (month, expected) in (1..=12).zip([
        11_500, 10_500, 9_500, 8_500, 7_500, 6_500, 5_500, 4_500, 3_500, 2_500, 1_500, 500,
    ]) {
        let result = calculate(&eligible_asset(2025, month)).unwrap();
        assert_eq!(result.depreciation_usd, d(expected));
        assert_eq!(result.closing_basis_usd, d(360_000 - expected));
        assert!(!result.citations.is_empty());
    }
}

/// Pub 946 (2025) p.41's August example: only the convention fraction, not its asset class.
#[test]
fn pub946_2025_mid_month_august_example_fraction() {
    let result = calculate(&eligible_asset(2025, 8)).unwrap();
    assert_eq!(result.applied_rate, Rate::new(1, 30) * Rate::new(3, 8));
}

#[test]
fn subsequent_years_use_reconciled_opening_basis_and_remaining_life() {
    for (year, prior, opening, remaining_half_months) in [
        (2024, 4_500, 355_500, 711),
        (2022, 28_500, 331_500, 663),
        (2018, 76_500, 283_500, 567),
    ] {
        let mut asset = eligible_asset(year, 8);
        asset.prior_allowed_or_allowable_usd = d(prior);
        let result = calculate(&asset).unwrap();
        assert_eq!(result.opening_basis_usd, d(opening));
        assert_eq!(result.applied_rate, Rate::new(24, remaining_half_months));
        assert_eq!(result.depreciation_usd, d(12_000));
        assert_eq!(result.closing_basis_usd, d(opening - 12_000));
    }
    // Valid cent-rounded prior history makes this differ by a cent from original basis / 30.
    let mut asset = eligible_asset(2024, 1);
    asset.building_basis_usd = Money::from_cents(20_025);
    asset.prior_allowed_or_allowable_usd = Money::from_cents(640);
    assert_eq!(
        calculate(&asset).unwrap().depreciation_usd,
        Money::from_cents(667)
    );
}

#[test]
fn one_product_cent_rounding_and_line_aggregation_are_separate() {
    let mut asset = eligible_asset(2025, 12);
    asset.building_basis_usd = Money::from_cents(360);
    assert_eq!(
        calculate(&asset).unwrap().depreciation_usd,
        Money::from_cents(1)
    );
    // Each invented asset yields $0.40; i1040 p.23 requires adding cents before line rounding.
    asset.building_basis_usd = d(288);
    let a = calculate(&asset).unwrap().depreciation_usd;
    assert_eq!(a, Money::from_cents(40));
    assert_eq!((a + a).round_dollars(), d(1));
}

#[test]
fn invalid_numbers_and_unsupported_service_years_are_distinct_refusals() {
    for year in [i32::MIN, 1986, 2026, i32::MAX] {
        assert_eq!(
            calculate(&eligible_asset(year, 8)),
            Err(Error::UnsupportedServiceYear)
        );
    }
    for month in [0, 13, u8::MAX] {
        assert_eq!(
            calculate(&eligible_asset(2025, month)),
            Err(Error::InvalidServiceMonth)
        );
    }
    for basis in [
        Money::ZERO,
        Money::from_cents(-1),
        Money::from_cents(i64::MIN),
    ] {
        let mut asset = eligible_asset(2025, 8);
        asset.building_basis_usd = basis;
        assert_eq!(calculate(&asset), Err(Error::NonpositiveBuildingBasis));
    }
    for prior in [
        Money::from_cents(-1),
        d(360_001),
        Money::from_cents(i64::MIN),
    ] {
        let mut asset = eligible_asset(2024, 8);
        asset.prior_allowed_or_allowable_usd = prior;
        assert_eq!(calculate(&asset), Err(Error::InvalidPriorDepreciation));
    }
    let mut asset = eligible_asset(2025, 8);
    asset.prior_allowed_or_allowable_usd = Money::from_cents(1);
    assert_eq!(
        calculate(&asset),
        Err(Error::PriorDepreciationInPlacementYear)
    );
}

#[test]
fn every_confirmation_refuses_missing_evidence_and_excluded_scope() {
    use ScopeCondition::*;
    // Each independent gate must fail closed, including table history and lease exceptions.
    type ConfirmationField = fn(&mut Eligibility) -> &mut Option<bool>;
    let gates: [(ScopeCondition, ConfirmationField); 10] = [
        (OwnedResidentialBuilding, |e| {
            &mut e.owned_residential_building
        }),
        (RentalOnlyFromPlacement, |e| {
            &mut e.rental_only_from_placement
        }),
        (MandatoryForeignAdsFromPlacement, |e| {
            &mut e.mandatory_foreign_ads_from_placement
        }),
        (NoTaxExemptUse, |e| &mut e.no_tax_exempt_use),
        (NoTaxExemptBondFinancing, |e| {
            &mut e.no_tax_exempt_bond_financing
        }),
        (NoLeaseBasedMinimum, |e| &mut e.no_lease_based_minimum),
        (UnchangedSeparateBuildingCostBasis, |e| {
            &mut e.unchanged_separate_building_cost_basis
        }),
        (FullCalendarYearsWithoutDisposition, |e| {
            &mut e.full_calendar_years_without_disposition
        }),
        (NonTableSlFromPlacement, |e| {
            &mut e.non_table_sl_from_placement
        }),
        (ReconciledAllowedOrAllowableHistory, |e| {
            &mut e.reconciled_allowed_or_allowable_history
        }),
    ];
    for (condition, field) in gates {
        let mut asset = eligible_asset(2025, 8);
        *field(&mut asset.eligibility) = None;
        assert_eq!(
            calculate(&asset),
            Err(Error::MissingConfirmation(condition))
        );
        *field(&mut asset.eligibility) = Some(false);
        assert_eq!(calculate(&asset), Err(Error::UnsupportedScope(condition)));
    }
}

#[test]
fn pre_2018_foreign_residential_uses_40_year_ads() {
    // Pub 946 (2025) p.33 fn.1; Pub 527 (2025) p.14 Table 2-1 fn.1: 40-year ADS for 1987-2017.
    // Basis $480,000 -> $12,000/yr full year ($500/half-month).
    // Placed in service Aug 2016: h = 9 half-months ($4,500) + 8 full years 2017..2024 ($96,000) = $100,500 prior.
    let mut asset = eligible_asset(2016, 8);
    asset.building_basis_usd = d(480_000);
    asset.prior_allowed_or_allowable_usd = d(100_500);
    let dep = calculate(&asset).unwrap();
    // Remaining half-months = 960 - (9 + 24*8) = 960 - 201 = 759; 379,500 * 24 / 759 = 12,000.
    assert_eq!(dep.opening_basis_usd, d(379_500));
    assert_eq!(dep.applied_rate, Rate::new(24, 759));
    assert_eq!(dep.depreciation_usd, d(12_000));
    assert_eq!(dep.closing_basis_usd, d(367_500));

    // Earliest supported MACRS year 1987: remaining = 960 - (9 + 24*37) = 960 - 897 = 63 > 24.
    let mut oldest = eligible_asset(1987, 8);
    oldest.building_basis_usd = d(480_000);
    oldest.prior_allowed_or_allowable_usd = d(448_500);
    let dep_old = calculate(&oldest).unwrap();
    assert_eq!(dep_old.applied_rate, Rate::new(24, 63));
    assert_eq!(dep_old.depreciation_usd, d(12_000));
}

#[test]
fn money_limits_and_remaining_basis_conservation() {
    for year in [1987, 2005, 2017, 2018, 2021, 2024, 2025] {
        for month in 1..=12 {
            for cents in [1, 2, 49, 50, 99, 100, 10_001, i64::MAX] {
                let mut asset = eligible_asset(year, month);
                asset.building_basis_usd = Money::from_cents(cents);
                for prior in [
                    Money::ZERO,
                    Money::from_cents(cents / 2),
                    asset.building_basis_usd,
                ] {
                    if year == 2025 && prior != Money::ZERO {
                        continue;
                    }
                    asset.prior_allowed_or_allowable_usd = prior;
                    let result = calculate(&asset).unwrap();
                    assert!(result.depreciation_usd >= Money::ZERO);
                    assert!(result.depreciation_usd <= result.opening_basis_usd);
                    assert_eq!(
                        result.closing_basis_usd + result.depreciation_usd,
                        asset.building_basis_usd - prior
                    );
                }
            }
        }
    }
}

#[test]
fn error_display_does_not_echo_private_amounts() {
    let mut asset = eligible_asset(2025, 8);
    asset.building_basis_usd = Money::from_cents(-12_345);
    let message = calculate(&asset).unwrap_err().to_string();
    assert_eq!(message, "Building basis must be positive");
}
