use chrono::Utc;
use uuid::Uuid;

/// Generates a time-ordered globally unique UUIDv7 string.
pub fn new_id() -> String {
    Uuid::now_v7().to_string()
}

/// Returns current UTC timestamp formatted as RFC3339 with millisecond precision.
pub fn utc_now_iso() -> String {
    Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}
