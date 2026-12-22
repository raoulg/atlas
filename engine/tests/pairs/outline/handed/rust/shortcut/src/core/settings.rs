//! How the shop is set.

use super::coins::CURRENCY;
use crate::door::SIGN;

#[allow(non_upper_case_globals)]
pub static settings: (u8, u8, &str, &str) = (9, 18, SIGN, CURRENCY);
