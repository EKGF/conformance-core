//! `conformance compare`: the numbers of results, after `conformance ask`.

use {
    super::{arguments::JudgeArguments, error::CommandError},
    crate::runner::{Compared, RunOutcome, Told},
    std::{io::BufRead as _, process::ExitCode},
};

impl JudgeArguments {
    /// Reads results until stdin ends, and shows the numbers that are wrong.
    /// Results of only some checks are no failure.
    pub(super) async fn compare(self) -> Result<ExitCode, CommandError> {
        let selection = self.open().await?;
        let told = tokio::task::spawn_blocking(|| {
            let lines = std::io::stdin().lock().lines();
            lines
                .map(|line| Ok(serde_json::from_str(&line?)?))
                .collect::<Result<Vec<Told>, CommandError>>()
        });
        let compared = selection
            .compare(told.await??)
            .map_err(CommandError::NotSelected)?;
        print!("{compared}");
        Ok(match compared {
            Compared::Numbers(wrong) if !wrong.is_empty() => {
                ExitCode::from(RunOutcome::FAILED)
            },
            Compared::Numbers(_) | Compared::Part { .. } => ExitCode::SUCCESS,
        })
    }
}
