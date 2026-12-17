//! JavaScript 数值语义的最小实现。
//!
//! 本模块复刻遗留 TypeScript 中依赖 JavaScript 运行时的三件事：数值转字符串
//! （`String(n)` / 模板插值）、字符串到数值的一元加号转换（`+str`），以及
//! `Math.round` 与 `10 ** place` 的数值舍入。

/// 把 `f64` 转成与 JavaScript `String(n)` 一致的字符串。
///
/// `-0` 输出 `"0"`，非有限值输出 `"NaN"`、`"Infinity"`、`"-Infinity"`，
/// 其余输出能最短往返的十进制表示，并按 ECMAScript 规则选择定点或指数形式。
///
/// ```
/// assert_eq!(framing_core::jsnum::number_to_string(90.0), "90");
/// assert_eq!(framing_core::jsnum::number_to_string(1e21), "1e+21");
/// assert_eq!(framing_core::jsnum::number_to_string(-0.0), "0");
/// ```
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "ECMAScript 最短表示算法中的下标与计数已由前置范围判断约束"
)]
pub fn number_to_string(x: f64) -> String {
    if x.is_nan() {
        return "NaN".to_string();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity" } else { "-Infinity" }.to_string();
    }
    if x == 0.0 {
        return "0".to_string();
    }
    if x.fract() == 0.0 && x.abs() < 9_007_199_254_740_992.0 {
        let n = x as i64;
        return n.to_string();
    }
    let json = match serde_json::to_string(&x) {
        Ok(text) => text,
        Err(_) => return String::new(),
    };
    let (sign, json) = match json.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", json.as_str()),
    };
    let (mantissa, exponent) = match json.find(['e', 'E']) {
        Some(i) => {
            let parsed = json[i + 1..].parse::<i64>().unwrap_or(0);
            (&json[..i], parsed)
        }
        None => (json, 0),
    };
    let (int, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let all = format!("{int}{frac}");
    let lead = all.len() - all.trim_start_matches('0').len();
    let digits = all[lead..].trim_end_matches('0');
    let k = digits.len() as i64;
    let n = int.len() as i64 - lead as i64 + exponent;
    let mut out = String::with_capacity(digits.len() + 8);
    out.push_str(sign);
    if k <= n && n <= 21 {
        out.push_str(digits);
        out.extend(std::iter::repeat_n('0', (n - k) as usize));
    } else if 0 < n && n <= 21 {
        out.push_str(&digits[..n as usize]);
        out.push('.');
        out.push_str(&digits[n as usize..]);
    } else if -6 < n && n <= 0 {
        out.push_str("0.");
        out.extend(std::iter::repeat_n('0', (-n) as usize));
        out.push_str(digits);
    } else {
        let e = n - 1;
        out.push_str(&digits[..1]);
        if k > 1 {
            out.push('.');
            out.push_str(&digits[1..]);
        }
        out.push('e');
        out.push(if e < 0 { '-' } else { '+' });
        out.push_str(&e.abs().to_string());
    }
    out
}

/// 复刻 JavaScript `Math.round`。
///
/// 半数向正无穷方向舍入（`-2.5` 得 `-2`），`(-0.5, 0)` 的结果为 `-0`。
/// 非有限值与整数原样返回。
///
/// ```
/// assert_eq!(framing_core::jsnum::math_round(2.5), 3.0);
/// assert_eq!(framing_core::jsnum::math_round(-2.5), -2.0);
/// assert_eq!(framing_core::jsnum::math_round(-0.5).to_bits(), (-0.0f64).to_bits());
/// ```
pub fn math_round(x: f64) -> f64 {
    if !x.is_finite() || x == x.trunc() {
        return x;
    }
    let floor = x.floor();
    let r = if x - floor >= 0.5 { floor + 1.0 } else { floor };
    if r == 0.0 && x < 0.0 { -0.0 } else { r }
}

fn is_js_whitespace(c: char) -> bool {
    c.is_whitespace() || c == '\u{FEFF}'
}

/// 复刻 JavaScript 的一元加号 `+str`（即 `ToNumber` 对字符串的规则）。
///
/// 去掉首尾空白；空串得 `0`；支持 `0x`/`0o`/`0b` 前缀、十进制小数与指数，
/// 以及 `Infinity`/`+Infinity`/`-Infinity`；无法解析时返回 `None`（对应 `NaN`）。
///
/// ```
/// use framing_core::jsnum::unary_plus;
/// assert_eq!(unary_plus(" 42 "), Some(42.0));
/// assert_eq!(unary_plus("0x10"), Some(16.0));
/// assert_eq!(unary_plus(""), Some(0.0));
/// assert_eq!(unary_plus("abc"), None);
/// ```
pub fn unary_plus(text: &str) -> Option<f64> {
    let t = text.trim_matches(is_js_whitespace);
    if t.is_empty() {
        return Some(0.0);
    }
    for (prefix, radix) in [
        ("0x", 16u32),
        ("0X", 16),
        ("0o", 8),
        ("0O", 8),
        ("0b", 2),
        ("0B", 2),
    ] {
        if let Some(rest) = t.strip_prefix(prefix) {
            if rest.is_empty() {
                return None;
            }
            let mut value = 0.0f64;
            for c in rest.chars() {
                let digit = c.to_digit(radix)?;
                value = value * f64::from(radix) + f64::from(digit);
            }
            return Some(value);
        }
    }
    match t {
        "Infinity" | "+Infinity" => return Some(f64::INFINITY),
        "-Infinity" => return Some(f64::NEG_INFINITY),
        _ => {}
    }
    if !valid_decimal(t) {
        return None;
    }
    let cleaned = t.strip_prefix('+').unwrap_or(t);
    cleaned.parse::<f64>().ok()
}

fn valid_decimal(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut i = 0;
    if matches!(bytes.first(), Some(b'+' | b'-')) {
        i += 1;
    }
    let int_start = i;
    while matches!(bytes.get(i), Some(b'0'..=b'9')) {
        i += 1;
    }
    let mut digits = i - int_start;
    if bytes.get(i) == Some(&b'.') {
        i += 1;
        let frac_start = i;
        while matches!(bytes.get(i), Some(b'0'..=b'9')) {
            i += 1;
        }
        digits += i - frac_start;
    }
    if digits == 0 {
        return false;
    }
    if matches!(bytes.get(i), Some(b'e' | b'E')) {
        i += 1;
        if matches!(bytes.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        let exp_start = i;
        while matches!(bytes.get(i), Some(b'0'..=b'9')) {
            i += 1;
        }
        if i == exp_start {
            return false;
        }
    }
    i == bytes.len()
}

/// 复刻遗留 `roundDecimalPlaces(n, place)`：`Math.round(n * 10 ** place) / 10 ** place`。
///
/// `place` 为 `None` 时按 JavaScript 默认参数取 `0`。
///
/// ```
/// assert_eq!(framing_core::jsnum::round_decimal_places(1.2345, Some(2.0)), 1.23);
/// assert_eq!(framing_core::jsnum::round_decimal_places(3.0, Some(-1.0)), 0.0);
/// ```
pub fn round_decimal_places(n: f64, place: Option<f64>) -> f64 {
    let place = place.unwrap_or(0.0);
    let multiplier = 10f64.powf(place);
    math_round(n * multiplier) / multiplier
}
