"""Tests of the release gate and of the check of the package."""
import sys
import tomllib
import unittest
from pathlib import Path

SCRIPTS = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(SCRIPTS))

import release_files  # noqa: E402
import release_gate  # noqa: E402
import test_package  # noqa: E402

WORKFLOWS = SCRIPTS.parent / '.github' / 'workflows'


class Gate(unittest.TestCase):
    def test_only_crates_io_opens_it(self):
        for line, is_open in (('publish = ["crates-io"]', True), ('publish = false', False),
                              ('publish = true', False), ('publish = []', False), ('', False)):
            manifest = tomllib.loads(f'[package]\nname = "x"\n{line}\n')
            self.assertEqual(release_gate.is_open(manifest), is_open, line)

    def test_a_folder_is_found_in_every_table(self):
        manifest = tomllib.loads('''
            [dependencies]
            a = { path = "../a" }
            b = "1"
            [dev-dependencies]
            c = { version = "1", path = "../c" }
            [target.'cfg(unix)'.dependencies]
            d = { path = "../d" }
            e = { version = "1" }
        ''')
        self.assertEqual(release_gate.from_folders(manifest), ['a', 'c', 'd'])


class Package(unittest.TestCase):
    def test_the_size_has_a_warning_and_a_limit(self):
        self.assertIsNone(test_package.size_problem(5_000_000))
        self.assertTrue(test_package.size_problem(5_000_001).startswith('::warning::'))
        self.assertTrue(test_package.size_problem(9_000_001).startswith('::error::'))

    def test_a_lost_file_is_named(self):
        self.assertEqual(test_package.missing(['src/a.rs', 'docs/b.md'], {'x-1/src/a.rs'}, 'x-1'), ['docs/b.md'])


class Files(unittest.TestCase):
    NAMES = [f'conformance_core-0.0.2{end}' for end in (
        '.tar.gz', '-py3-none-manylinux_2_28_x86_64.whl', '-py3-none-manylinux_2_27_aarch64.manylinux_2_28_aarch64.whl',
        '-py3-none-macosx_11_0_arm64.whl', '-py3-none-win_amd64.whl')]

    def test_only_the_tag_of_the_version_is_right(self):
        self.assertEqual(release_files.tag_problems('refs/tags/v0.0.2', '0.0.2'), [])
        for ref in ('refs/heads/main', 'refs/tags/v0.0.1', 'refs/tags/0.0.2', 'refs/heads/v0.0.2'):
            self.assertEqual(len(release_files.tag_problems(ref, '0.0.2')), 1, ref)

    def test_a_complete_release_is_right(self):
        self.assertEqual(release_files.file_problems(self.NAMES, '0.0.2'), [])

    def test_each_missing_file_is_named(self):
        for name in self.NAMES:
            rest = [other for other in self.NAMES if other != name]
            self.assertEqual(len(release_files.file_problems(rest, '0.0.2')), 1, name)

    def test_a_file_of_another_version_or_system_is_refused(self):
        for name in ('conformance_core-0.0.1.tar.gz', 'conformance_core-0x0.2.tar.gz', 'notes.txt',
                     'conformance_core-0.0.2-py3-none-linux_x86_64.whl'):
            self.assertEqual(len(release_files.file_problems([*self.NAMES, name], '0.0.2')), 1, name)


class Workflows(unittest.TestCase):
    def test_the_tests_run_on_three_systems_and_the_release_waits_for_them(self):
        ci = (WORKFLOWS / 'ci.yml').read_text(encoding='utf-8')
        self.assertIn('os: [ubuntu-latest, macos-latest, windows-latest]', ci)
        self.assertIn('python: ["3.11", "3.x"]', ci)
        release = (WORKFLOWS / 'release.yml').read_text(encoding='utf-8')
        self.assertIn('workflows: ["CI"]', release)
        self.assertTrue(ci.startswith('name: CI\n'))
        self.assertIn('scripts/release_gate.py', release)

    def test_the_python_package_has_the_same_gate(self):
        release = (WORKFLOWS / 'release.yml').read_text(encoding='utf-8')
        self.assertIn('dispatch-workflow: wheels.yml', release)
        wheels = (WORKFLOWS / 'wheels.yml').read_text(encoding='utf-8')
        self.assertIn('scripts/release_gate.py', wheels)
        # Every job but the check waits for the gate, itself or through the jobs that it needs.
        self.assertEqual(wheels.count("if: needs.check.outputs.open == 'true'"), 2)
        self.assertIn('needs: [source, wheel]', wheels)


if __name__ == '__main__':
    unittest.main()
