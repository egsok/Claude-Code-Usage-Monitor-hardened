use super::*;
use crate::accounts::{fingerprint, AccountProfile, AccountSettings};
use crate::models::AccountUsage;
use std::path::PathBuf;

/// Lets the provider finish replacing its login before the single retry.
const ROTATION_RETRY_DELAY: Duration = Duration::from_secs(3);

#[derive(Clone)]
struct Target {
    provider: ProviderId,
    profile: Option<AccountProfile>,
    path: Result<Option<PathBuf>, String>,
}

impl Target {
    fn signature(&self) -> String {
        if self.profile.is_none() {
            return String::new();
        }
        match &self.path {
            Ok(Some(path)) => account_source_signature(self.provider, path),
            Ok(None) => fingerprint(&format!(
                "{:?}",
                credential_watch_snapshot(CredentialWatchMode::ActiveSource(self.provider))
            )),
            Err(error) => fingerprint(error),
        }
    }
}

fn account_target(provider: ProviderId, profile: &AccountProfile) -> Target {
    let path = profile.credential_path(provider).map(|path| {
        path.or_else(|| match provider {
            ProviderId::Codex => codex::codex_auth_path(),
            ProviderId::Claude => crate::accounts::environment_directory(provider)
                .map(|directory| directory.join(".credentials.json"))
                .or_else(claude::native_credential_path),
            _ => None,
        })
    });
    Target {
        provider,
        profile: Some(profile.clone()),
        path,
    }
}

pub(super) fn default_account_source(provider: ProviderId) -> (Option<PathBuf>, String) {
    let target = account_target(provider, &AccountProfile::default());
    let signature = target.signature();
    (target.path.ok().flatten(), signature)
}

pub(super) fn paused_credentials_changed(data: &AppUsageData) -> bool {
    paused_credentials_changed_with(data, |account| {
        account_target(account.provider, &account.profile).signature()
    })
}

fn paused_credentials_changed_with(
    data: &AppUsageData,
    signature: impl Fn(&AccountUsage) -> String,
) -> bool {
    data.accounts
        .iter()
        .filter(|account| {
            account
                .error
                .is_some_and(|error| error.is_auth() || error == PollError::NoCredentials)
        })
        .any(|account| signature(account) != account.source_signature)
}

pub(super) fn poll_accounts(
    enabled: ProviderSet,
    settings: &AccountSettings,
    previous: Option<&AppUsageData>,
    force: bool,
    on_progress: impl FnMut(AppUsageData),
) -> Result<AppUsageData, PollFailure> {
    poll_accounts_with_progress(
        enabled,
        settings,
        previous,
        force,
        |provider, path| match path {
            Some(path) => match provider {
                ProviderId::Claude => claude::poll_account(path),
                ProviderId::Codex => codex::poll_account(path),
                _ => poll_provider(provider),
            },
            None => poll_provider(provider),
        },
        || std::thread::sleep(ROTATION_RETRY_DELAY),
        on_progress,
    )
}

#[cfg(test)]
fn poll_accounts_with<F>(
    enabled: ProviderSet,
    settings: &AccountSettings,
    poll: F,
) -> Result<AppUsageData, PollFailure>
where
    F: Fn(ProviderId, Option<&std::path::Path>) -> Result<UsageData, PollError> + Sync,
{
    poll_accounts_with_history(enabled, settings, None, false, poll)
}

#[cfg(test)]
fn poll_accounts_with_history<F>(
    enabled: ProviderSet,
    settings: &AccountSettings,
    previous: Option<&AppUsageData>,
    force: bool,
    poll: F,
) -> Result<AppUsageData, PollFailure>
where
    F: Fn(ProviderId, Option<&std::path::Path>) -> Result<UsageData, PollError> + Sync,
{
    poll_accounts_with_progress(enabled, settings, previous, force, poll, || {}, |_| {})
}

fn poll_accounts_with_progress<F>(
    enabled: ProviderSet,
    settings: &AccountSettings,
    previous: Option<&AppUsageData>,
    force: bool,
    poll: F,
    rotation_pause: impl Fn() + Sync,
    mut on_progress: impl FnMut(AppUsageData),
) -> Result<AppUsageData, PollFailure>
where
    F: Fn(ProviderId, Option<&std::path::Path>) -> Result<UsageData, PollError> + Sync,
{
    let mut targets = Vec::new();
    for provider in enabled.iter() {
        if let Some(accounts) = settings.get(provider) {
            for profile in accounts.profiles.iter().filter(|profile| profile.enabled) {
                targets.push(account_target(provider, profile));
            }
        } else {
            targets.push(Target {
                provider,
                profile: None,
                path: Ok(None),
            });
        }
    }
    // Profiles sharing a source must not race credit writes.
    // Each distinct source has one job, while unrelated accounts run concurrently.
    let mut groups: Vec<Vec<Target>> = Vec::new();
    for target in targets {
        if let Some(group) = groups.iter_mut().find(|group| {
            group[0].provider == target.provider
                && source_key(&group[0].path) == source_key(&target.path)
        }) {
            group.push(target);
        } else {
            groups.push(vec![target]);
        }
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut results = std::thread::scope(|scope| {
        let (sender, receiver) = std::sync::mpsc::channel();
        for _ in 0..groups.len().min(MAX_CONCURRENT_PROVIDER_POLLS) {
            let sender = sender.clone();
            let groups = &groups;
            let next = &next;
            let poll = &poll;
            let rotation_pause = &rotation_pause;
            scope.spawn(move || loop {
                let index = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(group) = groups.get(index) else {
                    break;
                };
                let target = &group[0];
                let mut signature = target.signature();
                let paused_error = if force {
                    None
                } else {
                    group.iter().find_map(|target| {
                        previous?.auth_error_for_source(
                            target.provider,
                            target.profile.as_ref()?,
                            &signature,
                        )
                    })
                };
                let mut result = Err(paused_error.unwrap_or(PollError::RequestFailed));
                diagnose::log_lazy(|| {
                    format!(
                        "{} account {} polling source={:?} paused={paused_error:?}",
                        target.provider.descriptor().display_name,
                        target
                            .profile
                            .as_ref()
                            .map(|profile| profile.name.as_str())
                            .unwrap_or("default"),
                        target.path
                    )
                });
                let attempts = if paused_error.is_some() { 0 } else { 2 };
                let mut rotated = false;
                for attempt in 1..=attempts {
                    retry_after::take_requested_pause();
                    result = match &target.path {
                        Err(_) => Err(PollError::NoCredentials),
                        Ok(path) => poll(target.provider, path.as_deref()).map(stamp_success),
                    };
                    let current_signature = target.signature();
                    if signature == current_signature {
                        break;
                    }
                    // Server pauses are tracked per token. A new token must not
                    // ask again early, so leave this retry to the next cycle.
                    let server_pause = retry_after::take_requested_pause()
                        || matches!(
                            result,
                            Err(error @ PollError::HttpStatus(_)) if error.is_transient()
                        );
                    // Never associate a response (or a stale reading) with
                    // replaced credentials.
                    signature = current_signature;
                    result = Err(PollError::RequestFailed);
                    if target.provider == ProviderId::Claude && attempt < attempts {
                        if server_pause {
                            break;
                        }
                        rotated = true;
                        // Withdraw the old login's figures while waiting.
                        for target in group {
                            let _ = sender.send((index, target.clone(), signature.clone(), None));
                        }
                        rotation_pause();
                        signature = target.signature();
                    }
                }
                // A login still being written looks signed out. Let the next
                // cycle decide.
                if rotated && result == Err(PollError::NoCredentials) {
                    result = Err(PollError::RequestFailed);
                }
                for target in group {
                    let result = Some(result.clone());
                    let _ = sender.send((index, target.clone(), signature.clone(), result));
                }
            });
        }
        drop(sender);
        receiver
            .into_iter()
            .filter_map(|(index, target, signature, result)| {
                let mut update = AppUsageData::default();
                append_account_result(&mut update, &target, &signature, result.as_ref());
                if !update.is_empty() || !update.accounts.is_empty() {
                    on_progress(update);
                }
                Some((index, target, signature, result?))
            })
            .collect::<Vec<_>>()
    });
    results.sort_by_key(|(index, _, _, _)| *index);
    let mut data = AppUsageData::default();
    let mut first_error = None;
    for (_, target, signature, result) in results {
        if let Ok(usage) = &result {
            diagnose::log_lazy(|| {
                format!(
                    "{} account {} usage received: session={} weekly={} stale={}",
                    target.provider.descriptor().display_name,
                    target
                        .profile
                        .as_ref()
                        .map(|profile| profile.name.as_str())
                        .unwrap_or("default"),
                    usage.session.percentage,
                    usage.weekly.percentage,
                    usage.stale
                )
            });
        }
        if let Err(error) = &result {
            crate::diagnose::log_lazy(|| {
                format!(
                    "{} account {} usage poll failed: {error:?}",
                    target.provider.descriptor().display_name,
                    target
                        .profile
                        .as_ref()
                        .map(|profile| profile.name.as_str())
                        .unwrap_or("default")
                )
            });
            first_error.get_or_insert(PollFailure {
                provider: target.provider,
                error: *error,
            });
        }
        append_account_result(&mut data, &target, &signature, Some(&result));
    }
    data.select_accounts(settings);
    // Account failures are data too: publish their status to the dashboard,
    // and keep polling other accounts instead of pausing the whole provider.
    match first_error {
        Some(error) if data.accounts.is_empty() && data.is_empty() => Err(error),
        _ => Ok(data),
    }
}

/// `None` is a changed login that has not answered yet.
fn append_account_result(
    data: &mut AppUsageData,
    target: &Target,
    signature: &str,
    result: Option<&Result<UsageData, PollError>>,
) {
    if let Some(profile) = &target.profile {
        data.accounts.push(AccountUsage {
            provider: target.provider,
            profile: profile.clone(),
            source_signature: signature.to_string(),
            source_path: target.path.as_ref().ok().cloned().flatten(),
            usage: result.and_then(|result| result.as_ref().ok()).cloned(),
            error: result.and_then(|result| result.as_ref().err()).copied(),
            selected: false,
        });
    } else if let Some(Ok(usage)) = result {
        data.insert(target.provider, usage.clone());
    }
}

fn source_key(path: &Result<Option<PathBuf>, String>) -> String {
    match path {
        Ok(Some(path)) => crate::accounts::source_key(path),
        other => format!("{other:?}"),
    }
}

pub(super) fn carry_accounts(fresh: &mut AppUsageData, previous: &AppUsageData) {
    for account in &mut fresh.accounts {
        if let Some(last) = previous
            .accounts
            .iter()
            .find(|last| {
                last.provider == account.provider
                    && last.profile.same_source(&account.profile)
                    && last.source_signature == account.source_signature
            })
            .and_then(|last| last.usage.as_ref())
        {
            if let Some(current) = account.usage.as_mut() {
                if account.provider == ProviderId::Claude {
                    carry_model_limits(current, last);
                }
            } else if account.error.is_some() {
                // A paused login keeps its last known reading too, but never
                // borrows one from a changed source or another account.
                let mut carried = last.clone();
                carried.stale = true;
                account.usage = Some(carried);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::file_signature;
    use crate::accounts::ProviderAccounts;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn settings() -> AccountSettings {
        AccountSettings {
            claude: ProviderAccounts {
                profiles: ["personal", "work"]
                    .into_iter()
                    .map(|name| AccountProfile {
                        id: name.into(),
                        name: name.into(),
                        config_dir: format!("C:\\account-tests\\{name}"),
                        ..Default::default()
                    })
                    .collect(),
                selected: "work".into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }

    fn usage(percentage: f64) -> UsageData {
        UsageData {
            session: UsageSection {
                available: true,
                percentage,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[test]
    fn ready_accounts_are_published_while_another_provider_is_waiting() {
        let mut settings = settings();
        settings.claude.profiles.truncate(1);
        settings.claude.selected = "personal".into();
        settings.codex.profiles[0].config_dir = "C:\\account-tests\\codex".into();
        let (release, wait) = std::sync::mpsc::channel();
        let wait = std::sync::Mutex::new(wait);
        let mut visible = AppUsageData::default();
        let mut order = Vec::new();
        let final_data = poll_accounts_with_progress(
            ProviderSet::from_enabled([ProviderId::Claude, ProviderId::Codex]),
            &settings,
            None,
            false,
            |provider, _| {
                if provider == ProviderId::Claude {
                    wait.lock()
                        .unwrap()
                        .recv_timeout(Duration::from_secs(5))
                        .unwrap();
                }
                Ok(usage(42.0))
            },
            || {},
            |update| {
                let provider = update.accounts[0].provider;
                order.push(provider);
                visible = merge_poll_progress(update, &visible, &settings);
                if provider == ProviderId::Codex {
                    assert!(visible.get(ProviderId::Codex).is_some());
                    assert!(visible.get(ProviderId::Claude).is_none());
                    release.send(()).unwrap();
                }
            },
        )
        .unwrap();
        assert_eq!(order, [ProviderId::Codex, ProviderId::Claude]);
        for provider in [ProviderId::Claude, ProviderId::Codex] {
            assert_eq!(visible.get(provider), final_data.get(provider));
        }
    }

    #[test]
    fn partial_account_results_preserve_selection_and_error_rules() {
        let settings = settings();
        let previous =
            poll_accounts_with(ProviderSet::default(), &settings, |_, _| Ok(usage(25.0))).unwrap();
        let personal = previous
            .accounts
            .iter()
            .find(|account| account.profile.id == "personal")
            .unwrap()
            .clone();
        let work = previous
            .accounts
            .iter()
            .find(|account| account.profile.id == "work")
            .unwrap()
            .clone();
        let delta = |account| {
            let mut data = AppUsageData::default();
            data.accounts.push(account);
            data
        };
        // The unselected account finishing first must not replace the selected
        // account's old reading or display itself as the selected account.
        let mut refreshed = personal.clone();
        refreshed.usage = Some(usage(60.0));
        let merged = merge_poll_progress(delta(refreshed.clone()), &previous, &settings);
        assert_eq!(
            merged.get(ProviderId::Claude).unwrap().session.percentage,
            25.0
        );
        assert!(
            merge_poll_progress(delta(refreshed), &AppUsageData::default(), &settings)
                .get(ProviderId::Claude)
                .is_none()
        );
        for (error, changed, keeps_reading) in [
            (PollError::RequestFailed, false, true),
            (PollError::AuthRequired, false, true),
            (PollError::RequestFailed, true, false),
        ] {
            let mut failed = work.clone();
            failed.usage = None;
            failed.error = Some(error);
            if changed {
                failed.source_signature.push('x');
            }
            let update = merge_poll_progress(delta(failed), &merged, &settings);
            assert_eq!(update.accounts.len(), 2);
            assert_eq!(update.get(ProviderId::Claude).is_some(), keeps_reading);
            if keeps_reading {
                assert!(update.get(ProviderId::Claude).unwrap().stale);
            }
            assert_eq!(
                update
                    .accounts
                    .iter()
                    .find(|account| account.profile.id == "personal")
                    .unwrap()
                    .usage
                    .as_ref()
                    .unwrap()
                    .session
                    .percentage,
                60.0
            );
        }
    }

    #[test]
    fn auth_failures_pause_only_the_failed_account_and_notify_once() {
        let settings = settings();
        for error in [
            PollError::AuthRequired,
            PollError::TokenExpired,
            PollError::HttpStatus(401),
            PollError::HttpStatus(403),
        ] {
            let first = poll_accounts_with(ProviderSet::default(), &settings, |_, path| {
                if path.unwrap().to_string_lossy().contains("work") {
                    Err(error)
                } else {
                    Ok(usage(25.0))
                }
            })
            .unwrap();
            assert_eq!(first.new_auth_failures(None, false).len(), 1);
            let calls = AtomicUsize::new(0);
            let second = poll_accounts_with_history(
                ProviderSet::default(),
                &settings,
                Some(&first),
                false,
                |_, path| {
                    assert!(
                        !path.unwrap().to_string_lossy().contains("work"),
                        "paused account must not refresh its CLI token"
                    );
                    calls.fetch_add(1, Ordering::SeqCst);
                    Ok(usage(30.0))
                },
            )
            .unwrap();
            assert_eq!(calls.load(Ordering::SeqCst), 1);
            assert_eq!(
                second.accounts[0]
                    .usage
                    .as_ref()
                    .unwrap()
                    .session
                    .percentage,
                30.0
            );
            assert_eq!(second.accounts[1].error, Some(error));
            assert!(second.new_auth_failures(Some(&first), false).is_empty());

            let forced = poll_accounts_with_history(
                ProviderSet::default(),
                &settings,
                Some(&second),
                true,
                |_, _| {
                    calls.fetch_add(1, Ordering::SeqCst);
                    Err(error)
                },
            )
            .unwrap();
            assert_eq!(calls.load(Ordering::SeqCst), 3);
            assert_eq!(forced.new_auth_failures(Some(&second), true).len(), 2);
        }
    }

    #[test]
    fn all_accounts_can_wait_for_login_and_resume_after_credential_change() {
        let directory = std::env::temp_dir().join(format!(
            "usage-auth-test-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&directory).unwrap();
        let path = directory.join(".credentials.json");
        std::fs::write(&path, "old fixture").unwrap();
        let mut settings = settings();
        settings.claude.profiles.truncate(1);
        settings.claude.profiles[0].config_dir = directory.to_string_lossy().into_owned();
        let first = poll_accounts_with(ProviderSet::default(), &settings, |_, _| {
            Err(PollError::TokenExpired)
        })
        .unwrap();
        assert!(first.is_empty());
        assert_eq!(first.new_auth_failures(None, false).len(), 1);
        let waiting = poll_accounts_with_history(
            ProviderSet::default(),
            &settings,
            Some(&first),
            false,
            |_, _| panic!("unchanged expired credentials must stay paused"),
        )
        .unwrap();
        assert!(waiting.new_auth_failures(Some(&first), false).is_empty());
        std::fs::write(&path, "new credentials fixture after login").unwrap();
        let resumed = poll_accounts_with_history(
            ProviderSet::default(),
            &settings,
            Some(&waiting),
            false,
            |_, _| Ok(usage(80.0)),
        )
        .unwrap();
        assert!(resumed.new_auth_failures(Some(&waiting), false).is_empty());
        assert_eq!(
            resumed.accounts[0]
                .usage
                .as_ref()
                .unwrap()
                .session
                .percentage,
            80.0
        );
        let failed_again = poll_accounts_with_history(
            ProviderSet::default(),
            &settings,
            Some(&resumed),
            false,
            |_, _| Err(PollError::AuthRequired),
        )
        .unwrap();
        assert_eq!(
            failed_again.new_auth_failures(Some(&resumed), false).len(),
            1
        );
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(directory).unwrap();
    }

    #[test]
    fn failing_selected_account_never_borrows_another_accounts_usage() {
        let settings = settings();
        let data = poll_accounts_with(ProviderSet::default(), &settings, |_, path| {
            if path.unwrap().to_string_lossy().contains("work") {
                Err(PollError::AuthRequired)
            } else {
                Ok(usage(25.0))
            }
        })
        .unwrap();
        assert_eq!(data.accounts.len(), 2);
        assert!(data.get(ProviderId::Claude).is_none());
        assert_eq!(
            data.accounts[0].usage.as_ref().unwrap().session.percentage,
            25.0
        );
        assert_eq!(data.accounts[1].error, Some(PollError::AuthRequired));
        assert_eq!(data.selected_account_name(ProviderId::Claude), Some("work"));
    }

    #[test]
    fn stale_data_survives_transient_or_auth_errors_only_for_the_same_source() {
        let settings = settings();
        let previous =
            poll_accounts_with(ProviderSet::default(), &settings, |_, _| Ok(usage(42.0))).unwrap();
        for (error, change_source, change_path, expected) in [
            (PollError::RequestFailed, false, false, true),
            (PollError::UnexpectedResponse, false, false, true),
            (PollError::NetworkError, false, false, true),
            (PollError::RequestFailed, true, false, false),
            (PollError::RequestFailed, false, true, false),
            (PollError::HttpStatus(429), false, false, true),
            (PollError::HttpStatus(503), false, false, true),
            (PollError::HttpStatus(429), true, false, false),
            (PollError::HttpStatus(429), false, true, false),
            (PollError::HttpStatus(401), false, false, true),
            (PollError::HttpStatus(403), false, false, true),
            (PollError::AuthRequired, false, false, true),
            (PollError::TokenExpired, false, false, true),
            (PollError::NoCredentials, false, false, true),
            (PollError::AuthRequired, true, false, false),
            (PollError::TokenExpired, false, true, false),
        ] {
            let mut fresh =
                poll_accounts_with(ProviderSet::default(), &settings, |_, _| Err(error)).unwrap();
            if change_source {
                fresh.accounts[1].source_signature.push('x');
            }
            if change_path {
                fresh.accounts[1].profile.config_dir.push('x');
            }
            carry_accounts(&mut fresh, &previous);
            assert_eq!(fresh.accounts[1].usage.is_some(), expected);
            if expected {
                assert!(fresh.accounts[1].usage.as_ref().unwrap().stale);
            }
        }
    }

    #[test]
    fn an_expired_account_keeps_its_timestamp_while_another_provider_updates() {
        let settings = AccountSettings::default();
        let enabled = ProviderSet::from_enabled([ProviderId::Claude, ProviderId::Codex]);
        let mut previous = poll_accounts_with(enabled, &settings, |_, _| Ok(usage(25.0))).unwrap();
        for account in &mut previous.accounts {
            account.usage.as_mut().unwrap().updated_at_unix = Some(123);
        }
        let fresh = poll_accounts_with_history(
            enabled,
            &settings,
            Some(&previous),
            false,
            |provider, _| {
                if provider == ProviderId::Claude {
                    Err(PollError::TokenExpired)
                } else {
                    Ok(usage(70.0))
                }
            },
        )
        .unwrap();
        let mut merged = carry_forward_failures(fresh, &previous, enabled);
        merged.select_accounts(&settings);
        let paused = merged
            .get(ProviderId::Claude)
            .expect("retain the expired account's last success");
        assert_eq!(paused.session.percentage, 25.0);
        assert_eq!(paused.updated_at_unix, Some(123));
        assert!(paused.stale);
        let active = merged.get(ProviderId::Codex).unwrap();
        assert_eq!(active.session.percentage, 70.0);
        assert!(active.updated_at_unix.unwrap() > 123);
        assert!(!active.stale);
        let mut requested = Vec::new();
        let requested = std::sync::Mutex::new(&mut requested);
        poll_accounts_with_history(enabled, &settings, Some(&merged), false, |provider, _| {
            requested.lock().unwrap().push(provider);
            Ok(usage(75.0))
        })
        .unwrap();
        assert_eq!(
            **requested.lock().unwrap(),
            [ProviderId::Codex],
            "unchanged expired Claude stays paused without blocking Codex"
        );
    }

    #[test]
    fn imported_default_sources_match_polling_and_survive_initial_failures() {
        let settings = AccountSettings::default();
        let enabled = ProviderSet::from_enabled([ProviderId::Claude, ProviderId::Codex]);
        let mut imported = AppUsageData::default();
        for provider in enabled.iter() {
            let (source_path, source_signature) = default_account_source(provider);
            imported.accounts.push(AccountUsage {
                provider,
                profile: AccountProfile::default(),
                source_path,
                source_signature,
                usage: Some(UsageData {
                    updated_at_unix: Some(123),
                    stale: true,
                    ..usage(42.0)
                }),
                error: None,
                selected: true,
            });
        }
        imported.select_accounts(&settings);
        let fresh =
            poll_accounts_with_history(enabled, &settings, Some(&imported), false, |_, _| {
                Err(PollError::NetworkError)
            })
            .unwrap();
        let mut carried = carry_forward_failures(fresh, &imported, enabled);
        carried.select_accounts(&settings);
        for provider in enabled.iter() {
            let reading = carried
                .get(provider)
                .expect("first failure must retain the default account's imported reading");
            assert_eq!(reading.updated_at_unix, Some(123));
            assert_eq!(reading.session.percentage, 42.0);
        }
    }

    #[test]
    fn transient_accounts_respect_interval_without_marking_healthy_usage_stale() {
        let settings = AccountSettings::default();
        let enabled = ProviderSet::from_enabled([ProviderId::Claude, ProviderId::Codex]);
        for failed in [ProviderId::Claude, ProviderId::Codex] {
            let data = poll_accounts_with(enabled, &settings, |provider, _| {
                if provider == failed {
                    Err(PollError::NetworkError)
                } else {
                    Ok(usage(75.0))
                }
            })
            .unwrap();
            assert_eq!(account_retry_delay_ms(&data, 1, 900_000), Some(900_000));
            assert_eq!(account_retry_delay_ms(&data, 2, 900_000), Some(900_000));
            assert_eq!(account_retry_delay_ms(&data, 99, 900_000), Some(900_000));
            assert!(data
                .iter()
                .all(|(_, usage)| !usage.stale && usage.session.percentage == 75.0));
            assert!(!has_paused_accounts(&data));
        }
    }

    #[test]
    fn paused_sources_only_request_a_poll_after_credentials_change() {
        let settings = AccountSettings::default();
        let enabled = ProviderSet::from_enabled([ProviderId::Claude, ProviderId::Codex]);
        let data = poll_accounts_with(enabled, &settings, |provider, _| {
            if provider == ProviderId::Claude {
                Err(PollError::TokenExpired)
            } else {
                Ok(usage(75.0))
            }
        })
        .unwrap();
        assert!(has_paused_accounts(&data));
        assert_eq!(
            account_retry_delay_ms(&data, 1, 900_000),
            None,
            "authentication cannot start a network retry loop"
        );
        assert!(!paused_credentials_changed_with(&data, |account| {
            assert_eq!(
                account.provider,
                ProviderId::Claude,
                "a healthy source must not be inspected by the auth watcher"
            );
            account.source_signature.clone()
        }));
        assert!(paused_credentials_changed_with(&data, |account| format!(
            "{}-rotated",
            account.source_signature
        )));
    }

    #[test]
    fn http_failure_survives_cache_and_clears_after_success() {
        let settings = settings();
        let failed = poll_accounts_with(ProviderSet::default(), &settings, |_, _| {
            Err(PollError::HttpStatus(429))
        })
        .unwrap();
        let cache = serde_json::to_string(&failed).unwrap();
        let failed: AppUsageData = serde_json::from_str(&cache).unwrap();
        assert_eq!(failed.accounts[0].error, Some(PollError::HttpStatus(429)));
        assert!(failed.accounts[0].usage.is_none());
        let calls = AtomicUsize::new(0);
        let recovered = poll_accounts_with_history(
            ProviderSet::default(),
            &settings,
            Some(&failed),
            false,
            |_, _| {
                calls.fetch_add(1, Ordering::SeqCst);
                Ok(usage(35.0))
            },
        )
        .unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        assert!(recovered
            .accounts
            .iter()
            .all(|account| account.error.is_none()));
        assert_eq!(
            recovered
                .get(ProviderId::Claude)
                .unwrap()
                .session
                .percentage,
            35.0
        );
        assert_eq!(
            serde_json::from_str::<PollError>("\"request_failed\"").unwrap(),
            PollError::RequestFailed
        );
    }

    #[test]
    fn cache_round_trip_selection_removal_and_path_changes_are_isolated() {
        let mut settings = settings();
        let mut data = poll_accounts_with(ProviderSet::default(), &settings, |_, path| {
            Ok(usage(if path.unwrap().to_string_lossy().contains("work") {
                80.0
            } else {
                20.0
            }))
        })
        .unwrap();
        let json = serde_json::to_string(&data).unwrap();
        data = serde_json::from_str(&json).unwrap();
        assert_eq!(
            data.get(ProviderId::Claude).unwrap().session.percentage,
            80.0
        );
        settings.claude.selected = "personal".into();
        data.select_accounts(&settings);
        assert_eq!(
            data.get(ProviderId::Claude).unwrap().session.percentage,
            20.0
        );
        settings.claude.profiles[0].config_dir = "C:\\a-different-account".into();
        data.select_accounts(&settings);
        assert!(data.get(ProviderId::Claude).is_none());
        assert_eq!(data.accounts.len(), 1);
        settings.claude.profiles.clear();
        data.select_accounts(&settings);
        assert!(data.is_empty());
        assert!(data.accounts.is_empty());
    }

    #[test]
    fn empty_restored_and_unchecked_accounts_never_poll_a_default_source() {
        let enabled = ProviderSet::from_enabled([ProviderId::Claude, ProviderId::Codex]);
        let mut settings = AccountSettings::default();
        let poll = |settings: &AccountSettings| {
            poll_accounts_with(enabled, settings, |_, _| panic!("unexpected request")).unwrap()
        };
        settings.claude.profiles.clear();
        settings.codex.profiles.clear();
        assert!(poll(&settings).accounts.is_empty());
        settings.claude.add();
        settings.codex.add();
        let data = poll(&settings);
        assert_eq!(data.accounts.len(), 2);
        for account in data.accounts {
            assert!(account.selected);
            assert_eq!(account.error, Some(PollError::NoCredentials));
            assert!(account.source_path.is_none());
        }
        for list in [&mut settings.claude, &mut settings.codex] {
            list.profiles[0].enabled = false;
            list.add();
        }
        assert!(poll(&settings).accounts.is_empty());
    }

    #[test]
    fn invalid_or_disabled_profiles_make_no_requests() {
        let mut settings = settings();
        settings.claude.profiles[0].config_dir.clear();
        settings.claude.profiles[1].enabled = false;
        let data = poll_accounts_with(ProviderSet::default(), &settings, |_, _| {
            panic!("invalid profile polled")
        })
        .unwrap();
        assert_eq!(data.accounts.len(), 1);
        assert_eq!(data.accounts[0].error, Some(PollError::NoCredentials));
        assert!(data.accounts[0].usage.is_none());
    }

    #[test]
    fn account_concurrency_is_bounded_and_duplicate_sources_are_polled_once() {
        let mut settings = settings();
        for index in 2..6 {
            settings.claude.profiles.push(AccountProfile {
                id: format!("profile_{index}"),
                config_dir: format!("C:\\account-tests\\{index}"),
                ..Default::default()
            });
        }
        let mut duplicate = settings.claude.profiles[0].clone();
        duplicate.id = "alias".into();
        duplicate.config_dir = duplicate.config_dir.to_uppercase();
        settings.claude.profiles.push(duplicate);
        let active = AtomicUsize::new(0);
        let peak = AtomicUsize::new(0);
        let calls = AtomicUsize::new(0);
        let data = poll_accounts_with(ProviderSet::default(), &settings, |_, _| {
            calls.fetch_add(1, Ordering::SeqCst);
            let current = active.fetch_add(1, Ordering::SeqCst) + 1;
            peak.fetch_max(current, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(20));
            active.fetch_sub(1, Ordering::SeqCst);
            Ok(usage(0.0))
        })
        .unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 6);
        assert_eq!(data.accounts.len(), 7);
        assert!(peak.load(Ordering::SeqCst) > 1);
        assert!(peak.load(Ordering::SeqCst) <= MAX_CONCURRENT_PROVIDER_POLLS);
    }

    /// One profile backed by a real fixture file, so rotation is detected the
    /// same way as in production. No login data is involved.
    fn rotation_fixture() -> (tempfile::TempDir, PathBuf, AccountSettings) {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(".credentials.json");
        std::fs::write(&path, "fixture before rotation").unwrap();
        let mut settings = settings();
        settings.claude.profiles.truncate(1);
        settings.claude.selected = "personal".into();
        settings.claude.profiles[0].config_dir = directory.path().to_string_lossy().into_owned();
        (directory, path, settings)
    }

    fn rotate(path: &std::path::Path, step: usize) {
        std::fs::write(path, "rotated fixture ".repeat(step + 2)).unwrap();
    }

    #[test]
    fn claude_rotation_retries_once_and_never_shows_the_old_login() {
        let (_directory, path, settings) = rotation_fixture();
        let enabled = ProviderSet::default();
        let previous = poll_accounts_with(enabled, &settings, |_, _| Ok(usage(10.0))).unwrap();
        assert!(previous.get(ProviderId::Claude).is_some());
        let calls = AtomicUsize::new(0);
        let mut visible = previous.clone();
        let mut shown = Vec::new();
        let data = poll_accounts_with_progress(
            enabled,
            &settings,
            Some(&previous),
            false,
            |_, _| {
                let call = calls.fetch_add(1, Ordering::SeqCst);
                if call == 0 {
                    rotate(&path, call);
                    Ok(usage(11.0))
                } else {
                    Ok(usage(80.0))
                }
            },
            // A login written in several steps must not use up the retry.
            || rotate(&path, 5),
            |update| {
                visible = merge_poll_progress(update, &visible, &settings);
                assert_eq!(visible.accounts.len(), 1, "the account must stay listed");
                assert!(visible.accounts[0].selected);
                assert_eq!(visible.accounts[0].error, None);
                shown.push(
                    visible
                        .get(ProviderId::Claude)
                        .map(|usage| usage.session.percentage),
                );
            },
        )
        .unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        assert_eq!(shown, [None, Some(80.0)]);
        assert_eq!(
            data.get(ProviderId::Claude).unwrap().session.percentage,
            80.0
        );
        assert_eq!(data.accounts.len(), 1);
        assert_eq!(data.accounts[0].source_signature, file_signature(&path));
        let mut cached = data;
        std::fs::write(&path, "another login").unwrap();
        cached.invalidate_changed_credentials();
        cached.select_accounts(&settings);
        assert!(cached.get(ProviderId::Claude).is_none());
        assert!(cached.accounts[0].usage.is_none());
    }

    #[test]
    fn claude_login_changing_on_every_attempt_is_polled_at_most_twice_per_cycle() {
        let (_directory, path, settings) = rotation_fixture();
        let enabled = ProviderSet::default();
        let previous = poll_accounts_with(enabled, &settings, |_, _| Ok(usage(10.0))).unwrap();
        let calls = AtomicUsize::new(0);
        let fresh =
            poll_accounts_with_history(enabled, &settings, Some(&previous), false, |_, _| {
                rotate(&path, calls.fetch_add(1, Ordering::SeqCst));
                Ok(usage(11.0))
            })
            .unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        let mut data = carry_forward_failures(fresh, &previous, enabled);
        data.select_accounts(&settings);
        assert!(data.get(ProviderId::Claude).is_none());
        assert!(data.accounts[0].usage.is_none());
        assert_eq!(data.accounts[0].error, Some(PollError::RequestFailed));
        // The next request waits for the ordinary interval.
        assert_eq!(account_retry_delay_ms(&data, 1, 300_000), Some(300_000));
    }

    #[test]
    fn claude_rotation_never_retries_early_past_a_server_pause() {
        for status in [429, 500, 503] {
            let (_directory, path, settings) = rotation_fixture();
            let calls = AtomicUsize::new(0);
            let data = poll_accounts_with(ProviderSet::default(), &settings, |_, _| {
                rotate(&path, calls.fetch_add(1, Ordering::SeqCst));
                Err(PollError::HttpStatus(status))
            })
            .unwrap();
            // Retry-After is tracked per token, so a new token must not be
            // used to ask again before the pause is over.
            assert_eq!(calls.load(Ordering::SeqCst), 1, "HTTP {status}");
            assert_eq!(data.accounts[0].error, Some(PollError::RequestFailed));
        }
        // The header counts with any status; without it a rejected old token
        // must not delay the new one.
        for (header, expected) in [(Some("120"), 1), (None, 2)] {
            let (_directory, path, settings) = rotation_fixture();
            let calls = AtomicUsize::new(0);
            poll_accounts_with(ProviderSet::default(), &settings, |_, _| {
                rotate(&path, calls.fetch_add(1, Ordering::SeqCst));
                let mut response = ureq::http::Response::builder().status(403);
                if let Some(value) = header {
                    response = response.header("Retry-After", value);
                }
                retry_after::note_requested_pause(
                    &response.body(ureq::Body::builder().data("{}")).unwrap(),
                );
                Err(PollError::HttpStatus(403))
            })
            .unwrap();
            assert_eq!(calls.load(Ordering::SeqCst), expected, "{header:?}");
        }
        // The new login's own pause is reported and ends the cycle.
        let (_directory, path, settings) = rotation_fixture();
        let calls = AtomicUsize::new(0);
        let data = poll_accounts_with(ProviderSet::default(), &settings, |_, _| {
            if calls.fetch_add(1, Ordering::SeqCst) == 0 {
                rotate(&path, 0);
                Err(PollError::HttpStatus(401))
            } else {
                Err(PollError::HttpStatus(429))
            }
        })
        .unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        assert_eq!(data.accounts[0].error, Some(PollError::HttpStatus(429)));
    }

    #[test]
    fn half_written_claude_login_is_not_reported_as_signed_out() {
        let (_directory, path, settings) = rotation_fixture();
        let calls = AtomicUsize::new(0);
        let data = poll_accounts_with(ProviderSet::default(), &settings, |_, _| {
            if calls.fetch_add(1, Ordering::SeqCst) == 0 {
                rotate(&path, 0);
            }
            Err(PollError::NoCredentials)
        })
        .unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        assert_eq!(data.accounts[0].error, Some(PollError::RequestFailed));
        // A login that is still missing next time really is signed out.
        let data = poll_accounts_with_history(
            ProviderSet::default(),
            &settings,
            Some(&data),
            false,
            |_, _| Err(PollError::NoCredentials),
        )
        .unwrap();
        assert_eq!(data.accounts[0].error, Some(PollError::NoCredentials));
    }

    #[test]
    fn claude_rotation_leaves_the_other_account_alone() {
        let (_directory, path, mut settings) = rotation_fixture();
        settings.claude.profiles.push(AccountProfile {
            id: "work".into(),
            name: "work".into(),
            config_dir: "C:\\account-tests\\work".into(),
            ..Default::default()
        });
        let work_calls = AtomicUsize::new(0);
        let calls = AtomicUsize::new(0);
        let data = poll_accounts_with(ProviderSet::default(), &settings, |_, source| {
            if source != Some(path.as_path()) {
                work_calls.fetch_add(1, Ordering::SeqCst);
                return Ok(usage(25.0));
            }
            rotate(&path, calls.fetch_add(1, Ordering::SeqCst));
            Ok(usage(11.0))
        })
        .unwrap();
        assert_eq!(work_calls.load(Ordering::SeqCst), 1);
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        assert!(data.get(ProviderId::Claude).is_none());
        let work = data
            .accounts
            .iter()
            .find(|a| a.profile.id == "work")
            .unwrap();
        assert_eq!(work.usage.as_ref().unwrap().session.percentage, 25.0);
        assert_eq!(work.error, None);
    }
}
