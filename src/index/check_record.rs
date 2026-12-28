//! How a check is written in the file.
//!
//! Each kind has its own record, so an unknown field, or a field of another
//! kind, is an error.

use {
    super::{
        CheckId,
        CheckKind,
        DocumentName,
        ErratumId,
        Evaluation,
        IriText,
        MediaType,
        Pointer,
        ScopeVariable,
        check::{Check, CheckQuestion, DocumentChoice},
    },
    crate::profile::ProfileToken,
    serde::Deserialize,
};

/// A check in the file. The field `kind` says which other fields it has.
#[derive(Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema), schemars(rename = "Check"))]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub(super) enum CheckRecord {
    /// The premise is consistent.
    Consistent(PremiseRecord),
    /// The premise is inconsistent.
    Inconsistent(PremiseRecord),
    /// The goal follows from the premise.
    Entails(GoalRecord),
    /// The goal does not follow from the premise.
    NotEntails(GoalRecord),
    /// The goal is exactly the set of facts that the product gives for the
    /// premise.
    Closure(GoalRecord),
    /// The document is right and can be read.
    Read(DocumentRecord),
    /// The document is wrong and must be refused.
    Refuse(DocumentRecord),
    /// Two documents have the same content.
    Same(SameRecord),
    /// The document, written in a syntax and read again, has the same content.
    Write(WriteRecord),
    /// The documents are in the profile.
    Member(MemberRecord),
    /// The documents are not in the profile.
    NotMember(MemberRecord),
    /// The data conforms to the shapes.
    Conforms(ReportRecord),
    /// The data doesn't conform to the shapes.
    Violates(ReportRecord),
    /// The shapes can't be used.
    ValidateFails(ValidationRecord),
    /// The rules give these facts.
    Derive(DeriveRecord),
    /// The rules can't be used.
    DeriveFails(RulesRecord),
    /// The expression gives these nodes.
    Evaluate(EvaluateRecord),
    /// The expression can't be evaluated.
    EvaluateFails(ExpressionRecord),
}

/// Declares the record of one or more kinds: its own fields, and those of all
/// checks.
macro_rules! record {
    ($name:ident { $($(#[$meta:meta])* $field:ident: $type:ty,)* }) => {
        #[derive(Deserialize)]
        #[cfg_attr(test, derive(schemars::JsonSchema))]
        #[serde(deny_unknown_fields)]
        pub(super) struct $name {
            /// The id of the check: the id of the case, a `/` and a name.
            id: CheckId,
            $($(#[$meta])* $field: $type,)*
            /// The profiles that this check belongs to.
            profiles: Vec<ProfileToken>,
            /// The semantics that it holds for. Empty when meaning plays no part.
            semantics: Vec<ProfileToken>,
            /// Exactly these datatypes are recognized, besides those that the semantics always
            /// requires. Sorted. Null when the semantics has no such parameter or fixes the set
            /// itself, and for all kinds without a premise.
            #[serde(deserialize_with = "super::nullable")]
            #[cfg_attr(test, schemars(with = "super::nullable::Nullable<Vec<IriText>>"))]
            recognized_datatypes: Option<Vec<IriText>>,
            /// Known mistakes in this check.
            errata: Vec<ErratumId>,
            /// For a check with errata: the kind that is right, or null when nobody can say.
            #[serde(deserialize_with = "super::nullable")]
            #[cfg_attr(test, schemars(with = "super::nullable::Nullable<CheckKind>"))]
            corrected: Option<CheckKind>,
        }

        impl $name {
            fn check(self, question: impl FnOnce($($type),*) -> CheckQuestion) -> Check {
                Check {
                    id: self.id,
                    question: question($(self.$field),*),
                    profiles: self.profiles,
                    semantics: self.semantics,
                    recognized_datatypes: self.recognized_datatypes,
                    errata: self.errata,
                    corrected: self.corrected,
                }
            }
        }
    };
}

record!(PremiseRecord {
    /// The facts and axioms.
    premise: DocumentName,
    /// The premise in other syntaxes.
    premise_alternatives: Vec<DocumentName>,
});
record!(GoalRecord {
    /// The facts and axioms.
    premise: DocumentName,
    /// The premise in other syntaxes.
    premise_alternatives: Vec<DocumentName>,
    /// What does or does not follow.
    goal: DocumentName,
    /// The goal in other syntaxes.
    goal_alternatives: Vec<DocumentName>,
});
record!(DocumentRecord {
    /// The document to read.
    document: DocumentName,
});
record!(SameRecord {
    /// The two documents.
    documents: [DocumentName; 2],
});
record!(WriteRecord {
    /// The document to read first.
    document: DocumentName,
    /// The syntax to write.
    write_as: MediaType,
});
record!(MemberRecord {
    /// All documents that the label covers.
    documents: Vec<DocumentName>,
    /// The profile that the documents are in, or not.
    profile: ProfileToken,
});
record!(ReportRecord {
    /// The data.
    data: DocumentName,
    /// The shapes. This can be the same document.
    shapes: DocumentName,
    /// Results of these severities make the data not conform. Sorted. Null when the standard says
    /// which.
    #[serde(deserialize_with = "super::nullable")]
    #[cfg_attr(test, schemars(with = "super::nullable::Nullable<Vec<IriText>>"))]
    disallowed_severities: Option<Vec<IriText>>,
    /// The expected report.
    report: DocumentName,
});
record!(ValidationRecord {
    /// The data.
    data: DocumentName,
    /// The shapes. This can be the same document.
    shapes: DocumentName,
    /// Results of these severities make the data not conform. Sorted. Null when the standard says
    /// which.
    #[serde(deserialize_with = "super::nullable")]
    #[cfg_attr(test, schemars(with = "super::nullable::Nullable<Vec<IriText>>"))]
    disallowed_severities: Option<Vec<IriText>>,
});
record!(DeriveRecord {
    /// The data.
    data:  DocumentName,
    /// The rules. This can be the same document.
    rules: DocumentName,
    /// Exactly the facts that are new.
    facts: DocumentName,
});
record!(RulesRecord {
    /// The data.
    data:  DocumentName,
    /// The rules. This can be the same document.
    rules: DocumentName,
});
record!(EvaluateRecord {
    /// The data.
    data: DocumentName,
    /// The expression, as a node of the data.
    expression: Pointer,
    /// The focus node, or null.
    #[serde(deserialize_with = "super::nullable")]
    #[cfg_attr(test, schemars(with = "super::nullable::Nullable<Pointer>"))]
    focus: Option<Pointer>,
    /// The variables that have a value. Sorted by name.
    scope: Vec<ScopeVariable>,
    /// Whether the order of the nodes counts.
    ordered: bool,
    /// Exactly the nodes that the expression gives.
    nodes: DocumentName,
});
record!(ExpressionRecord {
    /// The data.
    data: DocumentName,
    /// The expression, as a node of the data.
    expression: Pointer,
    /// The focus node, or null.
    #[serde(deserialize_with = "super::nullable")]
    #[cfg_attr(test, schemars(with = "super::nullable::Nullable<Pointer>"))]
    focus: Option<Pointer>,
    /// The variables that have a value. Sorted by name.
    scope: Vec<ScopeVariable>,
});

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
                r.check(|data, expression, focus, scope, ordered, nodes| {
                    let evaluation =
                        Evaluation { data, expression, focus, scope };
                    Q::Evaluate { evaluation, ordered, nodes }
                })
            },
            CheckRecord::EvaluateFails(r) => {
                r.check(|data, expression, focus, scope| {
                    let evaluation =
                        Evaluation { data, expression, focus, scope };
                    Q::EvaluateFails { evaluation }
                })
            },
        }
    }
}

#[cfg(test)]
impl schemars::JsonSchema for Check {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        CheckRecord::schema_name()
    }

    fn json_schema(
        generator: &mut schemars::SchemaGenerator,
    ) -> schemars::Schema {
        CheckRecord::json_schema(generator)
    }
}
