//! Results of checks that ran one at a time, brought together again.

use {
    super::{UnexpectedNumber, selection::Selection},
    crate::{
        index::{CheckId, CheckKind},
        judge::{Failure, Grade},
    },
    serde::Deserialize,
    std::{
        collections::{BTreeMap, HashMap},
        fmt,
    },
};

/// What `conformance ask` said about a check. The other fields don't matter
/// here.
#[derive(Debug, Deserialize)]
pub(crate) struct Told {
    pub(crate) check: CheckId,
    /// None when the check was not judged.
    grade:            Option<String>,
    failure:          Option<Failure>,
}

impl Told {
    /// The grade behind the name.
    fn grade(&self) -> Option<Grade> {
        let name = self.grade.as_deref()?;
        if let Some(failure) = self.failure {
            return Some(Grade::Failed(failure));
        }
        let others = [Grade::NotDecided];
        let known = Grade::NO_FAILURE.into_iter().chain(others);
        known.into_iter().find(|grade| grade.name() == name)
    }
}

/// What the numbers of a selection say at the end.
#[derive(Debug)]
pub(crate) enum Compared {
    /// These are wrong. None at all is good.
    Numbers(Vec<UnexpectedNumber>),
    /// Not every check ran, so the numbers say nothing.
    Part {
        selection: String,
        ran:       usize,
        selected:  usize,
    },
}

impl Selection {
    /// Compares the numbers of results with the expected ones. A check that ran
    /// more than once counts once, with its last result.
    ///
    /// # Errors
    /// The check that this selection does not have.
    pub(crate) fn compare(
        &self,
        told: impl IntoIterator<Item = Told>,
    ) -> Result<Compared, CheckId> {
        let selected: HashMap<CheckId, CheckKind> = self
            .selected()
            .into_iter()
            .map(|at| {
                let (_, check) = self.get(at);
                (check.id.clone(), check.kind())
            })
            .collect();
        let mut last = BTreeMap::new();
        for told in told {
            let Some(kind) = selected.get(&told.check) else {
                return Err(told.check);
            };
            let grade = told.grade();
            last.insert(told.check, (*kind, grade));
        }
        if last.len() < selected.len() {
            return Ok(Compared::Part {
                selection: self.to_string(),
                ran:       last.len(),
                selected:  selected.len(),
            });
        }
        let graded = last
            .into_iter()
            .filter(|(check, _)| self.known.get(check).is_none())
            .filter_map(|(_, (kind, grade))| Some((kind, grade?)));
        Ok(Compared::Numbers(
            self.expected.as_ref().map_or_else(Vec::new, |expected| {
                expected.compare(&self.to_string(), graded)
            }),
        ))
    }
}

/// A line for each thing that a person needs to know.
impl fmt::Display for Compared {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Numbers(numbers) => {
                numbers
                    .iter()
                    .try_for_each(|number| writeln!(f, "error: {number}"))
            },
            Self::Part { selection, ran, selected } => {
                writeln!(
                    f,
                    "{selection}: {ran} of {selected} checks ran, so the \
                     numbers of results were not compared"
                )
            },
        }
    }
}
