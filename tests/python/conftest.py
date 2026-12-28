"""Helpers for the tests of the Python part. They need the package to be installed."""
from __future__ import annotations

import shutil
import subprocess
from pathlib import Path

import pytest

from conformance_core.command import find_command

pytest_plugins = ["pytester"]
TESTS = Path(__file__).resolve().parent.parent
SETTINGS = """
[[run]]
name = "logic"
suite = "suite"
profile = "owl2-rl"
semantics = "owl2-rdf-based-semantics"
worker = "example_class.py"
time_limit = 5
"""


class Folder:
    """A folder with the example suite, the example worker and a `conformance.toml`."""

    def __init__(self, pytester: pytest.Pytester) -> None:
        self._pytester = pytester
        self.path = pytester.path
        shutil.copytree(TESTS / "suites/example", self.path / "suite")
        for name in ("example_class.py", "example_worker.py"):
            shutil.copy(TESTS / "worker" / name, self.path)
        self.settings(SETTINGS)

    def settings(self, text: str) -> None:
        """Replace the settings."""
        (self.path / "conformance.toml").write_text(text, encoding="utf-8")

    def known(self, *failures: tuple[str, str, str]) -> None:
        """Use a list of known failures: check, result and reason."""
        text = "".join(
            f'[[failure]]\ncheck = "{check}"\nresult = "{result}"\nreason = "{reason}"\n'
            for check, result, reason in failures
        )
        (self.path / "known.toml").write_text(text, encoding="utf-8")
        self.settings(SETTINGS + 'known_failures = "known.toml"\n')

    def worker(self, method: str, *, before: str = "") -> None:
        """Replace the worker. The method answers all questions about a premise."""
        (self.path / "example_class.py").write_text(f"""
import os, sys, time, subprocess
from conformance_core import *

class Trouble(Worker):
    product = "trouble"
    version = "1"
    media_types = ("application/n-triples",)

    def __init__(self):
        {before or "pass"}

    def entailment(self, question):
        {method}

    def consistency(self, question):
        evil = "disjointWith" in question.premise.path.read_text('utf-8')
        return self.entailment(question) if evil else Answer.NONE_FOUND

if __name__ == "__main__":
    Trouble.main()
""", encoding="utf-8")

    def pytest(self, *arguments: str) -> pytest.RunResult:
        """Run pytest here, as a user does."""
        return self._pytester.runpytest_subprocess("-p", "no:cacheprovider", *arguments)

    def command(self, *arguments: str) -> subprocess.CompletedProcess[str]:
        """Run the command here."""
        return subprocess.run(
            [find_command(), *arguments],
            cwd=self.path, capture_output=True, encoding="utf-8", check=False, timeout=60,
        )


@pytest.fixture
def folder(pytester: pytest.Pytester) -> Folder:
    """A fresh folder."""
    return Folder(pytester)
