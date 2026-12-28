"""The plug-in: each check is a test, and the judge decides."""
from __future__ import annotations

import json
import sys

import pytest
from conftest import SETTINGS, Folder

ENTAILS = "conformance.toml::logic::chain-1/entails"


def test_each_check_is_a_test(folder: Folder) -> None:
    result = folder.pytest("-v", "-rs")
    # 9 checks, and the one with the erratum says nothing about the product.
    result.assert_outcomes(passed=8, skipped=1)
    result.stdout.fnmatch_lines([
        f"{ENTAILS} PASSED*",
        "SKIPPED*erratum, answer as corrected",
    ])


def test_the_table_shows_what_passed_by_finding_nothing(folder: Folder) -> None:
    result = folder.pytest()
    result.stdout.fnmatch_lines([
        "logic: example-class 1.0.0",
        "kind of check  checks  passed  nothing found  failed *",
        "consistent          1       0              1       0 *",
    ])


def test_one_check_can_be_chosen_by_its_name(folder: Folder) -> None:
    folder.pytest(ENTAILS).assert_outcomes(passed=1)
    folder.pytest("-k", "chain-1").assert_outcomes(passed=3)


def test_the_kinds_can_be_chosen(folder: Folder) -> None:
    folder.settings(SETTINGS + 'kinds = ["entails", "closure"]\n')
    folder.pytest().assert_outcomes(passed=4, skipped=1)


def test_a_failure_shows_the_words_of_the_judge(folder: Folder) -> None:
    folder.worker("return Facts([])")
    result = folder.pytest(ENTAILS)
    result.assert_outcomes(failed=1)
    result.stdout.fnmatch_lines(["failed: nothing-found", "the check expects: entails", "*missing"])


def test_a_known_failure_is_an_expected_failure(folder: Folder) -> None:
    folder.worker("return Facts([])")
    folder.known(("chain-1/entails", "nothing-found", "no rules yet"))
    result = folder.pytest(ENTAILS, "-rx")
    result.assert_outcomes(xfailed=1)
    result.stdout.fnmatch_lines(["*known failure (nothing-found): no rules yet"])
    folder.pytest(ENTAILS, "--runxfail").assert_outcomes(failed=1)


def test_a_known_failure_that_passes_makes_the_run_fail(folder: Folder) -> None:
    folder.known(("chain-1/entails", "nothing-found", "no rules yet"))
    result = folder.pytest(ENTAILS)
    result.assert_outcomes(failed=1)
    result.stdout.fnmatch_lines(["*Remove it from the list"])


def test_a_known_failure_that_fails_in_another_way_makes_the_run_fail(folder: Folder) -> None:
    folder.worker("raise ValueError('new')")
    folder.known(("chain-1/entails", "nothing-found", "no rules yet"))
    result = folder.pytest(ENTAILS)
    result.assert_outcomes(failed=1)
    result.stdout.fnmatch_lines(["*error-internal instead of nothing-found"])


def test_what_the_worker_does_not_do_is_skipped(folder: Folder) -> None:
    folder.worker("raise Unsupported('no chains')")
    result = folder.pytest("-rs", "-k", "chain-1 or closure-1")
    # The two about entailment, and closure, for which there is no method at all.
    result.assert_outcomes(passed=1, skipped=3)
    result.stdout.fnmatch_lines(["*no chains"])


def test_a_crash_fails_one_check_and_the_next_one_goes_on(folder: Folder) -> None:
    folder.worker("print('the engine is broken'); os.kill(os.getpid(), 9)")
    result = folder.pytest("-k", "clash-1 or consistent")
    result.assert_outcomes(passed=1, failed=1)
    result.stdout.fnmatch_lines(["failed: crash", "*the engine is broken*"])


def test_a_product_that_hangs_fails_in_time(folder: Folder) -> None:
    folder.worker("time.sleep(600)")
    folder.settings(SETTINGS.replace("time_limit = 5", "time_limit = 0.5"))
    result = folder.pytest("-k", "clash-1 or consistent")
    result.assert_outcomes(passed=1, failed=1)
    result.stdout.fnmatch_lines(["failed: time-limit", "*0.5 s*"])


def test_a_list_of_known_failures_that_is_wrong_is_an_error(folder: Folder) -> None:
    folder.known(("no-such/check", "crash", "a typing mistake"))
    result = folder.pytest(ENTAILS)
    result.assert_outcomes(failed=1)
    result.stdout.fnmatch_lines(["*no-such/check, which is not in the suite*"])


@pytest.mark.parametrize(("text", "message"), [
    ("[[run]]\nname = 'x'\n", "*the field suite is missing"),
    (SETTINGS + "speed = 1\n", "*unknown fields: speed"),
    (SETTINGS + "kinds = 'entails'\n", "*the field kinds has a wrong type"),
    (SETTINGS + "command = ['x']\n", "*needs either worker or command"),
    (SETTINGS + SETTINGS, "*two runs have the same name"),
    (SETTINGS.replace("owl2-rl", "owl2-xl"), "*has no checks"),
    (SETTINGS.replace('"suite"', '"nowhere"'), "*nowhere*"),
    ("[other]\n", "*must have *run* tables*"),
    ("[[run", "*conformance.toml*"),
])
def test_wrong_settings_are_named(folder: Folder, text: str, message: str) -> None:
    folder.settings(text)
    result = folder.pytest()
    result.assert_outcomes(errors=1)
    result.stdout.fnmatch_lines([message])


def test_tests_can_run_side_by_side(folder: Folder) -> None:
    result = folder.pytest("-n", "2")
    result.assert_outcomes(passed=8, skipped=1)
    result.stdout.fnmatch_lines(["entails             4       3              0       0 *"])


def test_a_command_can_be_the_worker(folder: Folder) -> None:
    folder.settings(SETTINGS.replace(
        'worker = "example_class.py"',
        f'command = [{json.dumps(sys.executable)}, "-I", "example_worker.py"]',
    ))
    folder.pytest().assert_outcomes(passed=8, skipped=1)


def test_in_process_runs_the_product_inside_pytest(folder: Folder) -> None:
    folder.pytest("--conformance-in-process", ENTAILS).assert_outcomes(passed=1)
    folder.worker("return Answer.NOT_DERIVED")
    result = folder.pytest("--conformance-in-process", ENTAILS)
    result.assert_outcomes(failed=1)
    result.stdout.fnmatch_lines(["failed: nothing-found"])


def test_in_process_shows_the_exception_of_the_product(folder: Folder) -> None:
    folder.worker("raise ValueError('here it is')")
    result = folder.pytest("--conformance-in-process", ENTAILS)
    result.assert_outcomes(failed=1)
    result.stdout.fnmatch_lines([
        "*def entailment(self, question):", "*raise ValueError('here it is')",
    ])


def test_in_process_is_for_one_check(folder: Folder) -> None:
    result = folder.pytest("--conformance-in-process")
    assert result.ret == pytest.ExitCode.USAGE_ERROR
    result.stderr.fnmatch_lines(["*is for one check, but 9 are selected"])


def test_in_process_does_not_wait_when_the_judge_can_not_start(folder: Folder) -> None:
    folder.known(("no-such/check", "crash", "a typing mistake"))
    result = folder.pytest("--conformance-in-process", ENTAILS)
    result.assert_outcomes(failed=1)
    result.stdout.fnmatch_lines(["the command conformance ended with 2*", "*no-such/check*"])


def test_in_process_needs_one_worker_class(folder: Folder) -> None:
    (folder.path / "example_class.py").write_text("print('nothing here')\n", encoding="utf-8")
    result = folder.pytest("--conformance-in-process", ENTAILS)
    result.assert_outcomes(failed=1)
    result.stdout.fnmatch_lines(["*must have one worker class, but it has: none"])
