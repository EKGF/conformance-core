//! Tests with a profile that the list of profiles has only as a draft.

mod products;

use conformance_core::Arguments;
use conformance_core::profile::Profile;
use conformance_core::runner::Runner;
use products::{Table, example, selections};

#[tokio::test]
async fn an_unlisted_profile_is_run_and_named() {
    let suite = example().await;
    let unlisted: Vec<_> = suite.index().unlisted_profiles().into_iter().collect();
    let names: Vec<_> = unlisted
        .iter()
        .map(|profile| profile.token.as_str())
        .collect();
    // The other profiles of the example have an address.
    assert_eq!(
        names,
        if cfg!(feature = "drafts") {
            vec![]
        } else {
            vec!["owl2-rl"]
        }
    );
    let [logic, membership, _] = selections(&suite);
    let runner = Runner::new(Table).select(logic).select(membership);
    let outcome = runner.run(&Arguments::from_iter(["test"])).await.unwrap();
    assert_eq!(outcome.results()[0].records.len(), 9);
    let note = "note: the list of profiles does not have \"owl2-rl\"";
    let count = usize::from(!cfg!(feature = "drafts"));
    assert_eq!(outcome.summary().matches(note).count(), count);
    let report = outcome.results()[1].to_earl(outcome.identity().unwrap());
    let address = format!("conf:profile <{}>", Profile::OWL2_DL.iri());
    assert!(report.contains(&address), "{report}");
}
