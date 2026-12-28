//! Every kind of check with every answer.

use {
    super::*,
    crate::index::{Check, CheckKind, CheckQuestion},
    std::time::Duration,
};

/// Each answer with a letter for each kind, in the order of `CheckKind::ALL`:
/// consistent, inconsistent, entails, not-entails, closure, read, refuse, same,
/// write, member, not-member.
///
/// P passed, n passed with nothing found, W wrong answer, N nothing found, -
/// answer to another question.
fn table() -> Vec<(Answer, &'static str)> {
    vec![
        (Answer::Consistent, "PW---------"),
        (Answer::Inconsistent, "WP---------"),
        (Answer::NoneFound, "nN---------"),
        (Answer::Proved, "--PW-------"),
        (Answer::Refuted, "--WP-------"),
        (Answer::NotDerived, "--Nn-------"),
        (Answer::Accepted, "-----PW----"),
        (Answer::Refused, "-----WP----"),
        (Answer::Same, "----PPWPP--"),
        (Answer::Different(String::new()), "----WWWWW--"),
        (Answer::Member, "---------PW"),
        (Answer::NotMember, "---------WP"),
        (Answer::Unsupported(String::new()), "uuuuuuuuuuu"),
        (
            Answer::error(ProductErrorKind::Syntax, ""),
            "sssssssssss",
        ),
        (
            Answer::error(ProductErrorKind::Limit, ""),
            "lllllllllll",
        ),
        (
            Answer::error(ProductErrorKind::Internal, ""),
            "iiiiiiiiiii",
        ),
        (
            Answer::error(ProductErrorKind::Protocol, ""),
            "ppppppppppp",
        ),
        (Answer::Crash(String::new()), "ccccccccccc"),
        (Answer::TimeLimit(Duration::ZERO), "ttttttttttt"),
    ]
}

const fn letter(grade: Grade) -> char {
    match grade {
        Grade::Passed => 'P',
        Grade::PassedNothingFound => 'n',
        Grade::Unsupported => 'u',
        Grade::Failed(Failure::WrongAnswer) => 'W',
        Grade::Failed(Failure::NothingFound) => 'N',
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

fn check(kind: CheckKind, errata: bool, corrected: Option<CheckKind>) -> Check {
    let choice = || {
        crate::index::DocumentChoice {
            normative:    "d".parse().unwrap(),
            alternatives: Vec::new(),
        }
    };
    let document = || "d".parse().unwrap();
    let profile = || "p".parse().unwrap();
    let question = match kind {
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
    };
    Check {
        id: "c/x".parse().unwrap(),
        question,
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
            let expected = if matches!(answer, Answer::Unsupported(_)) {
                'u'
            } else {
                '?'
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
                b'P' | b'n' => 'A',
                b'u' => 'u',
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
