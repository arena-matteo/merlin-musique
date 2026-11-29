#!/usr/bin/env node
// Content playability check (Phase 3, AC1): every lesson loads and generates items;
// outside composition each item is also scored with a scripted (perfect) answer.
// It runs the Rust test `content_playable_report` and checks its JSON report.
//
//   npm run test:content-playable                 load, generate, score
//   npm run test:content-playable -- --load-only  load and generate only
//   npm run test:content-playable -- --check-log  + activity-log checks (Phase 3 S11)
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const args = new Set(process.argv.slice(2));
const EXPECTED_LESSONS = 111;

if (args.has('--check-log')) {
  console.error('content-playable: --check-log is added with Phase 3 S11 (scripted lesson runs through the commands).');
  process.exit(2);
}

const dir = mkdtempSync(join(tmpdir(), 'content-playable-'));
const out = join(dir, 'report.json');
const run = spawnSync(
  'cargo',
  ['test', '--manifest-path', join(ROOT, 'src-tauri/Cargo.toml'), '--lib', '--', '--ignored', '--exact', 'exercises::tests::content_playable_report'],
  {
    cwd: ROOT,
    stdio: ['ignore', 'inherit', 'inherit'],
    env: { ...process.env, CONTENT_PLAYABLE_OUT: out, CONTENT_PLAYABLE_MODE: args.has('--load-only') ? 'load' : 'score' },
  },
);
if (run.status !== 0) {
  console.error('content-playable: the Rust report test failed');
  process.exit(1);
}
const report = JSON.parse(readFileSync(out, 'utf8'));
rmSync(dir, { recursive: true, force: true });

const byModule = {};
let items = 0;
let scored = 0;
for (const l of report.lessons) {
  const m = (byModule[l.module] ??= { lessons: 0, exercises: 0, failed: 0 });
  m.lessons += 1;
  for (const e of l.exercises) {
    m.exercises += 1;
    items += e.generated;
    scored += e.scored;
    if (!e.ok || e.generated === 0) m.failed += 1;
  }
}
console.log(`content ${report.contentVersion} · mode ${report.mode} · ${report.lessons.length} lessons · ${items} items generated · ${scored} scored`);
for (const [id, m] of Object.entries(byModule)) {
  console.log(`  ${id.padEnd(12)} ${String(m.lessons).padStart(3)} lessons  ${String(m.exercises).padStart(3)} exercises  ${m.failed ? `${m.failed} FAILED` : 'ok'}`);
}
const problems = [...report.errors];
if (report.lessons.length !== EXPECTED_LESSONS) problems.push(`expected ${EXPECTED_LESSONS} lessons, found ${report.lessons.length}`);
if (problems.length) {
  console.error(`content-playable: FAIL (${problems.length})`);
  for (const p of problems.slice(0, 40)) console.error(`  ${p}`);
  process.exit(1);
}
console.log('content-playable: PASS');
