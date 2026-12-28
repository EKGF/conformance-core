//! Tests with a profile that the list of profiles does not have.

mod products;

use {
    conformance_core::{
        Arguments,
        profile::Profile,
        runner::{Runner, Selection},
        suite::Suite,
    },
    products::{Table, copy_example},
    std::fs,
};

#[tokio::test]
async fn an_unlisted_profile_is_run_and_named() {
    let folder = copy_example();
    let index = folder.path().join("index.json");
    let changed = fs::read_to_string(&index)
        .unwrap()
        .replace("\"owl2-rl\"", "\"owl2-rz\"");
    fs::write(&index, changed).unwrap();
    let suite = Suite::open_folder(folder.path()).await.unwrap();
    let unlisted = suite.index().unlisted_profiles();
    let names: Vec<_> = unlisted
        .iter()
        .map(|profile| profile.token.as_str())
        // Without the feature `drafts`, these are not in the list either.
        .filter(|name| !name.starts_with("shacl12-"))
        .collect();
    assert_eq!(names, ["owl2-rz"]);
    let select = |name: &str| Selection::new(&suite, name.parse().unwrap());
    let runner = Runner::new(Table)
        .select(
            select("owl2-rz")
                .semantics("owl2-rdf-based-semantics".parse().unwrap()),
        )
        .select(select("owl2-dl"));
    let outcome = runner.run(&Arguments::from_iter(["test"])).await.unwrap();
    assert_eq!(outcome.results()[0].records.len(), 9);
    let note = "note: the list of profiles does not have \"owl2-rz\"";
    assert_eq!(outcome.summary().matches(note).count(), 1);
    let product = outcome.identity().unwrap();
    let [unlisted, listed] =
        [0, 1].map(|at| outcome.results()[at].to_earl(product));
    assert!(
        unlisted.contains("conf:profile [ dct:identifier \"owl2-rz\" ] ;"),
        "{unlisted}"
    );
    let address = format!("conf:profile <{}>", Profile::OWL2_DL.iri());
    assert!(listed.contains(&address), "{listed}");
}
