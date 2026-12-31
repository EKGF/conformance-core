//! What the command writes for other programs.

use {
    crate::{
        index::{Case, CaseName, Check, CheckId, CheckKind},
        judge::{Failure, Grade},
        known::Verdict,
        product::ProductIdentity,
        runner::{CheckResult, Judgement},
    },
    serde::Serialize,
};

/// A check in the list.
#[derive(Debug, Serialize)]
pub(super) struct Listed<'c> {
    check:     &'c CheckId,
    kind:      CheckKind,
    case_name: &'c CaseName,
}

impl<'c> Listed<'c> {
    pub(super) const fn new(case: &'c Case, check: &'c Check) -> Self {
        Self {
            check:     &check.id,
            kind:      check.kind(),
            case_name: &case.name,
        }
    }
}

/// The result of a check.
#[derive(Debug, Serialize)]
pub(super) struct Reported<'r> {
    check:   &'r CheckId,
    kind:    CheckKind,
    result:  ResultName,
    /// The name of the exact grade. Null when the check was not judged.
    grade:   Option<&'static str>,
    /// How it failed, also when that is known.
    failure: Option<Failure>,
    /// In a few words.
    reason:  String,
    /// What a person needs to know, on more than one line.
    message: String,
    /// Null when the worker never said what it is.
    product: Option<&'r str>,
    version: Option<&'r str>,
}

/// The columns of the table of results.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "kebab-case")]
enum ResultName {
    Passed,
    NothingFound,
    /// The run is not good.
    Failed,
    /// It fails, in the way that the list says.
    KnownFailure,
    Unsupported,
    /// The check is wrong itself.
    Erratum,
}

impl<'r> Reported<'r> {
    pub(super) fn new(
        product: Option<&'r ProductIdentity>,
        judgement: &'r Judgement,
    ) -> Self {
        let record = &judgement.record;
        let grade = record.result.grade();
        let (result, reason) = match (&judgement.verdict, &record.result) {
            (Verdict::Bad(why), _) => (ResultName::Failed, why.clone()),
            (Verdict::Noted(why), CheckResult::Graded { grade, .. }) => {
                (
                    match grade {
                        Grade::Unsupported => ResultName::Unsupported,
                        Grade::Erratum(_) => ResultName::Erratum,
                        _ => ResultName::KnownFailure,
                    },
                    why.clone(),
                )
            },
            (
                Verdict::Good,
                CheckResult::Graded {
                    grade: grade @ Grade::PassedNothingFound,
                    ..
                },
            ) => (ResultName::NothingFound, grade.to_string()),
            (Verdict::Good, CheckResult::Graded { grade, .. }) => {
                (ResultName::Passed, grade.to_string())
            },
            // A damaged suite always gives a bad verdict.
            (_, CheckResult::NotJudged(why)) => {
                (ResultName::Failed, why.clone())
            },
        };
        Self {
            check: &record.check,
            kind: record.kind,
            result,
            grade: grade.map(Grade::name),
            failure: match grade {
                Some(Grade::Failed(failure)) => Some(failure),
                _ => None,
            },
            reason,
            message: record.message(),
            product: product.map(|product| product.name.as_str()),
            version: product.map(|product| product.version.as_str()),
        }
    }
}
