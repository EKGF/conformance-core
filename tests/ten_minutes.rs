//! A tiny product and its plug-in, for the page "Test your product in ten
//! minutes".

use {
    conformance_core::{
        index::MediaType,
        judge::Answer,
        known::KnownFailures,
        product::{Asked, FactSink, Product, ProductIdentity, Question, Reply},
        rdf::{Fact, FactReader, FactSyntax, Term},
        runner::{Runner, Selection},
        suite::Suite,
    },
    std::{collections::HashSet, process::ExitCode},
};

const TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
const SUBCLASS: &str = "http://www.w3.org/2000/01/rdf-schema#subClassOf";

/// The product: a set of facts and one rule.
#[derive(Default)]
struct TinyRules {
    facts: HashSet<Fact>,
}

impl TinyRules {
    /// If x is a C, and every C is a D, then x is a D.
    fn apply(&mut self) {
        loop {
            let mut new = Vec::new();
            for fact in self.facts.iter().filter(|f| is(&f.predicate, TYPE)) {
                for rule in self.facts.iter().filter(|r| {
                    is(&r.predicate, SUBCLASS) && r.subject == fact.object
                }) {
                    let mut more = fact.clone();
                    more.object = rule.object.clone();
                    new.push(more);
                }
            }
            let before = self.facts.len();
            self.facts.extend(new);
            if self.facts.len() == before {
                return;
            }
        }
    }
}

fn is(term: &Term, iri: &str) -> bool {
    matches!(term, Term::Iri(name) if name.as_str() == iri)
}

/// The plug-in: it translates between the questions and the product.
struct Plugin;

impl Product for Plugin {
    fn identity(&self) -> Option<ProductIdentity> {
        Some(ProductIdentity {
            name:    "tiny-rules".into(),
            version: "0.1.0".into(),
            iri:     None,
        })
    }

    fn reads(&self, media_type: &MediaType) -> bool {
        media_type.as_str() == "application/n-triples"
    }

    async fn answer(&self, question: &Question, facts: &mut FactSink) -> Reply {
        let (Asked::Consistency { premise } |
        Asked::Entailment { premise, .. } |
        Asked::Closure { premise }) = &question.asked
        else {
            return Answer::Unsupported("it only reasons".into()).into();
        };
        let mut product = TinyRules::default();
        let document = premise.open().await.expect("the suite is right");
        let mut reader = FactReader::new(document, FactSyntax::NTriples);
        while let Some(fact) = reader.next().await.expect("the facts are right")
        {
            product.facts.insert(fact);
        }
        product.apply();
        for fact in product.facts {
            if facts.send(fact).await.is_err() {
                break; // Too many facts. The runner knows, and says so.
            }
        }
        Reply::Facts { contradiction: false }
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    let suite = Suite::open_folder("tests/suites/example")
        .await
        .expect("the suite can be opened");
    let known = KnownFailures::open("tests/known-failures/ten-minutes.toml")
        .await
        .expect("the list can be read");
    let rules = Selection::new(&suite, "owl2-rl".parse().expect("a name"))
        .semantics("owl2-rdf-based-semantics".parse().expect("a name"))
        .known_failures(known);
    Runner::new(Plugin)
        .select(rules)
        .reports("target/conformance")
        .main()
        .await
}
