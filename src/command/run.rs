//! `conformance run`.

use {
    super::{arguments::RunArguments, error::CommandError},
    std::process::ExitCode,
};

impl RunArguments {
    /// Runs the checks, shows each one and the table, and writes the report.
    pub(super) async fn run(self) -> Result<ExitCode, CommandError> {
        let mut runner = self.checks.runner().await?;
        if let Some(folder) = self.reports {
            runner = runner.reports(folder);
        }
        let arguments = libtest_mimic::Arguments {
            filter: self.filter,
            ..libtest_mimic::Arguments::default()
        };
        let outcome = runner.run(&arguments).await?;
        print!("{}", outcome.summary());
        Ok(outcome.exit_code())
    }
}
