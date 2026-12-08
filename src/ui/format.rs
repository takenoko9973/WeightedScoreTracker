use num_format::{Locale, ToFormattedString};

pub trait CommaDisplay {
    /// カンマ区切りの文字列を返す。浮動小数点数は小数点以下 2 桁で表示する。
    fn to_comma(&self) -> String;

    /// 表示小数点以下桁を指定してカンマ区切り文字列を返す。
    /// 整数の場合は精度指定にかかわらず `to_comma` と同じ結果を返す。
    fn to_comma_fmt(&self, precision: usize) -> String;
}

// =================================================================
// 整数の桁区切り
// =================================================================

macro_rules! impl_comma_for_int {
    ($($t:ty),*) => {
        $(
            impl CommaDisplay for $t {
                fn to_comma(&self) -> String {
                    self.to_formatted_string(&Locale::en)
                }

                fn to_comma_fmt(&self, _precision: usize) -> String {
                    self.to_comma()
                }
            }
        )*
    };
}
impl_comma_for_int!(i8, i16, i32, i64, i128, isize);
impl_comma_for_int!(u8, u16, u32, u64, u128, usize);

// =================================================================
// 浮動小数点数の丸めと桁区切り
// =================================================================

impl CommaDisplay for f64 {
    fn to_comma(&self) -> String {
        self.to_comma_fmt(2)
    }

    fn to_comma_fmt(&self, precision: usize) -> String {
        let s = format!("{:.1$}", self, precision);
        format_float_string(&s)
    }
}

impl CommaDisplay for f32 {
    fn to_comma(&self) -> String {
        self.to_comma_fmt(2)
    }

    fn to_comma_fmt(&self, precision: usize) -> String {
        let s = format!("{:.1$}", self, precision);
        format_float_string(&s)
    }
}

fn format_float_string(s: &str) -> String {
    let (int_part, dec_part) = s.split_once('.').unwrap_or((s, ""));
    let formatted_int = if int_part == "-0" {
        // 整数に変換すると消える負号を残す。
        int_part.to_owned()
    } else {
        let Ok(value) = int_part.parse::<i128>() else {
            return s.to_owned();
        };
        value.to_formatted_string(&Locale::en)
    };

    if dec_part.is_empty() {
        formatted_int
    } else {
        format!("{formatted_int}.{dec_part}")
    }
}

#[cfg(test)]
mod tests {
    use super::CommaDisplay;

    #[test]
    fn integer_formats_with_commas() {
        assert_eq!(1234567_i64.to_comma(), "1,234,567");
        assert_eq!((-987654_i64).to_comma(), "-987,654");
    }

    #[test]
    fn float_formats_with_specified_precision() {
        assert_eq!(12345.6789_f64.to_comma_fmt(2), "12,345.68");
        assert_eq!((-1234.5_f64).to_comma_fmt(3), "-1,234.500");
    }

    #[test]
    fn float_formatting_preserves_negative_sign_when_integer_part_is_zero() {
        assert_eq!((-0.5_f64).to_comma_fmt(2), "-0.50");
        assert_eq!((-0.5_f32).to_comma(), "-0.50");
        assert_eq!((-0.4_f64).to_comma_fmt(0), "-0");
    }

    #[test]
    fn float_default_precision_is_two_digits() {
        assert_eq!(12.3_f64.to_comma(), "12.30");
        assert_eq!(12.3_f32.to_comma(), "12.30");
    }

    #[test]
    fn float_formats_with_commas_when_i64_max_rounds_up() {
        assert_eq!((i64::MAX as f64).to_comma(), "9,223,372,036,854,775,808.00");
    }

    #[test]
    fn nan_is_returned_as_is() {
        assert_eq!(f64::NAN.to_comma_fmt(2), "NaN");
    }
}
