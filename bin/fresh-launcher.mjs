#!/usr/bin/env node
import { join, resolve } from 'node:path';
import { parseArgs, validate } from '../src/args.mjs';
import { writeShortcut } from '../src/writer.mjs';

const usage = `fresh-launcher — create a Windows shortcut with a custom icon and AppUserModelID

Usage:
  fresh-launcher --target <exe> --output <file.lnk> --app-id <ID> --icon <file.ico> [--cwd <dir>] [--args <flags>] [--]

Flags:
  --target   path to the executable
  --output   .lnk path to create
  --app-id   AppUserModelID, e.g. Hermit.FreshEditor.Wired
  --icon     .ico file used for the shortcut icon
  --cwd      working directory
  --args     arguments passed to the executable (until "--" or next flag)
  --via-conhost  run via conhost.exe to bypass Windows Terminal and get a separate taskbar button
  --help     show this message
`;

try {
  const opts = parseArgs(process.argv.slice(2));
  if (opts.help) {
    console.log(usage);
  } else {
    if (process.platform !== 'win32') {
      throw new Error('fresh-launcher supports Windows only');
    }
    for (const key of ['target', 'output', 'icon', 'cwd']) {
      if (opts[key]) opts[key] = resolve(opts[key]);
    }
    if (opts.output && !opts.output.toLowerCase().endsWith('.lnk')) {
      opts.output += '.lnk';
    }
    validate(opts);
    if (opts.viaConhost) {
      const launchTarget = opts.target;
      const quote = value => (/\s/.test(value) ? `"${value.replace(/"/g, '\\"')}"` : value);
      opts.target = join(process.env.WINDIR || 'C:\\Windows', 'System32', 'conhost.exe');
      opts.args = [quote(launchTarget), ...opts.args];
    }
    writeShortcut(opts);
    console.log(`Created ${opts.output}`);
  }
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
