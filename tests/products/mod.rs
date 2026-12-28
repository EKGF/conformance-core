//! Example products: one that knows nothing, one with a table of answers,
//! and one that goes wrong in a way of choice.

#![allow(dead_code, reason = "each test uses a part of this module")]
#![allow(
    clippy::unused_async_trait_impl,
    reason = "these products have nothing to wait for"
)]

use {
    conformance_core::{
        Arguments,
        index::{CheckKind, MediaType},
        judge::{Answer, ProductErrorKind, Task},
        known::KnownFailures,
        product::{
            Asked,
            FactSink,
            Input,
            Product,
            ProductIdentity,
            Question,
            Reply,
        },
        runner::Selection,
        suite::Suite,
    },
    std::{fs, path::Path},
    tokio::io::AsyncReadExt,
};

/// The example suite.
pub async fn example() -> Suite {
    Suite::open_folder("tests/suites/example").await.unwrap()
}

/// The three selections of the example suite.
pub fn selections(suite: &Suite) -> [Selection; 3] {
    let select =
        |profile: &str| Selection::new(suite, profile.parse().unwrap());
    [
        select("owl2-rl")
            .semantics("owl2-rdf-based-semantics".parse().unwrap()),
        select("owl2-dl"),
        select("rdf11-turtle"),
    ]
}

fn identity(name: &str) -> ProductIdentity {
    ProductIdentity {
        name:    name.to_owned(),
        version: "1.0.0".to_owned(),
        iri:     None,
    }
}

/// Accepts everything and finds nothing. It still passes some checks.
#[derive(Debug)]
pub struct Nothing;

impl Product for Nothing {
    fn identity(&self) -> Option<ProductIdentity> { Some(identity("nothing")) }

    fn reads(&self, _: &MediaType) -> bool { true }

    async fn answer(&self, question: &Question, _: &mut FactSink) -> Reply {
        match question.task() {
            Task::Consistency | Task::Entailment | Task::Reading => {
                Reply::Facts { contradiction: false }
            },
            other => Answer::Unsupported(format!("no {other}")).into(),
        }
    }
}

/// A row of the table: the task, a text in the first document, a text in the
/// goal or second document, and the reply.
type Row = (Task, &'static str, &'static str, Canned);

#[derive(Debug, Clone, Copy)]
enum Canned {
    Is(fn() -> Answer),
    Facts(&'static str),
    Contradiction,
}

const TABLE: &[Row] = &[
    (Task::Consistency, "disjointWith", "", Canned::Contradiction),
    (Task::Consistency, "", "", Canned::Is(|| Answer::Consistent)),
    (
        Task::Entailment,
        "Tom",
        "example:Dog",
        Canned::Is(|| Answer::Refuted),
    ),
    (
        Task::Entailment,
        "Tom",
        "example:Animal> .\n<urn",
        Canned::Is(|| Answer::NotDerived),
    ),
    (
        Task::Entailment,
        "likes",
        "Fish> <urn:example:likes",
        Canned::Is(|| Answer::Refuted),
    ),
    (
        Task::Entailment,
        "likes",
        "",
        Canned::Facts(
            "<urn:example:Tom> <urn:example:likes> <urn:example:Fish> .\n\
             <urn:example:Fish> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <urn:example:Food> .\n",
        ),
    ),
    (Task::Entailment, "Tom", "", Canned::Is(|| Answer::Proved)),
    (
        Task::Closure,
        "",
        "",
        Canned::Facts(
            "<urn:example:Cat> <http://www.w3.org/2000/01/rdf-schema#subClassOf> <urn:example:Animal> .\n\
             _:b0 <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <urn:example:Cat> .\n\
             _:b0 <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <urn:example:Animal> .\n",
        ),
    ),
    (Task::Reading, "Fish", "", Canned::Is(|| Answer::Accepted)),
    (Task::Reading, "", "", Canned::Is(|| Answer::Refused)),
    (Task::Sameness, "", "", Canned::Is(|| Answer::Same)),
    (Task::Writing, "", "", Canned::Is(|| Answer::Same)),
    (
        Task::Membership,
        "Animal",
        "ns#type",
        Canned::Is(|| Answer::NotMember),
    ),
    (
        Task::Membership,
        "Animal",
        "",
        Canned::Is(|| Answer::Member),
    ),
];

/// Knows the right answer to every question of the example suite.
#[derive(Debug)]
pub struct Table;

impl Table {
    async fn text(input: Option<&Input>) -> String {
        let mut text = String::new();
        if let Some(input) = input {
            input
                .open()
                .await
                .unwrap()
                .read_to_string(&mut text)
                .await
                .unwrap();
        }
        text
    }
}

impl Product for Table {
    fn identity(&self) -> Option<ProductIdentity> { Some(identity("table")) }

    fn reads(&self, media_type: &MediaType) -> bool {
        ["text/turtle", "application/n-triples"].contains(&media_type.as_str())
    }

    async fn answer(&self, question: &Question, facts: &mut FactSink) -> Reply {
        let (first, second) = match &question.asked {
            Asked::Consistency { premise } | Asked::Closure { premise } => {
                (premise, None)
            },
            Asked::Entailment { premise, goal } => (premise, goal.as_ref()),
            Asked::Reading { document } | Asked::Writing { document, .. } => {
                (document, None)
            },
            Asked::Sameness { documents } => {
                (&documents[0], Some(&documents[1]))
            },
            Asked::Membership { documents, .. } => {
                (&documents[0], documents.get(1))
            },
            other => return Answer::Unsupported(format!("{other:?}")).into(),
        };
        let (first, second) = (
            Self::text(Some(first)).await,
            Self::text(second).await,
        );
        let row = TABLE.iter().find(|(task, one, two, _)| {
            *task == question.task() &&
                first.contains(one) &&
                second.contains(two)
        });
        match row.map(|(.., canned)| *canned) {
            None => Answer::Unsupported("not in the table".to_owned()).into(),
            Some(Canned::Is(answer)) => answer().into(),
            Some(Canned::Contradiction) => Reply::Facts { contradiction: true },
            Some(Canned::Facts(text)) => {
                facts.send_all(text.as_bytes()).await.unwrap();
                Reply::Facts { contradiction: false }
            },
        }
    }
}

/// A way to go wrong.
#[derive(Debug, Clone, Copy)]
pub enum Trouble {
    /// A panic.
    Panic,
    /// Waits for ever, but can be stopped.
    Wait,
    /// Works for ever and never gives control back.
    Loop,
    /// Stops with an error.
    Error(ProductErrorKind),
    /// Answers another question.
    OtherAnswer,
    /// Sends the wrong facts.
    WrongFacts,
}

/// Goes wrong at every question.
#[derive(Debug)]
pub struct Troubled(pub Trouble);

impl Product for Troubled {
    fn identity(&self) -> Option<ProductIdentity> { None }

    fn reads(&self, _: &MediaType) -> bool { true }

    async fn answer(&self, _: &Question, facts: &mut FactSink) -> Reply {
        match self.0 {
            Trouble::Panic => panic!("on purpose"),
            Trouble::Wait => std::future::pending().await,
            Trouble::Loop => {
                loop {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
            },
            Trouble::Error(kind) => Answer::error(kind, "on purpose").into(),
            Trouble::OtherAnswer => Answer::Member.into(),
            Trouble::WrongFacts => {
                facts
                    .send_all(&b"<urn:a> <urn:b> <urn:c> .\n"[..])
                    .await
                    .unwrap();
                Reply::Facts { contradiction: false }
            },
        }
    }
}

/// A copy of the example suite, to damage.
pub fn copy_example() -> tempfile::TempDir {
    fn copy(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap().map(Result::unwrap) {
            let target = to.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                copy(&entry.path(), &target);
            } else {
                fs::copy(entry.path(), target).unwrap();
            }
        }
    }
    let folder = tempfile::tempdir().unwrap();
    copy(Path::new("tests/suites/example"), folder.path());
    folder
}

pub fn arguments(more: &[&str]) -> Arguments {
    Arguments::from_iter(["test", "--test-threads=2"].iter().chain(more))
}

pub fn known(entries: &[(&str, &str)]) -> KnownFailures {
    let entry = |(check, result): &(&str, &str)| {
        [
            "[[failure]]",
            &format!("check = \"{check}\""),
            &format!("result = \"{result}\""),
            "reason = \"r\"
",
        ]
        .join(
            "
",
        )
    };
    let text: String = entries.iter().map(entry).collect();
    KnownFailures::from_toml(&text).unwrap()
}

/// Only the consistency checks of the example suite: one of each kind.
pub async fn consistency() -> Selection {
    let [logic, ..] = selections(&example().await);
    logic.kinds([CheckKind::Consistent, CheckKind::Inconsistent])
}
