//! Shared building blocks for state, DC, and territory tax modules.
//!
//! Provides exact bracket and flat-tax evaluation (zero floats), state-filtered
//! W-2 and 1099 withholding/wage aggregation, strict FIFO carryover allocation,
//! Tier 1 & Tier 2 PY/NR apportionment, OSTC / reciprocity, itemized decoupling,
//! TOML-driven local tax tables, [`NoIncomeTaxState`], and interview helpers.

pub mod apportionment;
pub mod carryover;
pub mod interview;
pub mod itemized;
pub mod local;
pub mod no_income_tax;
pub mod ostc;
pub mod tax;
pub mod withholding;

pub use apportionment::{
    ApportionmentRatioConfig, compute_apportionment_ratio, compute_apportionment_ratio_truncated,
    direct_allocation_with_prorated_deductions, prorate_by_days, prorate_by_months,
    prorate_by_ratio, tax_base_then_prorate,
};
pub use carryover::apply_fifo_carryover;
pub use interview::{register_tier1_resident_interview, register_tier2_ostc_interview};
pub use itemized::{
    SaltDisallowanceMode, apply_pease_limitation, disallowed_salt_income_tax, medical_deduction,
};
pub use local::{LocalityRateEntry, LocalityRateTable};
pub use no_income_tax::{CustomRulesHook, NoIncomeTaxState};
pub use ostc::{
    AZ_REVERSE_CREDIT_STATES, IN_REVERSE_CREDIT_STATES, OstcRatioConfig, OstcResult,
    ReciprocityRule, VA_REVERSE_CREDIT_STATES, WI_UNCAPPED_OSTC_STATES, eval_flat_rate_ostc,
    eval_proportional_ostc, eval_proportional_ostc_truncated, eval_reverse_ostc,
    is_az_reverse_credit_state, is_in_reverse_credit_state, is_va_reverse_credit_state,
    is_wage_reciprocal, is_wi_uncapped_ostc_state, reciprocal_states,
};
pub use tax::{Bracket, deserialize_percent_rate, eval_brackets, eval_flat_tax};
pub use withholding::{
    STATE_1099_WITHHOLDING_DEPS, STATE_W2_WAGES_DEPS, STATE_W2_WITHHOLDING_DEPS,
    sum_state_1099_withholding, sum_state_w2_wages, sum_state_w2_withholding,
};
