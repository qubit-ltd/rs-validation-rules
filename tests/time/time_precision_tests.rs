// =============================================================================
//    Copyright (c) 2025 - 2026 Haixing Hu.
//
//    SPDX-License-Identifier: Apache-2.0
//
//    Licensed under the Apache License, Version 2.0.
// =============================================================================

use qubit_validation_rules::registrations;
use qubit_validator::BindErrorKind;
use qubit_validator::BoundValidationContext;
use qubit_validator::InputType;
use qubit_validator::NamedValidationArgument;
use qubit_validator::ValidationArgument;
use qubit_validator::ValidationValue;
use qubit_validator::Validator;
use qubit_validator::ValidatorRegistry;
use qubit_validator::ViolationParam;
#[cfg(feature = "time")]
use time::Date;
#[cfg(feature = "time")]
use time::Month;
#[cfg(feature = "time")]
use time::UtcOffset;
#[cfg(feature = "time")]
use time::PrimitiveDateTime;
#[cfg(feature = "time")]
use time::Time;
#[cfg(feature = "time")]
use time::UtcDateTime;

fn create_test_registry() -> ValidatorRegistry {
    ValidatorRegistry::from_registrations(registrations()).expect("standard registrations are valid")
}

#[cfg(feature = "time")]
fn assert_precision_violation(input_type: InputType, value: ValidationValue<'_>, precision: &'static str) {
    let registry = create_test_registry();
    let args = [NamedValidationArgument::new(
        "precision",
        ValidationArgument::String(precision),
    )];
    let bound = registry
        .bind(qubit_validation_rules::ids::TIME_PRECISION, input_type, &args)
        .expect("precision rule binds");
    let outcome = bound
        .validate(value, &BoundValidationContext::new(&[]))
        .expect("time value validates");
    let qubit_validator::ValidationOutcome::Invalid(violations) = outcome else {
        panic!("expected a precision violation, got {outcome:?}");
    };
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].code().as_str(), "time.precision");
    assert_eq!(violations[0].params().len(), 1);
    assert_eq!(
        violations[0].params().get("precision"),
        Some(&ViolationParam::Token(precision))
    );
}

#[cfg(feature = "time")]
#[test]
fn test_time_precision_reports_configured_precision_for_each_registered_type() {
    use qubit_validation_rules::ids;
    use qubit_validation_rules::time::TemporalResolution;
    use qubit_validation_rules::time::TimePrecision;
    use qubit_validation_rules::time::TimePrecisionError;
    use time::Month;

    let date = Date::from_calendar_date(2026, Month::January, 1).unwrap();
    let precise = Time::from_hms_nano(12, 0, 0, 123_456_789).unwrap();
    let date_time = PrimitiveDateTime::new(date, precise);
    let utc = UtcDateTime::from(date_time.assume_utc());
    let registry = create_test_registry();
    let values = [
        (InputType::of::<Time>(), ValidationValue::Typed(&precise)),
        (InputType::of::<PrimitiveDateTime>(), ValidationValue::Typed(&date_time)),
        (InputType::of::<UtcDateTime>(), ValidationValue::Typed(&utc)),
    ];

    for (input_type, value) in values {
        for precision in ["second", "millisecond", "microsecond"] {
            assert_precision_violation(input_type, value, precision);
        }
        let args = [NamedValidationArgument::new(
            "precision",
            ValidationArgument::String("nanosecond"),
        )];
        let bound = registry
            .bind(ids::TIME_PRECISION, input_type, &args)
            .expect("nanosecond precision binds");
        assert_eq!(
            bound
                .validate(value, &BoundValidationContext::new(&[]))
                .expect("nanosecond precision validates"),
            qubit_validator::ValidationOutcome::Valid
        );
    }

    let rule = TimePrecision::new(TemporalResolution::Second);
    assert_eq!(rule.validate(&precise, &()), Err(TimePrecisionError::Precision));
    let args = [NamedValidationArgument::new(
        "precision",
        ValidationArgument::String("minute"),
    )];
    let error = registry
        .bind(ids::TIME_PRECISION, InputType::of::<Time>(), &args)
        .unwrap_err();
    assert_eq!(error.kind(), BindErrorKind::ParameterOutOfRange);
    assert_eq!(error.parameter(), Some("precision"));
}

#[cfg(feature = "time")]
#[test]
fn test_time_precision_checks_each_resolution_and_nanosecond_boundary() {
    use qubit_validation_rules::time::TemporalResolution;
    use qubit_validation_rules::time::TimePrecision;
    use qubit_validation_rules::time::TimePrecisionError;

    let date = Date::from_calendar_date(2026, Month::January, 1).unwrap();
    let cases = [
        (TemporalResolution::Second, 0, true),
        (TemporalResolution::Second, 1, false),
        (TemporalResolution::Millisecond, 1_000_000, true),
        (TemporalResolution::Millisecond, 1_000_001, false),
        (TemporalResolution::Microsecond, 1_000, true),
        (TemporalResolution::Microsecond, 1_001, false),
        (TemporalResolution::Nanosecond, 999_999_999, true),
    ];

    for (resolution, nanosecond, accepted) in cases {
        let time = Time::from_hms_nano(0, 0, 0, nanosecond).unwrap();
        let date_time = PrimitiveDateTime::new(date, time);
        let utc = UtcDateTime::from(date_time.assume_utc());
        let before_midnight = Time::from_hms_nano(23, 59, 59, nanosecond).unwrap();
        let prior_date = Date::from_calendar_date(2025, Month::December, 31).unwrap();
        let prior_day = PrimitiveDateTime::new(prior_date, before_midnight);
        let prior_utc = UtcDateTime::from(prior_day.assume_utc());
        let rule = TimePrecision::new(resolution);
        for result in [
            rule.validate(&time, &()),
            rule.validate(&date_time, &()),
            rule.validate(&utc, &()),
            rule.validate(&prior_day, &()),
            rule.validate(&prior_utc, &()),
        ] {
            assert_eq!(
                result,
                if accepted {
                    Ok(())
                } else {
                    Err(TimePrecisionError::Precision)
                }
            );
        }
    }
    assert!(Time::from_hms_nano(23, 59, 59, 1_000_000_000).is_err());
}

#[cfg(feature = "time")]
#[test]
fn test_time_precision_registers_all_time_types_and_preserves_utc_offset_instants() {
    use qubit_validation_rules::ids;
    use qubit_validation_rules::time::TemporalResolution;
    use qubit_validation_rules::time::TimePrecision;
    let date = Date::from_calendar_date(2026, Month::January, 1).unwrap();
    let local = Time::from_hms_nano(2, 0, 0, 123_456_789).unwrap();
    let utc_time = Time::from_hms_nano(0, 0, 0, 123_456_789).unwrap();
    let offset = PrimitiveDateTime::new(date, local)
        .assume_offset(UtcOffset::from_hms(2, 0, 0).unwrap());
    let utc = PrimitiveDateTime::new(date, utc_time).assume_utc();
    let offset_instant = UtcDateTime::from(offset);
    let utc_instant = UtcDateTime::from(utc);
    assert_eq!(offset_instant, utc_instant);

    let registry = create_test_registry();
    let args = [NamedValidationArgument::new(
        "precision",
        ValidationArgument::String("second"),
    )];
    for input in [
        InputType::of::<Time>(),
        InputType::of::<PrimitiveDateTime>(),
        InputType::of::<UtcDateTime>(),
    ] {
        assert!(registry.bind(ids::TIME_PRECISION, input, &args).is_ok());
    }

    let rule = TimePrecision::new(TemporalResolution::Second);
    assert_eq!(rule.validate(&offset_instant, &()), rule.validate(&utc_instant, &()));
    assert_precision_violation(
        InputType::of::<UtcDateTime>(),
        ValidationValue::Typed(&offset_instant),
        "second",
    );
}

#[cfg(feature = "time")]
#[test]
fn test_calendar_date_rejects_invalid_values_and_applies_gregorian_leap_rules() {
    assert!(Date::from_calendar_date(2023, Month::February, 29).is_err());
    assert!(Date::from_calendar_date(1900, Month::February, 29).is_err());
    assert!(Date::from_calendar_date(2000, Month::February, 29).is_ok());
    assert!(Date::from_calendar_date(2024, Month::February, 29).is_ok());
}
