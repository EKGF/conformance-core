"""Build the Python wheel, install it in fresh environments, and test it there.

It needs `uv`. With an argument, the wheel is also copied into that folder.
"""
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parent.parent
TOOLS = ("mypy>=1.15,<3", "pytest-xdist>=3.6,<4", "rdflib>=7,<8", "ruff>=0.12")
# The oldest one that we promise, and the newest one that is out.
PYTHONS = ("3.11", "3.15")
SOURCES = (
    "python", "tests/python", "tests/worker/example_class.py", "tests/worker/example_shacl.py",
    "tests/worker/example_sparql.py",
)
# An error for each file that is read or written without an encoding: Windows does not take UTF-8.
STRICT = {"PYTHONWARNDEFAULTENCODING": "1", "PYTHONWARNINGS": "error::EncodingWarning"}


def run(*arguments: str | Path, **variables: str) -> None:
    subprocess.run(arguments, cwd=ROOT, env=os.environ | variables, check=True)


def check_content(wheel: Path) -> None:
    with zipfile.ZipFile(wheel) as archive:
        names = archive.namelist()
    expected = {
        path.relative_to(ROOT / "python").as_posix()
        for path in (ROOT / "python").rglob("*")
        if path.is_file() and "__pycache__" not in path.parts
    }
    if missing := expected - set(names):
        raise RuntimeError(f"the wheel omits files: {sorted(missing)}")
    if not any("/scripts/conformance" in name for name in names):
        raise RuntimeError("the wheel has no command")


def test_wheel(wheel: Path, version: str, environment: Path) -> None:
    run("uv", "venv", "--python", version, environment)
    windows = os.name == "nt"
    programs = environment / ("Scripts" if windows else "bin")
    python = programs / ("python.exe" if windows else "python")
    run("uv", "pip", "install", "--python", python, f"conformance-core[pytest] @ {wheel.as_uri()}",
        *TOOLS)
    run(programs / "ruff", "check", *SOURCES)
    run(programs / "mypy", "--python-executable", python)
    run(programs / "pytest", **STRICT)


def main() -> None:
    with tempfile.TemporaryDirectory(prefix="wheel-") as temporary:
        folder = Path(temporary)
        run("uv", "build", "--wheel", "--out-dir", folder / "dist")
        (wheel,) = (folder / "dist").glob("*.whl")
        check_content(wheel)
        for version in PYTHONS:
            test_wheel(wheel, version, folder / version)
        if len(sys.argv) > 1:
            Path(sys.argv[1]).mkdir(parents=True, exist_ok=True)
            shutil.copy(wheel, sys.argv[1])


if __name__ == "__main__":
    main()
