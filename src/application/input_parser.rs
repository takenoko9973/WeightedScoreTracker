use num_format::{Locale, ToFormattedString, parsing::ParseFormatted};

use super::AppError;

// =================================================================
// スコアの整数入力
// =================================================================

pub(super) fn parse_i64(input: &str, message: &str) -> Result<i64, AppError> {
    let input_error = || AppError::Input(message.to_string());

    if let Ok(value) = input.parse::<i64>() {
        return Ok(value);
    }

    if !input.contains(',') {
        return Err(input_error());
    }

    if !input
        .chars()
        .all(|character| character.is_ascii_digit() || character == ',')
    {
        return Err(input_error());
    }

    // num-format の i64 解析は 20 バイトの固定バッファを使うため、桁数を i64 の最大 19 桁に制限する。
    if input
        .chars()
        .filter(|character| character.is_ascii_digit())
        .count()
        > 19
    {
        return Err(input_error());
    }

    let value = input
        .parse_formatted::<_, i64>(&Locale::en)
        .map_err(|_| input_error())?;

    if value.to_formatted_string(&Locale::en) != input {
        return Err(input_error());
    }

    Ok(value)
}

// =================================================================
// 減衰率の数値入力
// =================================================================

pub(super) fn parse_f64(input: &str, message: &str) -> Result<f64, AppError> {
    input
        .parse::<f64>()
        .map_err(|_| AppError::Input(message.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_i64_accepts_plain_and_canonical_formatted_integers() {
        for (input, expected) in [
            ("1234567", 1_234_567),
            ("1,234,567", 1_234_567),
            ("123", 123),
            ("1,234", 1_234),
            ("12,345", 12_345),
            ("0", 0),
            ("-1234", -1_234),
            ("+1234", 1_234),
            ("001234", 1_234),
            ("9223372036854775807", i64::MAX),
            ("9,223,372,036,854,775,807", i64::MAX),
        ] {
            assert_eq!(
                parse_i64(input, "invalid integer").unwrap(),
                expected,
                "{input}"
            );
        }
    }

    #[test]
    fn parse_i64_rejects_noncanonical_formatted_or_invalid_integers() {
        for input in [
            "1,23",
            "12,34,567",
            "1,,234",
            ",123",
            "123,",
            "001,234",
            "0,123",
            "+1,234",
            "-1,234",
            "1.5",
            "1,234.5",
            "1 234",
            "１,２３４",
            "9223372036854775808",
            "9,223,372,036,854,775,808",
            "10,000,000,000,000,000,000",
            "100,000,000,000,000,000,000",
            "",
            "not-a-number",
        ] {
            assert!(
                matches!(
                    parse_i64(input, "invalid integer"),
                    Err(AppError::Input(message)) if message == "invalid integer"
                ),
                "{input}"
            );
        }
    }
}
