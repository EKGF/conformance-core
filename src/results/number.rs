//! Numbers, each in one spelling.

/// The smallest and the largest value of an integer datatype. None when there
/// is no such limit.
fn limits(datatype: &str) -> Option<[Option<i128>; 2]> {
    let of = |least: i64, most: i64| [Some(least.into()), Some(most.into())];
    Some(match datatype {
        "integer" => [None, None],
        "nonPositiveInteger" => [None, Some(0)],
        "negativeInteger" => [None, Some(-1)],
        "nonNegativeInteger" => [Some(0), None],
        "positiveInteger" => [Some(1), None],
        "long" => of(i64::MIN, i64::MAX),
        "int" => of(i32::MIN.into(), i32::MAX.into()),
        "short" => of(i16::MIN.into(), i16::MAX.into()),
        "byte" => of(i8::MIN.into(), i8::MAX.into()),
        "unsignedLong" => [Some(0), Some(u64::MAX.into())],
        "unsignedInt" => of(0, u32::MAX.into()),
        "unsignedShort" => of(0, u16::MAX.into()),
        "unsignedByte" => of(0, u8::MAX.into()),
        _ => return None,
    })
}

/// None when it is no integer datatype, or no value of it.
pub(super) fn integer(datatype: &str, text: &str) -> Option<String> {
    let [least, most] = limits(datatype)?;
    let text = (!text.contains('.')).then(|| decimal(text)).flatten()?;
    // A number that is too long for this is beyond every limit on its side.
    let beyond = if text.starts_with('-') {
        i128::MIN
    } else {
        i128::MAX
    };
    let value = text.parse().unwrap_or(beyond);
    let good = least.is_none_or(|least| least <= value) &&
        most.is_none_or(|most| value <= most);
    good.then_some(text)
}

/// Digits without the ones that say nothing. The number of digits has no
/// limit.
pub(super) fn decimal(text: &str) -> Option<String> {
    let (sign, digits) = match text.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", text.strip_prefix('+').unwrap_or(text)),
    };
    let (whole, part) = digits.split_once('.').unwrap_or((digits, ""));
    let all_digits =
        |text: &str| text.bytes().all(|byte| byte.is_ascii_digit());
    if (whole.is_empty() && part.is_empty()) ||
        !all_digits(whole) ||
        !all_digits(part)
    {
        return None;
    }
    let whole = whole.trim_start_matches('0');
    let part = part.trim_end_matches('0');
    Some(match (whole, part) {
        ("", "") => "0".to_owned(),
        (whole, "") => format!("{sign}{whole}"),
        ("", part) => format!("{sign}0.{part}"),
        (whole, part) => format!("{sign}{whole}.{part}"),
    })
}

pub(super) fn double(text: &str) -> Option<String> {
    floating(text, |text| {
        Some(format!("{:e}", text.parse::<f64>().ok()?))
    })
}

pub(super) fn float(text: &str) -> Option<String> {
    floating(text, |text| {
        Some(format!("{:e}", text.parse::<f32>().ok()?))
    })
}

/// Rust rounds as XML Schema 1.1 says: a number that is too large becomes `INF`
/// or `-INF`, and one that is too small `0` or `-0`.
fn floating(
    text: &str,
    read: impl Fn(&str) -> Option<String>,
) -> Option<String> {
    match text {
        "INF" | "+INF" => Some("INF".to_owned()),
        "-INF" | "NaN" => Some(text.to_owned()),
        // Rust also reads words, which are no numbers in XML Schema.
        _ => {
            let good = text
                .bytes()
                .all(|byte| byte.is_ascii_digit() || b"+-.eE".contains(&byte));
            let number = good.then(|| read(text)).flatten()?;
            Some(number.replace("inf", "INF"))
        },
    }
}

/// A number of any datatype in one spelling, without an exponent. None when
/// the datatype is not the one of a number.
pub(super) fn plain(datatype: &str, text: &str) -> Option<String> {
    match datatype {
        "integer" | "decimal" => decimal(text),
        "double" => {
            let number = double(text)?;
            match number.parse::<f64>() {
                Ok(value) if value.is_finite() => decimal(&value.to_string()),
                _ => Some(number),
            }
        },
        _ => None,
    }
}
