import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const NOTEPAD = 'C:\\Windows\\System32\\notepad.exe';
const CLI = 'bin/fresh-launcher.mjs';
const skip = { skip: process.platform !== 'win32' || !existsSync(NOTEPAD) };

function fixture() {
  const dir = mkdtempSync(join(tmpdir(), 'fl-cli-'));
  const icon = join(dir, 'a.ico');
  writeFileSync(icon, Buffer.alloc(0));
  return { dir, icon };
}

function run(opts, env) {
  const argv = ['--target', opts.target, '--output', opts.output, '--app-id', opts.appId, '--icon', opts.icon];
  if (opts.cwd) argv.push('--cwd', opts.cwd);
  return spawnSync(process.execPath, [CLI, ...argv], { encoding: 'utf8', env });
}

test('--help prints usage and exits 0', () => {
  const r = spawnSync(process.execPath, [CLI, '--help'], { encoding: 'utf8' });
  assert.equal(r.status, 0);
  assert.match(r.stdout, /fresh-launcher/);
});

test('CLI rejects app-id with spaces and creates no shortcut', skip, () => {
  const { dir, icon } = fixture();
  try {
    const output = join(dir, 'Bad.lnk');
    const r = run({ target: NOTEPAD, output, appId: 'Hermit Fresh', icon });
    assert.equal(r.status, 1);
    assert.match(r.stderr, /AppUserModelID/);
    assert.equal(existsSync(output), false);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('CLI rejects missing target file', skip, () => {
  const { dir, icon } = fixture();
  try {
    const r = run({ target: join(dir, 'missing.exe'), output: join(dir, 'W.lnk'), appId: 'Hermit.F.Wired', icon });
    assert.equal(r.status, 1);
    assert.match(r.stderr, /Target does not exist/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('CLI rejects missing icon file', skip, () => {
  const { dir } = fixture();
  try {
    const r = run({ target: NOTEPAD, output: join(dir, 'W.lnk'), appId: 'Hermit.F.Wired', icon: join(dir, 'missing.ico') });
    assert.equal(r.status, 1);
    assert.match(r.stderr, /Icon does not exist/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('CLI appends .lnk to output path', skip, () => {
  const { dir, icon } = fixture();
  try {
    const r = run({ target: NOTEPAD, output: join(dir, 'Foo'), appId: 'Hermit.F.Wired', icon });
    assert.equal(r.status, 0, r.stderr);
    assert.equal(existsSync(join(dir, 'Foo.lnk')), true);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('CLI exits 1 when PowerShell is unavailable', skip, () => {
  const { dir, icon } = fixture();
  try {
    const r = run({ target: NOTEPAD, output: join(dir, 'W.lnk'), appId: 'Hermit.F.Wired', icon }, { ...process.env, PATH: '' });
    assert.equal(r.status, 1);
    assert.match(r.stderr, /powershell|ENOENT/i);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
