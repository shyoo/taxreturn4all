//! Bounded, non-table foreign residential building depreciation for TY2025.
//!
//! This pure calculator is intentionally not registered in the return graph. It does not
//! establish basis, classify a real asset, calculate passive losses or enable Schedule E.
//! See `research/specs/2025/us/foreign-rental-depreciation.md` for the verified scope.
use std::fmt;

use t4a_money::{Money, Rate};

use crate::Params;

/// Primary-source references for the arithmetic and its required scope.
pub const CITATIONS: &[&str] = &[
    "Pub 527 (2025) pp.8-11, ownership, placed in service, land and basis",
    "Pub 527 (2025) p.14, Table 2-1 footnote 1, 40-year pre-2018 ADS",
    "Pub 946 (2025) p.25, MACRS effective date (post-1986)",
    "Pub 946 (2025) pp.28-29, required ADS; p.33, recovery period, footnote 1 and lease minimum",
    "Pub 946 (2025) p.37, Rules Covering the Use of the Tables, rule 3",
    "Pub 946 (2025) pp.40-41, Straight Line Method and Mid-month convention",
    "i1040 (2025) p.23, Rounding Off to Whole Dollars",
];

/// Each item is an explicit caller assertion, never evidence verified by this module.
/// There is no default: None refuses missing evidence; Some(false) refuses excluded scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Eligibility {
    pub owned_residential_building: Option<bool>,
    pub rental_only_from_placement: Option<bool>,
    pub mandatory_foreign_ads_from_placement: Option<bool>,
    pub no_tax_exempt_use: Option<bool>,
    pub no_tax_exempt_bond_financing: Option<bool>,
    pub no_lease_based_minimum: Option<bool>,
    /// Original cost basis excludes land/other assets; no conversion, later adjustments,
    /// changing ownership shares, special basis reductions or embedded later improvements.
    pub unchanged_separate_building_cost_basis: Option<bool>,
    /// All tax years are full calendar years; no disposition or retirement. This does not
    /// require twelve months of asset use in the placement year.
    pub full_calendar_years_without_disposition: Option<bool>,
    pub non_table_sl_from_placement: Option<bool>,
    /// Allowed or allowable history is reconciled; no catch-up or method change required.
    pub reconciled_allowed_or_allowable_history: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScopeCondition {
    OwnedResidentialBuilding,
    RentalOnlyFromPlacement,
    MandatoryForeignAdsFromPlacement,
    NoTaxExemptUse,
    NoTaxExemptBondFinancing,
    NoLeaseBasedMinimum,
    UnchangedSeparateBuildingCostBasis,
    FullCalendarYearsWithoutDisposition,
    NonTableSlFromPlacement,
    ReconciledAllowedOrAllowableHistory,
}

/// USD input amounts are mandatory. Missing records must not become invented zero amounts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Asset {
    pub building_basis_usd: Money,
    pub prior_allowed_or_allowable_usd: Money,
    pub placed_in_service_year: i32,
    pub placed_in_service_month: u8,
    pub eligibility: Eligibility,
}

/// Cents are retained for later aggregation; a form caller rounds only the line total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Depreciation {
    pub opening_basis_usd: Money,
    pub depreciation_usd: Money,
    pub closing_basis_usd: Money,
    pub applied_rate: Rate,
    pub citations: &'static [&'static str],
}

/// Errors contain only public condition identifiers, never source paths or private amounts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DepreciationError {
    MissingConfirmation(ScopeCondition),
    UnsupportedScope(ScopeCondition),
    UnsupportedServiceYear,
    InvalidServiceMonth,
    NonpositiveBuildingBasis,
    InvalidPriorDepreciation,
    PriorDepreciationInPlacementYear,
}

impl fmt::Display for DepreciationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingConfirmation(condition) => {
                write!(f, "Required rental confirmation is missing: {condition:?}")
            }
            Self::UnsupportedScope(condition) => {
                write!(f, "Rental depreciation scope is unsupported: {condition:?}")
            }
            Self::UnsupportedServiceYear => f.write_str("Service year is outside supported scope"),
            Self::InvalidServiceMonth => f.write_str("Service month must be from 1 through 12"),
            Self::NonpositiveBuildingBasis => f.write_str("Building basis must be positive"),
            Self::InvalidPriorDepreciation => {
                f.write_str("Prior depreciation must be nonnegative and no greater than basis")
            }
            Self::PriorDepreciationInPlacementYear => {
                f.write_str("Prior depreciation must be zero for a current-year placement")
            }
        }
    }
}

impl std::error::Error for DepreciationError {}

/// Computes only 2025 depreciation for the explicitly confirmed scope.
///
/// Pub 946 (2025) p.40 requires opening adjusted basis divided by the remaining
/// recovery years for a subsequent year, rather than blindly repeating original basis / 30.
/// Page 41's mid-month fraction is represented in integer half-months, without tables.
pub fn foreign_residential_ads_2025(asset: &Asset) -> Result<Depreciation, DepreciationError> {
    use ScopeCondition::*;
    let e = asset.eligibility;
    for (condition, answer) in [
        (OwnedResidentialBuilding, e.owned_residential_building),
        (RentalOnlyFromPlacement, e.rental_only_from_placement),
        (
            MandatoryForeignAdsFromPlacement,
            e.mandatory_foreign_ads_from_placement,
        ),
        (NoTaxExemptUse, e.no_tax_exempt_use),
        (NoTaxExemptBondFinancing, e.no_tax_exempt_bond_financing),
        (NoLeaseBasedMinimum, e.no_lease_based_minimum),
        (
            UnchangedSeparateBuildingCostBasis,
            e.unchanged_separate_building_cost_basis,
        ),
        (
            FullCalendarYearsWithoutDisposition,
            e.full_calendar_years_without_disposition,
        ),
        (NonTableSlFromPlacement, e.non_table_sl_from_placement),
        (
            ReconciledAllowedOrAllowableHistory,
            e.reconciled_allowed_or_allowable_history,
        ),
    ] {
        match answer {
            None => return Err(DepreciationError::MissingConfirmation(condition)),
            Some(false) => return Err(DepreciationError::UnsupportedScope(condition)),
            Some(true) => {}
        }
    }
    let params = &Params::load().foreign_rental_ads;
    let year = asset.placed_in_service_year;
    if !(params.pre_tcja_earliest_service_year..=2025).contains(&year) {
        return Err(DepreciationError::UnsupportedServiceYear);
    }
    let recovery_years = if year < params.earliest_service_year {
        params.pre_tcja_recovery_years
    } else {
        params.recovery_years
    };
    let month = asset.placed_in_service_month;
    if !(1..=12).contains(&month) {
        return Err(DepreciationError::InvalidServiceMonth);
    }
    let basis = asset.building_basis_usd;
    let prior = asset.prior_allowed_or_allowable_usd;
    if basis <= Money::ZERO {
        return Err(DepreciationError::NonpositiveBuildingBasis);
    }
    if prior < Money::ZERO || prior > basis {
        return Err(DepreciationError::InvalidPriorDepreciation);
    }
    if year == 2025 && prior != Money::ZERO {
        return Err(DepreciationError::PriorDepreciationInPlacementYear);
    }
    // Pub 946 (2025) pp.33,40-41: 24 half-months per year; placement month gets half.
    // Pre-2018 foreign residential rental uses 40-year ADS (960 half-months); 2018+ uses 30-year (720 half-months).
    let first_year_half_months = 2 * (12 - i128::from(month)) + 1;
    let recovery_half_months = i128::from(recovery_years) * 24;
    let applied_rate = if year == 2025 {
        Rate::new(first_year_half_months, recovery_half_months)
    } else {
        let elapsed = first_year_half_months + 24 * i128::from(2025 - year - 1);
        Rate::new(24, recovery_half_months - elapsed)
    };
    // Numeric validation guarantees nonnegative subtraction and a rate below one,
    // including at i64::MAX cents. Money multiplies using i128 before cent rounding.
    let opening = basis - prior;
    let depreciation = opening.mul_rate(applied_rate).min(opening);
    Ok(Depreciation {
        opening_basis_usd: opening,
        depreciation_usd: depreciation,
        closing_basis_usd: opening - depreciation,
        applied_rate,
        citations: CITATIONS,
    })
}
