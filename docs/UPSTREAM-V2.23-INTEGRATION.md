# Upstream v2.23.6 integration

Authorized on 2026-11-12 after publishing and installing hardened.5.
Base/rollback: f1077b2, local tag before-upstream-v2.23.6-20261112.
Target: a2b2b31 (upstream v2.23.6). Candidate: 2.23.6-hardened.1.
Separate worktree/branch. After explicit approval, this candidate replaced the
local .5 installation on 2026-11-12 at 07:42 Moscow time, at the same EXE path.
The old EXE and full monitor profile were backed up and hash-verified. Existing
settings and startup entry remained unchanged (300000 ms; auto-eject false).
Claude/Codex cache timestamps advanced with poll_ok=true and no stale flags.
Installed Studio displayed the current compact theme with usage and closed;
only one monitor process remained. No network/auth settings were changed.
The user observed top clipping on side monitors during Computer Use, but not on
the center monitor, and recalls similar behavior on .5. The cause and whether it
persists outside Computer Use remain unverified; no placement changes were made.

## Merge policy

- Claude keeps GET usage only; Messages probes, CLI auth refresh and credential
  writes are excluded. Compatible desktop discovery and quota fixes are retained.
- Full Retry-After and completion-based automatic interval are retained; no reset
  fast polling, short partial-provider retries or manual cooldown bypass.
- The hidden controller and managed per-monitor windows keep their ownership and
  device-path identity. Upstream DISPLAYn positions do not replace saved IDs.
- taskbar_auto_eject=false remains distinct from the new lock_taskbar setting.
- Upstream GUI 0.37, WARP fallback, optional Copilot and compatible fixes are merged.
- Settings are saved as atomic field transactions, including new UI options.
- The original integration excluded upstream download/apply/WinGet code.
  From 2.23.7 the fork supports [signed updates on confirmation](updater.md).
- Existing decimal-day countdown and compact Fable layout remain; Copilot UI is added.
  Generic scoped quotas remain available to custom themes without guessing a model.
- Hardened application/profile/startup names and Windows system-proxy support remain.

## Validation

On 2026-11-12, Rust 1.95.0 offline/locked checks passed: 584 tests, Clippy,
formatting and a debug executable build. Four tests requiring real Desktop
credentials, public HTTPS or the real taskbar accessibility tree were ignored.
Studio opened the Hardened Compact 3 rows theme from a separate synthetic profile
and closed normally. This proves basic GUI startup/rendering, not tray, DPI,
multiple-monitor, WARP fallback or long-running acceptance.

No provider credentials were copied or changed. No Explorer restart, monitor
disconnect, network reconfiguration or real-provider stress tests were performed.
Security CI 43154109039 passed cargo-audit and cargo-deny for commit 58eb9c7.
The subsequent offline/locked release build passed (Rust 1.95.0).
EXE: 7,641,088 bytes, version 2.23.6-hardened.1; SHA-256:
`188F7638C5D0DDD99E650C0862CD6F2AE5717414C2108130DC19E1DEBE2D73C1`.
The preserved candidate copy matches the build. Release Studio also displayed
the compact theme and Settings page, switched between them, and closed normally
with a separate synthetic profile and no provider polling. Only the installed
hardened.5 monitor remained after that pre-installation check. The later local
installation is recorded above; no public candidate release has been published.

Merge commit d5fc7a4 was pushed to the separate integration branch. Security run
43153338871 passed cargo-audit; cargo-deny rejected the unused dirs dependency's
option-ext license. The code already uses upstream Windows known-folder APIs.
Removing dirs also pruned dirs-sys, option-ext and redox_users; every remaining
locked version and checksum is unchanged. No license exception was added.
The superseded Test-TaskbarTray.ps1 deletion is also retained from upstream;
the new VM harness has not been run and its updater scenarios are not hardened
acceptance scenarios.

Independent static review found and verified fixes for update-check completion
targeting a transient surface instead of the controller, and managed copies
ignoring lock_taskbar during automatic ejection. A local injected-result native
test now checks update completion without contacting GitHub. Review did not
establish hardware behavior; nonmanaged taskbar collision recovery remains
unverified on a real desktop.

## Conflict decisions

| Files | Resolution and reason |
| --- | --- |
| Cargo.toml, Cargo.lock | Upstream GUI/build dependencies; hardened identity, Windows system proxy, zip 9.5.1 and rustix 1.1.6 retained. |
| src/poller/claude.rs, src/poller/accounts.rs | Passive usage endpoint and source-pinned accounts retained; compatible Desktop discovery and absent-quota handling integrated. |
| src/poller/retry_after.rs | Hardened full server delay retained, including manual refresh. |
| src/poller/antigravity.rs, cursor.rs, grok.rs, opencode.rs | Upstream provider changes combined with stale-data/error handling; no provider recovery agent execution. |
| src/models.rs | Upstream quota/pool fields combined with recursive stale marking and scoped quota metadata. |
| src/window.rs, message_loop.rs, window_context_menu.rs, placement_regression_tests.rs | Upstream UI/lifecycle changes adapted to the hardened hidden controller and per-monitor copies; automatic polling gate retained. |
| src/app_settings.rs | New settings added without replacing atomic transactions, hardened profile identity or saved monitor positions. |
| src/studio_app.rs, studio_core.rs, studio_diagnostics.rs, tests.rs | New GUI API and options combined with field-level settings transactions and hardened controller discovery. |
| src/dashboard.rs | Upstream renderer fallback retained with hardened application/window identity. |
| src/localization/locales/*.toml | New upstream font options and existing hardened strings both retained. |
| src/theme_engine/tests.rs, theme_expression.rs, theme_limits.rs, src/themes/classic-usage-widget.json | Preserve readable countdowns and compact Fable layout; integrate absent-session visibility, Copilot and hover summaries. |
| src/theme_package.rs | Upstream name validation combined with zip 9.5.1 compatibility and hardened compressed-package tests. |
| src/updater.rs, src/updater/download.rs, src/updater/download/tests.rs, src/updater/tests.rs, docs/updater.md | Informational-only updater retained; upstream downloader/install tests and implementation excluded. |
| CHANGELOG.md | Preserve fork history and add upstream history with an explicitly unreleased integration candidate. |

The initial test run exposed ten merge-related test/theme mismatches; all were
resolved. Fable width assertions now distinguish Classic (+114 pixels) from the
upstream Compact Fluent Quad (+96), while other surfaces and headlines retain
their exact invariance checks. Unknown reset remains explicit as `--`.
