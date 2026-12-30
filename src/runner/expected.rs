//! How many checks of a selection should have which result.

use {
    super::{outcome::SelectionResult, record::CheckResult},
    crate::{index::CheckKind, judge::Grade},
    std::{fmt, sync::Arc},
};

/// The only results that a selection should have, each with its number.
#[derive(Debug, Clone, Default)]
pub(super) struct ExpectedResults(Arc<[(CheckKind, Grade, usize)]>);

/// A kind of check has a result more often or less often than it should.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnexpectedNumber {
    /// The selection.
    pub selection: String,
    /// The kind of check.
    pub kind:      CheckKind,
    /// The result.
    pub grade:     Grade,
    /// How many checks should have it.
    pub expected:  usize,
    /// How many checks have it.
    pub found:     usize,
}

impl ExpectedResults {
    pub(super) fn new(
        results: impl IntoIterator<Item = (CheckKind, Grade, usize)>,
    ) -> Self {
        Self(results.into_iter().collect())
    }

    /// The number of checks for a kind and a result. The same one may be there
    /// more than once.
    fn number(&self, kind: CheckKind, grade: Grade) -> usize {
        let same = self.0.iter().filter(|(k, g, _)| (*k, *g) == (kind, grade));
        same.map(|(.., number)| number).sum()
    }

    /// Whether a check of this kind may have this result.
    pub(super) fn has(&self, kind: CheckKind, grade: Grade) -> bool {
        self.number(kind, grade) > 0
    }

    /// The numbers that are not as they should be. They only count when each
    /// check ran. The list of known failures already names its checks one by
    /// one, so these are not in the numbers.
    pub(super) fn compare(
        &self,
        selection: &str,
        result: &SelectionResult,
    ) -> Vec<UnexpectedNumber> {
        if !result.is_complete() {
            return Vec::new();
        }
        // In the order of the list, and then of the checks.
        let mut found: Vec<(CheckKind, Grade, usize)> = Vec::new();
        let listed = self.0.iter().map(|(kind, grade, _)| (*kind, *grade, 0));
        let records = result.records.iter().filter(|r| r.known.is_none());
        let graded = records.filter_map(|record| {
            match &record.result {
                CheckResult::Graded { grade, .. } => {
                    Some((record.kind, *grade, 1))
                },
                CheckResult::NotJudged(_) => None,
            }
        });
        for (kind, grade, more) in listed.chain(graded) {
            let place =
                found.iter_mut().find(|(k, g, _)| (*k, *g) == (kind, grade));
            match place {
                Some((.., number)) => *number += more,
                None => found.push((kind, grade, more)),
            }
        }
        let numbers = found.into_iter().map(|(kind, grade, found)| {
            UnexpectedNumber {
                selection: selection.to_owned(),
                kind,
                grade,
                expected: self.number(kind, grade),
                found,
            }
        });
        numbers
            .filter(|number| number.expected != number.found)
            .collect()
    }
}

impl fmt::Display for UnexpectedNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}: {} checks of the kind {} have the result \"{}\", and not {}",
            self.selection, self.found, self.kind, self.grade, self.expected
        )
    }
}
