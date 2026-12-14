//! Engineering-notation formatting for CLI output (e.g. `65.97 uH`).

/// Format a value with an SI prefix chosen so the mantissa is in [1, 1000).
/// Uses ASCII `u` for micro so output is safe in any terminal/log.
pub fn eng(value: f64, unit: &str) -> String {
    if value == 0.0 {
        return format!("0 {unit}");
    }
    let prefixes = [
        (-12, "p"),
        (-9, "n"),
        (-6, "u"),
        (-3, "m"),
        (0, ""),
        (3, "k"),
        (6, "M"),
        (9, "G"),
    ];
    let exp = (value.abs().log10() / 3.0).floor() as i32 * 3;
    let exp = exp.clamp(-12, 9);
    let prefix = prefixes
        .iter()
        .find(|(e, _)| *e == exp)
        .map(|(_, p)| *p)
        .unwrap_or("");
    let mantissa = value / 10f64.powi(exp);
    format!("{mantissa:.2} {prefix}{unit}")
}

#[cfg(test)]
mod tests {
    use super::eng;

    #[test]
    fn formats_micro_and_kilo() {
        assert_eq!(eng(65.97e-6, "H"), "65.97 uH");
        assert_eq!(eng(100_000.0, "Hz"), "100.00 kHz");
        assert_eq!(eng(0.05, "V"), "50.00 mV");
        assert_eq!(eng(2.5, "ohm"), "2.50 ohm");
        assert_eq!(eng(0.0, "A"), "0 A");
    }
}
