// Bundle browser modules like Vite: Astronomy Engine's ESM export map does not
// load directly in Node, and Swiss Ephemeris intentionally has no CJS export.
import { build } from 'esbuild';
import { mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
const dir = await mkdtemp(join(tmpdir(), 'astradia-wellbeing-tests-'));
try {
  const output = join(dir, 'tests.mjs');
  await build({ entryPoints: ['scripts/wellbeing.test.ts'], bundle: true, platform: 'node', format: 'esm', jsx: 'automatic', outfile: output, banner: { js: "import { createRequire } from 'node:module'; const require = createRequire(import.meta.url);" }, logLevel: 'warning' });
  const result = spawnSync(process.execPath, ['--test', output], { stdio: 'inherit', env: { ...process.env, TZ: 'America/Los_Angeles' } });
  process.exitCode = result.status ?? 1;
} finally { await rm(dir, { recursive: true, force: true }); }
