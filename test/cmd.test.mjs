import { test } from 'node:test';
import assert from 'node:assert/strict';
import { isAbsolute } from 'node:path';
import { tokenize, resolveExe } from '../src/cmd.mjs';

test('tokenize splits simple command', () => {
  assert.deepEqual(tokenize('fresh.exe ./ -a'), ['fresh.exe', './', '-a']);
});

test('tokenize keeps quoted paths and args together', () => {
  assert.deepEqual(tokenize('"C:\\Program Files\\App\\app.exe" --flag "two words"'), ['C:\\Program Files\\App\\app.exe', '--flag', 'two words']);
});

test('tokenize handles single quotes', () => {
  assert.deepEqual(tokenize("app.exe 'two words'"), ['app.exe', 'two words']);
});

test('tokenize handles escaped double quote', () => {
  assert.deepEqual(tokenize('app.exe say \\"hi\\"'), ['app.exe', 'say', '"hi"']);
});

test('resolveExe finds fresh.exe via PATH', () => {
  const p = resolveExe('fresh.exe');
  assert.match(p, /fresh\.exe$/i);
  assert.equal(isAbsolute(p), true);
});

test('resolveExe prefers Code.exe over VS Code bin wrappers', () => {
  const p = resolveExe('code');
  assert.match(p, /Code\.exe$/i);
  assert.equal(isAbsolute(p), true);
});

test('resolveExe throws clear error on miss', () => {
  assert.throws(() => resolveExe('no-such-exe-xyz.exe'), /Could not resolve executable: no-such-exe-xyz\.exe/);
});
