//! Tests that the page "Test your product in ten minutes" has the code and the
//! list that the test `ten_minutes` runs.

const PAGE: &str = include_str!("../docs/ten-minutes.md");
const CODE: &str = include_str!("ten_minutes.rs");
const KNOWN: &str = include_str!("known-failures/ten-minutes.toml");

/// The code blocks of the page in this language.
fn blocks(language: &str) -> Vec<String> {
    // On Windows a checkout can have other line ends.
    let page = PAGE.replace("\r\n", "\n");
    page.split(&format!("```{language}\n"))
        .skip(1)
        .map(|rest| rest.split("```").next().unwrap().to_owned())
        .collect()
}

#[test]
fn the_page_has_the_code_that_is_tested() {
    let code = CODE
        .replace("\r\n", "\n")
        .replace("tests/suites/example", "suites/example")
        .replace(
            "known-failures/ten-minutes.toml",
            "known-failures.toml",
        );
    // The comment at the start is about this repository.
    let code = code.split_once("\n\n").unwrap().1;
    assert_eq!(blocks("rust"), [code]);
}

#[test]
fn the_page_has_the_list_that_is_tested() {
    let known = KNOWN.replace("\r\n", "\n");
    assert!(blocks("toml").contains(&known));
}
