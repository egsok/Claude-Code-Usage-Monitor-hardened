<div align="center">

<img src="src/icons/icon.svg" width="88" alt="">

# Limitik

**AI limits in your Windows taskbar**

**English** · [Русский](README.ru.md)

[![Latest release](https://img.shields.io/github/v/release/egsok/limitik?style=for-the-badge&color=2c1a72)](https://github.com/egsok/limitik/releases/latest)
![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%7C%2011-452ba6?style=for-the-badge)
[![License: MIT](https://img.shields.io/badge/License-MIT-e11b76?style=for-the-badge)](LICENSE)

[**Download for Windows**](https://github.com/egsok/limitik/releases/latest) · [User guide](USER_GUIDE.md) · [What's new](CHANGELOG.md)

<img src=".github/limitik.gif" width="420" alt="Limitik in the Windows taskbar, enlarged: usage bars, percentages and time to reset for Claude, Gemini and Codex. Sample data.">

</div>

How much of your Claude week is left? When does the five-hour window reset?
Limitik keeps the answer in the taskbar, so you don't have to open a settings
page or type `/usage` in the middle of work.

## What you see

Each row is one limit: the service, the window (`5h`, `7d`, `30d`), a bar, the percentage
used and the time until it resets. This is the default theme, Icon Grid, in its three palettes:

![Icon Grid with sample data for Claude, Gemini, Codex, OpenCode, Cursor, Grok and Copilot in three palettes and on a light taskbar](.github/icon-grid.png)

- **Seven services.** Claude Code, Codex, Google Antigravity, OpenCode Go, Cursor,
  Grok Build and GitHub Copilot. Turn on only the ones you use.
- **Several accounts** for Claude Code and Codex.
- **Every monitor.** Each taskbar can have its own copy with its own position and scale.
- **Used or remaining.** Count up from zero or down from the full allowance.
- **Your own look.** Pick another bundled theme or draw one in the visual Theme Studio.

## Installation

You need Windows 10 or 11 and at least one supported service that is already signed in.

1. Download `claude-code-usage-monitor.exe` from the [latest release](https://github.com/egsok/limitik/releases/latest).
   The file keeps the app's former name so that existing copies can update.
2. Put it in a permanent folder, for example `%LOCALAPPDATA%\Programs\Limitik`, and start it.
3. Right-click the widget or its tray icon, choose **Open Dashboard** and turn on
   your services under **Settings → Providers**.

The EXE has no Windows publisher certificate, so SmartScreen may warn you on the first
start. Before you choose **More info → Run anyway**, compare the file's hash with
`SHA256SUMS.txt` from the same release:

```powershell
Get-FileHash .\claude-code-usage-monitor.exe -Algorithm SHA256
```

**Updates.** Limitik tells you about a new version and installs it only after you confirm.
It checks the release signature before replacing the EXE and keeps the old file. Versions
before 2.23.7 have to be [updated manually](docs/updater.md#manual-update-and-recovery).

## Provider setup

Limitik uses the sign-in you already have. It never asks for a password.

| Provider | What to do |
| --- | --- |
| Claude Code | Sign in with the CLI or the Claude desktop app. Windows and WSL are both detected. |
| Codex | Sign in to the Codex CLI. |
| Google Antigravity | Sign in to Antigravity. |
| Cursor | Sign in to Cursor. |
| Grok Build | Run `grok login`. |
| GitHub Copilot | Sign in with the Copilot CLI (`copilot`, then `/login`) or `gh auth login`. |
| OpenCode Go | Add a workspace ID and a session cookie, [see how](USER_GUIDE.md#opencode-go). |

Environment variables and other details are in the [user guide](USER_GUIDE.md#provider-details).

## Data and privacy

- **No server of ours.** Limitik reads your local sign-in and asks each enabled
  service for usage directly. There is no telemetry or analytics.
- **Your credentials stay as they are.** Limitik does not change provider files.
  When a login expires, you renew it in the provider's own app.
- **It does not spend your limits.** Claude usage comes only from
  `GET /api/oauth/usage`, never from test messages. Limitik does not launch agent CLIs.
- **It does not hammer the services.** Automatic refreshes wait at least the interval
  you set. The one exception is a single repeat when the Claude login changes during
  a refresh. Every refresh respects the server's `Retry-After`.

Apart from the services, Limitik contacts GitHub to check for new versions.

## Troubleshooting

**No readings or an error.** Hover over the tray icon to see the reason, or look at
**Settings → Providers → Accounts**. An expired login is fixed by signing in again in
the provider's app. Then press **Refresh now**.

**Still not working.** Turn on logging in **Diagnostics**, repeat the problem, copy the log
and open an [issue](https://github.com/egsok/limitik/issues). Remove account names and other
personal details first. Report suspected vulnerabilities privately, as described in
[SECURITY.md](SECURITY.md).

| | |
| --- | --- |
| Log | `%TEMP%\claude-code-usage-monitor-hardened-upstream2.log` |
| Settings | `%APPDATA%\ClaudeCodeUsageMonitorHardenedUpstream2\settings.json` |

## Build from source

With [Rust](https://www.rust-lang.org/tools/install) and the Visual Studio C++ Build Tools installed:

```powershell
cargo +1.95.0 build --release --locked
```

The result is `target\release\claude-code-usage-monitor.exe`.
See [CONTRIBUTING.md](CONTRIBUTING.md) for development setup.

## Origin

Limitik grew out of [Claude Code Usage Monitor](https://github.com/CodeZeno/Claude-Code-Usage-Monitor)
by Code Zeno. This fork adds an independent widget on each monitor, signed updates and
its own themes, and it never launches agents or sends messages to read your usage.
Up to 2.23.9 it was called Claude Code Usage Monitor — Hardened. Details are in the
[integration notes](docs/UPSTREAM-V2.23-INTEGRATION.md).

## Author

Built by [Egor Sokolov](https://egorsokolov.ru/): 10 years in product (Sberbank, Rolf,
Claustrophobia), now building tools with AI agents. I write about it in Russian in my
Telegram channel «Нейросеть не виновата».

[![Telegram: Нейросеть не виновата](https://img.shields.io/badge/Telegram-%D0%9D%D0%B5%D0%B9%D1%80%D0%BE%D1%81%D0%B5%D1%82%D1%8C%20%D0%BD%D0%B5%20%D0%B2%D0%B8%D0%BD%D0%BE%D0%B2%D0%B0%D1%82%D0%B0-26A5E4?style=for-the-badge&logo=telegram&logoColor=white)](https://t.me/+ENz-Q2RhiR0xZWEy)

My other open-source tools:

- [plan-tango](https://github.com/egsok/plan-tango): a Claude ↔ Codex plan-review loop for Claude Code.
- [press-1](https://github.com/egsok/press-1): answer Claude Code's permission prompts with one key, from any window.
- [klava-nevinovata](https://github.com/egsok/klava-nevinovata): offline speech-to-text tuned for Russian IT, a fork of Handy.
- [napotom](https://github.com/egsok/napotom): a desktop video downloader with a queue, built on yt-dlp.

## License

[MIT](LICENSE). Licenses of the bundled libraries, fonts and icons are in
[THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).

Limitik is an independent project. It is not affiliated with, endorsed by or
sponsored by Anthropic, OpenAI, Google, Anysphere, xAI, GitHub, Microsoft or
OpenCode. Product names and logos belong to their owners and are used only to
identify the services.
