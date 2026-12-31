"""The numbers of results at the end of the session. The command compares them; this only asks."""
from __future__ import annotations

from collections.abc import Mapping
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

import pytest

from ..command import CommandFailed, Compared, Reported, compare_numbers
from .settings import Run, SettingsError, read_settings

# pytest-xdist sends such a field from the process that ran the test to the one that shows it.
FIELD = "conformance"


def attach(report: pytest.TestReport, file: Path, run: Run, reported: Reported) -> None:
    """Keep what the judge said with the report of pytest."""
    judged = {"check": reported.check, "grade": reported.grade, "failure": reported.failure}
    setattr(report, FIELD, {"file": str(file), "run": run.name, "judged": judged})


@dataclass
class RunResults:
    """The results of one run."""

    file: Path
    name: str
    judged: list[Mapping[str, Any]] = field(default_factory=list)

    def compare(self) -> Compared | None:
        """Ask the command. None when the run expects no numbers."""
        try:
            for run in read_settings(self.file):
                if run.name == self.name and run.expected_results is not None:
                    return compare_numbers(run.judging, self.judged, self.file.parent)
        except (CommandFailed, SettingsError, OSError) as error:
            return Compared((f"error: {error}",), is_wrong=True)
        return None


@dataclass
class ExpectedNumbers:
    """Collects the results of a session. With pytest-xdist only the controller has one."""

    # By the name that pytest gives to a run. Two folders can have a run with the same name.
    results: dict[str, RunResults] = field(default_factory=dict)
    compared: dict[str, Compared] = field(default_factory=dict)

    def pytest_runtest_logreport(self, report: pytest.TestReport) -> None:
        """Take a result."""
        told = getattr(report, FIELD, None)
        if told is not None:
            place, _, _ = report.nodeid.rpartition("::")
            results = self.results.setdefault(place, RunResults(Path(told["file"]), told["run"]))
            results.judged.append(told["judged"])

    @pytest.hookimpl(tryfirst=True)
    def pytest_sessionfinish(self, session: pytest.Session) -> None:
        """Compare, before the summary. A wrong number makes the session fail."""
        for place, results in self.results.items():
            if (compared := results.compare()) is not None:
                self.compared[place] = compared
        is_wrong = any(compared.is_wrong for compared in self.compared.values())
        if session.exitstatus == pytest.ExitCode.OK and is_wrong:
            session.exitstatus = pytest.ExitCode.TESTS_FAILED

    def pytest_terminal_summary(self, terminalreporter: pytest.TerminalReporter) -> None:
        """Show what the command said."""
        said = {place: compared for place, compared in self.compared.items() if compared.lines}
        if said:
            terminalreporter.section("conformance: expected results")
        for place, compared in said.items():
            for line in compared.lines:
                terminalreporter.write_line(f"{place}: {line}", red=compared.is_wrong)
