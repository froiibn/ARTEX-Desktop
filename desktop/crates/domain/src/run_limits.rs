//! One persisted deadline policy for every ordinary agent-run admission path.
use artex_core::{Error, Result, default_data};
use chrono::{DateTime, Duration, SecondsFormat, Utc};
use serde_json::{Value, json};

/// Zero disables the aggregate run deadline. Missing legacy configuration keeps
/// the schema default; transport/tool/task limits remain independently bounded.
/// Reject unrepresentable positive limits rather than panic or make them unlimited.
pub fn agent_run_deadline(agent: &Value, now: DateTime<Utc>) -> Result<Value> {
    let seconds = match agent["run_seconds"]
        .as_i64()
        .filter(|seconds| *seconds >= 0)
    {
        Some(seconds) => seconds,
        None => default_data("agents")?["run_seconds"]
            .as_i64()
            .expect("agent run limit default"),
    };
    if seconds == 0 {
        return Ok(Value::Null);
    }
    let deadline = Duration::try_seconds(seconds)
        .and_then(|duration| now.checked_add_signed(duration))
        .ok_or_else(|| {
            Error::new(
                "INVALID_PARAMS",
                "Agent run time exceeds the supported date range",
            )
        })?;
    Ok(json!(deadline.to_rfc3339_opts(SecondsFormat::Millis, true)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zero_positive_and_missing_limits_have_distinct_meanings() {
        let now = DateTime::parse_from_rfc3339("2026-01-01T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        assert_eq!(
            agent_run_deadline(&json!({"run_seconds":0}), now).unwrap(),
            Value::Null
        );
        assert_eq!(
            agent_run_deadline(&json!({"run_seconds":37}), now).unwrap(),
            json!("2026-01-01T00:00:37.000Z")
        );
        assert_eq!(
            agent_run_deadline(&json!({}), now).unwrap(),
            json!("2026-01-01T00:20:00.000Z")
        );
        assert_eq!(
            agent_run_deadline(&json!({"run_seconds":i64::MAX}), now)
                .unwrap_err()
                .code,
            "INVALID_PARAMS"
        );
    }
}
