//! `stats.StatValueFormat`, and the three formats `Stat` makes: `plainFormat`, `timeFormat` and `distanceFormat`
//! (Java: `net.minecraft.stats.StatValueFormat` and `Stat`).

use super::stat::Translator;

/// How a stat's count reads on the statistics screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatValueFormat {
    /// `plainFormat`: the count with US thousands commas (`NumberFormat.getIntegerInstance(Locale.US)`): "12,345".
    Plain,
    /// `timeFormat`: ticks as years, days, hours, minutes or seconds, the largest unit of which there is more than
    /// half.
    Time,
    /// `distanceFormat`: centimetres as kilometres, metres or centimetres, the same way.
    Distance,
}

impl StatValueFormat {
    /// `format(value)`.
    pub fn format(self, value: i32, tr: &dyn Translator) -> String {
        match self {
            StatValueFormat::Plain => integer_format(value),
            StatValueFormat::Time => {
                let seconds = value as f64 / 20.0;
                let minutes = seconds / 60.0;
                let hours = minutes / 60.0;
                let days = hours / 24.0;
                let years = days / 365.0;
                if years > 0.5 {
                    tr.get_with("stat.unit.years", &[&decimal_format(years, tr)])
                } else if days > 0.5 {
                    tr.get_with("stat.unit.days", &[&decimal_format(days, tr)])
                } else if hours > 0.5 {
                    tr.get_with("stat.unit.hours", &[&decimal_format(hours, tr)])
                } else if minutes > 0.5 {
                    tr.get_with("stat.unit.minutes", &[&decimal_format(minutes, tr)])
                } else {
                    // `"" + seconds`: Double.toString, which always has a point.
                    tr.get_with("stat.unit.seconds", &[&pc_nbt::snbt::double_to_string(seconds)])
                }
            }
            StatValueFormat::Distance => {
                let meters = value as f64 / 100.0;
                let km = meters / 1000.0;
                if km > 0.5 {
                    tr.get_with("stat.unit.km", &[&decimal_format(km, tr)])
                } else if meters > 0.5 {
                    tr.get_with("stat.unit.m", &[&decimal_format(meters, tr)])
                } else {
                    tr.get_with("stat.unit.cm", &[&value.to_string()])
                }
            }
        }
    }
}

/// `NumberFormat.getIntegerInstance(Locale.US).format(value)`: the digits in threes, with commas.
pub fn integer_format(value: i32) -> String {
    let digits = value.unsigned_abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 1);
    if value < 0 {
        out.push('-');
    }
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// `new DecimalFormat("########0.00").format(value)`: two decimals, rounded half to even on the double's exact value,
/// without grouping. Rust's formatting rounds the same way.
pub fn decimal_format(value: f64, tr: &dyn Translator) -> String {
    let text = format!("{value:.2}");
    match tr.decimal_separator() {
        '.' => text,
        sep => text.replacen('.', &sep.to_string(), 1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integer_format_groups_by_threes() {
        assert_eq!(integer_format(0), "0");
        assert_eq!(integer_format(999), "999");
        assert_eq!(integer_format(1000), "1,000");
        assert_eq!(integer_format(-1234567), "-1,234,567");
        assert_eq!(integer_format(i32::MIN), "-2,147,483,648");
    }
}
