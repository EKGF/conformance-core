//! One check, from the question to what its result means for the run.

use {
    super::{
        attempt::{Asker, Attempt},
        record::{CheckResult, Record},
        selection::{Selected, Selection},
    },
    crate::{
        index::CheckQuestion,
        judge::Answer,
        known::Verdict,
        product::{Judged, Product},
    },
    std::sync::Arc,
};

/// The result of a check, and whether it makes the run fail.
#[derive(Debug)]
pub(crate) struct Judgement {
    pub(crate) record:  Record,
    pub(crate) verdict: Verdict,
}

impl Judgement {
    /// Asks the product and judges the answer. It blocks its thread.
    pub(super) fn of<P: Product>(
        asker: &Asker<P>,
        selection: &Arc<Selection>,
        at: Selected,
    ) -> Self {
        let record = Record::new(selection, at, asker.ask(selection, at));
        let verdict = match &record.result {
            CheckResult::Graded { grade, answer, .. } => {
                match (
                    Verdict::of(*grade, selection.known.get(&record.check)),
                    answer,
                ) {
                    // The known failures have said what they think of it.
                    (Verdict::Good | Verdict::Noted(_), _)
                        if record.known.is_none() &&
                            !selection.may_have(record.kind, *grade) =>
                    {
                        Verdict::Bad(format!(
                            "is not one of the expected results: {grade}"
                        ))
                    },
                    (Verdict::Noted(what), Answer::Unsupported(why)) => {
                        Verdict::Noted(format!("{what}: {why}"))
                    },
                    (verdict, _) => verdict,
                }
            },
            CheckResult::NotJudged(why) => {
                Verdict::Bad(format!("not judged: {why}"))
            },
        };
        Self { record, verdict }
    }
}

impl Record {
    fn new(selection: &Selection, at: Selected, attempt: Attempt) -> Self {
        let (case, check) = selection.get(at);
        let (mut unchecked, mut other_spelling) = (None, false);
        let result = match attempt.judged {
            Err(why) => CheckResult::NotJudged(why),
            Ok(Judged { answer, detail, unchecked: why, spelled }) => {
                (unchecked, other_spelling) = (why, spelled);
                CheckResult::Graded {
                    grade: check.grade(&answer),
                    answer,
                    detail,
                }
            },
        };
        let by_value = match (&check.question, &result) {
            (
                CheckQuestion::Evaluate { by_value, .. },
                CheckResult::Graded {
                    answer: Answer::ExpectedResult | Answer::OtherResult(_),
                    ..
                },
            ) => by_value.clone(),
            _ => None,
        };
        let index = selection.suite.index();
        let errata = check.errata.iter().filter_map(|id| index.erratum(id));
        Self {
            check: check.id.clone(),
            kind: check.kind(),
            case_name: case.name.clone(),
            case_iri: case.iri.clone(),
            result,
            unchecked,
            other_spelling,
            by_value,
            versions: attempt.versions,
            known: selection
                .known
                .get(&check.id)
                .map(|known| known.reason.clone()),
            errata: errata.map(|erratum| erratum.reason.clone()).collect(),
        }
    }

    /// What was not looked at, although the check passed.
    pub(crate) fn unchecked_note(&self) -> Option<String> {
        self.unchecked.as_ref().map(|why| {
            format!("identity of the blank nodes not checked: {why}")
        })
    }

    /// What differs, although the check passed.
    pub(crate) fn spelling_note(&self) -> Option<String> {
        self.other_spelling.then(|| {
            "a calculated value has another spelling than the expected one"
                .to_owned()
        })
    }

    /// How the nodes were compared, if not by their text.
    pub(crate) fn by_value_note(&self) -> Option<String> {
        self.by_value.as_ref().map(|why| {
            format!("compared by value and datatype, not by text: {why}")
        })
    }

    /// What a person needs to know about a check that failed.
    pub(crate) fn message(&self) -> String {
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
        lines.extend(self.unchecked_note());
        lines.extend(self.spelling_note());
        lines.extend(self.by_value_note());
        for version in &self.versions {
            lines.push(format!(
                "read from another version of the document: {version}"
            ));
        }
        lines.join("\n")
    }
}
