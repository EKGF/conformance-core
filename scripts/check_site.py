#!/usr/bin/env python3
"""Check that the built website has every page of ours, and everything that our texts point to on it.

The README is on crates.io, and docs/python.md goes with the Python package. So they link to full addresses, which the
website builder does not check.

Usage: check_site.py <folder of the site>
"""
from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BASE = 'https://ekgf.org/conformance-core/'
TEXTS = ('README.md', 'CONTRIBUTING.md', 'docs/**/*.md', 'src/**/*.rs', 'python/**/*.py')
LINK = re.compile(re.escape(BASE) + r'([\w./-]*)(?:#([\w-]+))?')


def addresses(root: Path) -> dict[tuple[str, str], str]:
    """Each address that must exist, as a route and an anchor, with a file that needs it."""
    found = {}
    for pattern in TEXTS:
        for path in sorted(root.glob(pattern)):
            text, name = path.read_text(encoding='utf-8'), path.relative_to(root).as_posix()
            for route, anchor in LINK.findall(text):
                found.setdefault((route.strip('/'), anchor), name)
            if own := re.search(r'^permalink: (\S+)$', text, re.MULTILINE):
                found.setdefault((own[1].strip('/'), ''), name)
    return found


def problems(site: Path, root: Path) -> list[str]:
    """What is missing, one line for each thing."""
    found = []
    for (route, anchor), name in sorted(addresses(root).items()):
        page = site / route / 'index.html'
        if not page.is_file():
            found.append(f'{BASE}{route}: no page, but {name} needs it')
        elif anchor and f'id="{anchor}"' not in page.read_text(encoding='utf-8'):
            found.append(f'{BASE}{route}: no place "{anchor}", but {name} needs it')
    return found


def main() -> int:
    if len(sys.argv) != 2:
        print(__doc__, file=sys.stderr)
        return 2
    found = problems(Path(sys.argv[1]), ROOT)
    for problem in found:
        print(problem, file=sys.stderr)
    if not found:
        print(f'{len(addresses(ROOT))} addresses have a page')
    return 1 if found else 0


if __name__ == '__main__':
    sys.exit(main())
