<div align="center">

<img src="src/icons/icon.svg" width="88" alt="">

# Limitik

**AI limits in your Windows taskbar**

По-русски — Лимитик, лимиты нейросетей в панели задач

[**Download for Windows**](https://github.com/egsok/Claude-Code-Usage-Monitor-hardened/releases/latest) · [User guide](USER_GUIDE.md) · [What's new](CHANGELOG.md)

<img src=".github/limitik.gif" width="420" alt="Limitik in the Windows taskbar, enlarged: usage bars, percentages and time to reset for Claude, Gemini and Codex. Sample data.">

</div>

How much of your Claude week is left? When does the five-hour window reset?
Limitik keeps the answer in the taskbar, so you don't have to open a settings
page or type `/usage` in the middle of work.

Each row is one limit: the service, the window (`5h`, `7d`), a bar, the percentage
used and the time until it resets.

## What it does

- **Seven services in one place.** Claude Code, Codex, Google Antigravity,
  OpenCode Go, Cursor, Grok Build and GitHub Copilot. Turn on only the ones you use.
- **Several accounts** for Claude Code and Codex.
- **Every monitor.** Each taskbar can have its own copy with its own position and scale.
- **Used or remaining.** Count up from zero or down from the full allowance.
- **Themes.** Pick a bundled one or draw your own in the visual Theme Studio.
- **Updates on your terms.** Limitik tells you about a new version and installs it
  only after you confirm. The signature is checked before the EXE is replaced.

![Bundled themes with sample readings: Text Grid, Text Grid Cream, Text Grid Two Inks, Text Grid Mono, Three Rows and Pixel Hearts](.github/release-notes/themes-2.24.0.png)

## Installation

You need Windows 10 or 11 and at least one supported service that is already signed in.

1. Download `claude-code-usage-monitor.exe` from the
   [latest release](https://github.com/egsok/Claude-Code-Usage-Monitor-hardened/releases/latest).
2. Put it in a permanent folder, for example `%LOCALAPPDATA%\Programs\Limitik`.
3. Start it. The widget appears in the taskbar.
4. Right-click the widget or its tray icon, choose **Open Dashboard** and turn on
   your services under **Settings → Providers**.

To check the download, compare its hash with `SHA256SUMS.txt` from the same release:

```powershell
Get-FileHash .\claude-code-usage-monitor.exe -Algorithm SHA256
```

The file keeps its old name so that updates and startup entries from earlier
versions continue to work. There is no WinGet package.

### Updating

From 2.23.7, click the version number in the dashboard and confirm. For an older
version, close the app, keep a copy of the old EXE and put the new one at the same
path under the same name. Your settings and themes stay. See [updates](docs/updater.md).

Version 2 keeps its settings separately from version 1 and does not import them.
If you still have version 1, let only one of them start with Windows.

## Provider setup

Limitik uses the sign-in you already have. It never asks for a password.

| Provider | What to do |
| --- | --- |
| Claude Code | Sign in with the CLI or the Claude desktop app. Windows and WSL are both detected. |
| Codex | Sign in to the Codex CLI. |
| Google Antigravity | Sign in to Antigravity. |
| Cursor | Sign in to Cursor. `CURSOR_SESSION_TOKEN` overrides the detected session. |
| Grok Build | Run `grok login`. |
| GitHub Copilot | Sign in with the Copilot CLI (`copilot`, then `/login`) or `gh auth login`. |
| OpenCode Go | Needs a workspace ID and a session cookie, see below. |

Then enable the provider in **Settings → Providers**.

<details>
<summary><b>OpenCode Go</b>: workspace ID and cookie</summary>

For OpenCode Go, set `OPENCODE_GO_WORKSPACE_ID` and `OPENCODE_GO_AUTH_COOKIE`, or create `%APPDATA%\opencode-go\config.json`:

```json
{
  "workspaceId": "wrk_01...",
  "authCookie": "__Host-console_session=your-session-cookie-value"
}
```

The workspace ID is part of the OpenCode Go console URL: `https://opencode.ai/console/<workspaceId>/go`. Copy the `__Host-console_session` cookie from an authenticated `opencode.ai` browser session, including its name as shown above. A full Cookie header containing `__Host-console_session` or the legacy `auth` cookie is also accepted unchanged; no empty `auth=;` prefix is needed. Bare legacy `auth` cookie values remain supported. These formats work for both `authCookie` and `OPENCODE_GO_AUTH_COOKIE`. Set `OPENCODE_GO_CONFIG_FILE` to use a different config path. The monitor reads usage from the console JSON API using this workspace ID and cookie.

The JSON file is plain text. Protect it like a browser session cookie.

</details>

<details>
<summary><b>Grok Build</b>: where the reading comes from</summary>

Grok Build usage comes from the session the CLI stores in `%USERPROFILE%\.grok\auth.json`, read through the same billing endpoint as the CLI's own `/usage` panel. Set `GROK_HOME` if the CLI keeps its home directory elsewhere. Only xAI sign-in entries are used; corporate identity-provider tokens and stored API keys are excluded. A bare `XAI_API_KEY` is not enough: the shared weekly allowance is only readable with a signed-in session. Grok reports one pool per billing period rather than a five-hour window, so the monitor shows it on the long-window row alongside the other providers, leaving the short-window row empty. On-demand spending replaces the pool on that row once any is used, as it already does for Claude Code and Codex.

</details>

<details>
<summary><b>GitHub Copilot</b>: which login is used</summary>

GitHub Copilot usage comes from `api.github.com/copilot_internal/user`, the endpoint Copilot's own editors and CLI read. The monitor uses the first GitHub login that endpoint accepts, in this order: the `COPILOT_GITHUB_TOKEN`, `GH_TOKEN`, or `GITHUB_TOKEN` environment variable, the Copilot CLI login, then the GitHub CLI login, both read from Windows Credential Manager. Copilot spends one premium-request pool per calendar month, so the monitor shows it on the long-window row and leaves the short-window row empty. Metered chat and completion allowances, as on Copilot Free, are available to themes through `copilot.limits.chat` and `copilot.limits.completions`.

</details>

## Usage

Most settings live in the dashboard: services, refresh interval, monitors, theme,
language and startup with Windows. Open it from the widget menu or with a command:

```powershell
claude-code-usage-monitor --studio
```

New profiles start with **Icon Grid**. The [user guide](USER_GUIDE.md) explains
[its rows and signs](USER_GUIDE.md#icon-grid),
[how to make your own theme](USER_GUIDE.md#duplicate-and-customise-a-built-in-theme)
and [used or remaining](USER_GUIDE.md#show-used-or-remaining-allowance).

## Data and privacy

- **No server of ours.** Limitik reads your local sign-in and asks each enabled
  service for usage directly. There is no telemetry or analytics.
- **Your credentials stay as they are.** Limitik does not change provider files.
  When a login expires, you renew it in the provider's own app.
- **It does not spend your limits.** Claude usage comes only from
  `GET /api/oauth/usage`, never from test messages. Limitik does not launch agent CLIs.
- **It does not hammer the services.** Automatic refreshes wait at least the interval
  you set, and every refresh respects the server's `Retry-After`.

Apart from the services, Limitik contacts GitHub to check for new versions.

## Troubleshooting

**No readings or an error.** Hover over the tray icon to see the reason, or look at
**Settings → Providers → Accounts**. An expired login is fixed by signing in again in
the provider's app. Then press **Refresh now**.

**Still not working.** Turn on logging in **Diagnostics**, repeat the problem and copy
the log. From a terminal, the same is `claude-code-usage-monitor --diagnose`, which
clears the previous log first.

| | |
| --- | --- |
| Log | `%TEMP%\claude-code-usage-monitor-hardened-upstream2.log` |
| Settings | `%APPDATA%\ClaudeCodeUsageMonitorHardenedUpstream2\settings.json` |

If the app crashes, it writes the reason to the same log even when logging is off.
Remove account names and other personal details before you share a log. Report suspected
vulnerabilities privately, as described in [SECURITY.md](SECURITY.md).

## Build from source

Install [Rust via rustup](https://www.rust-lang.org/tools/install), then run:

```powershell
cargo +1.95.0 build --release --locked
```

The result is `target\release\claude-code-usage-monitor.exe`. It needs no separate
Visual C++ Redistributable. See [CONTRIBUTING.md](CONTRIBUTING.md) for development
setup, [dependency security](docs/dependency-security.md) for the CI checks and the
[Code of Conduct](CODE_OF_CONDUCT.md).

When upgrading Rust, change `rust-toolchain.toml`, `.github/workflows/release.yml`
and `rust-version` in `Cargo.toml` together.

## Origin

Limitik is based on [Claude Code Usage Monitor](https://github.com/CodeZeno/Claude-Code-Usage-Monitor)
by Code Zeno. It includes upstream v2.23.6 and selected fixes from v2.27.1. What this
fork adds or does differently: passive polling, no agent launches, an independent widget
on each monitor, signed updates and its own themes. Details are in the
[integration notes](docs/UPSTREAM-V2.23-INTEGRATION.md). Up to 2.23.9 it was called
Claude Code Usage Monitor — Hardened.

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
