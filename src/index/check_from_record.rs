//! Makes a check out of its record in the file.

use super::{
    Check,
    CheckQuestion,
    DocumentChoice,
    DocumentName,
    Evaluation,
    ExpectedAnswer,
    Statement,
    check_record::{
        ChangeRecord,
        CheckRecord,
        QueryRecord,
        QuestionRecord,
        UpdateRecord,
        WriteResultRecord,
    },
};

fn choice(
    normative: DocumentName,
    alternatives: Vec<DocumentName>,
) -> DocumentChoice {
    DocumentChoice { normative, alternatives }
}

impl From<CheckRecord> for Check {
    fn from(record: CheckRecord) -> Self {
        use CheckQuestion as Q;
        match record {
            CheckRecord::Consistent(r) => {
                r.check(|p, a| Q::Consistent { premise: choice(p, a) })
            },
            CheckRecord::Inconsistent(r) => {
                r.check(|p, a| Q::Inconsistent { premise: choice(p, a) })
            },
            CheckRecord::Entails(r) => {
                r.check(|p, pa, g, ga| {
                    Q::Entails {
                        premise: choice(p, pa),
                        goal:    choice(g, ga),
                    }
                })
            },
            CheckRecord::NotEntails(r) => {
                r.check(|p, pa, g, ga| {
                    Q::NotEntails {
                        premise: choice(p, pa),
                        goal:    choice(g, ga),
                    }
                })
            },
            CheckRecord::Closure(r) => {
                r.check(|p, pa, g, ga| {
                    Q::Closure {
                        premise: choice(p, pa),
                        goal:    choice(g, ga),
                    }
                })
            },
            CheckRecord::Read(r) => r.check(|document| Q::Read { document }),
            CheckRecord::Refuse(r) => {
                r.check(|document| Q::Refuse { document })
            },
            CheckRecord::Same(r) => r.check(|documents| Q::Same { documents }),
            CheckRecord::Write(r) => {
                r.check(|document, write_as| Q::Write { document, write_as })
            },
            CheckRecord::Member(r) => {
                r.check(|documents, profile| Q::Member { documents, profile })
            },
            CheckRecord::NotMember(r) => {
                r.check(|documents, profile| {
                    Q::NotMember { documents, profile }
                })
            },
            CheckRecord::Conforms(r) => {
                r.check(|data, shapes, disallowed_severities, report| {
                    Q::Conforms { data, shapes, disallowed_severities, report }
                })
            },
            CheckRecord::Violates(r) => {
                r.check(|data, shapes, disallowed_severities, report| {
                    Q::Violates { data, shapes, disallowed_severities, report }
                })
            },
            CheckRecord::ValidateFails(r) => {
                r.check(|data, shapes, disallowed_severities| {
                    Q::ValidateFails { data, shapes, disallowed_severities }
                })
            },
            CheckRecord::Derive(r) => {
                r.check(|data, rules, facts| Q::Derive { data, rules, facts })
            },
            CheckRecord::DeriveFails(r) => {
                r.check(|data, rules| Q::DeriveFails { data, rules })
            },
            CheckRecord::Evaluate(r) => {
                r.check(
                    |data,
                     expression,
                     focus,
                     scope,
                     ordered,
                     by_value,
                     nodes| {
                        let evaluation =
                            Evaluation { data, expression, focus, scope };
                        Q::Evaluate { evaluation, ordered, by_value, nodes }
                    },
                )
            },
            CheckRecord::EvaluateFails(r) => {
                r.check(|data, expression, focus, scope| {
                    let evaluation =
                        Evaluation { data, expression, focus, scope };
                    Q::EvaluateFails { evaluation }
                })
            },
            CheckRecord::Query(r) => r.into(),
            CheckRecord::QueryFails(r) => r.into(),
            CheckRecord::Update(r) => r.into(),
            CheckRecord::UpdateFails(r) => r.into(),
            CheckRecord::WriteResult(r) => r.into(),
        }
    }
}

impl From<QueryRecord> for Check {
    fn from(record: QueryRecord) -> Self {
        record.check(
            |text,
             dataset,
             services,
             requires,
             form,
             ordered,
             reduced,
             calculated,
             result| {
                let statement = Statement { text, dataset, services, requires };
                let expected = ExpectedAnswer {
                    form,
                    ordered,
                    reduced,
                    calculated,
                    result,
                };
                CheckQuestion::Query { statement, expected }
            },
        )
    }
}

impl From<QuestionRecord> for Check {
    fn from(record: QuestionRecord) -> Self {
        record.check(|text, dataset, services, requires| {
            let statement = Statement { text, dataset, services, requires };
            CheckQuestion::QueryFails { statement }
        })
    }
}

impl From<UpdateRecord> for Check {
    fn from(record: UpdateRecord) -> Self {
        record.check(|text, dataset, services, requires, result| {
            let statement = Statement { text, dataset, services, requires };
            CheckQuestion::Update { statement, result }
        })
    }
}

impl From<ChangeRecord> for Check {
    fn from(record: ChangeRecord) -> Self {
        record.check(|text, dataset, services, requires| {
            let statement = Statement { text, dataset, services, requires };
            CheckQuestion::UpdateFails { statement }
        })
    }
}

impl From<WriteResultRecord> for Check {
    fn from(record: WriteResultRecord) -> Self {
        record.check(
            |text,
             dataset,
             services,
             requires,
             form,
             ordered,
             reduced,
             calculated,
             result,
             write_as| {
                let statement = Statement { text, dataset, services, requires };
                let expected = ExpectedAnswer {
                    form,
                    ordered,
                    reduced,
                    calculated,
                    result,
                };
                CheckQuestion::WriteResult { statement, expected, write_as }
            },
        )
    }
}
