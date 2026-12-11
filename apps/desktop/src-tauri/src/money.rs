use crate::error::{AppError, AppResult};

/// PKR currency amount stored strictly as whole paisa (100 paisa = 1 PKR).
pub type Paisa = i64;

/// Converts whole rupees and paisa into total paisa safely.
pub fn pkr_to_paisa(rupees: i64, paisa: i64) -> AppResult<Paisa> {
    if !(0..100).contains(&paisa) {
        return Err(AppError::Validation(
            "Paisa component must be between 0 and 99".into(),
        ));
    }
    rupees
        .checked_mul(100)
        .and_then(|v| v.checked_add(paisa))
        .ok_or_else(|| AppError::Validation("PKR amount overflow".into()))
}

/// Applies an integer basis-points discount (e.g. 500 bps = 5.00%) using integer arithmetic.
pub fn apply_bps_discount(amount_paisa: Paisa, bps: i64) -> AppResult<Paisa> {
    if !(0..=10_000).contains(&bps) {
        return Err(AppError::Validation(
            "Discount basis points must be between 0 and 10000".into(),
        ));
    }
    let numerator = (amount_paisa as i128) * (bps as i128);
    // Round half-up using integer math (no floats)
    let discount = (numerator + 5_000) / 10_000;
    i64::try_from(discount).map_err(|_| AppError::Validation("Discount calculation overflow".into()))
}

/// Formats whole paisa as human-readable PKR string (e.g., 125050 -> "Rs. 1,250.50").
pub fn format_pkr(paisa: Paisa) -> String {
    let negative = paisa < 0;
    let abs = paisa.unsigned_abs();
    let rupees = abs / 100;
    let rem = abs % 100;
    let rupees_str = format_with_commas(rupees);
    if negative {
        format!("-Rs. {rupees_str}.{rem:02}")
    } else {
        format!("Rs. {rupees_str}.{rem:02}")
    }
}

fn format_with_commas(val: u64) -> String {
    let s = val.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (idx, ch) in s.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_and_formats_pkr_without_floats() {
        assert_eq!(pkr_to_paisa(1250, 50).unwrap(), 125_050);
        assert_eq!(format_pkr(125_050), "Rs. 1,250.50");
        assert_eq!(format_pkr(-500), "-Rs. 5.00");
        assert_eq!(apply_bps_discount(100_000, 1_500).unwrap(), 15_000);
    }
}
