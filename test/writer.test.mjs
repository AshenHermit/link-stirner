import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, writeFileSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { buildScript, writeShortcut } from '../src/writer.mjs';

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

test('script uses IShellLinkW IPropertyStore (not parsing-name store)', () => {
  const s = buildScript({ appId: 'Hermit.FreshEditor.Wired', output: 'C:/W.lnk' });
  assert.match(s, /IShellLinkW/);
  assert.match(s, /IPropertyStore/);
  assert.match(s, /IPersistFile/);
  assert.match(s, /9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3/);
});

test('script escapes single quotes in PowerShell strings', () => {
  const s = buildScript({ target: "C:/it's.exe", output: 'C:/W.lnk', icon: 'C:/a.ico', args: ["--flag='x'"], appId: 'Hermit.F.Wired' });
  assert.match(s, /it''s\.exe/);
  assert.match(s, /--flag=''x''/);
});

test('writeShortcut injectable exec receives powershell command', () => {
  let call;
  writeShortcut({ target: 'C:/f.exe' }, (cmd, args) => { call = { cmd, args }; });
  assert.equal(call.cmd, 'powershell');
  assert.equal(call.args[0], '-NoProfile');
  assert.equal(call.args[1], '-NonInteractive');
  assert.equal(call.args[2], '-Command');
  assert.match(call.args[3], /TargetPath/);
});

test('writeShortcut propagates exec failures', () => {
  assert.throws(
    () => writeShortcut({ target: 'C:/f.exe' }, () => { throw new Error('powershell failed'); }),
    /powershell failed/
  );
});

test('writeShortcut writes AppID into real .lnk (Windows smoke)', { skip: process.platform !== 'win32' }, () => {
  const dir = mkdtempSync(join(tmpdir(), 'fl-test-'));
  const icon = join(dir, 'a.ico');
  writeFileSync(icon, Buffer.alloc(0));
  const output = join(dir, 'W.lnk');
  const appId = 'Hermit.FreshEditor.Wired';
  writeShortcut({ target: 'C:/Windows/System32/notepad.exe', args: ['--no-restore'], output, icon, cwd: 'C:/', appId }, (cmd, args) => {
    execFileSync(cmd, args, { encoding: 'utf8' });
  });
  const bytes = readFileSync(output);
  const needle = Buffer.from(appId, 'utf16le');
  let found = false;
  for (let i = 0; i <= bytes.length - needle.length; i++) {
    if (bytes.subarray(i, i + needle.length).equals(needle)) { found = true; break; }
  }
  assert.ok(found, 'AppID not written into .lnk');
});
