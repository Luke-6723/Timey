//! Money held as whole cents (or pence), and turning it into text and back.

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AmountError {
    #[error("Enter an amount")]
    Empty,
    #[error("Enter an amount like 40 or 40.50")]
    NotANumber,
    #[error("Use at most two decimal places")]
    TooManyDecimals,
    #[error("That amount is too large")]
    TooLarge,
}

/// Parses text such as "40", "40.5" or "1,234.50" into cents. Negative amounts are rejected.
pub fn parse_amount(text: &str) -> Result<i64, AmountError> {
    let cleaned: String = text
        .trim()
        .chars()
        .filter(|character| *character != ',' && *character != ' ')
        .collect();
    if cleaned.is_empty() {
        return Err(AmountError::Empty);
    }

    let (whole, fraction) = cleaned.split_once('.').unwrap_or((cleaned.as_str(), ""));
    let has_digits = !whole.is_empty() || !fraction.is_empty();
    if !has_digits || !is_digits(whole) || !is_digits(fraction) {
        return Err(AmountError::NotANumber);
    }

    if fraction.len() > 2 {
        return Err(AmountError::TooManyDecimals);
    }

    let whole_value = parse_digits(whole)?;
    let fraction_cents = parse_digits(&format!("{fraction:0<2}"))?;

    whole_value
        .checked_mul(100)
        .and_then(|cents| cents.checked_add(fraction_cents))
        .ok_or(AmountError::TooLarge)
}

/// The amount with its currency in front: "$1,234.50", or "CHF 12.00" for a currency code.
pub fn format_money(cents: i64, currency: &str) -> String {
    format!(
        "{currency}{}{}",
        currency_gap(currency),
        format_grouped_amount(cents)
    )
}

/// Two decimal places and no separators, for CSV: "1234.50".
pub fn format_plain_amount(cents: i64) -> String {
    let cents = cents.max(0);

    format!("{}.{:02}", cents / 100, cents % 100)
}

/// How an amount is shown back in a text field: "40" for whole amounts, "40.50" otherwise.
pub fn format_amount_for_editing(cents: i64) -> String {
    let cents = cents.max(0);
    if cents % 100 == 0 {
        return (cents / 100).to_string();
    }

    format_plain_amount(cents)
}

fn format_grouped_amount(cents: i64) -> String {
    let cents = cents.max(0);

    format!("{}.{:02}", group_thousands(cents / 100), cents % 100)
}

fn group_thousands(value: i64) -> String {
    let digits = value.to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);

    for (index, digit) in digits.chars().enumerate() {
        let digits_left = digits.len() - index;
        if index > 0 && digits_left.is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }

    grouped
}

/// Letter codes such as "CHF" need a space before the number; symbols such as "$" do not.
fn currency_gap(currency: &str) -> &'static str {
    let is_letter_code =
        currency.chars().count() > 1 && currency.chars().all(|character| character.is_alphabetic());
    if is_letter_code {
        return " ";
    }

    ""
}

fn is_digits(text: &str) -> bool {
    text.chars().all(|character| character.is_ascii_digit())
}

fn parse_digits(digits: &str) -> Result<i64, AmountError> {
    if digits.is_empty() {
        return Ok(0);
    }

    // Only digits reach here, so the one way to fail is a number too big for i64.
    digits.parse().map_err(|_| AmountError::TooLarge)
}
