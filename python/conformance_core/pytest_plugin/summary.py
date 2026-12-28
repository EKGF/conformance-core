"""The table of results at the end. It counts what the judge said, and judges nothing."""
from __future__ import annotations

from collections import Counter, defaultdict
from collections.abc import Iterable, Iterator, Mapping

import pytest

from ..command import Result

COLUMNS: Mapping[Result, str] = {
    Result.PASSED: "passed",
    Result.NOTHING_FOUND: "nothing found",
    Result.FAILED: "failed",
    Result.KNOWN_FAILURE: "known failure",
    Result.UNSUPPORTED: "unsupported",
    Result.ERRATUM: "erratum",
}


def table(reports: Iterable[object]) -> Iterator[str]:
    """A row for each kind of check, for each run. There is no total, because a product that
    does nothing passes many checks of some kinds."""
    runs: dict[tuple[str, str], dict[str, Counter[Result]]] = defaultdict(
        lambda: defaultdict(Counter)
    )
    for report in reports:
        if not isinstance(report, pytest.TestReport) or report.when != "call":
            continue
        properties = dict(report.user_properties)
        if "conformance_result" in properties:
            key = str(properties["conformance_run"]), str(properties["conformance_product"])
            kind = str(properties["conformance_kind"])
            runs[key][kind][Result(properties["conformance_result"])] += 1
    for (run, product), kinds in runs.items():
        yield f"{run}: {product}"
        yield f"{'kind of check':<14}{'checks':>7}" + "".join(
            f"{title:>{len(title) + 2}}" for title in COLUMNS.values()
        )
        for kind, results in sorted(kinds.items()):
            yield f"{kind:<14}{results.total():>7}" + "".join(
                f"{results[result]:>{len(title) + 2}}" for result, title in COLUMNS.items()
            )
    if runs:
        yield "nothing found: passed, but a product that does nothing passes these too"
