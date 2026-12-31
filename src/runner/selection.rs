//! Which checks to run.

use {
    super::{RunnerError, expected::Numbers},
    crate::{
        index::{Case, Check, CheckKind},
        judge::Grade,
        known::KnownFailures,
        profile::ProfileToken,
        suite::Suite,
    },
    std::fmt,
};

/// The checks of a suite for one profile. Each selection gets its own summary
/// and report.
#[derive(Debug, Clone)]
pub struct Selection {
    pub(super) suite:     Suite,
    pub(super) profile:   ProfileToken,
    pub(super) semantics: Option<ProfileToken>,
    kinds:                Vec<CheckKind>,
    pub(super) known:     KnownFailures,
    pub(super) expected:  Option<Numbers>,
}

/// A selected check, by its place in the index.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Selected {
    case:  usize,
    check: usize,
}

impl Selection {
    /// All checks of a suite for a profile.
    #[must_use]
    pub fn new(suite: &Suite, profile: ProfileToken) -> Self {
        Self {
            suite: suite.clone(),
            profile,
            semantics: None,
            kinds: Vec::new(),
            known: KnownFailures::default(),
            expected: None,
        }
    }

    /// Only the checks that hold for this semantics. Checks for which
    /// meaning plays no part stay selected.
    #[must_use]
    pub fn semantics(mut self, semantics: ProfileToken) -> Self {
        self.semantics = Some(semantics);
        self
    }

    /// Only checks of these kinds.
    #[must_use]
    pub fn kinds(mut self, kinds: impl IntoIterator<Item = CheckKind>) -> Self {
        self.kinds = kinds.into_iter().collect();
        self
    }

    /// The failures that the product is known to have in this selection.
    #[must_use]
    pub fn known_failures(mut self, known: KnownFailures) -> Self {
        self.known = known;
        self
    }

    /// The only results that the checks should have: for each kind of check and
    /// result, the number of checks.
    ///
    /// Without this, "not supported" and any answer to a check with an erratum
    /// don't make the run fail. With it, a check fails when its result is not
    /// here. The run also fails when all checks ran and a number is another
    /// one, so nobody misses that checks came or went. [Known failures] have a
    /// list of their own and don't count here. [`ExpectedResults`] reads the
    /// numbers from a file.
    ///
    /// [Known failures]: Self::known_failures
    /// [`ExpectedResults`]: super::ExpectedResults
    #[must_use]
    pub fn expected_results(
        mut self,
        results: impl IntoIterator<Item = (CheckKind, Grade, usize)>,
    ) -> Self {
        self.expected = Some(Numbers::new(results));
        self
    }

    fn takes(&self, check: &Check) -> bool {
        check.profiles.contains(&self.profile) &&
            self.semantics.as_ref().is_none_or(|semantics| {
                check.semantics.is_empty() ||
                    check.semantics.contains(semantics)
            }) &&
            (self.kinds.is_empty() || self.kinds.contains(&check.kind()))
    }

    /// Whether a check of this kind may have this result.
    pub(super) fn may_have(&self, kind: CheckKind, grade: Grade) -> bool {
        self.expected
            .as_ref()
            .is_none_or(|expected| expected.has(kind, grade))
    }

    pub(crate) fn selected(&self) -> Vec<Selected> {
        let cases = self.suite.index().cases.iter().enumerate();
        cases
            .flat_map(|(at, case)| {
                let checks = case.checks.iter().enumerate();
                checks
                    .filter(|(_, check)| self.takes(check))
                    .map(move |(check, _)| Selected { case: at, check })
            })
            .collect()
    }

    pub(crate) fn get(&self, at: Selected) -> (&Case, &Check) {
        let case = &self.suite.index().cases[at.case];
        (case, &case.checks[at.check])
    }

    /// Every known failure must be about a check that runs and that can fail.
    pub(crate) fn validate(&self) -> Result<(), RunnerError> {
        if self.selected().is_empty() {
            return Err(RunnerError::EmptySelection(self.to_string()));
        }
        let index = self.suite.index();
        for known in self.known.iter() {
            let check = index
                .cases
                .iter()
                .filter(|case| case.id.as_str() == known.check.case())
                .flat_map(|case| &case.checks)
                .find(|check| check.id == known.check);
            let id = known.check.clone();
            match check {
                None => return Err(RunnerError::UnknownCheck(id)),
                Some(check) if !self.takes(check) => {
                    return Err(RunnerError::NotSelected {
                        check:     id,
                        selection: self.to_string(),
                    });
                },
                Some(check) if !check.errata.is_empty() => {
                    return Err(RunnerError::KnownErratum(id));
                },
                Some(_) => {},
            }
        }
        Ok(())
    }
}

/// The start of the names of the tests: suite, profile and semantics.
impl fmt::Display for Selection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}::{}",
            self.suite.index().suite.id,
            self.profile
        )?;
        self.semantics
            .as_ref()
            .map_or(Ok(()), |semantics| write!(f, "::{semantics}"))
    }
}
