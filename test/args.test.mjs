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
