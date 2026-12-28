//! Products and the recognized datatypes: one that takes any set, and one with
//! a set of its own that answers only where that is safe.

mod products;

use {
    conformance_core::{
        index::MediaType,
        judge::{Answer, Grade},
        product::{FactSink, Product, ProductIdentity, Question, Reply},
        runner::{Runner, Selection},
    },
    products::{arguments, example},
};

const INTEGER: &str = "http://www.w3.org/2001/XMLSchema#integer";

/// Knows that `01` and `1` are the same integer.
struct Numbers {
    /// Whether it always recognizes integers, whatever the question says.
    fixed: bool,
}

impl Product for Numbers {
    fn identity(&self) -> Option<ProductIdentity> { None }

    fn reads(&self, _: &MediaType) -> bool { true }

    #[allow(clippy::unused_async_trait_impl, reason = "nothing to wait for")]
    async fn answer(&self, question: &Question, _: &mut FactSink) -> Reply {
        let asked = question.recognized_datatypes.as_deref().unwrap_or(&[]);
        let integer = asked.iter().any(|datatype| datatype.as_str() == INTEGER);
        let answer = match (integer, self.fixed) {
            (true, _) => Answer::Proved,
            (false, false) => Answer::Refuted,
            // It would find the goal, but that is no answer to this question.
            (false, true) => {
                Answer::Unsupported(format!("always recognizes {INTEGER}"))
            },
        };
        answer.into()
    }
}

async fn grades(fixed: bool) -> Vec<(String, Option<Grade>)> {
    let suite = example().await;
    let rdfs = Selection::new(&suite, "rdfs11".parse().unwrap())
        .semantics("rdfs11".parse().unwrap());
    let runner = Runner::new(Numbers { fixed }).select(rdfs);
    let outcome = runner.run(&arguments(&[])).await.unwrap();
    let records = &outcome.results()[0].records;
    records
        .iter()
        .map(|record| (record.check.to_string(), record.result.grade()))
        .collect()
}

#[tokio::test]
async fn the_right_answer_depends_on_the_datatypes() {
    let entails = ("number-1/entails".to_owned(), Some(Grade::Passed));
    let not = |grade| ("number-1/not-entails".to_owned(), Some(grade));
    assert_eq!(grades(false).await, [
        entails.clone(),
        not(Grade::Passed)
    ]);
    assert_eq!(grades(true).await, [
        entails,
        not(Grade::Unsupported)
    ]);
}
