//! `conformance list`.

use {
    super::{
        arguments::SelectionArguments,
        error::CommandError,
        message::Listed,
    },
    std::{io::Write as _, process::ExitCode},
};

impl SelectionArguments {
    /// Shows the checks, in the order in which they run.
    pub(super) async fn list(self) -> Result<ExitCode, CommandError> {
        let selection = self.open().await?;
        let mut out = std::io::stdout().lock();
        for at in selection.selected() {
            let (case, check) = selection.get(at);
            serde_json::to_writer(&mut out, &Listed::new(case, check))?;
            out.write_all(b"\n")?;
        }
        Ok(ExitCode::SUCCESS)
    }
}
