//! Portable tests for the fail-closed Win32 process/thread wait contract.
use anyhow::{bail, Result};
use std::time::Duration;

pub fn finite_wait_millis(remaining: Duration) -> u32 {
    // INFINITE is 0xffff_ffff; never emit it, even for an excessive timeout.
    remaining.as_millis().min(u128::from(u32::MAX - 1)) as u32
}

pub fn require_signaled(status: u32, last_error: u32, operation: &str) -> Result<()> {
    match status {
        0 => Ok(()),                                                          // WAIT_OBJECT_0
        258 => bail!("{operation} timed out"),                                // WAIT_TIMEOUT
        u32::MAX => bail!("{operation} wait failed with error {last_error}"), // WAIT_FAILED
        other => bail!("{operation} returned unexpected wait status {other}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_signaled_wait_authorizes_progress() {
        assert!(require_signaled(0, 0, "injection").is_ok());
        for status in [258, u32::MAX, 128, 1] {
            assert!(require_signaled(status, 5, "injection").is_err());
        }
    }

    #[test]
    fn wait_failures_preserve_context() {
        assert!(require_signaled(u32::MAX, 5, "cleanup")
            .unwrap_err()
            .to_string()
            .contains("cleanup wait failed with error 5"));
        assert!(require_signaled(258, 0, "injection")
            .unwrap_err()
            .to_string()
            .contains("injection timed out"));
    }

    #[test]
    fn waits_are_finite_even_at_duration_limits() {
        assert_eq!(finite_wait_millis(Duration::ZERO), 0);
        assert_eq!(finite_wait_millis(Duration::from_secs(15)), 15_000);
        assert_eq!(finite_wait_millis(Duration::MAX), u32::MAX - 1);
    }
}
