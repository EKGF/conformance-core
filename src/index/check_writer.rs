//! Writes a check, with the fields in the order that `docs/index-format.md`
//! gives.

use {
    super::{Check, CheckQuestion, DocumentChoice, Evaluation},
    serde::{Serialize, Serializer, ser::SerializeMap},
};

impl Serialize for Check {
    fn serialize<S: Serializer>(
        &self,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        let mut out = serializer.serialize_map(None)?;
        out.serialize_entry("id", &self.id)?;
        out.serialize_entry("kind", &self.kind())?;
        self.question.write(&mut out)?;
        out.serialize_entry("profiles", &self.profiles)?;
        out.serialize_entry("semantics", &self.semantics)?;
        out.serialize_entry(
            "recognized_datatypes",
            &self.recognized_datatypes,
        )?;
        out.serialize_entry("errata", &self.errata)?;
        out.serialize_entry("corrected", &self.corrected)?;
        out.end()
    }
}

impl CheckQuestion {
    /// The fields of the kind.
    fn write<M: SerializeMap>(&self, out: &mut M) -> Result<(), M::Error> {
        match self {
            Self::Consistent { premise } | Self::Inconsistent { premise } => {
                premise.write("premise", out)
            },
            Self::Entails { premise, goal } |
            Self::NotEntails { premise, goal } |
            Self::Closure { premise, goal } => {
                premise.write("premise", out)?;
                goal.write("goal", out)
            },
            Self::Read { document } | Self::Refuse { document } => {
                out.serialize_entry("document", document)
            },
            Self::Same { documents } => {
                out.serialize_entry("documents", documents)
            },
            Self::Write { document, write_as } => {
                out.serialize_entry("document", document)?;
                out.serialize_entry("write_as", write_as)
            },
            Self::Member { documents, profile } |
            Self::NotMember { documents, profile } => {
                out.serialize_entry("documents", documents)?;
                out.serialize_entry("profile", profile)
            },
            Self::Conforms { data, shapes, disallowed_severities, .. } |
            Self::Violates { data, shapes, disallowed_severities, .. } |
            Self::ValidateFails { data, shapes, disallowed_severities } => {
                out.serialize_entry("data", data)?;
                out.serialize_entry("shapes", shapes)?;
                out.serialize_entry(
                    "disallowed_severities",
                    disallowed_severities,
                )?;
                self.expected().map_or(Ok(()), |(report, _)| {
                    out.serialize_entry("report", report)
                })
            },
            Self::Derive { data, rules, .. } |
            Self::DeriveFails { data, rules } => {
                out.serialize_entry("data", data)?;
                out.serialize_entry("rules", rules)?;
                self.expected().map_or(Ok(()), |(facts, _)| {
                    out.serialize_entry("facts", facts)
                })
            },
            Self::Evaluate { evaluation, ordered, nodes } => {
                evaluation.write(out)?;
                out.serialize_entry("ordered", ordered)?;
                out.serialize_entry("nodes", nodes)
            },
            Self::EvaluateFails { evaluation } => evaluation.write(out),
        }
    }
}

impl DocumentChoice {
    fn write<M: SerializeMap>(
        &self,
        name: &str,
        out: &mut M,
    ) -> Result<(), M::Error> {
        out.serialize_entry(name, &self.normative)?;
        out.serialize_entry(
            &format!("{name}_alternatives"),
            &self.alternatives,
        )
    }
}

impl Evaluation {
    fn write<M: SerializeMap>(&self, out: &mut M) -> Result<(), M::Error> {
        out.serialize_entry("data", &self.data)?;
        out.serialize_entry("expression", &self.expression)?;
        out.serialize_entry("focus", &self.focus)?;
        out.serialize_entry("scope", &self.scope)
    }
}
