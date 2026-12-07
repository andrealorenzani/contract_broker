// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Limits on repeated attempts: sign-ins of one account and from one address, and registrations
//! from one address.
//! The rule is pure; every store applies it to its stored [`Tally`] in one atomic step.

use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// How many attempts are allowed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Throttle {
    /// The attempts that count are those of the last `window`.
    pub window: Duration,
    /// Most attempts in a window.
    pub limit: usize,
    /// When set, the attempt that reaches the limit refuses all further ones for this long.
    pub lock: Option<Duration>,
}

/// Sign-ins of one account, or from one address: 5 failed in 10 minutes lock it for 15 minutes.
pub const SIGN_IN: Throttle = Throttle {
    window: Duration::from_secs(10 * 60),
    limit: 5,
    lock: Some(Duration::from_secs(15 * 60)),
};

/// Registrations from one client address: 10 per hour.
pub const REGISTRATION: Throttle = Throttle {
    window: Duration::from_secs(60 * 60),
    limit: 10,
    lock: None,
};

/// The stored attempts of one key. Times are microseconds since 1970 (UTC).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tally {
    /// Attempts that still count.
    #[serde(default)]
    pub hits: Vec<i64>,
    /// Everything is refused until then.
    #[serde(default)]
    pub locked_until: i64,
}

fn micros(span: Duration) -> i64 {
    i64::try_from(span.as_micros()).unwrap_or(i64::MAX)
}

impl Tally {
    /// Counts an attempt made `now`; false when it is refused. A refused attempt changes
    /// nothing, so it cannot extend a lock.
    pub fn attempt(&mut self, rule: &Throttle, now: DateTime<Utc>) -> bool {
        let now = now.timestamp_micros();
        if now < self.locked_until {
            return false;
        }
        let window = micros(rule.window);
        self.hits.retain(|hit| now.saturating_sub(*hit) < window);
        if self.hits.len() >= rule.limit {
            return false;
        }
        self.hits.push(now);
        if let Some(lock) = rule.lock
            && self.hits.len() == rule.limit
        {
            // The hits stay until the window passes (it is shorter than the lock), so that
            // [`Tally::forgive`] can take the last one back.
            self.locked_until = now.saturating_add(micros(lock));
        }
        true
    }

    /// Takes back the last counted attempt, which turned out not to be a failure, and the lock
    /// that it caused.
    pub fn forgive(&mut self, rule: &Throttle) {
        self.hits.pop();
        if self.hits.len() < rule.limit {
            self.locked_until = 0;
        }
    }

    /// When nothing stored here matters any more.
    pub fn expires(&self, rule: &Throttle) -> i64 {
        let counted = self
            .hits
            .iter()
            .max()
            .map_or(0, |hit| hit.saturating_add(micros(rule.window)));
        counted.max(self.locked_until)
    }

    /// Whether the record can be thrown away.
    pub fn expired(&self, now: DateTime<Utc>) -> bool {
        // The longest window of any rule bounds the life of a counted attempt.
        let longest = micros(REGISTRATION.window);
        let now = now.timestamp_micros();
        now >= self.locked_until
            && self
                .hits
                .iter()
                .all(|hit| now.saturating_sub(*hit) >= longest)
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeDelta;

    use super::*;

    // covers: REQ-084
    #[test]
    fn five_attempts_in_ten_minutes_lock_for_fifteen() {
        let start = Utc::now();
        let at = |minutes| start + TimeDelta::minutes(minutes);
        let mut tally = Tally::default();
        for minute in [0, 1, 2, 3, 4] {
            assert!(tally.attempt(&SIGN_IN, at(minute)), "{minute}");
        }
        for minute in [4, 10, 18] {
            assert!(!tally.attempt(&SIGN_IN, at(minute)), "{minute}");
        }
        assert!(!tally.expired(at(18)));
        // 15 minutes after the fifth attempt, which was at minute 4.
        assert!(tally.attempt(&SIGN_IN, at(19)));
        // Attempts older than the window do not count.
        let mut slow = Tally::default();
        for n in 0..20 {
            assert!(slow.attempt(&SIGN_IN, at(n * 3)), "{n}");
        }
        assert_eq!(slow.expires(&SIGN_IN), at(57 + 10).timestamp_micros());
    }

    // covers: REQ-155
    #[test]
    fn a_success_takes_back_its_own_attempt_and_no_other() {
        let now = Utc::now();
        let mut tally = Tally::default();
        for _ in 0..4 {
            assert!(tally.attempt(&SIGN_IN, now));
        }
        // Any number of successful sign-ins between the failures never locks.
        for _ in 0..20 {
            assert!(tally.attempt(&SIGN_IN, now));
            tally.forgive(&SIGN_IN);
        }
        // The fifth failure does, and a success does not reset what failed before it.
        assert!(tally.attempt(&SIGN_IN, now));
        assert!(!tally.attempt(&SIGN_IN, now));
    }

    // covers: REQ-094
    #[test]
    fn ten_registrations_per_hour() {
        let start = Utc::now();
        let mut tally = Tally::default();
        for _ in 0..10 {
            assert!(tally.attempt(&REGISTRATION, start));
        }
        assert!(!tally.attempt(&REGISTRATION, start + TimeDelta::minutes(59)));
        assert!(tally.attempt(&REGISTRATION, start + TimeDelta::minutes(60)));
        assert!(tally.expired(start + TimeDelta::hours(2)));
    }
}
