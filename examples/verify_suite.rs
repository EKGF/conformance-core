//! Reads a suite, compares every checksum, and shows how many checks of each
//! kind there are.
//!
//! `cargo run --example verify_suite -- <folder>`

use {
    conformance_core::{
        index::{CheckKind, Index},
        suite::Suite,
    },
    std::{error::Error, path::PathBuf},
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let folder = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .ok_or("give the folder of a suite")?,
    );
    let suite = Suite::open_folder(&folder).await?;
    suite.verify().await?;
    let index = suite.index();
    if tokio::fs::read(folder.join(Index::FILE_NAME)).await? !=
        index.to_json()?.as_bytes()
    {
        return Err(
            "the index is right, but not written in the one way it must be"
                .into(),
        );
    }
    println!("{}: {} cases", index.suite.id, index.cases.len());
    let checks = || index.cases.iter().flat_map(|case| &case.checks);
    for kind in CheckKind::ALL {
        let count = checks().filter(|check| check.kind() == kind).count();
        let errata = checks()
            .filter(|c| c.kind() == kind && !c.errata.is_empty())
            .count();
        println!("{kind:>13} {count:5} checks, {errata} with errata");
    }
    for unlisted in index.unlisted_profiles() {
        println!("note: {unlisted}");
    }
    Ok(())
}
