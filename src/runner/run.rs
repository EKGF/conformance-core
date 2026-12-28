//! The runner.

use {
    super::{
        RunnerError,
        attempt::{Asker, Attempt},
        outcome::{RunOutcome, SelectionResult},
        record::{CheckResult, Record},
        selection::{Selected, Selection},
        settings::Settings,
    },
    crate::{
        judge::Answer,
        known::Verdict,
        product::{Judged, Product},
        rdf::ComparisonLimit,
    },
    libtest_mimic::{Arguments, Completion, Failed, Trial},
    std::{
        collections::HashSet,
        path::PathBuf,
        process::ExitCode,
        sync::{Arc, Mutex, PoisonError},
        time::Duration,
    },
    tokio::runtime::Handle,
};

/// The results of a selection while the checks run.
type Records = Arc<Mutex<Vec<Record>>>;

/// Runs selections of checks against a product.
///
/// ```no_run
/// use conformance_core::product::Product;
/// use conformance_core::runner::{Runner, Selection};
/// use conformance_core::suite::Suite;
/// use std::process::ExitCode;
///
/// // In `tests/conformance.rs`, with `harness = false` in `Cargo.toml`.
/// # async fn example(product: impl Product) -> Result<ExitCode, Box<dyn std::error::Error>> {
/// let suite = Suite::open_folder("suites/own").await?;
/// let selection = Selection::new(&suite, "owl2-rl".parse()?);
/// Ok(Runner::new(product).select(selection).main().await)
/// # }
/// ```
#[derive(Debug)]
pub struct Runner<P> {
    product:    P,
    selections: Vec<Selection>,
    settings:   Settings,
    reports:    Option<PathBuf>,
}

impl<P: Product> Runner<P> {
    /// A runner for a product, with 30 seconds for each check.
    pub fn new(product: P) -> Self {
        Self {
            product,
            selections: Vec::new(),
            settings: Settings::default(),
            reports: None,
        }
    }

    /// Adds checks to run.
    #[must_use]
    pub fn select(mut self, selection: Selection) -> Self {
        self.selections.push(selection);
        self
    }

    /// The time that the product has for one check.
    #[must_use]
    pub const fn time_limit(mut self, limit: Duration) -> Self {
        self.settings.time = limit;
        self
    }

    /// The time that the product has to get ready for a check. A minute by
    /// default.
    #[must_use]
    pub const fn start_limit(mut self, limit: Duration) -> Self {
        self.settings.start = limit;
        self
    }

    /// The most work for comparing facts.
    #[must_use]
    pub const fn comparison_limit(mut self, limit: ComparisonLimit) -> Self {
        self.settings.comparison = limit;
        self
    }

    /// Writes a report for each selection into this folder, but only when all
    /// of its checks ran. Tools that start one process per test never do that.
    #[must_use]
    pub fn reports(mut self, folder: impl Into<PathBuf>) -> Self {
        self.reports = Some(folder.into());
        self
    }

    /// Runs with the arguments of the process, prints the summary to stderr
    /// and gives the exit code. Return it from `main`.
    pub async fn main(self) -> ExitCode {
        let arguments = Arguments::from_args();
        match self.run(&arguments).await {
            Ok(outcome) => {
                eprint!("{}", outcome.summary());
                outcome.exit_code()
            },
            Err(error) => {
                eprintln!("error: {error}");
                ExitCode::FAILURE
            },
        }
    }

    /// Runs the checks that the arguments ask for, or only lists them.
    ///
    /// The runtime needs its timer and its input and output, as
    /// `#[tokio::main]` gives them.
    ///
    /// # Errors
    /// When the run can't start or a report can't be written.
    pub async fn run(
        self,
        arguments: &Arguments,
    ) -> Result<RunOutcome, RunnerError> {
        self.validate()?;
        let product = Arc::new(self.product);
        let asker = Arc::new(Asker {
            product:  Arc::clone(&product),
            runtime:  Handle::current(),
            settings: self.settings,
            turn:     Mutex::new(()),
        });
        let mut trials = Vec::new();
        let mut running = Vec::new();
        for selection in self.selections {
            let selection = Arc::new(selection);
            let records = Records::default();
            let selected = selection.selected();
            running.push((
                Arc::clone(&selection),
                Arc::clone(&records),
                selected.len(),
            ));
            trials.extend(selected.into_iter().map(|at| {
                Self::trial(
                    Arc::clone(&asker),
                    Arc::clone(&selection),
                    at,
                    Arc::clone(&records),
                )
            }));
        }
        let conclusion = Self::run_trials(arguments.clone(), trials).await?;
        if !arguments.list {
            product.finish().await;
        }
        let results =
            running.into_iter().map(|(selection, records, selected)| {
                let mut records = std::mem::take(
                    &mut *records
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner),
                );
                records.sort_by(|a, b| a.check.cmp(&b.check));
                SelectionResult::new(&selection, selected, records)
            });
        let outcome =
            RunOutcome::new(product.identity(), results.collect(), conclusion);
        if let Some(folder) = &self.reports &&
            !arguments.list
        {
            outcome.write_reports(folder).await?;
        }
        Ok(outcome)
    }

    fn validate(&self) -> Result<(), RunnerError> {
        if self.selections.is_empty() {
            return Err(RunnerError::NoSelection);
        }
        let mut names = HashSet::new();
        for selection in &self.selections {
            selection.validate()?;
            if !names.insert(selection.to_string()) {
                return Err(RunnerError::SelectionTwice(selection.to_string()));
            }
        }
        Ok(())
    }

    /// The tests block their thread, so they get one outside the runtime.
    async fn run_trials(
        arguments: Arguments,
        trials: Vec<Trial>,
    ) -> Result<libtest_mimic::Conclusion, RunnerError> {
        let (done, result) = tokio::sync::oneshot::channel();
        std::thread::Builder::new()
            .name("runner".to_owned())
            .spawn(move || done.send(libtest_mimic::run(&arguments, trials)))
            .map_err(|error| RunnerError::Thread(error.to_string()))?;
        result
            .await
            .map_err(|error| RunnerError::Thread(error.to_string()))
    }

    fn trial(
        asker: Arc<Asker<P>>,
        selection: Arc<Selection>,
        at: Selected,
        records: Records,
    ) -> Trial {
        let (_, check) = selection.get(at);
        let name = format!("{selection}::{}::{}", check.kind(), check.id);
        Trial::ignorable_test(name, move || {
            let record =
                Self::record(&selection, at, asker.ask(&selection, at));
            let (_, check) = selection.get(at);
            let verdict = match &record.result {
                CheckResult::Graded { grade, .. } => {
                    Verdict::of(*grade, selection.known.get(&check.id))
                },
                CheckResult::NotJudged(why) => {
                    Verdict::Bad(format!("the suite is damaged: {why}"))
                },
            };
            let verdict = match (verdict, &record.result) {
                (
                    Verdict::Noted(what),
                    CheckResult::Graded {
                        answer: Answer::Unsupported(why),
                        ..
                    },
                ) => Verdict::Noted(format!("{what}: {why}")),
                (verdict, _) => verdict,
            };
            let message = record.message();
            records
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(record);
            match verdict {
                Verdict::Good => Ok(Completion::Completed),
                Verdict::Noted(why) => Ok(Completion::ignored_with(why)),
                Verdict::Bad(why) => {
                    Err(Failed::from(format!("{why}\n{message}")))
                },
            }
        })
    }

    fn record(selection: &Selection, at: Selected, attempt: Attempt) -> Record {
        let (case, check) = selection.get(at);
        let result = match attempt.judged {
            Err(why) => CheckResult::NotJudged(why),
            Ok(Judged { answer, detail }) => {
                CheckResult::Graded {
                    grade: check.grade(&answer),
                    answer,
                    detail,
                }
            },
        };
        let index = selection.suite.index();
        let errata = check.errata.iter().filter_map(|id| index.erratum(id));
        Record {
            check: check.id.clone(),
            kind: check.kind(),
            case_name: case.name.clone(),
            case_iri: case.iri.clone(),
            result,
            versions: attempt.versions,
            known: selection
                .known
                .get(&check.id)
                .map(|known| known.reason.clone()),
            errata: errata.map(|erratum| erratum.reason.clone()).collect(),
        }
    }
}

impl Record {
    /// What a person needs to know about a check that failed.
    fn message(&self) -> String {
        let mut lines = Vec::new();
        if self.case_name.as_str() != self.check.case() {
            lines.push(format!("case: {}", self.case_name));
        }
        if let CheckResult::Graded { answer, detail, .. } = &self.result {
            if !matches!(answer, Answer::Unsupported(_)) {
                lines.push(format!("the check expects: {}", self.kind));
            }
            lines.push(format!("the answer was: {answer}"));
            lines.extend(detail.clone());
        }
        for version in &self.versions {
            lines.push(format!(
                "read from another version of the document: {version}"
            ));
        }
        lines.join("\n")
    }
}
