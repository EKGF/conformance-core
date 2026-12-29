//! Every kind of check with every answer.

use {
    super::*,
    crate::{
        index::{
            Check,
            CheckKind,
            CheckQuestion,
            DocumentChoice,
            DocumentName,
            Evaluation,
            ExpectedAnswer,
            Pointer,
            ResultForm,
            Statement,
        },
        profile::ProfileToken,
    },
    std::time::Duration,
};

/// Each answer with a letter for each kind, in the order of `CheckKind::ALL`:
/// consistent, inconsistent, entails, not-entails, closure, read, refuse, same,
/// write, member, not-member, conforms, violates, validate-fails, derive,
/// derive-fails, evaluate, evaluate-fails, query, query-fails, update,
/// update-fails, write-result.
///
/// P passed, n passed with nothing found, W wrong answer, N nothing found, -
/// answer to another question, C conformance only.
fn table() -> Vec<(Answer, &'static str)> {
    vec![
        (Answer::Consistent, "PW---------------------"),
        (Answer::Inconsistent, "WP---------------------"),
        (Answer::NoneFound, "nN---------------------"),
        (Answer::Proved, "--PW-------------------"),
        (Answer::Refuted, "--WP-------------------"),
        (Answer::NotDerived, "--Nn-------------------"),
        (Answer::Accepted, "-----PW----------------"),
        (Answer::Refused, "-----WP----------------"),
        (Answer::Same, "-------P---------------"),
        (
            Answer::Different(String::new()),
            "-------W---------------",
        ),
        (Answer::ExpectedResult, "----PPW-P-----PWPWPWPWP"),
        (
            Answer::OtherResult(String::new()),
            "----WWW-W-----WWWWWWWWW",
        ),
        (Answer::Member, "---------PW------------"),
        (Answer::NotMember, "---------WP------------"),
        (Answer::Conforms, "-----------CWW---------"),
        (Answer::DoesNotConform, "-----------WCW---------"),
        (
            Answer::ExpectedReport { conforms: true },
            "-----------PWW---------",
        ),
        (
            Answer::ExpectedReport { conforms: false },
            "-----------WPW---------",
        ),
        (
            Answer::Failure(String::new()),
            "-----------WWPWPWPWPWPW",
        ),
        (
            Answer::Unsupported(String::new()),
            "uuuuuuuuuuuuuuuuuuuuuuu",
        ),
        (
            Answer::NotDecided(String::new()),
            "~~~~~~~~~~~~~~~~~~~~~~~",
        ),
        (
            Answer::error(ProductErrorKind::Syntax, ""),
            "sssssssssssssssssssssss",
        ),
        (
            Answer::error(ProductErrorKind::Limit, ""),
            "lllllllllllllllllllllll",
        ),
        (
            Answer::error(ProductErrorKind::Internal, ""),
            "iiiiiiiiiiiiiiiiiiiiiii",
        ),
        (
            Answer::error(ProductErrorKind::Protocol, ""),
            "ppppppppppppppppppppppp",
        ),
        (
            Answer::Crash(String::new()),
            "ccccccccccccccccccccccc",
        ),
        (
            Answer::TimeLimit(Duration::ZERO),
            "ttttttttttttttttttttttt",
        ),
    ]
}

const fn letter(grade: Grade) -> char {
    match grade {
        Grade::Passed => 'P',
        Grade::PassedNothingFound => 'n',
        Grade::Unsupported => 'u',
        Grade::NotDecided => '~',
        Grade::Failed(Failure::WrongAnswer) => 'W',
        Grade::Failed(Failure::NothingFound) => 'N',
        Grade::Failed(Failure::ConformanceOnly) => 'C',
        Grade::Failed(Failure::AnswerToAnotherQuestion) => '-',
        Grade::Failed(Failure::ErrorSyntax) => 's',
        Grade::Failed(Failure::ErrorLimit) => 'l',
        Grade::Failed(Failure::ErrorInternal) => 'i',
        Grade::Failed(Failure::ErrorProtocol) => 'p',
        Grade::Failed(Failure::Crash) => 'c',
        Grade::Failed(Failure::TimeLimit) => 't',
        Grade::Erratum(ErratumAnswer::AsCorrected) => 'A',
        Grade::Erratum(ErratumAnswer::Other) => 'O',
        Grade::Erratum(ErratumAnswer::NoRightAnswer) => '?',
    }
}

fn choice() -> DocumentChoice {
    DocumentChoice { normative: document(), alternatives: Vec::new() }
}

fn document() -> DocumentName { "d".parse().unwrap() }

fn profile() -> ProfileToken { "p".parse().unwrap() }

fn question(kind: CheckKind) -> CheckQuestion {
    match kind {
        CheckKind::Consistent => {
            CheckQuestion::Consistent { premise: choice() }
        },
        CheckKind::Inconsistent => {
            CheckQuestion::Inconsistent { premise: choice() }
        },
        CheckKind::Entails => {
            CheckQuestion::Entails { premise: choice(), goal: choice() }
        },
        CheckKind::NotEntails => {
            CheckQuestion::NotEntails { premise: choice(), goal: choice() }
        },
        CheckKind::Closure => {
            CheckQuestion::Closure { premise: choice(), goal: choice() }
        },
        CheckKind::Read => CheckQuestion::Read { document: document() },
        CheckKind::Refuse => CheckQuestion::Refuse { document: document() },
        CheckKind::Same => {
            CheckQuestion::Same { documents: [document(), document()] }
        },
        CheckKind::Write => {
            CheckQuestion::Write {
                document: document(),
                write_as: "a/b".parse().unwrap(),
            }
        },
        CheckKind::Member => {
            CheckQuestion::Member {
                documents: vec![document()],
                profile:   profile(),
            }
        },
        CheckKind::NotMember => {
            CheckQuestion::NotMember {
                documents: vec![document()],
                profile:   profile(),
            }
        },
        _ => result_question(kind),
    }
}

/// The question of a kind whose right answer is a result, or that there is
/// none.
fn result_question(kind: CheckKind) -> CheckQuestion {
    let evaluation = Evaluation {
        data:       document(),
        expression: Pointer {
            start: "urn:x".parse().unwrap(),
            path:  Vec::new(),
        },
        focus:      None,
        scope:      Vec::new(),
    };
    match kind {
        CheckKind::Conforms => {
            CheckQuestion::Conforms {
                data:                  document(),
                shapes:                document(),
                disallowed_severities: None,
                report:                document(),
            }
        },
        CheckKind::Violates => {
            CheckQuestion::Violates {
                data:                  document(),
                shapes:                document(),
                disallowed_severities: None,
                report:                document(),
            }
        },
        CheckKind::ValidateFails => {
            CheckQuestion::ValidateFails {
                data:                  document(),
                shapes:                document(),
                disallowed_severities: None,
            }
        },
        CheckKind::Derive => {
            CheckQuestion::Derive {
                data:  document(),
                rules: document(),
                facts: document(),
            }
        },
        CheckKind::DeriveFails => {
            CheckQuestion::DeriveFails { data: document(), rules: document() }
        },
        CheckKind::Evaluate => {
            CheckQuestion::Evaluate {
                evaluation,
                ordered: true,
                by_value: None,
                nodes: document(),
            }
        },
        CheckKind::EvaluateFails => CheckQuestion::EvaluateFails { evaluation },
        _ => statement_question(kind),
    }
}

/// The question of a kind that is about a query or an update.
fn statement_question(kind: CheckKind) -> CheckQuestion {
    let statement = Statement {
        text:     document(),
        dataset:  Vec::new(),
        services: Vec::new(),
        requires: Vec::new(),
    };
    let expected = ExpectedAnswer {
        form:       ResultForm::Solutions,
        ordered:    false,
        reduced:    false,
        calculated: Vec::new(),
        result:     document(),
    };
    match kind {
        CheckKind::Query => CheckQuestion::Query { statement, expected },
        CheckKind::QueryFails => CheckQuestion::QueryFails { statement },
        CheckKind::Update => {
            CheckQuestion::Update { statement, result: Vec::new() }
        },
        CheckKind::UpdateFails => CheckQuestion::UpdateFails { statement },
        CheckKind::WriteResult => {
            CheckQuestion::WriteResult {
                statement,
                expected,
                write_as: "text/csv".parse().unwrap(),
            }
        },
        other => panic!("no question for {other}"),
    }
}

fn check(kind: CheckKind, errata: bool, corrected: Option<CheckKind>) -> Check {
    Check {
        id: "c/x".parse().unwrap(),
        question: question(kind),
        profiles: vec![profile()],
        semantics: Vec::new(),
        recognized_datatypes: None,
        errata: if errata {
            vec!["e".parse().unwrap()]
        } else {
            Vec::new()
        },
        corrected,
    }
}

#[test]
fn every_kind_with_every_answer() {
    for (answer, expected) in table() {
        let grades: String = CheckKind::ALL
            .into_iter()
            .map(|kind| letter(check(kind, false, None).grade(&answer)))
            .collect();
        assert_eq!(grades, expected, "{answer:?}");
    }
}

#[test]
fn an_erratum_without_a_correction_never_passes_or_fails() {
    for (answer, _) in table() {
        for kind in CheckKind::ALL {
            let grade = letter(check(kind, true, None).grade(&answer));
            let expected = match answer {
                Answer::Unsupported(_) => 'u',
                Answer::NotDecided(_) => '~',
                _ => '?',
            };
            assert_eq!(grade, expected, "{kind} {answer:?}");
        }
    }
}

#[test]
fn an_erratum_with_a_correction_says_whether_the_answer_is_as_corrected() {
    for (answer, row) in table() {
        for kind in CheckKind::ALL {
            let Some(right) = kind.opposite() else {
                continue;
            };
            let column = CheckKind::ALL
                .iter()
                .position(|kind| *kind == right)
                .unwrap();
            let expected = match row.as_bytes()[column] {
                b'P' | b'n' | b'C' => 'A',
                b'u' => 'u',
                b'~' => '~',
                _ => 'O',
            };
            let grade = letter(check(kind, true, Some(right)).grade(&answer));
            assert_eq!(grade, expected, "{kind} {answer:?}");
        }
    }
}

#[test]
fn the_opposite_kind_asks_the_same() {
    for kind in CheckKind::ALL {
        if let Some(opposite) = kind.opposite() {
            assert_eq!(opposite.opposite(), Some(kind));
            assert_eq!(opposite.task(), kind.task());
        }
    }
}
