"""Tests of the check of the website, with a small repository and a small site."""
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import check_site  # noqa: E402


class CheckSite(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.site = self.root / 'site'
        self.write('README.md', f'[a]({check_site.BASE}a/#there) and <{check_site.BASE}>.')
        self.write('docs/b.md', '---\npermalink: /b/\n---\n')
        self.write('site/index.html', '')
        self.write('site/a/index.html', '<h2 id="there">')
        self.write('site/b/index.html', '')

    def write(self, name: str, text: str) -> None:
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding='utf-8')

    def problems(self) -> list[str]:
        return check_site.problems(self.site, self.root)

    def test_a_complete_site_has_no_problems(self):
        self.assertEqual(len(check_site.addresses(self.root)), 3)
        self.assertEqual(self.problems(), [])

    def test_a_lost_page_is_named_with_the_file_that_needs_it(self):
        (self.site / 'b' / 'index.html').unlink()
        problem, = self.problems()
        self.assertIn('conformance-core/b: no page, but docs/b.md needs it', problem)

    def test_a_lost_place_on_a_page_is_named(self):
        self.write('site/a/index.html', '<h2 id="elsewhere">')
        problem, = self.problems()
        self.assertIn('no place "there", but README.md', problem)


if __name__ == '__main__':
    unittest.main()
