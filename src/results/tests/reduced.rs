//! How often a row may be there with REDUCED.

use super::*;

/// How often a row may be there depends only on the rows that can correspond.
#[test]
fn reduced_counts_each_kind_of_row_on_its_own() {
    let reduced = rules(false, true, &[]);
    let judge = |expected: &[&[&str]], given: &[&[&str]]| {
        rows("x y", expected).compare(&rows("x y", given), &reduced, LIMIT)
    };
    let a = ["_:a", ""];
    let b = ["_:b", ""];
    let [c, d] = [["_:c", ""], ["_:d", ""]];
    // Each of these rows can be exchanged with the other.
    let expected: &[&[&str]] = &[&a, &a, &b];
    for (given, right) in [
        (&[&c[..], &d][..], true),
        (&[&c, &c, &d], true),
        (&[&c, &c, &d, &d], false),
        (&[&c, &c, &c, &d], false),
        (&[&c], false),
    ] {
        let verdict = judge(expected, given);
        assert_eq!(verdict == SAME, right, "{given:?}: {verdict:?}");
        assert!(right || matches!(verdict, RowVerdict::Different(_)));
    }
    // These can't: one has another value. So the row that is there three times
    // doesn't allow the other one twice.
    let one = ["_:a", "<urn:1>"];
    let two = ["_:b", "<urn:2>"];
    let expected: &[&[&str]] = &[&one, &one, &one, &two];
    assert_eq!(judge(expected, &[&one, &one, &two]), SAME);
    let verdict = judge(expected, &[&one, &two, &two]);
    assert!(
        matches!(verdict, RowVerdict::Different(_)),
        "{verdict:?}"
    );
}

/// The rows of a ring look alike, but not every way to exchange them is
/// possible.
#[test]
fn a_reduced_result_can_stay_undecided() {
    let reduced = rules(false, true, &[]);
    let ring = |names: [&str; 4], often: [usize; 4]| {
        let mut cells = Vec::new();
        for (at, often) in often.into_iter().enumerate() {
            let next = names[(at + 1) % 4];
            cells.extend(std::iter::repeat_n([names[at], next], often));
        }
        let cells: Vec<&[&str]> = cells.iter().map(|c| &c[..]).collect();
        rows("x y", &cells)
    };
    let expected = ring(["_:a", "_:b", "_:c", "_:d"], [2, 2, 1, 1]);
    for (often, undecided) in [
        ([2, 1, 2, 1], true),
        ([1, 1, 1, 1], false),
        ([2, 2, 2, 1], false),
    ] {
        let given = ring(["_:p", "_:q", "_:r", "_:s"], often);
        let verdict = expected.compare(&given, &reduced, LIMIT);
        assert_eq!(
            matches!(verdict, RowVerdict::NotDecided(_)),
            undecided,
            "{often:?}: {verdict:?}"
        );
    }
}

/// The rows with `urn:1` share no node with each other, but the rows with
/// `urn:2` make a ring of their nodes. So they can't be exchanged freely.
#[test]
fn a_row_that_shares_its_node_with_another_kind_stays_undecided() {
    let reduced = rules(false, true, &[]);
    let ring = |names: [&str; 4], often: [usize; 4]| {
        let mut cells = Vec::new();
        for (at, often) in often.into_iter().enumerate() {
            let next = names[(at + 1) % 4];
            let one = ["<urn:1>", names[at], ""];
            cells.extend(std::iter::repeat_n(one, often));
            cells.push(["<urn:2>", names[at], next]);
        }
        let cells: Vec<&[&str]> = cells.iter().map(|c| &c[..]).collect();
        rows("kind x y", &cells)
    };
    let expected = ring(["_:a", "_:b", "_:c", "_:d"], [2, 2, 1, 1]);
    // Two rows that are there twice are neighbours in the first ring, and not
    // in this one.
    let given = ring(["_:p", "_:q", "_:r", "_:s"], [2, 1, 2, 1]);
    let verdict = expected.compare(&given, &reduced, LIMIT);
    assert!(
        matches!(verdict, RowVerdict::NotDecided(_)),
        "{verdict:?}"
    );
}
