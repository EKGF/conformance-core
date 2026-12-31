//! The arguments of the command.

use {
    super::error::CommandError,
    crate::{
        index::CheckKind,
        known::KnownFailures,
        process::ProcessProduct,
        profile::ProfileToken,
        runner::{ExpectedResults, Runner, Selection},
        suite::Suite,
    },
    clap::{Args, Parser, Subcommand},
    std::{ffi::OsString, path::PathBuf, process::Command, time::Duration},
};

/// Tests how well a product follows a standard. The product runs as a process,
/// the worker.
#[derive(Debug, Parser)]
#[command(name = "conformance", version)]
pub(super) struct Arguments {
    #[command(subcommand)]
    pub(super) action: Action,
}

#[derive(Debug, Subcommand)]
pub(super) enum Action {
    /// Run the checks, and show a table of the results.
    Run(RunArguments),
    /// Show the checks, one JSON object on each line.
    List(SelectionArguments),
    /// Run the checks that are named on stdin, one on each line. Each gives one
    /// JSON object on stdout. Tools such as the pytest plug-in use this.
    Ask(AskArguments),
    /// Compare the numbers of results with the expected ones, after `ask`. It
    /// reads the lines that `ask` wrote from stdin.
    Compare(JudgeArguments),
}

/// Which checks.
#[derive(Debug, Args)]
pub(super) struct SelectionArguments {
    /// The folder of the suite.
    #[arg(long, value_name = "FOLDER")]
    suite:     PathBuf,
    /// Only checks for this profile, such as owl2-rl.
    #[arg(long)]
    profile:   ProfileToken,
    /// Only checks that hold for this semantics, such as
    /// owl2-rdf-based-semantics.
    #[arg(long, value_name = "PROFILE")]
    semantics: Option<ProfileToken>,
    /// Only checks of this kind, such as entails. Give it more than once for
    /// more kinds.
    #[arg(long = "kind", value_name = "KIND", value_parser = parse_kind)]
    kinds:     Vec<CheckKind>,
}

impl SelectionArguments {
    pub(super) async fn open(&self) -> Result<Selection, CommandError> {
        let suite = Suite::open_folder(&self.suite).await?;
        let mut selection = Selection::new(&suite, self.profile.clone())
            .kinds(self.kinds.iter().copied());
        if let Some(semantics) = &self.semantics {
            selection = selection.semantics(semantics.clone());
        }
        selection.validate()?;
        Ok(selection)
    }
}

fn parse_kind(name: &str) -> Result<CheckKind, String> {
    let found = CheckKind::ALL
        .into_iter()
        .find(|kind| kind.as_str() == name);
    found.ok_or_else(|| {
        let names = CheckKind::ALL.map(CheckKind::as_str);
        format!("the kinds are {}", names.join(", "))
    })
}

/// Which checks, and what is known about their results.
#[derive(Debug, Args)]
pub(super) struct JudgeArguments {
    #[command(flatten)]
    selection:        SelectionArguments,
    /// The file with the checks that the product is known to fail.
    #[arg(long, value_name = "FILE")]
    known_failures:   Option<PathBuf>,
    /// The file with the number of checks for each result. A check with
    /// another result fails.
    #[arg(long, value_name = "FILE")]
    expected_results: Option<PathBuf>,
}

impl JudgeArguments {
    pub(super) async fn open(&self) -> Result<Selection, CommandError> {
        let mut selection = self.selection.open().await?;
        if let Some(path) = &self.known_failures {
            selection =
                selection.known_failures(KnownFailures::open(path).await?);
        }
        if let Some(path) = &self.expected_results {
            selection =
                selection.expected_results(ExpectedResults::open(path).await?);
        }
        Ok(selection)
    }
}

/// How to run checks with a worker.
#[derive(Debug, Args)]
pub(super) struct AskArguments {
    #[command(flatten)]
    judge:       JudgeArguments,
    /// The time for one check, in seconds. The runner has as much time again
    /// to judge the facts
    #[arg(long, value_name = "SECONDS", default_value = "30", value_parser = parse_seconds)]
    time_limit:  Duration,
    /// The time that the worker has to start, in seconds.
    #[arg(long, value_name = "SECONDS", default_value = "30", value_parser = parse_seconds)]
    start_limit: Duration,
    /// The command that starts the worker, after `--`.
    #[arg(last = true, required = true, value_name = "WORKER")]
    worker:      Vec<OsString>,
}

impl AskArguments {
    pub(super) async fn runner(
        &self,
    ) -> Result<Runner<ProcessProduct>, CommandError> {
        let selection = self.judge.open().await?;
        let [program, arguments @ ..] = self.worker.as_slice() else {
            return Err(CommandError::NoWorker);
        };
        let mut command = Command::new(program);
        command.args(arguments);
        let product =
            ProcessProduct::new(command).start_limit(self.start_limit);
        // The runner gives up a little later than the product does itself, so
        // that the message has the last words of the worker.
        let start = self.start_limit.saturating_add(Duration::from_secs(10));
        Ok(Runner::new(product)
            .time_limit(self.time_limit)
            .start_limit(start)
            .select(selection))
    }
}

fn parse_seconds(text: &str) -> Result<Duration, String> {
    let seconds = text
        .parse()
        .map_err(|_| "this is not a number".to_owned())?;
    Duration::try_from_secs_f64(seconds)
        .ok()
        .filter(|limit| !limit.is_zero())
        .ok_or_else(|| "the time must be more than zero".to_owned())
}

/// How to run all checks.
#[derive(Debug, Args)]
pub(super) struct RunArguments {
    /// Only checks with this text in their name. No reports are written then.
    #[arg(long, value_name = "TEXT")]
    pub(super) filter:  Option<String>,
    /// Write a report in EARL into this folder.
    #[arg(long, value_name = "FOLDER")]
    pub(super) reports: Option<PathBuf>,
    #[command(flatten)]
    pub(super) checks:  AskArguments,
}
