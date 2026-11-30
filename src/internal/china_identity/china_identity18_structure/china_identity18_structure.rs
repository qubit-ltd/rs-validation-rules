// =============================================================================
//    Copyright (c) 2025 - 2026 Haixing Hu.
//
//    SPDX-License-Identifier: Apache-2.0
//
//    Licensed under the Apache License, Version 2.0.
// =============================================================================

use qubit_validator::Validator;
use time::Date;
use time::Month;

use super::super::china_identity_error::ChinaIdentityError;
use super::super::china_identity_facts::ChinaIdentityFacts;

/// Validates the structure of an 18-character mainland China identity number.
///
/// This rule checks the length, ASCII digits in the body, final checksum
/// character, calendar birth date, and checksum. It does not check whether the
/// region code is assigned, the number was issued, or the holder's identity.
///
/// # Examples
///
/// ```
/// use qubit_validation_rules::identity::ChinaIdentity18Structure;
///
/// let facts = ChinaIdentity18Structure::parse("11010519491231002X")
///     .expect("valid structural example");
/// assert_eq!(facts.birth_date().to_string(), "1949-12-31");
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ChinaIdentity18Structure;

impl ChinaIdentity18Structure {
    /// Parses `value` and returns its encoded birth date when the structure is
    /// valid.
    ///
    /// Returns [`ChinaIdentityError`] for a wrong length, non-ASCII or
    /// non-digit body character, invalid calendar date, invalid final
    /// character, or incorrect checksum. A successful result does not prove
    /// issuance or a valid region code.
    ///
    /// # Parameters
    /// - `value`: Candidate 18-byte identity number.
    ///
    /// # Returns
    /// Parsed facts containing the encoded birth date.
    ///
    /// # Errors
    /// Returns the first structural failure detected in the input.
    pub fn parse(value: &str) -> Result<ChinaIdentityFacts, ChinaIdentityError> {
        let b = value.as_bytes();
        if b.len() != 18 {
            return Err(ChinaIdentityError::InvalidLength);
        }
        for (i, digit) in b.iter().enumerate().take(17) {
            if !digit.is_ascii() {
                return Err(ChinaIdentityError::NonAsciiBodyDigit { position: i as u8 });
            }
            if !digit.is_ascii_digit() {
                return Err(ChinaIdentityError::InvalidBodyDigit { position: i as u8 });
            }
        }
        if !(b[17].is_ascii_digit() || matches!(b[17], b'X' | b'x')) {
            return Err(ChinaIdentityError::InvalidChecksumCharacter);
        }
        let year = parse_digits(&b[6..10]);
        let month = parse_digits(&b[10..12]);
        let day = parse_digits(&b[12..14]);
        let date = year
            .zip(month)
            .zip(day)
            .and_then(|((year, month), day)| {
                let month = Month::try_from(u8::try_from(month).ok()?).ok()?;
                let day = u8::try_from(day).ok()?;
                Date::from_calendar_date(i32::from(year), month, day).ok()
            })
            .ok_or(ChinaIdentityError::InvalidBirthDate)?;
        let sum = [7, 9, 10, 5, 8, 4, 2, 1, 6, 3, 7, 9, 10, 5, 8, 4, 2]
            .iter()
            .zip(&b[..17])
            .map(|(w, c)| (*w as u32) * u32::from(*c - b'0'))
            .sum::<u32>();
        let expected = b"10X98765432"[(sum % 11) as usize];
        let actual = b[17].to_ascii_uppercase();
        if actual != expected {
            return Err(ChinaIdentityError::InvalidChecksum);
        }
        Ok(ChinaIdentityFacts::from_birth_date(date))
    }
}

/// Parses an ASCII digit slice as an unsigned integer.
///
/// # Parameters
///
/// * `bytes` - ASCII digits to parse.
///
/// # Returns
///
/// The parsed value, or `None` for non-digits or overflow.
fn parse_digits(bytes: &[u8]) -> Option<u16> {
    bytes.iter().try_fold(0_u16, |value, byte| {
        value.checked_mul(10)?.checked_add(u16::from(byte.checked_sub(b'0')?))
    })
}

impl Validator<str, ()> for ChinaIdentity18Structure {
    /// Structural failure emitted for an invalid candidate.
    type Error = ChinaIdentityError;

    /// Accepts values that pass all identity-number structure checks.
    ///
    /// # Parameters
    /// - `value`: Candidate identity number.
    /// - `context`: Unused unit context.
    ///
    /// # Returns
    /// Returns `Ok(())` when the candidate passes every structural check.
    ///
    /// # Errors
    /// Returns the structural failure from [`Self::parse`].
    fn validate(&self, value: &str, _: &()) -> Result<(), Self::Error> {
        Self::parse(value).map(|_| ())
    }
}
