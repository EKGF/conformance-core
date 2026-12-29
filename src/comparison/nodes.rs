//! A list of nodes: the values of `rdf:_1`, `rdf:_2` and so on of one subject.

use {
    super::{ResultError, values::Values},
    crate::{
        index::IriText,
        rdf::{BlankLabel, Fact, FactSet, Term},
    },
};

const MEMBER: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#_";
/// The subject of each list, so that a product can choose its own.
const LIST: &str = "urn:conformance:nodes";

/// The fact for the node at a place in a list. The first place is 1.
pub(crate) fn node_fact(place: usize, node: Term) -> Fact {
    Fact::new(
        IriText::constant(LIST),
        IriText::constant(&format!("{MEMBER}{place}")),
        node,
    )
}

/// The nodes in their order.
fn nodes(facts: &FactSet) -> Result<Vec<&Term>, ResultError> {
    let mut places = vec![None; facts.len()];
    let mut subject = None;
    for fact in facts.iter() {
        let place = match (&fact.predicate, &fact.graph) {
            (Term::Iri(iri), None) => {
                iri.as_str()
                    .strip_prefix(MEMBER)
                    .filter(|digits| !digits.starts_with(['0', '+']))
                    .and_then(|digits| digits.parse::<usize>().ok())
            },
            _ => None,
        };
        let place = place
            .and_then(|place| places.get_mut(place.checked_sub(1)?))
            .filter(|_| *subject.get_or_insert(&fact.subject) == &fact.subject)
            .ok_or(ResultError::Nodes)?;
        // There are as many places as facts, so a place that is there twice
        // leaves another one empty.
        *place = Some(&fact.object);
    }
    places
        .into_iter()
        .collect::<Option<_>>()
        .ok_or(ResultError::Nodes)
}

/// The nodes as facts that are the same for the same list. When the order
/// doesn't count, each node still counts as often as it is there. With
/// `values`, literals with the same datatype and value are the same.
pub(super) fn view(
    facts: &FactSet,
    ordered: bool,
    mut values: Option<&mut Values>,
) -> Result<Vec<Fact>, ResultError> {
    let list = nodes(facts)?.into_iter().enumerate();
    Ok(list
        .map(|(at, node)| {
            let node = values
                .as_mut()
                .map_or_else(|| node.clone(), |values| values.first(node));
            if ordered {
                node_fact(at + 1, node)
            } else {
                let mut fact = node_fact(1, node);
                fact.subject = BlankLabel::made(format!("#node-{at}")).into();
                fact
            }
        })
        .collect())
}
