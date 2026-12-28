//! Which answers fit which task: the table in `docs/process-protocol.md`,
//! tried with every answer on every check of the example suite.

mod products;

use {
    conformance_core::{
        index::MediaType,
        judge::{Answer, ErratumAnswer, Failure, Grade, Task},
        process::ProcessProduct,
        product::{FactSink, Product, ProductIdentity, Question, Reply},
        runner::{RunOutcome, Runner},
    },
    products::{arguments, every_selection, example},
    std::{collections::BTreeMap, process::Command},
};

const PYTHON: &str = if cfg!(windows) { "python" } else { "python3" };

/// The answers of each task, as the documentation lists them.
fn table() -> BTreeMap<String, Vec<String>> {
    let text = include_str!("../docs/process-protocol.md");
    let names = |cell: &str| -> Vec<String> {
        cell.split('`')
            .skip(1)
            .step_by(2)
            .map(str::to_owned)
            .collect()
    };
    text.lines()
        .skip_while(|line| !line.starts_with("| Task |"))
        .skip(2)
        .take_while(|line| line.starts_with('|'))
        .map(|line| {
            let cells: Vec<&str> = line.trim_matches('|').split('|').collect();
            (names(cells[0]).remove(0), names(cells[3]))
        })
        .collect()
}

async fn run(product: impl Product) -> RunOutcome {
    let suite = example().await;
    let runner = every_selection(&suite)
        .into_iter()
        .fold(Runner::new(product), Runner::select);
    runner.run(&arguments(&[])).await.unwrap()
}

/// The task and the grade of each check.
fn grades(outcome: &RunOutcome) -> Vec<(Task, Grade)> {
    let records = outcome.results().iter().flat_map(|r| &r.records);
    records
        .map(|record| (record.kind.task(), record.result.grade().unwrap()))
        .collect()
}

const fn is_good(grade: Grade) -> bool {
    matches!(
        grade,
        Grade::Passed |
            Grade::PassedNothingFound |
            Grade::Erratum(ErratumAnswer::AsCorrected)
    )
}

#[tokio::test]
async fn only_the_answers_of_a_task_count() {
    let table = table();
    let mut answers: Vec<&String> = table.values().flatten().collect();
    answers.sort_unstable();
    answers.dedup();
    let mut tasks = Vec::new();
    for answer in answers {
        let mut command = Command::new(PYTHON);
        command.args(["-I", "tests/worker/always_worker.py", answer]);
        let outcome = run(ProcessProduct::new(command)).await;
        for (task, grade) in grades(&outcome) {
            if table[&task.to_string()].contains(answer) {
                assert_ne!(
                    grade,
                    Grade::Failed(Failure::AnswerToAnotherQuestion),
                    "{answer} for {task}"
                );
            } else {
                assert!(!is_good(grade), "{answer} for {task}: {grade}");
            }
            tasks.push(task.to_string());
        }
    }
    tasks.sort_unstable();
    tasks.dedup();
    assert!(
        tasks.iter().eq(table.keys()),
        "the example has no check for a task: {tasks:?}"
    );
}

/// Always gives the same answer.
struct Always(Answer);

impl Product for Always {
    fn identity(&self) -> Option<ProductIdentity> { None }

    fn reads(&self, _: &MediaType) -> bool { true }

    fn answer(
        &self,
        _: &Question,
        _: &mut FactSink,
    ) -> impl Future<Output = Reply> {
        std::future::ready(self.0.clone().into())
    }
}

/// A product in Rust could name an answer that only the runner can find out.
#[tokio::test]
async fn a_product_can_not_judge_itself() {
    for answer in [
        Answer::ExpectedResult,
        Answer::OtherResult(String::new()),
        Answer::ExpectedReport { conforms: true },
        Answer::ExpectedReport { conforms: false },
        Answer::NotDecided(String::new()),
    ] {
        for (task, grade) in grades(&run(Always(answer.clone())).await) {
            assert!(
                matches!(
                    grade,
                    Grade::Failed(Failure::ErrorInternal) |
                        Grade::Erratum(ErratumAnswer::Other)
                ),
                "{answer} for {task}: {grade}"
            );
        }
    }
}
