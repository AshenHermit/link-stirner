import { test } from 'node:test';
import assert from 'node:assert/strict';
import { buildScript } from '../src/writer.mjs';

test('script sets WScript.Shell properties', () => {
  const s = buildScript({ target: 'C:/f.exe', args: ['--no-restore'], output: 'C:/W.lnk', icon: 'C:/a.ico', cwd: 'C:/w' });
  assert.match(s, /TargetPath = 'C:\/f\.exe'/);
  assert.match(s, /Arguments = '--no-restore'/);
  assert.match(s, /IconLocation = 'C:\/a\.ico,0'/);
});

test('script contains AppID property store write', () => {
  const s = buildScript({ appId: 'Hermit.FreshEditor.Wired' });
  assert.match(s, /System\.AppUserModel\.ID/);
  assert.match(s, /Hermit\.FreshEditor\.Wired/);
});
