# Design: фиксируем npm shim для stirlink

## Intent / why

`npm install -g @ashenhermit/link-stirner` должен делать команду `stirlink`
доступной в PowerShell и cmd без правки `PATH`. npm для `-g` уже имеет
global prefix в `PATH` (`%APPDATA%\npm`), но генерирует shim на основе
`package.json` `bin`. Для нативного `.exe` это может быть рабочий shim,
однако полагаться на поведение `cmd-shim` версии npm хрупко. Задача —
гарантированно записать shim, который вызывает `stirlink.exe` напрямую.

## Goals

- `stirlink --version` работает после `npm install -g` в PowerShell и cmd.
- Никаких изменений `PATH`, реестра и симлинков (Developer Mode не требуется).
- Idempotent: повторный `npm install -g` / локальная установка — no-op.

## Non-goals

- winget manifest / Command alias ( winget job уже `if: false` в release.yml,
  манифест ещё не в `microsoft/winget-pkgs`).
- Unix-совместимость (`package.json`: `"os": ["win32"]`).
- Установка/копирование самого `stirlink.exe` — это делает CI и zip-релиз.

## Constraints

- npm global prefix вычисляется, не хардкодится: `npm config get prefix`
  с fallback на `process.execPath` (catalog Node install root).
- Shim-файлы находятся в `<prefix>\stirlink{,.cmd,.ps1}`, реальный бинарник —
  в `<package-root>\stirlink.exe` (упакован через `files`).
- postinstall выполняется при локальной установке из репозитория, где
  `stirlink.exe` может отсутствовать — скрипт не должен падать.
- npm scripts best practice: warnings instead of hard failure for minor
  issues; non-zero exit only for real errors.

## Approaches

1. **postinstall переписывает npm-сгенерированные shims (выбран)** —
   минимальный, не требует прав, не трогает PATH.
2. `cmd-shim` как dependency — лишняя зависимость и не гарантирует обход
   problems с `.exe` в разных версиях npm; проще записать 3 коротких файла.
3. Windows symlink в npm prefix — требует Developer Mode / админа; хрупко.

## Decisions (builder calls)

- Имя скрипта: `scripts/fix-npm-shim.js`, чистый Node.js без зависимостей.
- `npm prefix` получаем через `child_process.execFileSync(process.execPath,
  [npmCliPath, 'config', 'get', 'prefix'])`; путь к `npm-cli.js` ищем рядом с
  `process.execPath` (`../node_modules/npm/bin/npm-cli.js`). Fallback —
  `path.resolve(process.execPath, '..', '..')` (para Node install root) если
  npm cli не найден.
- Записываем ровно те shim'ы, которые npm создал: `.cmd`, `.ps1`, и
  extensionless `stirlink` (sh-обвязка для Git Bash). Если файла нет —
  пропускаем, не создаём (чтобы не мусорить при локальной установке).
- Перезапись только если файл уже существует. Логика централизована в
  functions `cmdShim(exe)`, `ps1Shim(exe)`, `shShim(exe)`.
- В `.cmd` и `.ps1` вызываем абсолютный путь к `stirlink.exe` с `%*` / `@args`;
  это работает даже при копировании shim'а. `.cmd` — `@ECHO off` + вызов exe,
  `.ps1` — `& 'exe' @args` + `exit $LASTEXITCODE`. Extensionless shim:
  `#!/bin/sh` + `exec "<exe>" "$@"` для Git Bash.

## Verification evidence (2026-11-29)

- `npm install -g .` → `added 1 package`, postinstall переписал 3 shim'а.
- `cmd /c "stirlink --version"` → `stirlink 0.1.0`, exit 0.
- `powershell -NoProfile -Command "stirlink --version"` → `stirlink 0.1.0`, exit 0.
- `stirlink doctor` через shim → 4/4 проверки ok.
- Повторный `npm install -g .` без uninstall → `EEXIST` на extensionless shim
  (酸酯 npm), лечится `npm uninstall -g` перед reinstall. Это задокументировано
  в README. Postinstall при повторном ручном запуске — idempotent.