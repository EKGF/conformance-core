//! One report: a product, a profile and the result of each check.

use {
    super::turtle::Quoted,
    crate::{
        judge::{Answer, Grade},
        product::ProductIdentity,
        profile::{ProfileToken, report_terms},
        runner::{CheckResult, Record, SelectionResult},
    },
    std::fmt::{self, Display, Formatter},
};

/// The report in Turtle. The records are sorted and there is no date in it,
/// so the same results give the same text.
pub(crate) struct EarlReport<'r> {
    product: &'r ProductIdentity,
    result:  &'r SelectionResult,
}

impl<'r> EarlReport<'r> {
    pub(crate) const fn new(
        product: &'r ProductIdentity,
        result: &'r SelectionResult,
    ) -> Self {
        Self { product, result }
    }

    fn subject(&self) -> String {
        self.product.iri.as_ref().map_or_else(
            || "_:product".to_owned(),
            |iri| format!("<{iri}>"),
        )
    }

    fn head(&self, f: &mut Formatter<'_>) -> fmt::Result {
        writeln!(f, "@prefix conf: <{}> .", report_terms())?;
        writeln!(f, "@prefix dct: <http://purl.org/dc/terms/> .")?;
        writeln!(
            f,
            "@prefix doap: <http://usefulinc.com/ns/doap#> ."
        )?;
        writeln!(f, "@prefix earl: <http://www.w3.org/ns/earl#> .")?;
        writeln!(f, "\n_:runner a earl:Assertor, earl:Software ;")?;
        writeln!(
            f,
            "    dct:title {} ;",
            Quoted(env!("CARGO_PKG_NAME"))
        )?;
        writeln!(
            f,
            "    doap:revision {} .",
            Quoted(env!("CARGO_PKG_VERSION"))
        )?;
        writeln!(
            f,
            "\n{} a doap:Project, earl:Software, earl:TestSubject ;",
            self.subject()
        )?;
        writeln!(
            f,
            "    dct:title {} ;",
            Quoted(&self.product.name)
        )?;
        writeln!(
            f,
            "    doap:name {} ;",
            Quoted(&self.product.name)
        )?;
        let version = Quoted(&self.product.version);
        writeln!(
            f,
            "    doap:release [ a doap:Version ; doap:revision {version} ] ."
        )
    }

    fn assertion(&self, f: &mut Formatter<'_>, record: &Record) -> fmt::Result {
        writeln!(f, "\n[] a earl:Assertion ;")?;
        writeln!(f, "    earl:assertedBy _:runner ;")?;
        writeln!(f, "    earl:subject {} ;", self.subject())?;
        let id = Quoted(record.check.as_str());
        match &record.case_iri {
            Some(iri) => writeln!(f, "    earl:test <{iri}> ;")?,
            None => {
                writeln!(
                    f,
                    "    earl:test [ a earl:TestCase ; dct:identifier {id} ] ;"
                )?;
            },
        }
        writeln!(f, "    earl:mode earl:automatic ;")?;
        writeln!(
            f,
            "    conf:suite {} ;",
            Quoted(self.result.suite.as_str())
        )?;
        writeln!(f, "    conf:check {id} ;")?;
        writeln!(
            f,
            "    conf:kind {} ;",
            Quoted(record.kind.as_str())
        )?;
        writeln!(
            f,
            "    conf:profile {} ;",
            Named(&self.result.profile)
        )?;
        if let Some(semantics) = &self.result.semantics {
            writeln!(f, "    conf:semantics {} ;", Named(semantics))?;
        }
        write!(
            f,
            "    earl:result [ a earl:TestResult ; earl:outcome earl:{}",
            outcome(record)
        )?;
        for note in notes(record) {
            write!(f, " ;\n        earl:info {}@en", Quoted(&note))?;
        }
        writeln!(f, " ] .")
    }
}

impl Display for EarlReport<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        self.head(f)?;
        self.result
            .records
            .iter()
            .try_for_each(|record| self.assertion(f, record))
    }
}

/// A profile: its address, or only its name when nobody has given it an
/// address.
struct Named<'r>(&'r ProfileToken);

impl Display for Named<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self.0.resolve() {
            Ok(profile) => write!(f, "<{}>", profile.iri()),
            Err(unlisted) => {
                write!(
                    f,
                    "[ dct:identifier {} ]",
                    Quoted(unlisted.token.as_str())
                )
            },
        }
    }
}

const fn outcome(record: &Record) -> &'static str {
    match record.result.grade() {
        Some(Grade::Passed | Grade::PassedNothingFound) => "passed",
        Some(Grade::Failed(_)) => "failed",
        Some(Grade::Unsupported) => "inapplicable",
        // The check or the suite is wrong, or the result can't be compared. So
        // nothing is known about the product.
        Some(Grade::Erratum(_) | Grade::NotDecided) | None => "cantTell",
    }
}

/// Everything that the outcome alone doesn't say.
fn notes(record: &Record) -> Vec<String> {
    let mut notes = Vec::new();
    match &record.result {
        CheckResult::NotJudged(why) => {
            notes.push(format!("not judged: {why}"));
        },
        CheckResult::Graded { grade: Grade::Passed, .. } => {},
        // The text of an answer can differ between runs, so only errors have
        // it.
        CheckResult::Graded { grade, answer, .. } => {
            notes.push(match answer {
                Answer::Unsupported(why) | Answer::NotDecided(why) => {
                    format!("{grade}: {why}")
                },
                Answer::Error(error) => format!("{grade}: {}", error.message),
                _ => grade.to_string(),
            });
        },
    }
    notes.extend(
        record
            .errata
            .iter()
            .map(|reason| format!("erratum: {reason}")),
    );
    notes.extend(
        record
            .known
            .iter()
            .map(|reason| format!("known failure: {reason}")),
    );
    notes.extend(record.unchecked_note());
    notes.extend(record.spelling_note());
    notes.extend(record.by_value_note());
    let versions = record.versions.iter();
    notes.extend(versions.map(|name| {
        format!("read from another version of the document: {name}")
    }));
    notes
}
