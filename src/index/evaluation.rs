//! What a check on a node expression asks.

use {
    super::{DocumentName, IriText, VariableName},
    serde::{Deserialize, Serialize},
};

/// Names a node of a document by a way to it, because a blank node has no name
/// of its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Pointer {
    /// The node where the way starts.
    pub start: IriText,
    /// The predicates to follow, one after the other. From each node there is
    /// exactly one such fact. An empty way ends at the start.
    pub path:  Vec<IriText>,
}

/// A variable that has a value before the evaluation starts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ScopeVariable {
    /// The name, without a `?` or `$`.
    pub name:  VariableName,
    /// The value.
    pub value: Pointer,
}

/// A node expression, and what it is evaluated on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evaluation {
    /// The data. The expression, the focus node and the values of the scope
    /// are nodes of this document too.
    pub data:       DocumentName,
    /// The expression.
    pub expression: Pointer,
    /// The focus node, if there is one.
    pub focus:      Option<Pointer>,
    /// The variables that have a value, sorted by name.
    pub scope:      Vec<ScopeVariable>,
}
