//! Automatic checks read metadata only. Installation requires confirmation.

use std::time::Duration;

pub(crate) mod install;
mod release;
pub use release::ReleaseDescriptor;
use release::{release_descriptor, GitHubRelease};

#[derive(Debug)]
pub enum UpdateCheckResult {
    UpToDate,
    Available(ReleaseDescriptor),
}

fn github_agent() -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::NativeTls)
        .root_certs(ureq::tls::RootCerts::PlatformVerifier)
        .build();
    ureq::Agent::config_builder()
        .https_only(true)
        .timeout_global(Some(Duration::from_secs(30)))
        .tls_config(tls)
        .build()
        .into()
}

pub fn check_for_updates() -> Result<UpdateCheckResult, String> {
    let (owner, repo) = github_repo()?;
    let url = format!("https://api.github.com/repos/{owner}/{repo}/releases/latest");
    let agent = github_agent();
    let result = agent
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .header(
            "User-Agent",
            concat!(env!("CARGO_PKG_NAME"), "/", env!("CARGO_PKG_VERSION")),
        )
        .header("X-GitHub-Api-Version", "2022-11-28")
        .call();
    let release: GitHubRelease = match result {
        Ok(mut response) => response
            .body_mut()
            .read_json()
            .map_err(|error| format!("Unable to parse GitHub release data: {error}"))?,
        Err(ureq::Error::StatusCode(403 | 429)) => {
            // The public Latest redirect is independent of the anonymous API quota.
            // Read only the tag. Never follow Location or use it as a download URL.
            let latest = format!("https://github.com/{owner}/{repo}/releases/latest");
            let response = agent
                .head(&latest)
                .config()
                .max_redirects(0)
                .build()
                .call()
                .map_err(|error| format!("Unable to check {latest}: {error}"))?;
            let location = response
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok());
            release::latest_redirect(response.status().as_u16(), location)
                .ok_or_else(|| format!("Unable to verify the latest release at {latest}"))?
        }
        Err(error) => return Err(format!("Unable to check GitHub releases: {error}")),
    };
    Ok(
        match release_descriptor(release, env!("CARGO_PKG_VERSION"))? {
            Some(release) => UpdateCheckResult::Available(release),
            None => UpdateCheckResult::UpToDate,
        },
    )
}

fn github_repo() -> Result<(&'static str, &'static str), String> {
    let repository = env!("CARGO_PKG_REPOSITORY")
        .strip_prefix("https://github.com/")
        .ok_or("Package repository must be a GitHub HTTPS URL.")?;
    let (owner, repo) = repository
        .trim_end_matches('/')
        .split_once('/')
        .ok_or("Package repository is missing its owner or name.")?;
    if owner.is_empty() || repo.is_empty() || repo.contains('/') {
        return Err("Invalid package repository URL.".into());
    }
    Ok((owner, repo))
}

#[cfg(test)]
mod tests {
    #[test]
    fn releases_belong_to_the_hardened_fork() {
        assert_eq!(
            super::github_repo().unwrap(),
            ("egsok", "Claude-Code-Usage-Monitor-hardened")
        );
    }

    #[test]
    fn release_checks_cannot_launch_or_write_executables() {
        let production = include_str!("updater.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        for forbidden in [
            "Command::",
            "std::fs::",
            "--apply-update",
            "install::download(",
        ] {
            assert!(
                !production.contains(forbidden),
                "release checker contains {forbidden}"
            );
        }
    }
}
