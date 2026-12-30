//! Python-compatible number formatting (`:,`, `:+.1f`, `:g`, `round`, `repr(float)`).

fn group_digits(digits: &str) -> String {
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    let len = digits.len();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (len - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// Python `f"{value:,}"` for an integer.
pub fn comma(value: i64) -> String {
    let sign = if value < 0 { "-" } else { "" };
    let digits = value.unsigned_abs().to_string();
    format!("{}{}", sign, group_digits(&digits))
}

/// Python `render_common.signed`: `+3`, `-1` or `0` with thousands separators.
pub fn signed(value: i64) -> String {
    if value > 0 {
        format!("+{}", comma(value))
    } else if value < 0 {
        format!("-{}", comma(value.unsigned_abs() as i64))
    } else {
        "0".to_string()
    }
}

/// Python `f"{value:+.1f}%"` with the `abs(value) < 0.05` zero snap.
pub fn pct(value: f64) -> String {
    if value.abs() < 0.05 {
        return "0.0%".to_string();
    }
    format!("{:+.1}%", value)
}

/// Python `f"{value:g}"` (default precision 6).
pub fn fmt_g(value: f64) -> String {
    if value.is_nan() {
        return "nan".to_string();
    }
    if value.is_infinite() {
        return if value > 0.0 {
            "inf".to_string()
        } else {
            "-inf".to_string()
        };
    }
    if value == 0.0 {
        return if value.is_sign_negative() {
            "-0".to_string()
        } else {
            "0".to_string()
        };
    }
    let sci = format!("{:.5e}", value);
    let (mant, exp_text) = sci.split_once('e').unwrap_or((sci.as_str(), "0"));
    let exp: i32 = exp_text.parse().unwrap_or(0);
    let (sign, mant) = match mant.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", mant),
    };
    let digits: String = mant.chars().filter(|c| c.is_ascii_digit()).collect();
    if !(-4..6).contains(&exp) {
        let mut trimmed = mant.to_string();
        if trimmed.contains('.') {
            while trimmed.ends_with('0') {
                trimmed.pop();
            }
            if trimmed.ends_with('.') {
                trimmed.pop();
            }
        }
        let exp_sign = if exp < 0 { '-' } else { '+' };
        format!("{}{}e{}{:02}", sign, trimmed, exp_sign, exp.abs())
    } else {
        let point = 1 + exp;
        let mut out = if point <= 0 {
            format!("0.{}{}", "0".repeat((-point) as usize), digits)
        } else if (point as usize) >= digits.len() {
            format!("{}{}", digits, "0".repeat(point as usize - digits.len()))
        } else {
            format!(
                "{}.{}",
                &digits[..point as usize],
                &digits[point as usize..]
            )
        };
        if out.contains('.') {
            while out.ends_with('0') {
                out.pop();
            }
            if out.ends_with('.') {
                out.pop();
            }
        }
        format!("{}{}", sign, out)
    }
}

/// Python `round(value, ndigits)` for a small non-negative `ndigits`: the binary
/// value is rounded to the nearest decimal (ties to even) and parsed back.
pub fn round_ndigits(value: f64, ndigits: usize) -> f64 {
    if !value.is_finite() {
        return value;
    }
    let text = format!("{:.*}", ndigits, value);
    text.parse::<f64>().unwrap_or(value)
}

/// Python `repr(float)` / `json.dumps` float formatting.
pub fn py_float_repr(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_string();
    }
    if value.is_infinite() {
        return if value > 0.0 {
            "Infinity".to_string()
        } else {
            "-Infinity".to_string()
        };
    }
    let abs = value.abs();
    if abs != 0.0 && (abs < 1e-4 || abs >= 1e16) {
        let sci = format!("{:e}", value);
        if let Some((mant, exp)) = sci.split_once('e') {
            let exp_num: i32 = exp.parse().unwrap_or(0);
            let sign = if exp_num < 0 { '-' } else { '+' };
            return format!("{}e{}{:02}", mant, sign, exp_num.abs());
        }
        return sci;
    }
    let text = format!("{}", value);
    if text.contains('.') || text.contains('e') || text.contains('E') {
        text
    } else {
        format!("{}.0", text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_and_comma() {
        assert_eq!(signed(3), "+3");
        assert_eq!(signed(-12), "-12");
        assert_eq!(signed(0), "0");
        assert_eq!(signed(1234), "+1,234");
        assert_eq!(comma(-1234567), "-1,234,567");
        assert_eq!(comma(0), "0");
    }

    #[test]
    fn pct_formatting() {
        assert_eq!(pct(21.69), "+21.7%");
        assert_eq!(pct(-5.0), "-5.0%");
        assert_eq!(pct(0.01), "0.0%");
        assert_eq!(pct(-0.04), "0.0%");
        assert_eq!(pct(41.64), "+41.6%");
    }

    #[test]
    fn g_formatting() {
        assert_eq!(fmt_g(10.0), "10");
        assert_eq!(fmt_g(12.5), "12.5");
        assert_eq!(fmt_g(500.0), "500");
        assert_eq!(fmt_g(0.00001), "1e-05");
        assert_eq!(fmt_g(1234567.0), "1.23457e+06");
    }

    #[test]
    fn float_repr_matches_python() {
        assert_eq!(py_float_repr(0.0), "0.0");
        assert_eq!(py_float_repr(41.64), "41.64");
        assert_eq!(py_float_repr(-50.0), "-50.0");
        assert_eq!(py_float_repr(100.0), "100.0");
        assert_eq!(py_float_repr(1e-5), "1e-05");
        assert_eq!(py_float_repr(1e16), "1e+16");
    }

    #[test]
    fn rounding() {
        assert_eq!(round_ndigits(41.635, 2), 41.63);
        assert_eq!(round_ndigits(41.636, 2), 41.64);
        assert_eq!(round_ndigits(0.0, 2), 0.0);
        assert_eq!(round_ndigits(-50.0, 2), -50.0);
    }
}
