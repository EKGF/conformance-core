"""The file `conformance.toml`, which says what to test."""
from __future__ import annotations

import sys
import tomllib
from dataclasses import dataclass, fields
from pathlib import Path
from typing import Any

FILE_NAME = "conformance.toml"


class SettingsError(Exception):
    """The file is wrong."""


@dataclass(frozen=True, slots=True, kw_only=True)
class Run:
    """One table `[[run]]`: the checks of a suite for a profile, and a worker.

    Paths start at the folder of the file.
    """

    name: str
    suite: str
    profile: str
    semantics: str | None = None
    kinds: tuple[str, ...] = ()
    worker: str | None = None
    """A Python file. It runs with the Python that runs pytest."""
    command: tuple[str, ...] = ()
    """The whole command, for another Python or another language."""
    known_failures: str | None = None
    expected_results: str | None = None
    time_limit: float | None = None
    start_limit: float | None = None

    @classmethod
    def read(cls, table: dict[str, Any]) -> Run:
        """Check a table."""
        known = {field.name for field in fields(cls)}
        if unknown := sorted(table.keys() - known):
            raise SettingsError(f"unknown fields: {', '.join(unknown)}")
        for name in ("name", "suite", "profile"):
            if name not in table:
                raise SettingsError(f"the field {name} is missing")
        for name, value in table.items():
            if name in ("kinds", "command"):
                right = isinstance(value, list) and all(isinstance(item, str) for item in value)
            elif name in ("time_limit", "start_limit"):
                right = isinstance(value, int | float) and not isinstance(value, bool)
            else:
                right = isinstance(value, str)
            if not right:
                raise SettingsError(f"the field {name} has a wrong type")
        values: dict[str, Any] = {k: tuple(v) if isinstance(v, list) else v for k, v in table.items()}
        run = cls(**values)
        if "::" in run.name:
            raise SettingsError("a name can't have '::'")
        if (run.worker is None) == (not run.command):
            raise SettingsError(f"run {run.name} needs either worker or command")
        return run

    @property
    def selection(self) -> list[str]:
        """The arguments of the command that select the checks."""
        arguments = [f"--suite={self.suite}", f"--profile={self.profile}"]
        if self.semantics is not None:
            arguments.append(f"--semantics={self.semantics}")
        return arguments + [f"--kind={kind}" for kind in self.kinds]

    @property
    def judging(self) -> list[str]:
        """The arguments of the command that select the checks and say what is known about them."""
        files = {"known-failures": self.known_failures, "expected-results": self.expected_results}
        return self.selection + [f"--{k}={v}" for k, v in files.items() if v is not None]

    @property
    def limits(self) -> list[str]:
        """The arguments of the command about time."""
        limits = {"time": self.time_limit, "start": self.start_limit}
        return [f"--{name}-limit={value}" for name, value in limits.items() if value is not None]

    @property
    def worker_command(self) -> list[str]:
        """What starts the worker."""
        if self.worker is None:
            return list(self.command)
        return [sys.executable, self.worker]


def read_settings(path: Path) -> list[Run]:
    """Read and check the file."""
    try:
        content = tomllib.loads(path.read_text(encoding="utf-8"))
    except tomllib.TOMLDecodeError as error:
        raise SettingsError(str(error)) from error
    tables = content.pop("run", None)
    if content or not isinstance(tables, list) or not all(isinstance(t, dict) for t in tables):
        raise SettingsError("the file must have [[run]] tables and nothing else")
    runs = [Run.read(table) for table in tables]
    if len({run.name for run in runs}) != len(runs):
        raise SettingsError("two runs have the same name")
    return runs
