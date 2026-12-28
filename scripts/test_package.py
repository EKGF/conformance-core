"""Test the distributable crate exactly as Cargo packages it."""
import json
import os
from pathlib import Path
import subprocess
import tarfile
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parent.parent
# crates.io refuses a crate of more than 10 MB.
WARN_BYTES = 5_000_000
MAX_BYTES = 9_000_000
NOTES = "${{ runner.temp }}/CHANGELOG_RELEASE.md"


def run(*arguments: str, cwd: Path, env: dict[str, str] | None = None) -> None:
    subprocess.run(arguments, cwd=cwd, env=env, check=True)


def check_release_policy() -> None:
    package = tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]
    if package.get("publish", True) is not True:
        raise RuntimeError("the crate must be publishable")
    if package["version"] == "0.0.0":
        raise RuntimeError("the unpublished scaffold version must not be released")
    workflow = (ROOT / ".github/workflows/ci.yml").read_text()
    # Generated release notes must live outside the checkout that Cargo packages.
    for field in ("output-file", "body_path"):
        if f"{field}: {NOTES}" not in workflow:
            raise RuntimeError(f"release notes {field} must point outside the Cargo package")
    if f"crate: {package['name']}" not in workflow:
        raise RuntimeError("the publisher must publish this crate")


def check_size(size: int) -> None:
    print(f"the package has {size} bytes")
    if size > MAX_BYTES:
        raise RuntimeError(f"the package has more than {MAX_BYTES} bytes")
    if size > WARN_BYTES:
        print(f"::warning::the package has more than {WARN_BYTES} bytes")


def main() -> None:
    check_release_policy()
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"],
        cwd=ROOT,
    ))
    package, = metadata["packages"]
    name = f"{package['name']}-{package['version']}"
    # The tests need the example suite and the workers too, not only the Rust files.
    listed = subprocess.check_output(["git", "ls-files", "tests", "schema", "docs"], cwd=ROOT, text=True)
    expected = {f"{name}/{path}" for path in listed.splitlines()}
    env = os.environ.copy()
    env["RUSTUP_TOOLCHAIN"] = tomllib.loads(
        (ROOT / "rust-toolchain.toml").read_text())["toolchain"]["channel"]
    with tempfile.TemporaryDirectory(prefix="crate-package-") as temporary:
        directory = Path(temporary)
        run("cargo", "package", "--locked", "--no-verify", "--target-dir", str(directory / "pkg"),
            cwd=ROOT, env=env)
        archive = directory / "pkg" / "package" / f"{name}.crate"
        check_size(archive.stat().st_size)
        with tarfile.open(archive) as bundle:
            missing = expected - set(bundle.getnames())
            if missing:
                raise RuntimeError(f"package omits files: {sorted(missing)}")
            bundle.extractall(directory, filter="data")
        # Prove this exact archive in a fresh target directory.
        env["CARGO_TARGET_DIR"] = str(directory / "target")
        run("cargo", "test", "--locked", "--all-targets", cwd=directory / name, env=env)
        run("cargo", "test", "--locked", "--doc", cwd=directory / name, env=env)


if __name__ == "__main__":
    main()
