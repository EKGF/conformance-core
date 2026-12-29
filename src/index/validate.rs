//! Checks that the parts of an index fit together.

use {
    super::{
        Case,
        Check,
        CheckQuestion,
        Document,
        DocumentName,
        ErratumId,
        Index,
        IriText,
        Mistake,
        SuitePath,
    },
    crate::results::ResultFormat,
    std::{
        collections::{HashMap, HashSet},
        hash::Hash,
    },
};

/// Goes once through an index and stops at the first mistake.
pub(super) struct Validator<'i> {
    index:  &'i Index,
    errata: HashSet<&'i ErratumId>,
    /// Each path by its small letters.
    paths:  HashMap<String, &'i SuitePath>,
}

impl<'i> Validator<'i> {
    pub(super) fn new(index: &'i Index) -> Self {
        Self {
            index,
            errata: HashSet::new(),
            paths: HashMap::new(),
        }
    }

    pub(super) fn run(mut self) -> Result<(), Mistake> {
        for erratum in &self.index.errata {
            if !self.errata.insert(&erratum.id) {
                return Err(Mistake::ErratumTwice(erratum.id.clone()));
            }
        }
        let mut ids = HashSet::new();
        for case in &self.index.cases {
            if !ids.insert(case.id.as_str().to_ascii_lowercase()) {
                return Err(Mistake::CaseTwice(case.id.clone()));
            }
        }
        for pair in self.index.cases.windows(2) {
            if pair[0].id > pair[1].id {
                return Err(Mistake::NotSorted {
                    before: pair[0].id.clone(),
                    after:  pair[1].id.clone(),
                });
            }
        }
        self.index.cases.iter().try_for_each(|case| self.case(case))
    }

    fn case(&mut self, case: &'i Case) -> Result<(), Mistake> {
        let mut names = HashSet::new();
        for document in &case.documents {
            if !names.insert(&document.name) {
                return Err(Mistake::DocumentTwice {
                    case:     case.id.clone(),
                    document: document.name.clone(),
                });
            }
            self.path(&document.path)?;
        }
        case.documents
            .iter()
            .try_for_each(|document| Self::conversion(case, document))?;
        let mut iris = HashSet::new();
        for import in &case.imports {
            if let Some(document) = &import.document &&
                (Self::exists(case, document)?.part().is_some() ||
                    case.is_expected(document))
            {
                return Err(Mistake::ImportOfPart {
                    case:     case.id.clone(),
                    document: document.clone(),
                });
            }
            let reason = import.reason.as_deref().map(str::trim);
            if import.document.is_some() == reason.is_some() ||
                reason == Some("")
            {
                return Err(Mistake::ImportReason {
                    case: case.id.clone(),
                    iri:  import.iri.clone(),
                });
            }
            if !iris.insert(&import.iri) {
                return Err(Mistake::ImportTwice {
                    case: case.id.clone(),
                    iri:  import.iri.clone(),
                });
            }
        }
        let mut ids = HashSet::new();
        for check in &case.checks {
            if check.id.case() != case.id.as_str() {
                return Err(Mistake::CheckOutsideCase {
                    check: check.id.clone(),
                    case:  case.id.clone(),
                });
            }
            if !ids.insert(check.id.as_str().to_ascii_lowercase()) {
                return Err(Mistake::CheckTwice(check.id.clone()));
            }
            self.check(case, check)?;
        }
        Ok(())
    }

    fn path(&mut self, path: &'i SuitePath) -> Result<(), Mistake> {
        let first = *self
            .paths
            .entry(path.as_str().to_ascii_lowercase())
            .or_insert(path);
        if first == path {
            Ok(())
        } else {
            Err(Mistake::PathsDifferInCase {
                first:  first.clone(),
                second: path.clone(),
            })
        }
    }

    fn conversion(case: &Case, document: &Document) -> Result<(), Mistake> {
        let Some(from) = &document.derived_from else {
            return Ok(());
        };
        if Self::exists(case, &from.document)?.derived_from.is_some() {
            return Err(Mistake::NotDerivedFromOriginal {
                case:     case.id.clone(),
                document: document.name.clone(),
            });
        }
        Ok(())
    }

    fn exists<'c>(
        case: &'c Case,
        name: &DocumentName,
    ) -> Result<&'c Document, Mistake> {
        case.document(name).ok_or_else(|| {
            Mistake::NoSuchDocument {
                case:     case.id.clone(),
                document: name.clone(),
            }
        })
    }

    /// The expected result is N-Triples or N-Quads, and is not another part of
    /// a document. Lists of the newer kinds are sorted.
    fn expected(case: &Case, check: &Check) -> Result<(), Mistake> {
        for (name, part) in check.question.expected() {
            let document = Self::exists(case, name)?;
            let syntax = if check.question.expects_csv() {
                document.media_type.as_str() == ResultFormat::CSV
            } else {
                document.media_type.is_line_based_rdf()
            };
            let fits = syntax && document.part().is_none_or(|own| own == part);
            if !fits {
                return Err(Mistake::ExpectedResult {
                    check:    check.id.clone(),
                    document: name.clone(),
                });
            }
        }
        let sorted = match &check.question {
            CheckQuestion::Conforms { disallowed_severities, .. } |
            CheckQuestion::Violates { disallowed_severities, .. } |
            CheckQuestion::ValidateFails { disallowed_severities, .. } => {
                let severities = disallowed_severities.iter().flatten();
                is_sorted(severities.map(IriText::as_str))
            },
            CheckQuestion::Evaluate { evaluation, .. } |
            CheckQuestion::EvaluateFails { evaluation } => {
                is_sorted(evaluation.scope.iter().map(|v| v.name.as_str()))
            },
            _ => true,
        };
        if sorted {
            Ok(())
        } else {
            Err(Mistake::ListNotSorted(check.id.clone()))
        }
    }

    fn check(&self, case: &Case, check: &Check) -> Result<(), Mistake> {
        if let CheckQuestion::Evaluate { by_value: Some(why), .. } =
            &check.question &&
            why.trim().is_empty()
        {
            return Err(Mistake::ByValueReason(check.id.clone()));
        }
        let documents = check.question.documents();
        for name in &documents {
            if Self::exists(case, name)?.part().is_some() ||
                case.is_expected(name)
            {
                return Err(Mistake::AnswerInQuestion {
                    check:    check.id.clone(),
                    document: (*name).clone(),
                });
            }
        }
        Self::expected(case, check)?;
        if let Some(why) = check.question.statement_mistake(case) {
            return Err(Mistake::Statement { check: check.id.clone(), why });
        }
        // Premise and goal may be the same document; everything else is a list
        // without repeats.
        let unique = match &check.question {
            CheckQuestion::Entails { premise, goal } |
            CheckQuestion::NotEntails { premise, goal } |
            CheckQuestion::Closure { premise, goal } => {
                all_differ(premise.names()) && all_differ(goal.names())
            },
            // `documents` names data and shapes once when they are the same.
            _ => all_differ(documents.iter()),
        };
        if documents.is_empty() || !unique {
            return Err(Mistake::DocumentsOfCheck(check.id.clone()));
        }
        if check.profiles.is_empty() {
            return Err(Mistake::NoProfile(check.id.clone()));
        }
        if !(all_differ(&check.profiles) &&
            all_differ(&check.semantics) &&
            all_differ(&check.errata))
        {
            return Err(Mistake::LabelTwice(check.id.clone()));
        }
        if let Some(datatypes) = &check.recognized_datatypes {
            if check.question.premise().is_none() {
                return Err(Mistake::DatatypesWithoutPremise(check.id.clone()));
            }
            if !is_sorted(datatypes.iter().map(IriText::as_str)) {
                return Err(Mistake::DatatypesNotSorted(check.id.clone()));
            }
        }
        if check.corrected.is_some() &&
            (check.errata.is_empty() ||
                check.corrected != check.kind().opposite())
        {
            return Err(Mistake::Corrected(check.id.clone()));
        }
        match check.errata.iter().find(|id| !self.errata.contains(id)) {
            None => Ok(()),
            Some(id) => {
                Err(Mistake::NoSuchErratum {
                    check:   check.id.clone(),
                    erratum: id.clone(),
                })
            },
        }
    }
}

/// Whether a list is sorted, without repeats.
fn is_sorted<'t>(items: impl Iterator<Item = &'t str>) -> bool {
    items.is_sorted_by(|a, b| a < b)
}

fn all_differ<T: Eq + Hash>(items: impl IntoIterator<Item = T>) -> bool {
    let mut seen = HashSet::new();
    items.into_iter().all(|item| seen.insert(item))
}
