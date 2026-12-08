// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The pairs of consumer and provider a verification run speaks about, and the test badge made
//! from the latest run of each consumer (ADR-222, ADR-223). Pure, no I/O.

use std::collections::BTreeMap;

use crate::{
    model::{ProviderName, ServiceName},
    store::{BadgePair, Finding, Status},
};

/// The pairs `(consumer, provider)` of a run, each with whether one of its checks failed.
/// Findings without both names, or with a text that cannot be a name, belong to no pair. The map
/// is ordered, so that every writer locks the rows in the same order.
pub(crate) fn pairs(findings: &[Finding]) -> BTreeMap<(&str, &str), bool> {
    let mut pairs = BTreeMap::new();
    for finding in findings {
        let (Some(consumer), Some(provider)) = (&finding.consumer, &finding.provider) else {
            continue;
        };
        if ServiceName::new(consumer.as_str()).is_err()
            || ProviderName::new(provider.as_str()).is_err()
        {
            continue;
        }
        *pairs
            .entry((consumer.as_str(), provider.as_str()))
            .or_insert(false) |= finding.status == Status::Fail;
    }
    pairs
}

/// One entry per consumer out of rows `(consumer, run, failed)`: a provider may be named by its
/// name and by its alias, and the later run wins.
pub(crate) fn latest_per_consumer(
    rows: impl IntoIterator<Item = (String, i64, bool)>,
) -> Vec<BadgePair> {
    let mut latest: BTreeMap<String, (i64, bool)> = BTreeMap::new();
    for (consumer, run, failed) in rows {
        let entry = latest.entry(consumer).or_insert((run, failed));
        if run > entry.0 {
            *entry = (run, failed);
        }
    }
    latest
        .into_iter()
        .map(|(consumer, (_, failed))| BadgePair { consumer, failed })
        .collect()
}

/// The state of the test badge of a service page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Badge {
    /// There is a consumer with a run, and none fails.
    AllPass,
    /// Some consumers fail.
    SomeFail,
    /// Every consumer fails.
    AllBroken,
    /// No consumer has a run left: never green without a run.
    NoResults,
}

impl Badge {
    /// The words of the badge.
    pub fn words(self) -> &'static str {
        match self {
            Self::AllPass => "All tests pass",
            Self::SomeFail => "Not all tests pass",
            Self::AllBroken => "All consumers broken",
            Self::NoResults => "No test results",
        }
    }

    /// The colour class and the icon of the badge.
    pub fn look(self) -> (&'static str, &'static str) {
        match self {
            Self::AllPass => ("ok", "check"),
            Self::SomeFail => ("warn", "warn"),
            Self::AllBroken => ("fail", "alert"),
            Self::NoResults => ("none", "history"),
        }
    }
}

/// The badge of the consumers of a service, one pair each; red wins over yellow.
pub fn badge(pairs: &[BadgePair]) -> Badge {
    let failing = pairs.iter().filter(|pair| pair.failed).count();
    if pairs.is_empty() {
        Badge::NoResults
    } else if failing == pairs.len() {
        Badge::AllBroken
    } else if failing > 0 {
        Badge::SomeFail
    } else {
        Badge::AllPass
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Check;

    fn pair(consumer: &str, failed: bool) -> BadgePair {
        BadgePair {
            consumer: consumer.into(),
            failed,
        }
    }

    // covers: REQ-182
    #[test]
    fn the_badge_has_four_states_and_red_wins() {
        assert_eq!(badge(&[]), Badge::NoResults);
        assert_eq!(badge(&[pair("a", false)]), Badge::AllPass);
        assert_eq!(badge(&[pair("a", false), pair("b", true)]), Badge::SomeFail);
        // One consumer, failing: both rules hold and red wins.
        assert_eq!(badge(&[pair("a", true)]), Badge::AllBroken);
        assert_eq!(badge(&[pair("a", true), pair("b", true)]), Badge::AllBroken);
    }

    // covers: REQ-182
    #[test]
    fn a_warning_is_no_failure_and_unnamed_findings_belong_to_no_pair() {
        let finding = |consumer: Option<&str>, status| Finding {
            check: Check::BrokenContract,
            status,
            consumer: consumer.map(str::to_owned),
            provider: Some("orders".into()),
            call: None,
            counterpart_version: None,
            message: "m".into(),
        };
        let findings = [
            finding(Some("shop"), Status::Pass),
            finding(Some("shop"), Status::Warn),
            finding(Some("billing"), Status::Pass),
            finding(Some("billing"), Status::Fail),
            finding(Some("not a name"), Status::Fail),
            finding(None, Status::Fail),
        ];
        let found: Vec<_> = pairs(&findings).into_iter().collect();
        assert_eq!(
            found,
            [(("billing", "orders"), true), (("shop", "orders"), false)]
        );
        let rows = [
            ("shop".to_owned(), 3, true),
            ("shop".to_owned(), 7, false),
            ("shop".to_owned(), 5, true),
        ];
        assert_eq!(latest_per_consumer(rows), [pair("shop", false)]);
    }
}
