//! Only an explicit confirmation in the controller may start a download.
use super::ReleaseDescriptor;
use sha2::{Digest, Sha256};
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;
use windows::core::PCWSTR;
use windows::Win32::Security::Cryptography::*;
use windows::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_WRITE_THROUGH};

const PUBLIC_KEY: &[u8; 72] = include_bytes!("release-key.blob");
const MAX_EXE: u64 = 64 * 1024 * 1024;
const ASSET: &str = "claude-code-usage-monitor.exe";

pub(crate) struct VerifiedUpdate(Vec<u8>);

fn signed_digest(version: &str, bytes: &[u8]) -> [u8; 32] {
    // The former repository name is a fixed part of the signature format.
    // Versions from 2.23.7 verify it, so it must not follow the rename.
    Sha256::new()
        .chain_update(b"egsok/Claude-Code-Usage-Monitor-hardened/windows-x64/v1\n")
        .chain_update(version)
        .chain_update(b"\n")
        .chain_update(bytes)
        .finalize()
        .into()
}

fn verify(
    key: &[u8; 72],
    version: &str,
    bytes: Vec<u8>,
    signature: &[u8],
) -> Result<VerifiedUpdate, String> {
    if signature.len() != 64 || bytes.is_empty() || bytes.len() > MAX_EXE as usize {
        return Err("Invalid update size".into());
    }
    let hash = signed_digest(version, &bytes);
    let mut handle = BCRYPT_KEY_HANDLE::default();
    // SAFETY: CNG borrows the slices only during each call. The imported public
    // key stays live through verification and is destroyed on both outcomes.
    let status = unsafe {
        BCryptImportKeyPair(
            BCRYPT_ECDSA_P256_ALG_HANDLE,
            None,
            BCRYPT_ECCPUBLIC_BLOB,
            &mut handle,
            key,
            0,
        )
        .ok()
        .map_err(|e| e.to_string())?;
        let result = BCryptVerifySignature(handle, None, &hash, signature, BCRYPT_FLAGS(0));
        let _ = BCryptDestroyKey(handle);
        result
    };
    status
        .ok()
        .map_err(|_| "Invalid release signature".to_string())?;
    Ok(VerifiedUpdate(bytes))
}

pub(crate) fn download(release: &ReleaseDescriptor) -> Result<VerifiedUpdate, String> {
    let (owner, repo) = super::github_repo()?;
    let version = &release.latest_version;
    let url = format!("https://github.com/{owner}/{repo}/releases/download/v{version}/{ASSET}");
    let agent = super::github_agent();
    let get = |url: &str, limit| {
        let mut response = agent.get(url).call().map_err(|e| e.to_string())?;
        response
            .body_mut()
            .with_config()
            .limit(limit)
            .read_to_vec()
            .map_err(|e| e.to_string())
    };
    let signature = get(&format!("{url}.sig"), 64)?;
    let bytes = get(&url, MAX_EXE)?;
    verify(PUBLIC_KEY, version, bytes, &signature)
}

impl VerifiedUpdate {
    pub(crate) fn install(self, relaunch_env: &str) -> Result<(), String> {
        let target = std::env::current_exe().map_err(|e| e.to_string())?;
        self.replace(&target, |path| {
            let mut command = std::process::Command::new(path);
            if crate::diagnose::is_enabled() {
                command.args(["--diagnose", "--diagnose-append"]);
            }
            if std::env::args_os().any(|arg| arg == "--no-poll") {
                command.arg("--no-poll");
            }
            command.env(relaunch_env, "update").spawn()?;
            Ok(())
        })
        .map_err(|e| e.to_string())
    }

    fn replace(
        self,
        target: &Path,
        launch: impl FnOnce(&Path) -> io::Result<()>,
    ) -> io::Result<()> {
        let suffix = format!("{}.{}", env!("CARGO_PKG_VERSION"), std::process::id());
        let staged = target.with_extension(format!("{suffix}.part"));
        let backup = target.with_extension(format!("{suffix}.bak"));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .share_mode(0)
            .open(&staged)?;
        let write = file.write_all(&self.0).and_then(|_| file.sync_all());
        drop(file);
        let result = write.and_then(|_| {
            // Windows permits renaming the running image. Never overwrite another backup.
            move_new(target, &backup)?;
            if let Err(e) = move_new(&staged, target) {
                restore(&backup, target)?;
                return Err(e);
            }
            // Recheck the actual target under a read lock excluding writes and
            // renames. Keep the handle open until the new process has started.
            let started = (|| {
                let mut locked = OpenOptions::new().read(true).share_mode(1).open(target)?;
                let mut contents = Vec::new();
                (&mut locked).take(MAX_EXE + 1).read_to_end(&mut contents)?;
                if contents != self.0 {
                    return Err(io::Error::other("Update changed before launch"));
                }
                launch(target)
            })();
            if let Err(e) = started {
                move_new(target, &staged).map_err(|error| rollback_error(&backup, error))?;
                restore(&backup, target)?;
                return Err(e);
            }
            Ok(())
        });
        if result.is_err() {
            let _ = fs::remove_file(staged);
        }
        result
    }
}

fn rollback_error(backup: &Path, error: io::Error) -> io::Error {
    io::Error::other(format!("Restore {} manually: {error}", backup.display()))
}

fn restore(backup: &Path, target: &Path) -> io::Result<()> {
    move_new(backup, target).map_err(|e| rollback_error(backup, e))
}

fn move_new(from: &Path, to: &Path) -> io::Result<()> {
    let wide = |p: &Path| {
        p.as_os_str()
            .encode_wide()
            .chain(Some(0))
            .collect::<Vec<_>>()
    };
    let (from, to) = (wide(from), wide(to));
    // SAFETY: both paths are nul-terminated and live through the call.
    unsafe {
        MoveFileExW(
            PCWSTR(from.as_ptr()),
            PCWSTR(to.as_ptr()),
            MOVEFILE_WRITE_THROUGH,
        )
    }
    .map_err(|e| io::Error::other(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_accepts_the_embedded_release_key() {
        let mut handle = BCRYPT_KEY_HANDLE::default();
        // SAFETY: the blob is static, and the test owns the imported handle.
        unsafe {
            BCryptImportKeyPair(
                BCRYPT_ECDSA_P256_ALG_HANDLE,
                None,
                BCRYPT_ECCPUBLIC_BLOB,
                &mut handle,
                PUBLIC_KEY,
                0,
            )
            .ok()
            .unwrap();
            BCryptDestroyKey(handle).ok().unwrap();
        }
    }

    #[test]
    fn signature_binds_version_binary_and_publisher() {
        let bytes = b"test executable".to_vec();
        let mut key = [0; 72];
        let mut sig = [0; 64];
        let mut handle = BCRYPT_KEY_HANDLE::default();
        let mut size = 0;
        let hash = signed_digest("2.23.8", &bytes);
        // SAFETY: these buffers are fixed-size CNG P-256 blobs. This test
        // generates an ephemeral key and never opens a persistent signing key.
        unsafe {
            BCryptGenerateKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, &mut handle, 256, 0)
                .ok()
                .unwrap();
            BCryptFinalizeKeyPair(handle, 0).ok().unwrap();
            BCryptExportKey(
                handle,
                None,
                BCRYPT_ECCPUBLIC_BLOB,
                Some(&mut key),
                &mut size,
                0,
            )
            .ok()
            .unwrap();
            assert_eq!(size, 72);
            BCryptSignHash(
                handle,
                None,
                &hash,
                Some(&mut sig),
                &mut size,
                BCRYPT_FLAGS(0),
            )
            .ok()
            .unwrap();
            assert_eq!(size, 64);
            BCryptDestroyKey(handle).ok().unwrap();
        }
        assert!(verify(&key, "2.23.8", bytes.clone(), &sig).is_ok());
        assert!(verify(&key, "2.23.9", bytes.clone(), &sig).is_err());
        assert!(verify(&key, "2.23.8", b"changed".to_vec(), &sig).is_err());
        assert!(verify(PUBLIC_KEY, "2.23.8", bytes.clone(), &sig).is_err());
        assert!(verify(&key, "2.23.8", bytes.clone(), &sig[..63]).is_err());
        sig[0] ^= 1;
        assert!(verify(&key, "2.23.8", bytes, &sig).is_err());
    }

    #[test]
    fn failed_launch_restores_old_bytes_and_preserves_unrelated_files() {
        let dir = tempfile::tempdir_in(std::env::current_exe().unwrap().parent().unwrap()).unwrap();
        let exe = dir.path().join("monitor.exe");
        fs::write(&exe, b"old").unwrap();
        let attempt = || {
            VerifiedUpdate(b"new".to_vec()).replace(&exe, |path| {
                assert_eq!(fs::read(path).unwrap(), b"new");
                Err(io::Error::other("launch failed"))
            })
        };
        assert!(attempt().is_err());
        assert_eq!(fs::read(&exe).unwrap(), b"old");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        let backup = exe.with_extension(format!(
            "{}.{}.bak",
            env!("CARGO_PKG_VERSION"),
            std::process::id()
        ));
        fs::write(&backup, b"unrelated").unwrap();
        assert!(attempt().is_err());
        assert_eq!(fs::read(backup).unwrap(), b"unrelated");
        assert_eq!(fs::read(exe).unwrap(), b"old");
    }

    #[test]
    fn windows_swaps_a_running_copy_and_launches_its_replacement() {
        const TEST: &str =
            "updater::install::tests::windows_swaps_a_running_copy_and_launches_its_replacement";
        let exe = std::env::current_exe().unwrap();
        let child = |path: &Path, role: &str| {
            std::process::Command::new(path)
                .args(["--exact", TEST])
                .env("CCUM_TEST_ROLE", role)
                .output()
        };
        if exe.file_name().unwrap() == "fixture monitor.exe" {
            match std::env::var("CCUM_TEST_ROLE").unwrap().as_str() {
                "new" => {
                    assert!(fs::read(&exe).unwrap().ends_with(b"new fixture"));
                    fs::write(exe.with_extension("started"), b"ok").unwrap();
                }
                "old" => {
                    let mut bytes = fs::read(&exe).unwrap();
                    bytes.extend_from_slice(b"new fixture");
                    VerifiedUpdate(bytes)
                        .replace(&exe, |target| {
                            let output = child(target, "new")?;
                            assert!(
                                output.status.success(),
                                "{}",
                                String::from_utf8_lossy(&output.stdout)
                            );
                            Ok(())
                        })
                        .unwrap();
                }
                _ => panic!("unknown fixture role"),
            }
            return;
        }
        let dir = tempfile::tempdir_in(exe.parent().unwrap()).unwrap();
        let fixture = dir.path().join("fixture monitor.exe");
        fs::copy(&exe, &fixture).unwrap();
        let result = child(&fixture, "old").unwrap();
        assert!(
            result.status.success(),
            "{} {}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
        assert!(fs::read(&fixture).unwrap().ends_with(b"new fixture"));
        assert_eq!(fs::read(fixture.with_extension("started")).unwrap(), b"ok");
        let backup = fs::read_dir(dir.path())
            .unwrap()
            .map(|f| f.unwrap().path())
            .find(|p| p.extension().unwrap() == "bak")
            .unwrap();
        assert_eq!(fs::read(backup).unwrap(), fs::read(exe).unwrap());
    }
}
