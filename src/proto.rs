#![doc = include_str!("../docs/proto.md")]

mod decimals;
mod google;
mod integers;
mod messages;

pub use messages::{Decimal, I128, I256, N128, N192, N256, N384, N512, U128, U256};
