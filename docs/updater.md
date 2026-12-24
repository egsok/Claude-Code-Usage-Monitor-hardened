# Limitik updates

## Getting onto the stable channel

Install the latest release manually if you use a build older than 2.23.7.
Earlier hardened v2 builds
check this fork's GitHub Latest but ignore tags with prerelease suffixes.
The fork now uses stable vMAJOR.MINOR.PATCH tags independently of upstream.
The old v2.23.6-hardened.3 tag was never published as a release.

From 2.23.7, the background check requests metadata only, normally every 24 hours.
From 2.23.9, if the GitHub API returns HTTP 403 or 429, the monitor sends a
HEAD request to this repository's GitHub Latest page. It accepts only a 302
with a stable release tag in this repository's canonical URL. It does not
follow the redirect or use its URL to download files. The same confirmation
and signature checks apply.

The repository was renamed to `egsok/limitik` with 2.24.0. GitHub redirects the
API and download addresses used by 2.23.7 to 2.23.9. The Latest page check in 2.23.9
does not accept the new name, so a 2.23.9 copy behind a rate-limited address
has to be updated manually. The old repository name must never be reused:
a new repository under it would end the redirects.

Click the version in the dashboard or use **Settings → Check for updates** in
the default context menu. Save any edits before accepting the restart prompt.
Decline to keep the running version. A writable installation folder is required.
No elevation, package manager, provider sign-in or startup change is involved.

## Manual update and recovery

1. Download the EXE and SHA256SUMS.txt from the same release.
2. Compare the EXE SHA-256 using PowerShell `Get-FileHash`.
3. Close the monitor and retain the old EXE for rollback.
4. Replace the EXE at its existing path and start it. Retain the profile and
   provider credentials. V1 and v2 use separate profiles.

The in-app installer keeps the old image beside the EXE with a
`.<version>.<process-id>.bak` suffix. It attempts to restore that file if
moving the new file or starting its process fails. A successful process
launch does not prove the new UI started. A power loss between renames
can require manual recovery. Close the monitor and restore the saved
file to the original EXE name to roll back.

## Signing and release checks

Only a newer stable release is offered. After confirmation, the monitor
requests `claude-code-usage-monitor.exe.sig` and the EXE from fixed GitHub
release paths for this fork. It checks the signature before staging any
file and compares the installed bytes under a read lock before launch.
Missing or invalid signatures block in-app installation.

The signature uses ECDSA P-256, SHA-256 and the 64-byte P1363 format.
Sign the following concatenated bytes, with LF separators and no BOM.

- ASCII `egsok/Claude-Code-Usage-Monitor-hardened/windows-x64/v1` and LF
  (the former repository name, kept so that older versions accept updates)
- The exact stable version without the leading v and LF
- The unmodified Windows EXE, at most 64 MiB

CI builds the tagged commit with Rust 1.95.0 and the lockfile and creates
a draft with the EXE, checksums and third-party notices. After checking
the tag, build, release notes, version and checksums, the maintainer signs the downloaded CI asset locally.
Use the private key corresponding to `src/updater/release-key.blob`
(CNG ECCPUBLICBLOB). Never upload private key material. Add the detached
signature to the draft, download and verify all four files, then publish
as Latest. There is no automatic WinGet submission.

This is an application signature, separate from Authenticode. It does
not protect a first manual install, a compromised signing account or a
compromised build that the maintainer signs. Losing the signing key
without first shipping a replacement trust key requires a manual update.
Run `cargo +1.95.0 test --locked updater` on Windows to test version
checks, signature rejection, replacement and rollback on disposable files.
