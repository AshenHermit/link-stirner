import { test } from 'node:test';
import assert from 'node:assert/strict';
import { parseArgs, validate } from '../src/args.mjs';

test('parseArgs reads all flags', () => {
  const o = parseArgs(['--target','C:/fresh.exe','--output','Wired.lnk','--app-id','Hermit.FreshEditor.Wired','--icon','C:/a.ico','--cwd','C:/webdev/Wired','--args','--no-restore']);
  assert.equal(o.target, 'C:/fresh.exe');
  assert.equal(o.appId, 'Hermit.FreshEditor.Wired');
  assert.deepEqual(o.args, ['--no-restore']);
});

test('validate rejects appid with spaces', () => {
  assert.throws(() => validate({ appId: 'Hermit Fresh' }), /AppUserModelID/);
});

test('validate rejects appid without dot', () => {
  assert.throws(() => validate({ appId: 'HermitFresh' }), /AppUserModelID/);
});

test('validate rejects too-long appid', () => {
  assert.throws(() => validate({ appId: 'A'.repeat(129) }), /128/);
});

test('parseArgs reads --cmd', () => {
  const o = parseArgs(['--cmd', 'fresh.exe ./ -a']);
  assert.equal(o.cmd, 'fresh.exe ./ -a');
});

test('parseArgs reads --via-conhost', () => {
  const o = parseArgs(['--via-conhost', '--target', 'C:/f.exe']);
  assert.equal(o.viaConhost, true);
});

test('parseArgs -- terminates --args and resumes flag parsing', () => {
  const o = parseArgs(['--args', '--no-restore', '--', '--target', 'C:/f.exe']);
  assert.deepEqual(o.args, ['--no-restore']);
  assert.equal(o.target, 'C:/f.exe');
});

test('validate requires target', () => {
  assert.throws(() => validate({ target: '', output: 'W.lnk', appId: 'Hermit.F.Wired', icon: process.execPath }), /--target/);
});

test('validate requires output', () => {
  assert.throws(() => validate({ target: process.execPath, output: '', appId: 'Hermit.F.Wired', icon: process.execPath }), /--output/);
});

test('validate requires app-id', () => {
  assert.throws(() => validate({ target: process.execPath, output: 'W.lnk', appId: '', icon: process.execPath }), /--app-id/);
});

test('validate requires icon', () => {
  assert.throws(() => validate({ target: process.execPath, output: 'W.lnk', appId: 'Hermit.F.Wired', icon: '' }), /--icon/);
});
