//! What a grade means for the run, with the known failures in mind.

use {super::KnownFailure, crate::judge::Grade};

/// Whether a check makes the run fail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// Nothing to say.
    Good,
    /// No failure of the run, but no pass of the check either.
    Noted(String),
    /// The run fails.
    Bad(String),
}

impl Verdict {
    pub(crate) fn of(grade: Grade, known: Option<&KnownFailure>) -> Self {
        let Some(known) = known else {
            return match grade {
                Grade::Passed | Grade::PassedNothingFound => Self::Good,
                Grade::Unsupported | Grade::Erratum(_) => {
                    Self::Noted(grade.to_string())
                },
                // Nobody chose this, so it must not go by unseen.
                Grade::Failed(_) | Grade::NotDecided => {
                    Self::Bad(grade.to_string())
                },
            };
        };
        match grade {
            Grade::Failed(failure) if failure == known.result => {
                Self::Noted(format!(
                    "known failure ({failure}): {}",
                    known.reason
                ))
            },
            Grade::Failed(failure) => {
                Self::Bad(format!(
                    "fails in another way than the known failures say: \
                     {failure} instead of {}",
                    known.result
                ))
            },
            other => {
                Self::Bad(format!(
                    "is in the known failures, but the result is \"{other}\". \
                     Remove it from the list"
                ))
            },
        }
    }
}
