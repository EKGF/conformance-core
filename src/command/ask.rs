//! `conformance ask`: one check at a time, in the order that another program
//! chooses.

use {
    super::{arguments::AskArguments, error::CommandError, message::Reported},
    crate::{
        index::CheckId,
        process::ProcessProduct,
        product::Product as _,
        runner::SingleChecks,
    },
    std::{
        io::{BufRead as _, Write as _},
        process::ExitCode,
        sync::Arc,
    },
};

impl AskArguments {
    /// Answers until stdin ends. A check that fails is no failure of the
    /// command.
    pub(super) async fn ask(self) -> Result<ExitCode, CommandError> {
        let checks = Arc::new(self.runner().await?.into_single_checks()?);
        let asked = Arc::clone(&checks);
        // Reading and asking block their thread, so they get one outside the
        // runtime.
        let result =
            tokio::task::spawn_blocking(move || answer_all(&asked)).await;
        checks.product().finish().await;
        result??;
        Ok(ExitCode::SUCCESS)
    }
}

fn answer_all(
    checks: &SingleChecks<ProcessProduct>,
) -> Result<(), CommandError> {
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let check = CheckId::new(line?)?;
        let judgement = checks
            .ask(&check)
            .ok_or_else(|| CommandError::NotSelected(check))?;
        let identity = checks.product().identity();
        serde_json::to_writer(
            &mut out,
            &Reported::new(identity.as_ref(), &judgement),
        )?;
        out.write_all(b"\n")?;
        out.flush()?;
    }
    Ok(())
}
