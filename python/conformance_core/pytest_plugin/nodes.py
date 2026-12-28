"""The nodes that pytest shows: the file, its runs, and a test for each check."""
from __future__ import annotations

from collections.abc import Iterator
from pathlib import Path
from typing import Any

import pytest

from ..command import CommandFailed, Judge, Listed, Reported, Result, list_checks
from ..in_process import ask_in_process, load_worker
from .settings import Run, SettingsError, read_settings

IN_PROCESS = "--conformance-in-process"
# Somebody who looks around in a debugger needs time.
DEBUG_LIMITS = ["--time-limit=86400", "--start-limit=86400"]


class CheckFailed(Exception):
    """The check makes the run fail. The judge said so."""


class ConformanceFile(pytest.File):
    """A file `conformance.toml`."""

    def collect(self) -> Iterator[ConformanceRun]:
        """A node for each run."""
        try:
            runs = read_settings(self.path)
        except SettingsError as error:
            raise self.CollectError(f"{self.path}: {error}") from None
        for run in runs:
            yield ConformanceRun.from_parent(self, name=run.name, run=run)


class ConformanceRun(pytest.Collector):
    """The checks for one product and profile. It keeps the judge and the worker."""

    def __init__(self, *, run: Run, **arguments: Any) -> None:
        super().__init__(**arguments)
        self.run = run
        self.judge: Judge | None = None

    @property
    def folder(self) -> Path:
        """Where paths start, and where the worker runs."""
        return self.path.parent

    def collect(self) -> Iterator[ConformanceCheck]:
        """A test for each check."""
        try:
            checks = list_checks(self.run.selection, self.folder)
        except CommandFailed as error:
            raise self.CollectError(str(error)) from None
        for listed in checks:
            yield ConformanceCheck.from_parent(self, name=listed.check, listed=listed)

    def ask(self, check: str) -> Reported:
        """Run a check. The first one starts the judge, which starts the worker."""
        known = self.run.known_failures_arguments
        if self.config.getoption(IN_PROCESS):
            if self.run.worker is None:
                raise CommandFailed(f"{IN_PROCESS} needs a run with a worker, not a command")
            worker = load_worker(self.folder / self.run.worker)
            return ask_in_process(
                [*self.run.selection, *known, *DEBUG_LIMITS], worker, check, self.folder
            )
        if self.judge is None:
            arguments = [*self.run.selection, *known, *self.run.limits]
            self.judge = Judge(arguments, self.run.worker_command, self.folder)
        return self.judge.ask(check)

    def teardown(self) -> None:
        """After the last check of this run."""
        if self.judge is not None:
            self.judge.close()
            self.judge = None


class ConformanceCheck(pytest.Item):
    """One check as a test."""

    parent: ConformanceRun

    def __init__(self, *, listed: Listed, **arguments: Any) -> None:
        super().__init__(**arguments)
        self.listed = listed

    def runtest(self) -> None:
        """Ask the judge, and tell pytest in its own words."""
        reported = self.parent.ask(self.name)
        self.user_properties += [
            ("conformance_run", self.parent.name),
            ("conformance_product", f"{reported.product} {reported.version}"),
            ("conformance_kind", reported.kind),
            ("conformance_result", reported.result.value),
        ]
        match reported.result:
            case Result.PASSED | Result.NOTHING_FOUND:
                return
            case Result.UNSUPPORTED | Result.ERRATUM:
                pytest.skip(reported.reason)
            case Result.KNOWN_FAILURE:
                # The judge is strict: another way of failing, or a pass, is Result.FAILED.
                pytest.xfail(reported.reason)
        # A known failure comes here too with --runxfail, where pytest.xfail does nothing.
        raise CheckFailed(f"{reported.reason}\n{reported.message}")

    def repr_failure(self, excinfo: pytest.ExceptionInfo[BaseException], style: Any = None) -> Any:
        """The words of the judge are enough. An exception of the product keeps its traceback."""
        if isinstance(excinfo.value, CheckFailed | CommandFailed):
            return str(excinfo.value)
        return super().repr_failure(excinfo, style)

    def reportinfo(self) -> tuple[Path, None, str]:
        """The file and the name of the test."""
        return self.path, None, f"{self.parent.name}::{self.name}"
