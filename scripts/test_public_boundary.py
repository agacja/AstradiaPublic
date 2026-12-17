import contextlib
import hashlib
import importlib.util
import io
import json
from pathlib import Path
import tempfile
import unittest

spec = importlib.util.spec_from_file_location('boundary', Path(__file__).with_name('check-public-boundary.py'))
boundary = importlib.util.module_from_spec(spec)
spec.loader.exec_module(boundary)

class PublicationBoundaryTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name).resolve()
        boundary.ROOT = self.root
        boundary.MANIFEST = self.root / 'public-files.json'
        self.good = self.root / 'public.ts'
        self.good.write_text('export const title = "Astradia";\n')
        self.approve()

    def tearDown(self):
        self.temp.cleanup()

    def approve(self):
        files = {p.relative_to(self.root).as_posix(): {'sha256': hashlib.sha256(p.read_bytes()).hexdigest()}
                 for p in self.root.rglob('*') if p.is_file() and p.name != 'public-files.json'}
        boundary.MANIFEST.write_text(json.dumps({'files': files}))

    def check(self):
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            return boundary.main()

    def put(self, name, content='// reviewed\n'):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        if isinstance(content, bytes):
            path.write_bytes(content)
        else:
            path.write_text(content)
        self.approve()
        return path

    def test_exact_reviewed_snapshot_passes(self):
        self.assertEqual(self.check(), 0)

    def test_unreviewed_file_and_modified_source_fail(self):
        (self.root / 'extra.ts').write_text('export const value = 1;')
        self.assertEqual(self.check(), 1)
        (self.root / 'extra.ts').unlink()
        self.good.write_text('export const title = "changed";')
        self.assertEqual(self.check(), 1)

    def test_private_paths_and_imports_fail_even_if_added_to_manifest(self):
        for name in ['astro-charts/server-rust/src/trader.rs', 'astro-charts/server/lib/astrology.ts',
                     'astro-charts/scripts/data/curve-BTC.json', 'audit/notes.md', 'astro-charts/railway.toml',
                     'astro-charts/server-rust/data/calibration-2026.json']:
            path = self.put(name)
            self.assertEqual(self.check(), 1, name)
            path.unlink()
        self.approve()
        self.assertEqual(self.check(), 0)
        self.good.write_text("import { score } from '../server/lib/private';")
        self.approve()
        self.assertEqual(self.check(), 1)

    def test_only_the_example_environment_files_pass(self):
        for name in ['astro-charts/.env.example', 'astro-charts/.env.mock']:
            self.put(name, 'VITE_MOCK=1\n')
            self.assertEqual(self.check(), 0, name)
        for name in ['astro-charts/.env', 'astro-charts/server-rust/.env.production', '.env.example.bak']:
            path = self.put(name, 'KEY=value\n')
            self.assertEqual(self.check(), 1, name)
            path.unlink()
            self.approve()

    def test_private_module_references_fail_even_if_added_to_manifest(self):
        for name, text in [
            ('worker.rs', 'use crate::trader::run;\n'),
            ('routes.rs', 'let plan = astradia::replay::run();\n'),
        ]:
            path = self.put(name, text)
            self.assertEqual(self.check(), 1, name)
            path.unlink()
        self.put('signing.rs', 'use crate::http::http_client;\nuse crate::engine::Signal;\n')
        self.assertEqual(self.check(), 0)

    def test_a_file_published_in_part_must_carry_its_notice(self):
        name = 'astro-charts/server-rust/src/engine.rs'
        self.put(name, 'pub fn score() -> f64 { 0.42 }\n')
        self.assertEqual(self.check(), 1)
        self.put(name, f'//! {boundary.NOTICE}: the engine.\npub struct Signal;\n')
        self.assertEqual(self.check(), 0)

    def test_a_binary_file_passes_only_where_one_is_expected(self):
        picture = b'\x89PNG\r\n\x1a\n\xff\xfe\x00'
        self.put('astro-charts/public/landing/fog/one.png', picture)
        self.assertEqual(self.check(), 0)
        self.put('astro-charts/src/one.png', picture)
        self.assertEqual(self.check(), 1)

    def test_symlink_cannot_pull_in_external_files(self):
        (self.root / 'escape.ts').symlink_to(Path(__file__).resolve())
        self.assertEqual(self.check(), 1)

if __name__ == '__main__':
    unittest.main()
