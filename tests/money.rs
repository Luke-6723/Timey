use timey::money::{
    AmountError, format_amount_for_editing, format_money, format_plain_amount, parse_amount,
};

#[test]
fn parse_amount_reads_whole_and_decimal_amounts() {
    assert_eq!(parse_amount("40"), Ok(4000));
    assert_eq!(parse_amount("40.5"), Ok(4050));
    assert_eq!(parse_amount(" 1,234.56 "), Ok(123_456));
    assert_eq!(parse_amount(".75"), Ok(75));
    assert_eq!(parse_amount("500."), Ok(50_000));
}

#[test]
fn parse_amount_rejects_bad_input() {
    assert_eq!(parse_amount(""), Err(AmountError::Empty));
    assert_eq!(parse_amount("   "), Err(AmountError::Empty));
    assert_eq!(parse_amount("-5"), Err(AmountError::NotANumber));
    assert_eq!(parse_amount("$40"), Err(AmountError::NotANumber));
    assert_eq!(parse_amount("."), Err(AmountError::NotANumber));
    assert_eq!(parse_amount("1.2.3"), Err(AmountError::NotANumber));
    assert_eq!(parse_amount("40.505"), Err(AmountError::TooManyDecimals));
    assert_eq!(
        parse_amount("99999999999999999999"),
        Err(AmountError::TooLarge)
    );
}

#[test]
fn format_money_groups_thousands_and_places_currency() {
    assert_eq!(format_money(50_000, "$"), "$500.00");
    assert_eq!(format_money(123_456_789, "£"), "£1,234,567.89");
    assert_eq!(format_money(5, "€"), "€0.05");
    assert_eq!(format_money(1_200, "CHF"), "CHF 12.00");
}

#[test]
fn plain_and_editing_formats_have_no_separators() {
    assert_eq!(format_plain_amount(123_456), "1234.56");
    assert_eq!(format_amount_for_editing(4_000), "40");
    assert_eq!(format_amount_for_editing(4_050), "40.50");
}
