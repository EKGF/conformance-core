"""The command `conformance`, which has the only judge."""
from __future__ import annotations

import json
import subprocess
from collections.abc import Iterable, Mapping, Sequence
from dataclasses import dataclass
from enum import Enum
from importlib.metadata import distribution
from pathlib import Path
from typing import IO, Any

DISTRIBUTION = "conformance-core"
COMMAND = "conformance"
END_SECONDS = 10.0
WRONG_NUMBER = 101


class CommandFailed(Exception):
    """The command could not do its work. That says nothing about the product."""


class Result(Enum):
    """The result of a check: the columns of the table."""

    PASSED = "passed"
    NOTHING_FOUND = "nothing-found"
    FAILED = "failed"
    KNOWN_FAILURE = "known-failure"
    UNSUPPORTED = "unsupported"
    ERRATUM = "erratum"


@dataclass(frozen=True, slots=True)
class Listed:
    """A check that is selected."""

    check: str
    kind: str
    case_name: str


@dataclass(frozen=True, slots=True)
class Reported:
    """What the judge says about a check."""

    check: str
    kind: str
    result: Result
    grade: str | None
    """The exact grade. None when the check was not judged."""
    failure: str | None
    reason: str
    message: str
    product: str | None
    version: str | None

    @classmethod
    def parse(cls, line: str) -> Reported:
        """Read a line of `conformance ask`."""
        fields = json.loads(line)
        return cls(**{**fields, "result": Result(fields["result"])})


def find_command() -> Path:
    """The command of this very package, wherever it is installed."""
    for file in distribution(DISTRIBUTION).files or ():
        if file.stem == COMMAND and file.suffix in ("", ".exe"):
            return Path(str(file.locate())).resolve()
    raise CommandFailed(f"the package {DISTRIBUTION} is installed without its command {COMMAND}")


def list_checks(selection: Sequence[str], folder: Path) -> list[Listed]:
    """The checks of a selection, in the order of the suite."""
    done = subprocess.run(
        [find_command(), "list", *selection],
        cwd=folder, capture_output=True, encoding="utf-8", check=False,
    )
    if done.returncode != 0:
        raise CommandFailed(done.stderr.strip())
    return [Listed(**json.loads(line)) for line in done.stdout.splitlines()]


@dataclass(frozen=True, slots=True)
class Compared:
    """What the command says about the numbers of results."""

    lines: tuple[str, ...]
    is_wrong: bool


def compare_numbers(
    arguments: Sequence[str], results: Iterable[Mapping[str, Any]], folder: Path
) -> Compared:
    """Compare the numbers of results with the expected ones."""
    done = subprocess.run(
        [find_command(), "compare", *arguments], input="".join(json.dumps(r) + "\n" for r in results),
        cwd=folder, capture_output=True, encoding="utf-8", check=False,
    )
    if done.returncode not in (0, WRONG_NUMBER):
        raise CommandFailed(done.stderr.strip())
    return Compared(tuple(done.stdout.splitlines()), done.returncode == WRONG_NUMBER)


class Judge:
    """A running `conformance ask`: it runs the worker, asks and judges."""

    def __init__(self, arguments: Sequence[str], worker: Sequence[str], folder: Path) -> None:
        # Its stderr stays ours: there it says why it can't go on.
        self._process = subprocess.Popen(
            [find_command(), "ask", *arguments, "--", *worker],
            cwd=folder, stdin=subprocess.PIPE, stdout=subprocess.PIPE, encoding="utf-8",
        )

    def ask(self, check: str) -> Reported:
        """Run a check."""
        self.request(check)
        return self.result()

    def request(self, check: str) -> None:
        """Ask for a check, and do not wait."""
        try:
            self._input.write(check + "\n")
            self._input.flush()
        except OSError:  # Windows has no BrokenPipeError for this.
            raise self._ended() from None

    def no_more(self) -> None:
        """Say that there are no more checks."""
        self._input.close()

    def result(self) -> Reported:
        """Wait for the next result."""
        line = self._output.readline()
        if not line:
            raise self._ended()
        return Reported.parse(line)

    def is_running(self) -> bool:
        """Whether the command is there."""
        return self._process.poll() is None

    def close(self) -> None:
        """Let the command and the worker end by themselves, or else stop the command."""
        try:
            self._input.close()
        except OSError:
            pass  # It has ended already.
        try:
            self._process.wait(END_SECONDS)
        except subprocess.TimeoutExpired:
            self._process.kill()
            self._process.wait()
        self._output.close()

    @property
    def _input(self) -> IO[str]:
        assert self._process.stdin is not None
        return self._process.stdin

    @property
    def _output(self) -> IO[str]:
        assert self._process.stdout is not None
        return self._process.stdout

    def _ended(self) -> CommandFailed:
        return CommandFailed(
            f"the command {COMMAND} ended with {self._process.wait()}; see its stderr"
        )
