"""The pytest plug-in: each check of a suite is a test. pytest loads it by itself."""
from __future__ import annotations

from pathlib import Path

import pytest

from .nodes import IN_PROCESS, ConformanceCheck, ConformanceFile
from .settings import FILE_NAME
from .summary import table


def pytest_addoption(parser: pytest.Parser) -> None:
    """Add our option."""
    parser.getgroup("conformance").addoption(
        IN_PROCESS,
        action="store_true",
        help="run one conformance check with the worker inside pytest, for a debugger",
    )


def pytest_collect_file(file_path: Path, parent: pytest.Collector) -> ConformanceFile | None:
    """Take the files with our name."""
    if file_path.name != FILE_NAME:
        return None
    return ConformanceFile.from_parent(parent, path=file_path)


def pytest_collection_finish(session: pytest.Session) -> None:
    """Inside pytest nothing protects the next check from the last one."""
    checks = sum(isinstance(item, ConformanceCheck) for item in session.items)
    if session.config.getoption(IN_PROCESS) and checks != 1:
        raise pytest.UsageError(f"{IN_PROCESS} is for one check, but {checks} are selected")


def pytest_terminal_summary(terminalreporter: pytest.TerminalReporter) -> None:
    """Show the table."""
    reports = [report for group in terminalreporter.stats.values() for report in group]
    lines = list(table(reports))
    if lines:
        terminalreporter.section("conformance")
        for line in lines:
            terminalreporter.write_line(line)
