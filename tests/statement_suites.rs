//! Tests of suites with queries and updates: damaged ones, those of others, and
//! what a process gets out of them.

mod products;

use {
    conformance_core::{
        judge::Answer,
        process::ProcessProduct,
        product::Product,
        runner::{CheckResult, RunOutcome, Runner, Selection},
        suite::Suite,
    },
    products::{Table, arguments, copy_example, statement_selections},
    std::{fs, process::Command},
};

const PYTHON: &str = if cfg!(windows) { "python" } else { "python3" };

async fn run_all(product: impl Product, suite: &Suite) -> RunOutcome {
    let runner = statement_selections(suite)
        .into_iter()
        .fold(Runner::new(product), Runner::select);
    runner.run(&arguments(&[])).await.unwrap()
}

/// The endpoints with their data and the features that a query needs reach the
/// process.
#[tokio::test]
async fn a_process_gets_the_services_and_the_features() {
    const SERVICES: &str = "\"services\": [],\n          \"requires\": []";
    let folder = copy_example();
    let index = folder.path().join("index.json");
    let text = fs::read_to_string(&index).unwrap();
    assert!(text.contains(SERVICES));
    let text = text.replacen(
        SERVICES,
        "\"services\": [{\"endpoint\": \"urn:example:endpoint\", \"dataset\": \
         [{\"graph\": \"urn:example:g\", \"document\": \"friends\"}]}], \
         \"requires\": [\"urn:example:feature\"]",
        1,
    );
    fs::write(&index, text).unwrap();
    let suite = Suite::open_folder(folder.path()).await.unwrap();
    let mut command = Command::new(PYTHON);
    command.args(["-I", "tests/worker/statement_worker.py", "tell"]);
    let outcome = run_all(ProcessProduct::new(command), &suite).await;
    let records = outcome.results().iter().flat_map(|r| &r.records);
    let told = records.filter_map(|record| {
        match &record.result {
            CheckResult::Graded {
                answer: Answer::Unsupported(why), ..
            } => Some(why.as_str()),
            _ => None,
        }
    });
    let told: Vec<_> =
        told.filter(|why| !why.starts_with("[[], []]")).collect();
    let path = folder.path().join("cases/query-1/friends.nt");
    let friends = serde_json::to_string(&fs::read_to_string(path).unwrap());
    let expected = format!(
        "[[[\"urn:example:endpoint\", [[\"urn:example:g\", {}]]]], \
         [\"urn:example:feature\"]]",
        friends.unwrap()
    );
    assert_eq!(
        told.iter().filter(|why| **why == expected).count(),
        1,
        "{told:?} {expected}"
    );
}

/// A wrong expected result is never the fault of a product.
#[tokio::test]
async fn a_damaged_result_is_the_fault_of_the_suite() {
    for (from, to, says) in [
        (
            "\"calculated\": [\n                \"half\"",
            "\"calculated\": [\n                \"whole\"",
            "no column ?whole",
        ),
        (
            "\"result\": \"ask-result\"",
            "\"result\": \"rows-result\"",
            "another form",
        ),
    ] {
        let folder = copy_example();
        let index = folder.path().join("index.json");
        let text = fs::read_to_string(&index).unwrap();
        let from = from.replace("                \"", "            \"");
        let to = to.replace("                \"", "            \"");
        assert!(text.contains(&from), "{from}");
        fs::write(&index, text.replace(&from, &to)).unwrap();
        let suite = Suite::open_folder(folder.path()).await.unwrap();
        let outcome = run_all(Table, &suite).await;
        assert!(outcome.has_failed());
        let records = outcome.results()[0].records.iter();
        let whys: Vec<&String> = records
            .filter_map(|record| {
                match &record.result {
                    CheckResult::NotJudged(why) => Some(why),
                    CheckResult::Graded { .. } => None,
                }
            })
            .collect();
        assert_eq!(whys.len(), 1);
        assert!(whys[0].contains(says), "{}", whys[0]);
    }
}

/// The suites of `sparql-conformance`, when their folder is given: every
/// expected result can be read.
#[tokio::test]
async fn other_suites_can_be_used() {
    let Some(folder) = std::env::var_os("CONFORMANCE_SUITES") else {
        return;
    };
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let suite = Suite::open_folder(&path).await.unwrap();
        let mut profiles: Vec<_> = suite
            .index()
            .cases
            .iter()
            .flat_map(|case| &case.checks)
            .flat_map(|check| &check.profiles)
            .cloned()
            .collect();
        profiles.sort();
        profiles.dedup();
        let mut runner = Runner::new(Table);
        for profile in profiles {
            runner = runner.select(Selection::new(&suite, profile));
        }
        let outcome = runner.run(&arguments(&[])).await.unwrap();
        let mut counts = [0; 2];
        for record in outcome.results().iter().flat_map(|r| &r.records) {
            match &record.result {
                CheckResult::NotJudged(why) => {
                    panic!("{}: {why}", record.check)
                },
                CheckResult::Graded { .. } => counts[0] += 1,
            }
            counts[1] += 1;
        }
        println!("{}: {counts:?}", path.display());
    }
}
