import { spawnSync } from 'node:child_process';
import { readdirSync } from 'node:fs';
import { basename, dirname, extname, join, resolve } from 'node:path';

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
  const lines = (r.stdout || '').split(/\r?\n/).map(s => s.trim()).filter(Boolean);
  if (r.status !== 0 || !lines.length) throw new Error(`Could not resolve executable: ${name}`);

  let found = lines.find(p => /\.exe$/i.test(p))
    || lines.find(p => /\.(cmd|bat)$/i.test(p))
    || lines[0];

  if (/\.(cmd|bat)$/i.test(found)) {
    const dir = dirname(found);
    const stem = basename(found, extname(found)).toLowerCase() + '.exe';
    for (const candidate of [dir, dirname(dir)]) {
      const exe = readdirSync(candidate).find(f => f.toLowerCase() === stem);
      if (exe) {
        found = join(candidate, exe);
        break;
      }
    }
  }

  return resolve(found);
}
