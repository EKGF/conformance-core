//! The table of results. It has a row for each kind of check and no total,
//! because a product that does nothing passes many checks of some kinds.

use {
    super::{outcome::SelectionResult, record::CheckResult},
    crate::{
        index::CheckKind,
        judge::{ErratumAnswer, Failure, Grade},
        product::ProductIdentity,
        profile::ProfileToken,
    },
    std::{
        collections::BTreeMap,
        fmt::{self, Display, Formatter},
    },
};

pub(super) struct Summary<'r> {
    product: Option<&'r ProductIdentity>,
    result:  &'r SelectionResult,
    rows:    BTreeMap<CheckKind, Row>,
}

/// The numbers of one kind of check.
#[derive(Default)]
struct Row {
    checks:        usize,
    passed:        usize,
    nothing_found: usize,
    failed:        usize,
    /// Failed, but whether the data conforms is right.
    conformance:   usize,
    known:         usize,
    unsupported:   usize,
    as_corrected:  usize,
    other_erratum: usize,
    /// The suite is damaged, or the result can't be compared.
    not_judged:    usize,
}

impl<'r> Summary<'r> {
    pub(super) fn new(
        product: Option<&'r ProductIdentity>,
        result: &'r SelectionResult,
    ) -> Self {
        let mut rows: BTreeMap<CheckKind, Row> = BTreeMap::new();
        for record in &result.records {
            let row = rows.entry(record.kind).or_default();
            row.checks += 1;
            let number = match &record.result {
                CheckResult::NotJudged(_) => &mut row.not_judged,
                CheckResult::Graded { grade, .. } => {
                    match grade {
                        Grade::Passed => &mut row.passed,
                        Grade::PassedNothingFound => &mut row.nothing_found,
                        Grade::Failed(_) if record.known.is_some() => {
                            &mut row.known
                        },
                        Grade::Failed(Failure::ConformanceOnly) => {
                            &mut row.conformance
                        },
                        Grade::Failed(_) => &mut row.failed,
                        Grade::Unsupported => &mut row.unsupported,
                        Grade::NotDecided => &mut row.not_judged,
                        Grade::Erratum(ErratumAnswer::AsCorrected) => {
                            &mut row.as_corrected
                        },
                        Grade::Erratum(_) => &mut row.other_erratum,
                    }
                },
            };
            *number += 1;
        }
        Self { product, result, rows }
    }
}

impl Display for Summary<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let result = self.result;
        write!(
            f,
            "\n{}, profile {}",
            result.suite, result.profile
        )?;
        if let Some(semantics) = &result.semantics {
            write!(f, ", {semantics}")?;
        }
        if let Some(product) = self.product {
            write!(f, ": {} {}", product.name, product.version)?;
        }
        writeln!(f)?;
        for name in [Some(&result.profile), result.semantics.as_ref()] {
            if let Some(Err(unlisted)) = name.map(ProfileToken::resolve) {
                writeln!(f, "note: {unlisted}")?;
            }
        }
        if !result.is_complete() {
            writeln!(
                f,
                "only {} of {} checks ran",
                result.records.len(),
                result.selected
            )?;
        }
        // Only for products that validate: the others never get this result.
        let conformance = self.rows.values().any(|row| row.conformance > 0);
        let only = |text: &str| {
            if conformance {
                format!("{text:>18}")
            } else {
                String::new()
            }
        };
        writeln!(
            f,
            "{:<14}{:>7}{:>8}{:>15}{:>8}{}{:>15}{:>13}{:>12}{:>9}{:>12}",
            "kind of check",
            "checks",
            "passed",
            "nothing found",
            "failed",
            only("conformance only"),
            "known failure",
            "unsupported",
            "erratum ok",
            "erratum",
            "not judged"
        )?;
        for (kind, row) in &self.rows {
            writeln!(
                f,
                "{kind:<14}{:>7}{:>8}{:>15}{:>8}{}{:>15}{:>13}{:>12}{:>9}{:\
                 >12}",
                row.checks,
                row.passed,
                row.nothing_found,
                row.failed,
                only(&row.conformance.to_string()),
                row.known,
                row.unsupported,
                row.as_corrected,
                row.other_erratum,
                row.not_judged
            )?;
        }
        self.notes(f, conformance)
    }
}

impl Summary<'_> {
    /// What the columns mean, and what a person must know besides them.
    fn notes(&self, f: &mut Formatter<'_>, conformance: bool) -> fmt::Result {
        let records = &self.result.records;
        writeln!(
            f,
            "nothing found: passed, but a product that does nothing passes \
             these too"
        )?;
        if conformance {
            writeln!(
                f,
                "conformance only: not passed; whether the data conforms is \
                 right, but not the report"
            )?;
        }
        let unchecked = records
            .iter()
            .filter(|record| record.unchecked.is_some())
            .count();
        if unchecked > 0 {
            writeln!(
                f,
                "identity of the blank nodes not checked: {unchecked} of the \
                 passed checks, because the product did not give the input \
                 back as it is in the suite"
            )?;
        }
        let spelled = records.iter().filter(|r| r.other_spelling).count();
        if spelled > 0 {
            writeln!(
                f,
                "another spelling: {spelled} of the passed checks have a \
                 calculated value with another spelling than expected"
            )?;
        }
        let by_value = records
            .iter()
            .filter(|r| r.result.grade() == Some(Grade::Passed))
            .filter(|r| r.by_value.is_some())
            .count();
        if by_value > 0 {
            writeln!(
                f,
                "compared by value: {by_value} of the passed checks compare \
                 literals by value and datatype, not by text, because the \
                 standard names no spelling"
            )?;
        }
        let undecided = records
            .iter()
            .filter(|r| r.result.grade() == Some(Grade::NotDecided))
            .count();
        if undecided > 0 {
            writeln!(
                f,
                "not decided: {undecided} of the checks that are not judged. \
                 Nobody can say whether the result is right, because matching \
                 its blank nodes takes too many steps"
            )?;
        }
        writeln!(
            f,
            "erratum ok: the check is wrong, and the answer is as corrected"
        )
    }
}
