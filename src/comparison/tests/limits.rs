//! Paths and reports that are large, or that never end.

use super::*;

/// A path of so many levels. Each level uses the next one twice, so its text
/// doubles with each level.
fn doubling(levels: usize) -> String {
    let mut path = String::new();
    for n in 0..levels {
        let next = n + 1;
        let _ = writeln!(
            path,
            "_:l{n} first _:a{n}
             _:l{n} rest _:k{n}
             _:k{n} first _:a{n}
             _:k{n} rest nil
             _:a{n} sh:inversePath _:l{next}"
        );
    }
    REPORT.replace("resultPath :p", "resultPath _:l0") +
        &path +
        &format!("_:l{levels} sh:inversePath :end\n")
}

#[tokio::test]
async fn paths_have_limits() {
    let small = doubling(5);
    assert!(is_same(ResultKind::Report, &small, &small).await);
    for (levels, error) in [
        (30, ResultError::LongPaths(16 * 1024 * 1024)),
        (60, ResultError::DeepPath(100)),
    ] {
        let given = doubling(levels);
        let result = compare(ResultKind::Report, REPORT, &given).await;
        assert_eq!(result, Err(error.clone()));
        assert!(error.is_limit());
    }
}

#[tokio::test]
async fn too_many_facts_are_a_limit() {
    let limit = ComparisonLimit { facts: 30, ..ComparisonLimit::default() };
    let right = facts(REPORT).await;
    let many: String = (0..31).fold(String::new(), |all, n| {
        all + &format!(":a :p{n} :b\n")
    });
    let result = compare_with(
        limit,
        ResultKind::Report,
        &right,
        &facts(&many).await,
    );
    assert_eq!(
        result,
        Err(ResultError::Limit(ComparisonError::Facts {
            limit: 30,
        }))
    );
}

/// So many results. Each has a shape and a path without a name; with the input
/// when `input` is true. The last one is special, as `last` says.
fn large(label: &str, count: usize, input: bool, last: &str) -> String {
    let mut all =
        "_:r type sh:ValidationReport\n_:r sh:conforms false\n".to_owned();
    for n in 0..count {
        let value = if n + 1 == count { last } else { "'same" };
        let _ = writeln!(
            all,
            "_:r sh:result _:{label}{n}
             _:{label}{n} sh:focusNode _:{label}f{n}
             _:{label}{n} sh:value {value}
             _:{label}{n} sh:sourceShape _:{label}s{n}
             _:{label}{n} sh:resultPath _:{label}p{n}
             _:{label}p{n} first :p
             _:{label}p{n} rest _:{label}q{n}
             _:{label}q{n} first :q
             _:{label}q{n} rest nil"
        );
        if input {
            let _ = writeln!(
                all,
                "_:{label}f{n} type :Thing DATA
                 _:{label}s{n} sh:path _:{label}t{n} SHAPES
                 _:{label}t{n} sh:inversePath :p SHAPES"
            );
        }
    }
    all
}

/// The number of steps has a limit that a comparison of each result with each
/// other one would exceed. So a slow way is seen on every machine.
#[tokio::test]
async fn ten_thousand_results_that_look_alike_are_no_problem() {
    let kind = ResultKind::Report;
    // Without optimization, all of them take too long for a test.
    let count = if cfg!(debug_assertions) {
        2_000
    } else {
        10_000
    };
    let limit = ComparisonLimit {
        steps: 200 * count as u64,
        ..ComparisonLimit::default()
    };
    for input in [false, true] {
        let expected = facts(&large("a", count, input, "'last")).await;
        let given = facts(&large("b", count, input, "'last")).await;
        assert_eq!(
            compare_with(limit, kind, &expected, &given),
            Ok(SAME)
        );
        let wrong = facts(&large("b", count, input, "'other")).await;
        let Ok(Verdict::Different(how)) =
            compare_with(limit, kind, &expected, &wrong)
        else {
            panic!("the mistake is not seen")
        };
        assert!(how.lines().count() < 15, "{how}");
        assert!(how.contains("\"last\"") && how.contains("\"other\""));
    }
}
