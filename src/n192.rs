#![doc = include_str!("../docs/n192.md")]

use crate::dec::api::{decimal_core, decimal_type};

/// Size of the value in bytes.
pub const BYTES: usize = 24;

decimal_core!(3, 2);

decimal_type! {
    /// A signed decimal with 18 digits before the decimal point and 36 after
    /// it, held in 24 bytes.
    ///
    /// The default value is zero. A value is plain data: `Copy`, comparable,
    /// hashable and sortable. Comparison is by the stored value, so an exact
    /// 1 and a truncated `~1` are equal under `==`; their bytes, from
    /// [`to_be_bytes`](Numeric::to_be_bytes), differ.
    ///
    /// No operation allocates.
    Numeric, module = "n192", whole = 18, places = 36
}
