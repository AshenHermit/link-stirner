import { spawnSync } from 'node:child_process';
import { resolve } from 'node:path';

export function tokenize(cmd) {
  const tokens = [];
  let current = '';
  let quote = null;
  let started = false;

  for (let i = 0; i < cmd.length; i++) {
    const ch = cmd[i];
    if (ch === '\\' && (cmd[i + 1] === '"' || cmd[i + 1] === "'")) {
      current += cmd[++i];
      started = true;
      continue;
    }
    if (ch === '"' || ch === "'") {
      if (quote === ch) {
        quote = null;
      } else if (quote === null) {
        quote = ch;
        started = true;
      } else {
        current += ch;
      }
      continue;
    }
    if (/\s/.test(ch) && quote === null) {
      if (started) tokens.push(current);
      current = '';
      started = false;
      continue;
    }
    current += ch;
    started = true;
  }
  if (started) tokens.push(current);
  return tokens;
}

export function resolveExe(name) {
  const r = spawnSync('where.exe', [name], { encoding: 'utf8' });
  const line = (r.stdout || '').split(/\r?\n/).map(s => s.trim()).find(Boolean);
  if (r.status !== 0 || !line) throw new Error(`Could not resolve executable: ${name}`);
  return resolve(line);
}
