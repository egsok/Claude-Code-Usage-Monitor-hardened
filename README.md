![Windows](https://img.shields.io/badge/platform-Windows-blue)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)

# Claude Code Usage Monitor Hardened

[English](#english) · [Русский](#русский)

This is a security-focused fork of
[CodeZeno/Claude-Code-Usage-Monitor](https://github.com/CodeZeno/Claude-Code-Usage-Monitor).
The original project provides a useful native Windows taskbar monitor. This fork
keeps that functionality while narrowing what a passive monitoring utility is
allowed to execute and update on the user's machine.

![Screenshot](.github/animation.gif)

## Release channels / Версии

**[Download the latest v2 / Скачать последнюю версию v2](https://github.com/egsok/Claude-Code-Usage-Monitor-hardened/releases/latest)**

- [v2 installation / Установка v2](https://github.com/egsok/Claude-Code-Usage-Monitor-hardened/blob/agent/upstream-v2.23-hardened-integration/README.md#installation)
- [Signed updates and recovery / Обновления и восстановление](https://github.com/egsok/Claude-Code-Usage-Monitor-hardened/blob/agent/upstream-v2.23-hardened-integration/docs/updater.md)
- [Rollback from 2.23.7 / Откат с 2.23.7 на 2.23.6-hardened.2](https://github.com/egsok/Claude-Code-Usage-Monitor-hardened/releases/tag/v2.23.6-hardened.2)

**Upgrading from a v2 build earlier than 2.23.7?** Install the latest release manually.
Download the EXE from **Assets**, verify it against `SHA256SUMS.txt`, close
the monitor, back up the old EXE and replace it at the same path. Start the
new EXE. For future releases, click the version in the dashboard and confirm.
The monitor verifies the release signature before replacing the EXE and restarting.

**Переход со старых сборок v2 на 2.23.7 или новее выполняется вручную.**
Скачайте EXE из **Assets**, сверьте его SHA-256 с `SHA256SUMS.txt` и закройте монитор. Сохраните копию
прежнего EXE, замените его новым по тому же пути и запустите. В следующий раз
нажмите на номер версии в настройках и подтвердите обновление. Монитор проверит
подпись выпуска, заменит EXE и перезапустится.

**v1 → v2.** V2 uses a separate profile and reads Claude usage without sending
Messages API probes. It does not import v1 settings automatically.
У v2 отдельный профиль. Настройки из v1 автоматически не переносятся.
Для проверки лимитов Claude в v2 нет резервного запроса к Messages API.

The sections below cover **v1** (`main`, source version 1.7.0).
Ниже описана **v1** с резервным запросом к Messages API.
[v1.6.4 release / Выпуск v1.6.4](https://github.com/egsok/Claude-Code-Usage-Monitor-hardened/releases/tag/v1.6.4).

## English

A lightweight Windows taskbar widget for people already using Claude Code, with optional Codex and Google Antigravity usage display.

It sits in your taskbar and shows how much of your Claude Code, Codex, and/or Antigravity usage window you have left, without needing to open the terminal or the provider site.

### Why This Fork Exists

During a source review, we found two behaviors that were useful for convenience
but broader than we want from a passive usage monitor:

1. When credentials expired, the original app could start Claude Code or Codex
   CLI commands in the inherited working directory to trigger an authentication
   refresh. Agent CLIs can load project-local configuration, instructions, and
   hooks, so launching them implicitly creates behavior beyond simply reading
   usage information.
2. The portable self-updater could download the executable from the latest
   GitHub release and replace the running binary without a separately verified
   digital signature or checksum.

These behaviors appeared to be convenience features; we found no indication of
malicious intent. This fork simply adopts a narrower trust model.

### Hardened Changes

- Never launches Claude Code or Codex CLI commands. If Claude's short-lived
  access token expires, the app keeps the last known values visible, marks them
  as paused, and reconnects automatically after Claude Code refreshes its local
  credentials. The last successful Claude usage snapshot persists across app
  restarts without storing credentials. Any required login remains a manual
  user action.
- Portable v1 checks for releases without downloading or replacing its EXE.
- Includes a regression test that guards against reintroducing background agent
  CLI launches.
- Uses a repository and future package identity separate from the upstream app.
- Shows reset countdowns of 24 hours or more in tenths of a day, rounded down
  (`47h 59m` becomes `1.9d`). Whole-day truncation could otherwise hide almost
  24 hours and misleadingly show `1d` when nearly two days remained.

This remains a local credential-reading utility: it must read provider OAuth
credentials and send them to the corresponding official usage endpoints. See
[Privacy And Security](#privacy-and-security) for the exact data flow.

### What's New in v1.7.0

- **Settings → Monitors** selects taskbar copies with checkboxes. Each copy keeps
  its own position and DPI; all share the same usage data and polling.
- Monitor selection follows Windows device identity instead of taskbar order.
  First launch migrates to the primary screen and backs up the old settings.
- Disconnected screens keep their positions. If none of the selected taskbars
  is available, one temporary copy appears on the primary taskbar.
- Floating stays a single window; switching back restores the taskbar copies.
- Explorer recovery recreates child widgets without restarting polling. Tray
  movement is debounced, and taskbar geometry queries no longer call the appbar service.
- Claude fallback probes now use the current Haiku alias. Hardened restrictions remain.

### Previous release: v1.6.4

- Reset countdowns from 24 hours upward now show tenths of a day instead of
  truncating to whole days. For example, `47h 59m` is shown as `1.9d`, not `1d`.
- The compact provider layout reserves more room for countdown text, so values
  such as `54%·14h` and decimal-day countdowns stay clear of the next provider.

## What You Get

- A **5h** bar for your current 5-hour Claude usage window
- A **7d** bar for your current 7-day window
- A compact **Fable** weekly-limit indicator beside the overall 7-day Claude
  limit, when Anthropic returns that model-specific quota
- Optional Codex usage bars alongside Claude Code
- Optional Antigravity model usage bars for Google's 5-hour and weekly Gemini quota windows
- A live countdown until each limit resets
- A small native widget that lives directly in the Windows taskbar
- System tray icon badges showing your enabled model usage percentage
- Left-click the tray icon to toggle the taskbar widget on or off
- Right-click options for refresh, displayed models, update frequency, language, startup, widget visibility, and updates
- Taskbar copies on selected monitors, with independently saved positions
- Taskbar, freely movable floating-window, and tray-only placement modes

### Fable Weekly Limit

When Anthropic returns a model-specific weekly Fable quota, the widget shows it
as a separate compact `F` meter beside the overall `7d` Claude meter. Both
values remain visible without increasing the Windows taskbar height. The Fable
meter is hidden automatically when an authoritative usage response does not
include that quota. A trailing `~` means the last known value is being shown
while a more detailed provider response is retried.

![Compact Fable weekly-limit indicator in the Windows taskbar](.github/screenshots/fable-taskbar.png)

## Who This Is For

This app is for Windows users who already have **Claude Code (CLI or App) installed and signed in**.

Codex support is optional. To show Codex usage, install and sign in to the Codex CLI, then enable Codex from the right-click **Models** menu.

Antigravity support is optional too. To show Antigravity usage, install and sign in to Google Antigravity, then enable the **Antigravity** model from the right-click **Models** menu.

It works best if you want a simple "how close am I to the limit?" display that is always visible.

## Requirements

- Windows 10 or Windows 11
- Claude Code (CLI or App) installed and authenticated
- Optional: Codex CLI installed and authenticated, if you want Codex usage
- Optional: Google Antigravity installed and authenticated, if you want Antigravity usage

If you use Claude Code through WSL, that is supported too. The monitor can read your Claude Code credentials from Windows or from your WSL environment.

## Install

For v1, build from `main` or download `claude-code-usage-monitor.exe` from
[v1.6.4](https://github.com/egsok/Claude-Code-Usage-Monitor-hardened/releases/tag/v1.6.4).

For portable use with **Start with Windows**, place the executable in a stable
folder before enabling the option. Recommended per-user location:

```text
%LOCALAPPDATA%\Programs\ClaudeCodeUsageMonitor\claude-code-usage-monitor.exe
```

Do not enable startup from a temporary download or build directory: the Run
entry intentionally follows the exact executable that enabled it.

Portable v1 updates require manual installation.

## Use

Run:

```powershell
claude-code-usage-monitor
```

Once running, it will appear in your taskbar and as one or more tray icons in the notification area.

- Drag the visible grip on the left edge to move the widget
- Use **Settings → Monitors** to select screens; drag each copy within its own taskbar
- Reset position from a widget to reset that copy, or from the tray to reset all copies
- To hide every copy, use **Tray only** or left-click a provider tray icon
- Use **Settings → Placement → Floating** to move the widget anywhere on screen
- Use **Settings → Placement → Tray only** to hide the widget while keeping its tray icons
- Right-click the taskbar widget or tray icon for refresh, displayed models, update frequency, Start with Windows, reset position, language, updates, and exit
- Left-click the tray icon to toggle the taskbar widget on or off
- Enable `Start with Windows` from the right-click menu if you want it to launch automatically when you sign in

### Models

Use the right-click **Models** menu to choose what the widget displays:

- **Claude Code** is enabled by default
- **Codex** can be enabled alongside Claude Code or shown by itself
- **Antigravity** can be enabled alongside the other providers or shown by itself as its own model column

When multiple models are shown, each model has its own usage bar and matching usage text color. Antigravity prefers Google's Gemini quota summary when available and falls back to model quota data when needed.

### System Tray Icon

The tray icon shows your current 5-hour usage as a percentage badge.

If multiple providers are enabled, the app shows one tray icon per provider. If only one model is enabled, it shows one tray icon.

The Claude Code tray icon uses the same warm usage colors as the Claude bar. The Codex tray icon uses a black and white badge style. The Antigravity tray icon uses a blue badge style.

Hovering over a tray icon shows the usage values for that model.

## Diagnostics

If you need to troubleshoot startup or visibility issues, run:

```powershell
claude-code-usage-monitor --diagnose
```

This writes a log file to:

```text
%TEMP%\claude-code-usage-monitor.log
```

Settings are saved to:

```text
%APPDATA%\ClaudeCodeUsageMonitor\settings.json
```

The last successful Claude usage snapshot is saved separately to:

```text
%APPDATA%\ClaudeCodeUsageMonitor\usage-cache.json
```

## Account Support

This app works with the same account types that Claude Code itself supports.

As of **March 19, 2026**, Anthropic's Claude Code setup documentation says:

- **Supported:** Pro, Max, Teams, Enterprise, and Console accounts
- **Not supported:** the free Claude.ai plan

If Anthropic changes Claude Code availability in the future, this app should follow whatever Claude Code supports, as long as the usage data remains exposed through the same authenticated endpoints.

## Privacy And Security

This project is **open source**, so you can inspect exactly what it does.

What the app reads:

- Your local Claude Code OAuth credentials from `~/.claude/.credentials.json`
- If needed, the same credentials file inside an installed WSL distro
- If Codex is enabled, your local Codex credentials from `$CODEX_HOME/auth.json` or `~/.codex/auth.json`
- If Antigravity is enabled, your local Antigravity OAuth token from Windows Credential Manager target `gemini:antigravity`

What the app sends over the network:

- Requests to Anthropic's Claude endpoints to read your usage and rate-limit information
- Requests to ChatGPT's Codex usage endpoint to read your Codex usage and rate-limit information, if Codex is enabled
- Requests to Google's Cloud Code / Antigravity endpoints to read your Antigravity quota information, if Antigravity is enabled
- Requests to GitHub only when the app checks this fork for a newer release
- If proxy environment variables such as `HTTPS_PROXY`, `HTTP_PROXY`, or `ALL_PROXY` are set, those outbound requests may use that proxy

What the app stores locally:

- Widget position
- Selected taskbar / screen
- Placement mode and floating-window position
- Widget visibility
- Polling frequency
- Language preference
- Last update check time
- Displayed model preferences
- The last successful Claude usage percentages and reset times, including any
  model-specific Fable limit returned by Anthropic; no credentials are stored
  in this cache

What it does **not** do:

- It does not send your credentials to any other server
- It does not use a separate backend service
- It does not collect analytics or telemetry
- It does not upload your project files
- It does not directly edit your Codex credentials file

Notes:

- If Claude's access token expires, the app keeps the last known Claude values visible with a pause marker and watches the credential file. Open Claude Code and send a message; the monitor reconnects automatically after Claude Code refreshes the token.
- If your Codex token expires, the app reports an authentication error and waits for you to sign in manually.
- The app never launches Claude Code or Codex CLI commands in the background
- If your Antigravity token is expired, open Antigravity and sign in again. The monitor does not write Windows Credential Manager entries itself.
- Portable v1 installs never download or replace executable files
- Proxies should be trusted because proxied usage requests include your OAuth bearer token inside the TLS connection

## How It Works

The monitor:

1. Finds your enabled model login credentials
2. Reads your current usage from Anthropic, ChatGPT, and/or Google's Antigravity endpoints
3. Shows the result directly in the Windows taskbar
4. Keeps the widget aligned with the selected taskbar and tray area
5. Refreshes periodically in the background

If the newer usage endpoint is unavailable, it can fall back to reading the rate-limit headers returned by Claude's Messages API.

## Open Source

This project is licensed under MIT.

If you want to inspect the behavior or audit the code, everything is in this repository.

## Русский

Это security-focused fork проекта
[CodeZeno/Claude-Code-Usage-Monitor](https://github.com/CodeZeno/Claude-Code-Usage-Monitor) —
полезного нативного Windows-виджета, который показывает лимиты Claude Code,
Codex и Google Antigravity прямо в панели задач. Hardened-версия сохраняет эту
функциональность, но сужает полномочия фоновой утилиты.

### Почему появился этот fork

При проверке исходного кода мы обнаружили два удобных, но нежелательных для
пассивного монитора поведения:

1. При истечении авторизации исходная версия могла сама запускать команды Claude
   Code или Codex CLI в унаследованной рабочей директории, чтобы обновить токен.
   Агентские CLI могут загружать локальные инструкции, конфигурацию и hooks
   проекта, поэтому такой запуск способен делать больше, чем простое чтение
   статистики использования.
2. Portable self-updater мог скачать исполняемый файл из последнего GitHub
   Release и заменить текущий `.exe` без отдельной проверки цифровой подписи или
   контрольной суммы.

Это выглядело как реализация функций для удобства, а не как злонамеренное
поведение. Hardened-fork просто использует более строгую модель доверия.

### Что изменено

- Приложение никогда не запускает Claude Code или Codex CLI. Если короткий
  access token Claude истёк, последние значения остаются на экране с отметкой
  паузы. После обновления credentials самим Claude Code монитор подключается
  автоматически. Последний успешный snapshot использования сохраняется между
  перезапусками без credentials. Если потребуется вход, пользователь выполняет
  его вручную.
- Portable-версия v1 только сообщает о новом выпуске. Она не скачивает
  и не заменяет собственный `.exe`.
- Добавлен регрессионный тест, запрещающий возвращение фонового запуска агентов.
- Репозиторий и будущий WinGet package ID отделены от оригинального проекта.
- Таймеры сброса от 24 часов показывают дни с десятыми долями и округлением вниз
  (`47ч 59м` отображается как `1.9д`). При выводе только целых дней терялось до
  23 часов 59 минут, поэтому почти двое суток могли выглядеть как `1д`.

### Что нового в v1.7.0

- В **Настройки → Мониторы** можно галочками выбрать экраны для показа виджета.
  Каждая копия запоминает свою позицию; данные и опрос провайдеров общие.
- Мониторы запоминаются по идентификатору устройства Windows. При первом запуске
  выбирается основной экран и создаётся резервная копия прежних настроек.
- При отключении всех выбранных экранов появляется временная копия на основном.
  При подключении выбранного экрана возвращаются сохранённые позиции.
- Floating остаётся одним окном. Возврат в панель задач восстанавливает копии.
- Восстановление после перезапуска Explorer не останавливает приложение; события
  трея обрабатываются после завершения серии изменений, чтобы уменьшить дрожание.
- Обновлена модель резервного запроса Claude; ограничения hardened-версии сохранены.

### Предыдущий релиз: v1.6.4

- Таймеры от 24 часов теперь показывают десятые доли дня вместо целых дней:
  например, `47ч 59м` отображается как `1.9д`, а не как `1д`.
- В компактной раскладке увеличено место под таймер: значения вроде `54%·14ч`
  и дробного количества дней больше не заходят под следующий индикатор.

Утилите по-прежнему требуется читать локальные OAuth-данные провайдеров и
отправлять их на официальные endpoints статистики. Полный перечень читаемых,
отправляемых и сохраняемых данных приведён в разделе
[Privacy And Security](#privacy-and-security).

Для запуска нужны Windows 10/11 и уже авторизованный Claude Code. Поддержка
Codex и Google Antigravity включается опционально. Если access token Claude
истёк, откройте Claude Code и отправьте сообщение: монитор заметит обновление
credentials и восстановит данные автоматически. Если Claude запросит вход,
выполните его вручную.

Если Anthropic возвращает отдельный недельный лимит Fable, он показывается в
строке `7d` рядом с общим недельным лимитом Claude как самостоятельный
компактный индикатор `F`. Оба значения остаются видны без увеличения высоты
панели задач. Если полноценный ответ не содержит отдельного лимита Fable,
индикатор автоматически скрывается. Символ `~` означает, что временно показано
последнее известное значение, пока приложение повторяет подробный запрос.

![Компактный индикатор недельного лимита Fable в панели задач](.github/screenshots/fable-taskbar.png)

Выбрать экраны можно через **Настройки → Мониторы**. Перетаскивание за левую
ручку меняет положение только этой копии внутри её панели. Сброс из меню
виджета действует на него, сброс из трея — на все копии. После смены разъёма
Windows может присвоить экрану новый идентификатор: тогда выберите его заново.

Через **Настройки → Размещение** можно оставить виджет в панели задач,
переключить его в свободно перемещаемое плавающее окно или оставить только
значки в системном трее. Для перемещения используется заметная ручка на левом
краю виджета; позиция сохраняется между запусками.
