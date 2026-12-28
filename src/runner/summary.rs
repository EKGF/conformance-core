//! The table of results. It has a row for each kind of check and no total,
//! because a product that does nothing passes many checks of some kinds.

use {
    super::{outcome::SelectionResult, record::CheckResult},
    crate::{
        index::CheckKind,
        judge::{ErratumAnswer, Grade},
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
    known:         usize,
    unsupported:   usize,
    as_corrected:  usize,
    other_erratum: usize,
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
                        Grade::Failed(_) => &mut row.failed,
                        Grade::Unsupported => &mut row.unsupported,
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
        writeln!(
            f,
            "{:<14}{:>7}{:>8}{:>15}{:>8}{:>15}{:>13}{:>12}{:>9}{:>12}",
            "kind of check",
            "checks",
            "passed",
            "nothing found",
            "failed",
            "known failure",
            "unsupported",
            "erratum ok",
            "erratum",
            "not judged"
        )?;
        for (kind, row) in &self.rows {
            writeln!(
                f,
                "{kind:<14}{:>7}{:>8}{:>15}{:>8}{:>15}{:>13}{:>12}{:>9}{:>12}",
                row.checks,
                row.passed,
                row.nothing_found,
                row.failed,
                row.known,
                row.unsupported,
                row.as_corrected,
                row.other_erratum,
                row.not_judged
            )?;
        }
        writeln!(
            f,
            "nothing found: passed, but a product that does nothing passes \
             these too"
        )?;
        writeln!(
            f,
            "erratum ok: the check is wrong, and the answer is as corrected"
        )
    }
}
