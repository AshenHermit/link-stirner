import { existsSync } from 'node:fs';

const KNOWN = new Set(['--target', '--output', '--app-id', '--icon', '--cwd', '--args', '--help', '--via-conhost', '--cmd']);

const KEYS = {
  '--target': 'target',
  '--output': 'output',
  '--app-id': 'appId',
  '--icon': 'icon',
  '--cwd': 'cwd',
  '--cmd': 'cmd',
};

export function parseArgs(argv) {
  const opts = { target: '', args: [], output: '', appId: '', icon: '', cwd: '', help: false, viaConhost: false, cmd: '' };

  for (let i = 0; i < argv.length; i++) {
    const flag = argv[i];
    if (flag === '--via-conhost') {
      opts.viaConhost = true;
      continue;
    }
    if (flag === '--help' || flag === '-h') {
      opts.help = true;
      continue;
    }
    if (flag === '--') continue;
    if (flag === '--args') {
      i++;
      while (i < argv.length) {
        const token = argv[i];
        if (token === '--') {
          i++;
          break;
        }
        if (KNOWN.has(token)) break;
        opts.args.push(token);
        i++;
      }
      i--;
      continue;
    }
    const key = KEYS[flag];
    if (!key) throw new Error(`Unknown flag: ${flag}`);
    if (i + 1 >= argv.length) throw new Error(`Missing value for ${flag}`);
    opts[key] = argv[++i];
  }

  return opts;
}

export function validate(opts) {
  if (opts.appId !== undefined && opts.appId !== '') {
    if (opts.appId.length > 128) {
      throw new Error('AppUserModelID must be at most 128 characters');
    }
    if (!/^[A-Za-z0-9]+(\.[A-Za-z0-9]+){1,3}$/.test(opts.appId)) {
      throw new Error('AppUserModelID must be dot-separated pascal-case segments with no spaces');
    }
  }
  for (const [flag, key] of [['--target', 'target'], ['--output', 'output'], ['--app-id', 'appId'], ['--icon', 'icon']]) {
    if (!opts[key]) throw new Error(`Missing required flag: ${flag}`);
  }
  if (opts.target !== undefined && opts.target !== '' && !existsSync(opts.target)) {
    throw new Error(`Target does not exist: ${opts.target}`);
  }
  if (opts.icon !== undefined && opts.icon !== '' && !existsSync(opts.icon)) {
    throw new Error(`Icon does not exist: ${opts.icon}`);
  }
  if (opts.output !== undefined && opts.output !== '' && !opts.output.toLowerCase().endsWith('.lnk')) {
    throw new Error('Output must be a .lnk file');
  }
}
