"""The numbers of results that a run should have."""
from __future__ import annotations

import shutil

import pytest
from conftest import SETTINGS, Folder

RIGHT = (
    ("consistent", "passed-nothing-found", 1),
    ("inconsistent", "passed", 1),
    ("entails", "passed", 3),
    ("entails", "erratum-as-corrected", 1),
    ("not-entails", "passed-nothing-found", 2),
    ("closure", "passed", 1),
)
WRONG = tuple((kind, result, 1 if number == 3 else number) for kind, result, number in RIGHT)
MESSAGE = (
    '*conformance.toml::logic: error: example::owl2-rl::owl2-rdf-based-semantics: 3 checks of the '
    'kind entails have the result "passed", and not 1'
)
PARALLEL = pytest.mark.parametrize("parallel", [(), ("-n", "2")], ids=["alone", "xdist"])


@PARALLEL
def test_the_right_numbers_pass_and_say_nothing(folder: Folder, parallel: tuple[str, ...]) -> None:
    folder.expected(*RIGHT)
    result = folder.pytest(*parallel)
    result.assert_outcomes(passed=8, skipped=1)
    assert result.ret == pytest.ExitCode.OK
    result.stdout.no_fnmatch_line("*expected results*")


@PARALLEL
def test_a_wrong_number_fails_although_each_test_passes(
    folder: Folder, parallel: tuple[str, ...]
) -> None:
    folder.expected(*WRONG)
    result = folder.pytest(*parallel)
    result.assert_outcomes(passed=8, skipped=1)
    assert result.ret == pytest.ExitCode.TESTS_FAILED
    lines = [line for line in result.stdout.lines if "error: example" in line]
    # Only one process compares.
    assert len(lines) == 1
    result.stdout.fnmatch_lines([MESSAGE])


def test_a_result_that_is_not_listed_fails_its_test(folder: Folder) -> None:
    folder.worker("raise Unsupported('no chains')")
    folder.pytest("-k", "clash-1/inconsistent").assert_outcomes(skipped=1)
    folder.expected(*RIGHT)
    result = folder.pytest("-k", "clash-1/inconsistent")
    result.assert_outcomes(failed=1)
    result.stdout.fnmatch_lines(["*is not one of the expected results: not supported*"])


@PARALLEL
@pytest.mark.parametrize("part", [("-k", "chain-1"), ("conformance.toml::logic::chain-1/entails",)])
def test_some_checks_are_not_compared(
    folder: Folder, part: tuple[str, ...], parallel: tuple[str, ...]
) -> None:
    folder.expected(*WRONG)
    result = folder.pytest(*part, *parallel)
    assert result.ret == pytest.ExitCode.OK
    result.stdout.fnmatch_lines(["*of 9 checks ran, so the numbers of results were not compared"])


def test_the_last_failures_are_not_compared(folder: Folder) -> None:
    folder.expected(*WRONG)
    keep = ("-p", "cacheprovider")
    worker = (folder.path / "example_class.py").read_text(encoding="utf-8")
    folder.worker("return Answer.NOT_DERIVED")
    assert folder.pytest(*keep).ret == pytest.ExitCode.TESTS_FAILED
    (folder.path / "example_class.py").write_text(worker, encoding="utf-8")
    result = folder.pytest(*keep, "--lf")
    assert result.ret == pytest.ExitCode.OK
    result.stdout.fnmatch_lines(["*so the numbers of results were not compared"])


def test_a_known_failure_is_not_in_the_numbers(folder: Folder) -> None:
    folder.worker("return Answer.NOT_DERIVED")
    folder.known(*(
        (f"{case}/entails", "nothing-found", "no rules yet")
        for case in ("chain-1", "import-1", "something-1")
    ))
    folder.settings((folder.path / "conformance.toml").read_text("utf-8") + 'kinds = ["entails"]\n')
    folder.expected(("entails", "erratum-as-corrected", 1))
    result = folder.pytest()
    result.assert_outcomes(xfailed=3, skipped=1)
    assert result.ret == pytest.ExitCode.OK
    result.stdout.no_fnmatch_line("*expected results*")


@PARALLEL
def test_the_same_configuration_twice_is_counted_apart(
    folder: Folder, parallel: tuple[str, ...]
) -> None:
    """Two folders with the same names, of which one has a wrong number."""
    folder.expected(*RIGHT)
    for name in ("one", "two"):
        (folder.path / name).mkdir()
        for file in ("suite", "conformance.toml", "expected.toml", "example_class.py"):
            source = folder.path / file
            copy = shutil.copytree if source.is_dir() else shutil.copy
            copy(source, folder.path / name / file)
    result = folder.pytest("one", "two", *parallel)
    result.assert_outcomes(passed=16, skipped=2)
    assert result.ret == pytest.ExitCode.OK
    result.stdout.fnmatch_lines_random([
        "one/conformance.toml::logic: example-class 1.0.0",
        "two/conformance.toml::logic: example-class 1.0.0",
    ])
    folder.expected(*WRONG)
    shutil.copy(folder.path / "expected.toml", folder.path / "two")
    result = folder.pytest("one", "two", *parallel)
    assert result.ret == pytest.ExitCode.TESTS_FAILED
    result.stdout.fnmatch_lines(["two/conformance.toml::logic: error: *"])
    result.stdout.no_fnmatch_line("one/conformance.toml::logic: error: *")


def test_a_check_that_runs_twice_counts_once(folder: Folder) -> None:
    folder.expected(*RIGHT)
    result = folder.pytest("--keep-duplicates", "conformance.toml", "conformance.toml")
    result.assert_outcomes(passed=16, skipped=2)
    assert result.ret == pytest.ExitCode.OK


def test_two_runs_of_a_file_have_their_own_numbers(folder: Folder) -> None:
    folder.expected(*RIGHT)
    text = (folder.path / "conformance.toml").read_text(encoding="utf-8")
    second = SETTINGS.replace('"logic"', '"entails"') + 'kinds = ["entails"]\n'
    folder.settings(text + second + 'expected_results = "second.toml"\n')
    (folder.path / "second.toml").write_text(
        '[[expected]]\nkind = "entails"\nresult = "passed"\nchecks = 4\n'
        '[[expected]]\nkind = "entails"\nresult = "erratum-as-corrected"\nchecks = 1\n',
        encoding="utf-8",
    )
    result = folder.pytest()
    assert result.ret == pytest.ExitCode.TESTS_FAILED
    result.stdout.fnmatch_lines(["conformance.toml::entails: error: *, and not 4"])
    result.stdout.no_fnmatch_line("conformance.toml::logic: error: *")


def test_a_wrong_file_is_named(folder: Folder) -> None:
    folder.expected(("entails", "failed", 1))
    result = folder.pytest("-k", "chain-1/entails")
    result.assert_outcomes(failed=1)
    result.stdout.fnmatch_lines(["*the results are passed, *, and not failed*"])
