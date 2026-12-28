//! The results of a run.

use {
    super::{
        RunnerError,
        record::Record,
        selection::Selection,
        summary::Summary,
    },
    crate::{
        earl::EarlReport,
        index::SuiteId,
        product::ProductIdentity,
        profile::ProfileToken,
    },
    libtest_mimic::Conclusion,
    std::{path::Path, process::ExitCode},
};

/// The results of a run.
#[derive(Debug)]
pub struct RunOutcome {
    identity:   Option<ProductIdentity>,
    results:    Vec<SelectionResult>,
    conclusion: Conclusion,
}

/// The results of one selection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectionResult {
    /// The suite.
    pub suite:     SuiteId,
    /// The profile.
    pub profile:   ProfileToken,
    /// The semantics, if the selection is for one.
    pub semantics: Option<ProfileToken>,
    /// The number of checks in the selection. Not all of them need to have
    /// run.
    pub selected:  usize,
    /// The results, sorted by check.
    pub records:   Vec<Record>,
}

impl SelectionResult {
    pub(super) fn new(
        selection: &Selection,
        selected: usize,
        records: Vec<Record>,
    ) -> Self {
        Self {
            suite: selection.suite.index().suite.id.clone(),
            profile: selection.profile.clone(),
            semantics: selection.semantics.clone(),
            selected,
            records,
        }
    }

    /// Whether every check of the selection ran.
    #[must_use]
    pub const fn is_complete(&self) -> bool {
        self.records.len() == self.selected
    }

    /// The results as an EARL report in Turtle. The same results always give
    /// the same text.
    #[must_use]
    pub fn to_earl(&self, product: &ProductIdentity) -> String {
        EarlReport::new(product, self).to_string()
    }

    /// The name of the file of the report: product, suite, profile and
    /// semantics.
    fn file_name(&self, product: &ProductIdentity) -> String {
        let safe = |c: char| {
            if c.is_ascii_alphanumeric() || "._-".contains(c) {
                c
            } else {
                '-'
            }
        };
        let product: String = product.name.chars().map(safe).collect();
        let semantics = self
            .semantics
            .iter()
            .map(|semantics| format!("-{semantics}"));
        let semantics: String = semantics.collect();
        // The first letters keep a name such as ".." from having a meaning.
        format!(
            "earl-{product}-{}-{}{semantics}.ttl",
            self.suite, self.profile
        )
    }
}

impl RunOutcome {
    pub(super) const fn new(
        identity: Option<ProductIdentity>,
        results: Vec<SelectionResult>,
        conclusion: Conclusion,
    ) -> Self {
        Self { identity, results, conclusion }
    }

    /// The product, if it said what it is.
    #[must_use]
    pub const fn identity(&self) -> Option<&ProductIdentity> {
        self.identity.as_ref()
    }

    /// The results of each selection.
    #[must_use]
    pub fn results(&self) -> &[SelectionResult] { &self.results }

    /// Whether a check made the run fail.
    #[must_use]
    pub const fn has_failed(&self) -> bool { self.conclusion.num_failed > 0 }

    /// The exit code for `main`.
    pub fn exit_code(&self) -> ExitCode { self.conclusion.exit_code() }

    /// The results per kind of check, as a table for people. Empty when fewer
    /// than two checks ran.
    #[must_use]
    pub fn summary(&self) -> String {
        if self
            .results
            .iter()
            .map(|result| result.records.len())
            .sum::<usize>() <
            2
        {
            return String::new();
        }
        self.results
            .iter()
            .map(|result| Summary::new(self.identity(), result).to_string())
            .collect()
    }

    pub(super) async fn write_reports(
        &self,
        folder: &Path,
    ) -> Result<(), RunnerError> {
        let complete =
            self.results.iter().filter(|result| result.is_complete());
        for result in complete {
            let product = self.identity().ok_or(RunnerError::NoIdentity)?;
            let path = folder.join(result.file_name(product));
            let written = async {
                tokio::fs::create_dir_all(folder).await?;
                tokio::fs::write(&path, result.to_earl(product)).await
            };
            written.await.map_err(|error| {
                RunnerError::Report { path: path.clone(), error }
            })?;
        }
        Ok(())
    }
}
