# link-stirner / stirlink — дизайн

Дата: 2026-11-29. Ветка: `link-stirner` (repo `C:\Users\hermit\webdev\fresh-launcher`, remote `https://github.com/AshenHermit/link-stirner.git`).

## Зачем

В текущем Node.js CLI каждый сценарий — отдельный вызов с кучей флагов; конфиг не сохраняется, ярлыки пересоздаются вручную. Нужен один бинарник `stirlink.exe`, который хранит описания проектов в JSON и умеет создавать/обновлять/запускать ярлыки. Ключевое требование из предыдущего эксперимента: иконка живой кнопки панели задач берётся не из `.lnk`, а из свойств окна, и работает только полная четвёрка `AppUserModel`свойств. Это должно сохраниться без внешних `.ps1`-скриптов.

## Goals

- Один `stirlink.exe` на все команды; конфиги — JSON, по файлу на запись.
- `create/remove/edit/list/run/sync/doctor` + мини-TUI без аргументов.
- `create` кладёт `.lnk` на Desktop; PNG-иконка ресайзится и конвертится в мульти-ICO.
- Отдельная кнопка в панели задач и своя иконка для каждого проекта (VS Code, fresh, любые GUI/console).
- Сборка и публикация релизов по тегу `vX.X`: GitHub Releases + WinGet.

## Non-goals

- Linux/macOS, админ-права, Patches установки VS Code, глобальная замена иконок.
- Демон/служба, автообновление внутри приложения, свой WinGet source.
- Изменение ярлыков, не зарегистрированных в конфигах `stirlink`.

## Anti-goals

- Отдельные скрипты на команду, `.ps1`-хелперы рядом с ярлыком.
- Общий `config.json` с ручным редактированием/merge-конфликтами.

## Constraints

- Windows 10+, без прав администратора.
- AppID: ≤128 символов, без пробелов.
- Выходной файл всегда `.lnk`.
- Иконка обязана существовать на момент создания.
- `RelaunchCommand` и `RelaunchDisplayNameResource` выставляются **только парой**; без пары `RelaunchIconResource` игнорируется (проверено).
- Не трогать незакоммиченные правки пользователя: `package.json` и `docs/` в ветке `link-stirner`.
- Без push/PR/merge без явной просьбы.

## Рассмотренные подходы

| Решение | Выбрано | Альтернативы и почему отклонены |
|---|---|---|
| Запись `.lnk` | Чистый Rust COM (`windows` crate): `IShellLinkW` + `IPropertyStore` | PowerShell-скрипт — лишний процесс и зависимость; копирование готового `.lnk` — нельзя задать AppID |
| Иконка панели | Внутренний режим `--launch <id>` того же `stirlink.exe`: ярлык указывает на бинарник, он запускает приложение и ставит 4 свойства окна | Внешний `.ps1` — мусор рядом с ярлыком; DLL-инъекция — избыточна и требует админа |
| Конфиги | `%APPDATA%\stirlink\links\<id>.json`, `icons\<id>.ico` | Один `config.json` — конфликты и сложный `edit` |
| TUI | `dialoguer` + `console`: меню стрелками и пошаговые промпты | `ratatui` — тяжелее, чем нужно для мини-TUI |
| PNG→ICO | `image` для decode/resize + собственный ICO-контейнер с PNG-кадрами | `ico` crate — лишняя зависимость; внешний `magick` — не гарантирован |
| Тип консоли | Авто-определение PE `Subsystem` (2=GUI, 3=console), консольные через `conhost.exe`, override `--console` | Всегда `conhost` — ломает GUI; всегда напрямую — console-приложения теряют отдельную кнопку |
| WinGet | `wingetcreate update` + PR в `microsoft/winget-pkgs` с `WINGET_PAT` | Свой source требует хостинга; первый манифест всё равно подаётся вручную |

## Решения билдера (приняты здесь, не согласованы отдельно)

- Имя data-директории — `stirlink` (не `link-stirner`), чтобы совпадать с бинарником.
- Имя файла на Desktop: `<name>.lnk`; `--name` по умолчанию равен `<id>`; `--output` может переопределить путь.
- AppID по умолчанию: `StirLink.<id>` после санитизации; `--app-id` переопределяет.
- Тестовый оверрайд: env `STIRLINK_HOME` подменяет `%APPDATA%\stirlink`, чтобы тесты не трогали реальные данные.
- Бинарник собирается как **console-приложение** (обычный subsystem), чтобы `list`/`doctor`/ошибки были видны из терминала; в скрытом режиме `--launch <id>` на старте вызывается `FreeConsole()`, поэтому окно консоли от ярлыка не появляется.
- `icon_source` при `create` нормализуется в абсолютный путь; `sync` переконвертирует иконку именно из него, независимо от cwd.
- `remove` и перезапись существующего `.lnk` сверяют, что файл уже наш: target заканчивается на `stirlink.exe`, аргументы равны `--launch <id>`, AppID совпадает с конфигом. При несовпадении — отказ без `--force`.
- `sync` всегда переписывает target ярлыка на `current_exe()`; после обновления WinGet пользователь запускает `stirlink sync`, `doctor` предупреждает о рассинхроне пути.
- Поиск окна: сначала по PID запущенного процесса; если процесс уже передал команду работающему экземпляру — по exe-пути владельца окна с приоритетом недавно изменённого заголовка/foreground. Если за 15 с окно не найдено — таймаут, иконка остаётся родной; `doctor` сообщает об этом.

## Команды

```
stirlink create <id> --name "Work Project" --icon .\work.ico --exec code --args "C:\Projects\Work"
stirlink remove <id>
stirlink edit <id> [--name ...] [--icon ...] [--exec ...] [--args ...] [--app-id ...] [--console ...] [--output ...]
stirlink list
stirlink run <id>
stirlink sync
stirlink doctor
stirlink                       # мини-TUI
```

`create`: валидирует id/AppID/иконку, конвертирует иконку, пишет JSON, создаёт `.lnk`.
`edit`: применяет только переданные флаги, затем пересоздаёт `.lnk`.
`remove`: удаляет JSON, сгенерированную иконку и `.lnk` (только если он из конфига).
`list`: таблица `id | name | exec | args | output | lnk-ok`.
`sync`: пересоздаёт `.lnk` для всех конфигов; ненулевой exit при ошибке.
`run`: та же логика запуска, что и внутренний режим.
`doctor`: проверяет каталоги, доступность Desktop, корректность JSON, существование иконки, резолв `exec` через `where.exe`, длину/пробелы AppID, наличие `.lnk`, `conhost.exe`, PE-подсистему; печатает проблемы и подсказки.
Без аргументов: `dialoguer::Select` → выбрать действие → `create/edit` дополнительно спрашивают поля; остальные выполняются сразу.

## Формат конфига

`%APPDATA%\stirlink\links\<id>.json`:

```json
{
  "id": "vscode-work",
  "name": "Work Project",
  "icon_source": ".\\work.ico",
  "icon": "C:\\Users\\hermit\\AppData\\Roaming\\stirlink\\icons\\vscode-work.ico",
  "exec": "code",
  "args": ["C:\\Projects\\Work"],
  "app_id": "StirLink.vscode-work",
  "console": null,
  "output": "C:\\Users\\hermit\\Desktop\\Work Project.lnk"
}
```

`console: null` = авто по PE; `true`/`false` = явный override. `args` — массив токенов (кавычки в `--args` обрабатываются общим `tokenize`).

## Запуск и иконка панели

1. Резолв `exec`: `where.exe <name>`, все строки; приоритет `.exe`; для `.cmd`/`.bat` искать `<stem>.exe` в той же папке и родителе (случай `bin\code` → `Code.exe`); иначе первая строка.
2. PE Subsystem target-файла: 2 → GUI, 3 → console.
3. Console: запуск `C:\Windows\System32\conhost.exe <resolved-exe> <args...>`; окно принадлежит PID conhost (класс `ConsoleWindowClass`).
4. GUI: прямой запуск `<resolved-exe> <args...>`; окно ищется по PID запущенного процесса.
5. Опрос `EnumWindows`/`GetWindowThreadProcessId` до 15 с: сначала видимый top-level window с PID запущенного процесса; если его нет (процесс передал команду работающему экземпляру), — окно, владелец которого имеет тот же путь exe, с приоритетом недавно изменённого заголовка/foreground. При таймауте иконка остаётся родной, `doctor` сообщает о проблеме.
6. `SHGetPropertyStoreForWindow` + `IPropertyStore::SetValue`/`Commit`, четыре `PROPERTYKEY` с fmtid `9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3`:
   - pid 5 `ID` = AppID;
   - pid 2 `RelaunchCommand` = цитированная команда запуска;
   - pid 4 `RelaunchDisplayNameResource` = `name` (plain text);
   - pid 3 `RelaunchIconResource` = `<abs icon>,0`.
7. Бинарник — console-приложение; в режиме `--launch <id>` на старте вызывается `FreeConsole()`, поэтому launcher не показывает окно и завершается после п. 6.

На `.lnk` дополнительно выставляется AppID через `IPropertyStore` и `SetIconLocation(icon, 0)`, `SetArguments("--launch <id>")`, `SetWorkingDirectory(dir(binary))`, `SetDescription(name)`.

## ICO

Взять `image::open`, для размеров 16/32/48/64/128/256 сделать `resize` (Lanczos3, in-place fit с прозрачным паддингом), закодировать каждый кадр в PNG, собрать ICO вручную: `ICONDIR` + `ICONDIRENTRY` (32bpp, planes=1) + сдвиги + PNG-байты. Сохранить в `icons\<id>.ico`. Уже существующий `.ico` просто скопировать. `sync` переконвертирует заново из `icon_source`.

## Релиз

`.github/workflows/release.yml`, trigger `push.tags: ['v*']`:

1. `dtolnay/rust-toolchain@stable`, target `x86_64-pc-windows-msvc`, `cargo build --release --locked`.
2. `Compress-Archive`: `stirlink.exe` + `README.md` + `LICENSE` → `stirlink-<tag>-x86_64-pc-windows-msvc.zip`; посчитать SHA256.
3. `softprops/action-gh-release@v2`: загрузить zip, `generate_release_notes: true`, в тело добавить checksum.
4. WinGet job: `wingetcreate update AshenHermit.link-stirner --version <v> --urls <zip-url> --submit --token ${{ secrets.WINGET_PAT }}`.
5. README документирует `WINGET_PAT` и ручную первую подачу манифеста в `winget-pkgs` (до первого мержа шаг 4 не сработает).

## Отдано билдеру

Порядок файлов/модулей, конкретные версии крейтов, детали error handling и юнит-тестов, текст README, точные флаги `clap` и формат сообщений `doctor`.
