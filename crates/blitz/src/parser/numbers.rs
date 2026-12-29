//! Working out a number that is written in a program.

use std::ops::Range;

use super::Parser;
use crate::kinds;

impl Parser<'_> {
    /// The number that these tokens are, with the sign before it, or `None` if
    /// they are anything else.
    pub(super) fn number_in(&self, tokens: Range<usize>) -> Option<i64> {
        let mut rest = tokens.filter(|&at| !self.ignored[at]).peekable();
        let is = |at: usize, text: &str| &self.text[self.tokens[at].range()] == text;
        let is_negative = rest.next_if(|&at| is(at, "-")).is_some();
        let first = rest.next()?;
        if rest.next().is_some() || self.tokens[first].kind() != kinds::INTEGER {
            return None;
        }
        let number = value(&self.text[self.tokens[first].range()])?;
        Some(if is_negative { -number } else { number })
    }

    /// Whether the compiler cannot read the number that comes next. AmiBlitz 3's `atoi` and
    /// `fetch_HexValue` show where it stops, and each limit was tried in both versions.
    ///
    /// AmiBlitz 3 has an option for the FPU, which allows more digits beside a point. Without
    /// `is_strict`, this is only what that refuses too.
    pub(super) fn is_too_big(&self, is_strict: bool) -> bool {
        let most = if is_strict || self.is_blitz_basic_2() {
            MOST_WITH_A_POINT
        } else {
            MOST_WITH_THE_FPU
        };
        let text = self.peek_text(0);
        match text.as_bytes().first() {
            Some(b'$') => text[1..].trim_start_matches('0').len() > 8,
            Some(b'%') => text[1..].trim_start_matches('0').len() > 32,
            Some(b'0'..=b'9' | b'.') => is_decimal_too_big(text, most),
            _ => false,
        }
    }
}

/// Whether the compiler cannot read a decimal number. A whole number a little over 32 bits
/// is accepted, and loses what does not fit.
fn is_decimal_too_big(text: &str, most: u32) -> bool {
    let (number, power) = text
        .split_once(['e', 'E'])
        .map_or((text, None), |(number, power)| (number, Some(power)));
    let has_point = power.is_some() || number.contains('.');
    let is_part_too_big = |digits: &str| {
        let mut value = 0_u32;
        for digit in digits.bytes() {
            if value >= 1 << 29 {
                return true;
            }
            value = value
                .wrapping_mul(10)
                .wrapping_add(u32::from(digit.wrapping_sub(b'0')));
        }
        has_point && value >= most
    };
    let power = power.map(|power| power.trim_start_matches(['+', '-']).parse());
    let is_power_too_big = |power: Result<u32, _>| power.map_or(true, |power| power > MOST_ZEROS);
    number.split('.').any(is_part_too_big) || power.is_some_and(is_power_too_big)
}

/// The digits on each side of a point must make a number under this.
const MOST_WITH_A_POINT: u32 = 0x0080_0000;
const MOST_WITH_THE_FPU: u32 = 0x7FFF_FFFF;

/// The highest number that can come after an `e`.
const MOST_ZEROS: u32 = 18;

/// What a whole number such as `42`, `$2A` or `%101010` is worth. It is `None` if that is far
/// more than Blitz can hold.
pub(super) fn value(text: &str) -> Option<i64> {
    let (digits, base) = match text.as_bytes().first()? {
        b'$' => (&text[1..], 16),
        b'%' => (&text[1..], 2),
        _ => (text, 10),
    };
    i64::from_str_radix(digits, base).ok()
}
