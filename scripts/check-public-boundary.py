#!/usr/bin/env python3
"""Fail closed on unreviewed files. Run BEFORE pushing a public commit."""
import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MANIFEST = ROOT / 'public-files.json'
IGNORED_DIRS = {'.git', 'node_modules', 'target', 'dist', '__pycache__'}

# Never part of the public source, whatever the manifest says: research and
# audit material, the retired engine, backups, deployment descriptors,
# environment files other than the two examples, the trading worker, and model
# data under its usual names.
PRIVATE_PATH = re.compile(r'''
    (^|/)(?:rust-native|audit|research|db-backup|backups?)(/|$)
  | ^astro-charts/server/
  | ^astro-charts/scripts/(?:data|fixtures)/
  | (^|/)\.env(?:\.(?!example$|mock$)[^/]*)?$
  | (^|/)(?:trader|replay|preflight)\.rs$
  | (^|/)Dockerfile\.bot$
  | (^|/)railway[^/]*\.toml$
  | (?:calibration|backtest|replay|weights).*(?:\.json|\.csv|\.parquet)$
''', re.I | re.X)

# Published only in a form that says what it leaves out. One of these without
# the notice is the private file, not the public one.
NOTICE = 'WITHHELD FROM THE PUBLIC SOURCE'
WITHHELD_IN_PART = frozenset('astro-charts/' + name for name in '''
    server-go/internal/dayscore/dayscore.go
    server-go/internal/httpapi/social.go
    server-go/internal/track/origin.go
    server-go/internal/track/track.go
    server-rust/src/api.rs
    server-rust/src/display/calendar.rs
    server-rust/src/display/celestial.rs
    server-rust/src/display/kabbalah.rs
    server-rust/src/engine.rs
    server-rust/src/exchange.rs
    server-rust/src/model.rs
    server-rust/src/platform/analysis.rs
    server-rust/src/platform/comparison.rs
    server-rust/src/platform/financial.rs
    server-rust/src/platform/forecasts.rs
    server-rust/src/platform/signals.rs
    server-rust/src/platform/sky.rs
    server-rust/src/runtime.rs
    server-rust/src/strategy.rs
    src/components/TransitTracker.tsx
    src/components/TrumpChartSection.tsx
    src/mocks/handlers/astrology.ts
    src/mocks/handlers/kabbalah.ts
    src/mocks/handlers/research.ts
    src/utils/astrology.ts
'''.split())

SECRET = re.compile(r'-----BEGIN (?:RSA |EC |OPENSSH )?PRIVATE KEY-----|(?:gh[pousr]_[A-Za-z0-9]{30,}|github_pat_[A-Za-z0-9_]{40,}|sk_live_[A-Za-z0-9]{16,}|AKIA[0-9A-Z]{16}|xox[baprs]-[A-Za-z0-9-]{20,})')
PRIVATE_IMPORT = re.compile(r'''(?:from\s*|import\s*|require\s*\(|include_str!\s*\(|include_bytes!\s*\()["'][^"']*(?:rust-native|server/lib|server-go/internal/bot|/audit/|/scripts/data/)''')
# Source may not reach into the private modules already named in PRIVATE_PATH.
PRIVATE_SYMBOL = re.compile(r'\b(?:crate|astradia)::(?:trader|replay|preflight)\b')
SOURCE = ('.ts', '.tsx', '.js', '.mjs', '.cjs', '.rs', '.go')
# The only places a file that is not text may be: the bundled ephemeris data,
# the pictures the pages show, and the certificate fixtures of the Apple tests.
BINARY = re.compile(r'''
    ^astro-charts/ephemeris-service/data/ephemeris/[^/]+\.se1$
  | ^astro-charts/public/.+\.(?:jpe?g|png|webp)$
  | ^astro-charts/server-rust/src/platform/apple/(?:[^/]+\.cer|fixtures/[^/]+\.(?:der|pk8))$
''', re.X)

def files():
    if (ROOT / '.git').exists():
        output = subprocess.check_output(['git', 'ls-files', '--cached', '--others', '--exclude-standard', '-z'], cwd=ROOT)
        listed = set(output.decode().strip('\0').split('\0')) - {''}
        # A tracked file that was deleted and not yet staged is not there.
        return {name for name in listed if (ROOT / name).exists() or (ROOT / name).is_symlink()}
    return {p.relative_to(ROOT).as_posix() for p in ROOT.rglob('*')
            if p.is_file() and not (set(p.relative_to(ROOT).parts) & IGNORED_DIRS)}

def main():
    approved = json.loads(MANIFEST.read_text())['files']
    observed = files()
    errors = []
    for path in sorted(observed - set(approved) - {'public-files.json'}):
        errors.append(f'unreviewed file: {path}')
    for path in sorted(set(approved) - observed):
        errors.append(f'missing reviewed file: {path}')
    for name in sorted(observed):
        path = ROOT / name
        if path.is_symlink() or not path.resolve().is_relative_to(ROOT):
            errors.append(f'non-local file: {name}')
            continue
        if PRIVATE_PATH.search(name):
            errors.append(f'private or generated path: {name}')
        content = path.read_bytes()
        if name in approved and hashlib.sha256(content).hexdigest() != approved[name]['sha256']:
            errors.append(f'changed file needs publication review: {name}')
        try:
            text = content.decode('utf-8')
        except UnicodeDecodeError:
            if not BINARY.search(name):
                errors.append(f'unapproved binary type: {name}')
            continue
        if SECRET.search(text):
            errors.append(f'possible secret (value redacted): {name}')
        if name in WITHHELD_IN_PART and NOTICE not in text:
            errors.append(f'published only with its withheld parts removed, and the notice is missing: {name}')
        if name.endswith(SOURCE) and PRIVATE_IMPORT.search(text):
            errors.append(f'private implementation import: {name}')
        if name.endswith(SOURCE) and PRIVATE_SYMBOL.search(text):
            errors.append(f'private module reference: {name}')
    if errors:
        print('\n'.join(errors), file=sys.stderr)
        return 1
    print(f'Public boundary passed: {len(approved)} reviewed files; no unapproved files or imports.')
    return 0

if __name__ == '__main__':
    sys.exit(main())
