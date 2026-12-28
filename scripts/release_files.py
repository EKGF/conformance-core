#!/usr/bin/env python3
"""Check what the workflow `wheels.yml` is about to publish on PyPI.

Usage: release_files.py tag <ref>       is this Git ref the tag of the version in Cargo.toml?
       release_files.py files <folder>  does the folder have exactly the files of a release?
"""
from __future__ import annotations

import re
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# Every other system builds the package from the source archive.
PLATFORMS = (r'manylinux_2_28_x86_64', r'manylinux_2_28_aarch64', r'macosx_\d+_\d+_arm64', r'win_amd64')


def tag_problems(ref: str, version: str) -> list[str]:
    """What is wrong with starting the workflow here."""
    expected = f'refs/tags/v{version}'
    return [] if ref == expected else [f'this is {ref}, and not {expected}']


def file_problems(names: list[str], version: str) -> list[str]:
    """Which files are missing, and which are too many."""
    start = f'conformance_core-{re.escape(version)}'
    # A wheel can name an older system too: the parts have a dot between them.
    wanted = [rf'{start}\.tar\.gz', *(rf'{start}-py3-none-(?:\w+\.)*{platform}(?:\.\w+)*\.whl' for platform in PLATFORMS)]
    found = {pattern: [name for name in names if re.fullmatch(pattern, name)] for pattern in wanted}
    known = {name for matches in found.values() for name in matches}
    return [f'{len(matches)} files for {pattern}, and not one' for pattern, matches in found.items() if len(matches) != 1] \
        + [f'{name} is not a file of this release' for name in sorted(set(names) - known)]


def main() -> int:
    version = tomllib.loads((ROOT / 'Cargo.toml').read_text(encoding='utf-8'))['package']['version']
    match sys.argv[1:]:
        case ['tag', ref]:
            found = tag_problems(ref, version)
        case ['files', folder]:
            found = file_problems([path.name for path in Path(folder).iterdir()], version)
        case _:
            print(__doc__, file=sys.stderr)
            return 2
    for problem in found:
        print(problem, file=sys.stderr)
    return 1 if found else 0


if __name__ == '__main__':
    sys.exit(main())
