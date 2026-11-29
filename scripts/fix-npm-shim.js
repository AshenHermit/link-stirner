// npm generates shims from package.json `bin`. For a native Windows .exe the
// generated `node`-based wrapper is fragile across npm versions. On global
// install, rewrite the shims in npm's global prefix so they call the packaged
// stirlink.exe directly. No PATH, registry or symlink changes required.
const { execFileSync } = require('node:child_process')
const fs = require('node:fs')
const path = require('node:path')

const BIN_NAME = 'stirlink'
const EXE_NAME = 'stirlink.exe'

function npmPrefix() {
  const cli = path.join(
    path.dirname(process.execPath),
    'node_modules',
    'npm',
    'bin',
    'npm-cli.js'
  )
  if (fs.existsSync(cli)) {
    try {
      const prefix = execFileSync(process.execPath, [cli, 'config', 'get', 'prefix'], {
        encoding: 'utf8',
        stdio: ['ignore', 'pipe', 'ignore'],
      }).trim()
      if (prefix && fs.existsSync(prefix)) return prefix
    } catch {
      // fall through to the Node install root
    }
  }
  return path.resolve(path.dirname(process.execPath), '..')
}

function cmdShim(exe) {
  // %~dp0 already ends with a backslash; use the absolute exe path so this
  // works even when the shim is copied or npm's layout changes.
  return (
    '@ECHO off\r\n' +
    `"${exe}" %*\r\n`
  )
}

function ps1Shim(exe) {
  const q = exe.replace(/'/g, "''")
  return (
    '#!/usr/bin/env pwsh\n' +
    '$ErrorActionPreference = "Stop"\n' +
    `& '${q}' @args\n` +
    'exit $LASTEXITCODE\n'
  )
}

function shShim(exe) {
  const sh = exe.split(path.sep).join('/')
  return `#!/bin/sh\nexec "${sh}" "$@"\n`
}

function main() {
  if (process.platform !== 'win32') return

  const exe = path.join(__dirname, '..', EXE_NAME)
  if (!fs.existsSync(exe)) {
    // Local install from a source checkout: no packaged binary, nothing to fix.
    return
  }

  const binDir = npmPrefix()
  const rewrites = [
    [path.join(binDir, BIN_NAME + '.cmd'), cmdShim(exe)],
    [path.join(binDir, BIN_NAME + '.ps1'), ps1Shim(exe)],
    [path.join(binDir, BIN_NAME), shShim(exe)],
  ]

  let writes = 0
  for (const [target, content] of rewrites) {
    // Only rewrite shims npm actually created. Do not create files for a
    // local install or an unusual npm layout.
    if (fs.existsSync(target)) {
      fs.writeFileSync(target, content, 'utf8')
      writes++
    }
  }
  if (writes) {
    console.log(`stirlink: fixed ${writes} npm shim(s) in ${binDir}`)
  }
}

try {
  main()
} catch (err) {
  // A shim failure should not make an otherwise successful install fail.
  console.warn(`stirlink: could not fix npm shims: ${err.message}`)
}
