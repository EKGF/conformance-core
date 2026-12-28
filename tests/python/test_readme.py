"""The example in the README, run as a reader runs it."""
from __future__ import annotations

import subprocess
import sys

from conftest import TESTS, Folder

from conformance_core.command import find_command


def test_the_example_of_the_readme_runs(folder: Folder) -> None:
    readme = (TESTS.parent / "README.md").read_text(encoding="utf-8")
    _, rest = readme.split("```python\n")
    (folder.path / "repeater.py").write_text(rest.split("```")[0], encoding="utf-8")
    question = ("run", "--suite", "suite", "--profile", "owl2-rl")
    done = subprocess.run(
        [find_command(), *question, "--", sys.executable, "repeater.py"],
        cwd=folder.path, capture_output=True, encoding="utf-8", check=False,
    )
    # It only repeats facts, so it can't pass everything. But nothing goes wrong.
    assert done.returncode == 101, done.stderr
    assert "example, profile owl2-rl: repeater 1.0" in done.stdout
    assert "4 passed; 4 failed; 1 ignored" in done.stdout
    assert "error-" not in done.stdout
