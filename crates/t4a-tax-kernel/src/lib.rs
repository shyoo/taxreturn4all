#![no_std]

//! Pure `#![no_std]` tax computation kernel for Tax Return 4 All.
//!
//! Designed as a **Charon / Aeneas → Lean 4** extraction target depending solely on
//! [`t4a_money_core`]:
//! - No `alloc`, no `std`, no `serde`, no `Hash` derives.
//! - Uses explicit `while` loops over indices, slice indexing, fixed-size arrays, and primitive
//!   integer helpers rather than iterator adapters, closures, or opaque `core` helpers.
//! - Forbids `unsafe` and denies floating-point arithmetic via workspace lints.

pub mod apportionment;
pub mod brackets;
pub mod business_assets;
pub mod capital;
pub mod carryover;
pub mod core_forms;
pub mod credits_retirement;
pub mod eic;
pub mod f8812;
pub mod f8959;
pub mod family_education;
pub mod international_credits;
pub mod itemized;
pub mod ostc;
pub mod penalties_and_intake;
pub mod schedules_ace;
pub mod ss_benefits;
pub mod tax_computation;

/// Returns the smaller of two `i64` values without invoking `Ord::min`.
pub const fn min_i64(a: i64, b: i64) -> i64 {
    if a < b { a } else { b }
}

/// Returns the larger of two `i64` values without invoking `Ord::max`.
pub const fn max_i64(a: i64, b: i64) -> i64 {
    if a > b { a } else { b }
}

/// Returns the smaller of two `u32` values without invoking `Ord::min`.
pub const fn min_u32(a: u32, b: u32) -> u32 {
    if a < b { a } else { b }
}
