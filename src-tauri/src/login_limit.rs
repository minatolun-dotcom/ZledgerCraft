//! Limits repeated wrong passwords for the same user name.

use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Wrong passwords allowed before the name is locked for a few minutes.
pub const MAX_FAILS: u32 = 5;
/// Minutes a user name stays locked after too many wrong passwords.
pub const LOCK_MINUTES: u64 = 5;

fn lock_time() -> Duration {
    Duration::from_secs(LOCK_MINUTES * 60)
}

/// Counts wrong passwords per user name since the last success or lock end.
#[derive(Default)]
pub struct LoginLimiter {
    fails: HashMap<String, (u32, Instant)>,
}

impl LoginLimiter {
    fn key(name: &str) -> String {
        name.trim().to_ascii_lowercase()
    }

    /// Refuse a try while the name is locked.
    pub fn check(&mut self, name: &str, now: Instant) -> Result<(), String> {
        let key = Self::key(name);
        if let Some((count, last)) = self.fails.get(&key).copied() {
            let elapsed = now.saturating_duration_since(last);
            if elapsed >= lock_time() {
                self.fails.remove(&key);
            } else if count >= MAX_FAILS {
                let left = lock_time() - elapsed;
                let mins = ((left.as_secs() + 59) / 60).max(1);
                return Err(format!(
                    "Too many wrong passwords for this user name. Try again in {} minute{}.",
                    mins,
                    if mins == 1 { "" } else { "s" }
                ));
            }
        }
        Ok(())
    }

    /// Add one wrong password for a name.
    pub fn record_fail(&mut self, name: &str, now: Instant) {
        let key = Self::key(name);
        if key.is_empty() {
            return;
        }
        let old = self.fails.get(&key).copied();
        if let Some((_, last)) = old {
            if now.saturating_duration_since(last) >= lock_time() {
                self.fails.remove(&key);
            }
        }
        let entry = self.fails.entry(key).or_insert((0, now));
        entry.0 = entry.0.saturating_add(1);
        entry.1 = now;
    }

    /// Clear the count after a good sign in.
    pub fn record_ok(&mut self, name: &str) {
        self.fails.remove(&Self::key(name));
    }
}
