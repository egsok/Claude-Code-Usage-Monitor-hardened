use super::*;

pub fn themes_directory() -> PathBuf {
    crate::app_settings::app_data_directory().join("themes")
}

#[derive(Clone, Debug)]
pub struct ManagedAsset {
    pub relative_path: String,
    pub absolute_path: PathBuf,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
}

pub fn assets_directory() -> PathBuf {
    themes_directory().join("assets")
}

// Lobe Icons (MIT), see src/themes/assets/Lobe-Icons-LICENSE.txt. Embedded
// images are available even before the editable asset library is installed.
pub(crate) fn builtin_icon(path: &str) -> Option<&'static [u8]> {
    match path {
        "assets/limits-icons-claude-dark.png" => Some(include_bytes!(
            "../themes/assets/limits-icons-claude-dark.png"
        )),
        "assets/limits-icons-claude-light.png" => Some(include_bytes!(
            "../themes/assets/limits-icons-claude-light.png"
        )),
        "assets/limits-icons-gemini-dark.png" => Some(include_bytes!(
            "../themes/assets/limits-icons-gemini-dark.png"
        )),
        "assets/limits-icons-gemini-light.png" => Some(include_bytes!(
            "../themes/assets/limits-icons-gemini-light.png"
        )),
        "assets/limits-icons-codex-dark.png" => Some(include_bytes!(
            "../themes/assets/limits-icons-codex-dark.png"
        )),
        "assets/limits-icons-codex-light.png" => Some(include_bytes!(
            "../themes/assets/limits-icons-codex-light.png"
        )),
        "assets/limits-icons-codex-filled-dark.png" => Some(include_bytes!(
            "../themes/assets/limits-icons-codex-filled-dark.png"
        )),
        "assets/limits-icons-codex-filled-light.png" => Some(include_bytes!(
            "../themes/assets/limits-icons-codex-filled-light.png"
        )),
        "assets/limits-icons-opencode-dark.png" => Some(include_bytes!(
            "../themes/assets/limits-icons-opencode-dark.png"
        )),
        "assets/limits-icons-opencode-light.png" => Some(include_bytes!(
            "../themes/assets/limits-icons-opencode-light.png"
        )),
        "assets/limits-icons-cursor-dark.png" => Some(include_bytes!(
            "../themes/assets/limits-icons-cursor-dark.png"
        )),
        "assets/limits-icons-cursor-light.png" => Some(include_bytes!(
            "../themes/assets/limits-icons-cursor-light.png"
        )),
        "assets/limits-icons-grok-dark.png" => Some(include_bytes!(
            "../themes/assets/limits-icons-grok-dark.png"
        )),
        "assets/limits-icons-grok-light.png" => Some(include_bytes!(
            "../themes/assets/limits-icons-grok-light.png"
        )),
        "assets/limits-icons-copilot-dark.png" => Some(include_bytes!(
            "../themes/assets/limits-icons-copilot-dark.png"
        )),
        "assets/limits-icons-copilot-light.png" => Some(include_bytes!(
            "../themes/assets/limits-icons-copilot-light.png"
        )),
        "assets/mono-limits-icons-claude-dark.png" => Some(include_bytes!(
            "../themes/assets/mono-limits-icons-claude-dark.png"
        )),
        "assets/mono-limits-icons-claude-light.png" => Some(include_bytes!(
            "../themes/assets/mono-limits-icons-claude-light.png"
        )),
        "assets/mono-limits-icons-gemini-dark.png" => Some(include_bytes!(
            "../themes/assets/mono-limits-icons-gemini-dark.png"
        )),
        "assets/mono-limits-icons-gemini-light.png" => Some(include_bytes!(
            "../themes/assets/mono-limits-icons-gemini-light.png"
        )),
        "assets/mono-limits-icons-codex-filled-dark.png" => Some(include_bytes!(
            "../themes/assets/mono-limits-icons-codex-filled-dark.png"
        )),
        "assets/mono-limits-icons-codex-filled-light.png" => Some(include_bytes!(
            "../themes/assets/mono-limits-icons-codex-filled-light.png"
        )),
        "assets/mono-limits-icons-opencode-dark.png" => Some(include_bytes!(
            "../themes/assets/mono-limits-icons-opencode-dark.png"
        )),
        "assets/mono-limits-icons-opencode-light.png" => Some(include_bytes!(
            "../themes/assets/mono-limits-icons-opencode-light.png"
        )),
        "assets/mono-limits-icons-cursor-dark.png" => Some(include_bytes!(
            "../themes/assets/mono-limits-icons-cursor-dark.png"
        )),
        "assets/mono-limits-icons-cursor-light.png" => Some(include_bytes!(
            "../themes/assets/mono-limits-icons-cursor-light.png"
        )),
        "assets/mono-limits-icons-grok-dark.png" => Some(include_bytes!(
            "../themes/assets/mono-limits-icons-grok-dark.png"
        )),
        "assets/mono-limits-icons-grok-light.png" => Some(include_bytes!(
            "../themes/assets/mono-limits-icons-grok-light.png"
        )),
        "assets/mono-limits-icons-copilot-dark.png" => Some(include_bytes!(
            "../themes/assets/mono-limits-icons-copilot-dark.png"
        )),
        "assets/mono-limits-icons-copilot-light.png" => Some(include_bytes!(
            "../themes/assets/mono-limits-icons-copilot-light.png"
        )),
        _ => None,
    }
}

pub(super) fn supported_asset_extension(path: &Path) -> Option<String> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    matches!(extension.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp").then_some(extension)
}

pub(super) fn managed_asset_relative_path(file_name: &str) -> String {
    format!("assets/{file_name}")
}

pub fn list_assets() -> Result<Vec<ManagedAsset>, String> {
    let directory = assets_directory();
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let mut assets = std::fs::read_dir(&directory)
        .map_err(|error| error.to_string())?
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let absolute_path = entry.path();
            supported_asset_extension(&absolute_path)?;
            let (width, height) = image::image_dimensions(&absolute_path).ok()?;
            let metadata = entry.metadata().ok()?;
            let name = absolute_path.file_name()?.to_str()?.to_string();
            Some(ManagedAsset {
                relative_path: managed_asset_relative_path(&name),
                absolute_path,
                name,
                width,
                height,
                bytes: metadata.len(),
            })
        })
        .collect::<Vec<_>>();
    assets.sort_by_key(|asset| asset.name.to_ascii_lowercase());
    Ok(assets)
}

pub fn import_asset(source: &Path) -> Result<ManagedAsset, String> {
    if !source.is_file() {
        return Err("Choose an image file to add to the asset library".into());
    }
    let source_bytes = std::fs::read(source).map_err(|error| error.to_string())?;
    let source_name = source
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| "The selected image needs a valid file name".to_string())?;
    import_asset_bytes(source_name, &source_bytes)
}

pub fn import_asset_bytes(file_name: &str, source_bytes: &[u8]) -> Result<ManagedAsset, String> {
    let source_path = Path::new(file_name);
    if source_path.file_name().and_then(|name| name.to_str()) != Some(file_name) {
        return Err("The selected image needs a valid file name".into());
    }
    let extension = supported_asset_extension(source_path)
        .ok_or_else(|| "Supported images are PNG, JPEG, GIF, and WebP".to_string())?;
    let image = image::load_from_memory(source_bytes)
        .map_err(|error| format!("Unable to read the selected image: {error}"))?;
    let (width, height) = (image.width(), image.height());
    let directory = assets_directory();
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let source_stem = source_path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .map(safe_file_stem)
        .filter(|stem| !stem.is_empty())
        .unwrap_or_else(|| "image".into());

    let mut suffix = 1usize;
    let (file_name, target) = loop {
        let file_name = if suffix == 1 {
            format!("{source_stem}.{extension}")
        } else {
            format!("{source_stem}-{suffix}.{extension}")
        };
        let target = directory.join(&file_name);
        // Managed files can be deleted; never alias a built-in reference.
        if builtin_icon(&managed_asset_relative_path(&file_name)).is_some() {
            suffix += 1;
            continue;
        }
        if !target.exists() {
            break (file_name, target);
        }
        if std::fs::read(&target).ok().as_deref() == Some(source_bytes) {
            let bytes = std::fs::metadata(&target)
                .map(|metadata| metadata.len())
                .unwrap_or(source_bytes.len() as u64);
            return Ok(ManagedAsset {
                relative_path: managed_asset_relative_path(&file_name),
                absolute_path: target,
                name: file_name,
                width,
                height,
                bytes,
            });
        }
        suffix += 1;
    };

    let temporary = directory.join(format!(".{file_name}.{}.tmp", std::process::id()));
    std::fs::write(&temporary, source_bytes).map_err(|error| error.to_string())?;
    if let Err(error) = std::fs::rename(&temporary, &target) {
        let _ = std::fs::remove_file(&temporary);
        return Err(error.to_string());
    }
    Ok(ManagedAsset {
        relative_path: managed_asset_relative_path(&file_name),
        absolute_path: target,
        name: file_name,
        width,
        height,
        bytes: source_bytes.len() as u64,
    })
}

pub(super) fn managed_asset_file_name(path: &str) -> Option<&str> {
    let normalized = path.strip_prefix("assets/")?;
    (!normalized.is_empty()
        && !normalized.contains('/')
        && !normalized.contains('\\')
        && Path::new(normalized)
            .file_name()
            .and_then(|name| name.to_str())
            == Some(normalized))
    .then_some(normalized)
}

pub fn delete_asset(path: &str) -> Result<(), String> {
    let file_name = managed_asset_file_name(path)
        .ok_or_else(|| "The selected file is not a managed asset".to_string())?;
    let target = assets_directory().join(file_name);
    remove_asset_references_from_saved_themes(path)?;
    std::fs::remove_file(target).map_err(|error| error.to_string())
}

pub(super) fn remove_asset_references_from_saved_themes(path: &str) -> Result<(), String> {
    let mut updates = Vec::new();
    for entry in std::fs::read_dir(themes_directory())
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
    {
        let theme_path = entry.path();
        if !theme_path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("json"))
        {
            continue;
        }
        let source = std::fs::read_to_string(&theme_path).map_err(|error| error.to_string())?;
        let mut theme: ThemeDocument =
            serde_json::from_str(&source).map_err(|error| error.to_string())?;
        if remove_asset_references(&mut theme, path) > 0 {
            theme.prepare_runtime();
            let errors = theme.validate();
            if !errors.is_empty() {
                return Err(errors.join("\n"));
            }
            updates.push((theme_path, theme));
        }
    }
    for (theme_path, theme) in updates {
        crate::app_settings::write_json_atomic(&theme_path, &theme)?;
    }
    Ok(())
}

pub fn remove_asset_references(theme: &mut ThemeDocument, path: &str) -> usize {
    let mut removed = 0;
    for surface in &mut theme.surfaces {
        if matches!(
            &surface.background,
            LayerBackground::Image { path: image, .. } if image == path
        ) {
            surface.background = LayerBackground::None;
            removed += 1;
        }
        for object in &mut surface.children {
            if matches!(
                &object.background,
                LayerBackground::Image { path: image, .. } if image == path
            ) {
                object.background = LayerBackground::None;
                removed += 1;
            }
        }
    }
    removed
}

pub fn theme_asset_usage(theme: &ThemeDocument, path: &str) -> usize {
    theme
        .surfaces
        .iter()
        .map(|surface| {
            usize::from(matches!(
                &surface.background,
                LayerBackground::Image { path: image, .. } if image == path
            )) + surface
                .children
                .iter()
                .filter(|object| {
                    matches!(
                        &object.background,
                        LayerBackground::Image { path: image, .. } if image == path
                    )
                })
                .count()
        })
        .sum()
}

pub fn save_theme(theme: &ThemeDocument) -> Result<PathBuf, String> {
    let mut theme = theme.clone();
    theme.prepare_runtime();
    if theme.is_builtin() {
        return Err(format!(
            "{} is read-only; duplicate it to make changes",
            theme.name
        ));
    }
    let errors = theme.validate();
    if !errors.is_empty() {
        return Err(errors.join("\n"));
    }
    let directory = themes_directory();
    std::fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
    let path = directory.join(format!("{}.json", safe_file_stem(&theme.id)));
    crate::app_settings::write_json_atomic(&path, &theme)?;
    Ok(path)
}

pub fn is_managed_theme_path(path: &Path) -> bool {
    let directory = themes_directory();
    path.parent().is_some_and(|parent| {
        parent == directory
            || std::fs::canonicalize(parent)
                .ok()
                .zip(std::fs::canonicalize(&directory).ok())
                .is_some_and(|(parent, directory)| parent == directory)
    })
}

pub fn delete_theme(path: &Path) -> Result<(), String> {
    if !is_managed_theme_path(path) {
        return Err("Only themes saved in Theme Studio can be deleted".into());
    }
    let directory = std::fs::canonicalize(themes_directory()).map_err(|error| error.to_string())?;
    let path = std::fs::canonicalize(path).map_err(|error| error.to_string())?;
    if path.parent() != Some(directory.as_path()) {
        return Err("Theme path is outside the managed themes folder".into());
    }
    let theme = load_theme(&path)?;
    if theme.is_builtin() {
        return Err(format!("{} is built-in and cannot be deleted", theme.name));
    }
    std::fs::remove_file(path).map_err(|error| error.to_string())
}

pub fn load_theme(path: &Path) -> Result<ThemeDocument, String> {
    let content = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut theme: ThemeDocument = serde_json::from_str(&content).map_err(|e| e.to_string())?;
    if theme.id == HARDENED_COMPACT_THEME_ID && old_stock_compact(&theme)? {
        theme = serde_json::from_str(include_str!(concat!(
            env!("OUT_DIR"),
            "/hardened-claude-three-rows.json"
        )))
        .map_err(|e| e.to_string())?;
    }
    theme.prepare_runtime();
    let errors = theme.validate();
    if errors.is_empty() {
        Ok(theme)
    } else {
        Err(errors.join("\n"))
    }
}

// Fingerprint the parsed document, independent of JSON formatting. Only
// unedited .2 and the first narrow layout upgrade in memory, never on disk.
fn old_stock_compact(theme: &ThemeDocument) -> Result<bool, String> {
    use sha2::{Digest, Sha256};
    const KNOWN: [[u8; 32]; 2] = [
        [
            203, 249, 96, 144, 230, 187, 134, 195, 113, 200, 151, 47, 59, 158, 120, 234, 202, 247,
            123, 162, 111, 164, 173, 10, 98, 28, 90, 36, 223, 83, 165, 124,
        ],
        [
            138, 239, 37, 80, 157, 13, 208, 83, 64, 114, 151, 89, 148, 197, 95, 16, 10, 103, 147,
            174, 38, 228, 136, 9, 113, 92, 185, 206, 236, 241, 144, 205,
        ],
    ];
    let bytes = serde_json::to_vec(theme).map_err(|e| e.to_string())?;
    let hash: [u8; 32] = Sha256::digest(bytes).into();
    Ok(KNOWN.contains(&hash))
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ThemeOrigin {
    FreshProfile,
    UnsetPath,
    MissingFile,
    InvalidTheme,
    ObsoleteStarter,
    Selected,
}

pub(crate) struct StartupTheme {
    pub origin: ThemeOrigin,
    pub path: Option<PathBuf>,
    pub document: ThemeDocument,
}

/// Classify before installing bundled files. A deleted settings file alone
/// does not make a populated profile a new installation.
pub(crate) fn startup_theme(selected: Option<&str>) -> StartupTheme {
    let selected = selected
        .filter(|path| !path.trim().is_empty())
        .map(PathBuf::from);
    let fresh = selected.is_none()
        && match std::fs::read_dir(crate::app_settings::app_data_directory()) {
            Ok(mut entries) => entries.next().is_none(),
            Err(error) => error.kind() == std::io::ErrorKind::NotFound,
        };
    let classic = ensure_starter_theme().ok();
    let origin = match selected {
        Some(path) => match load_theme(&path) {
            Ok(theme) if theme.is_obsolete_studio_starter() => ThemeOrigin::ObsoleteStarter,
            Ok(document) => {
                return StartupTheme {
                    origin: ThemeOrigin::Selected,
                    path: Some(path),
                    document,
                }
            }
            Err(_) if matches!(path.try_exists(), Ok(false)) => ThemeOrigin::MissingFile,
            Err(_) => ThemeOrigin::InvalidTheme,
        },
        None if fresh => {
            let path = themes_directory().join(format!("{LIMITS_ICONS_THEME_ID}.json"));
            if let Some(document) = classic.as_ref().and_then(|_| load_theme(&path).ok()) {
                return StartupTheme {
                    origin: ThemeOrigin::FreshProfile,
                    path: Some(path),
                    document,
                };
            }
            ThemeOrigin::FreshProfile
        }
        None => ThemeOrigin::UnsetPath,
    };
    crate::diagnose::log_lazy(|| format!("Classic startup fallback: {origin:?}"));
    StartupTheme {
        origin,
        path: classic,
        document: ThemeDocument::starter(),
    }
}

pub fn ensure_starter_theme() -> Result<PathBuf, String> {
    let directory = themes_directory();
    for (expected_id, source) in BUILTIN_THEME_SOURCES {
        let mut theme: ThemeDocument = serde_json::from_str(source)
            .map_err(|error| format!("Built-in theme '{expected_id}' is invalid JSON: {error}"))?;
        if theme.id != *expected_id {
            return Err(format!(
                "Built-in theme id '{}' does not match '{expected_id}'",
                theme.id
            ));
        }
        theme.prepare_runtime();
        let errors = theme.validate();
        if !errors.is_empty() {
            return Err(format!(
                "Built-in theme '{}' is invalid:\n{}",
                theme.name,
                errors.join("\n")
            ));
        }
        let path = directory.join(format!("{expected_id}.json"));
        let canonical = serde_json::to_vec_pretty(&theme).map_err(|error| error.to_string())?;
        let current = std::fs::read(&path).ok();
        if current.as_deref() != Some(canonical.as_slice()) {
            crate::app_settings::write_json_atomic(&path, &theme)?;
        }
    }
    ensure_bundled_editable_themes(&directory, &assets_directory())?;
    rename_stock_themes(&directory, &assets_directory())?;
    for removed_id in REMOVED_BUILTIN_THEME_IDS {
        let path = directory.join(format!("{removed_id}.json"));
        match std::fs::remove_file(path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.to_string()),
        }
    }
    Ok(directory.join(format!("{CLASSIC_THEME_ID}.json")))
}

pub(super) fn ensure_bundled_editable_themes(
    directory: &Path,
    asset_directory: &Path,
) -> Result<(), String> {
    for (expected_id, source, marker) in BUNDLED_EDITABLE_THEME_SOURCES {
        let install_marker = directory.join(marker);
        if install_marker.exists() {
            continue;
        }
        std::fs::create_dir_all(directory).map_err(|error| error.to_string())?;
        if *expected_id == PIXEL_HEARTS_THEME_ID {
            std::fs::create_dir_all(asset_directory).map_err(|error| error.to_string())?;
            for (file_name, source) in BUNDLED_THEME_ASSETS {
                let path = asset_directory.join(file_name);
                if !path.exists() {
                    std::fs::write(path, source).map_err(|error| error.to_string())?;
                }
            }
        }

        let mut bundled: ThemeDocument = serde_json::from_str(source).map_err(|error| {
            format!("Bundled editable theme '{expected_id}' is invalid JSON: {error}")
        })?;
        if bundled.id != *expected_id {
            return Err(format!(
                "Bundled editable theme id '{}' does not match '{expected_id}'",
                bundled.id
            ));
        }
        bundled.prepare_runtime();
        let errors = bundled.validate();
        if !errors.is_empty() {
            return Err(format!(
                "Bundled editable theme '{}' is invalid:\n{}",
                bundled.name,
                errors.join("\n")
            ));
        }

        let path = directory.join(format!("{expected_id}.json"));
        if !path.exists() {
            crate::app_settings::write_json_atomic(&path, &bundled)?;
            std::fs::write(install_marker, b"1").map_err(|error| error.to_string())?;
            continue;
        }

        // Upgrade the original locally-created Minecraft theme without
        // replacing any other user edits. Once changed, later menu choices are
        // preserved because only the old prototype reference is recognized.
        if let Ok(mut installed) = load_theme(&path) {
            if migrate_minecraft_context_menu(&mut installed) {
                crate::app_settings::write_json_atomic(&path, &installed)?;
            }
        }
        std::fs::write(install_marker, b"1").map_err(|error| error.to_string())?;
    }
    Ok(())
}

/// Editable copies keep the name they were installed with. Give the ones the
/// user never renamed their Limitik names once; ids, files and edits stay.
pub(super) fn rename_stock_themes(directory: &Path, asset_directory: &Path) -> Result<(), String> {
    const RENAMES: &[(&str, &str, &str)] = &[
        ("hardened-duo", "Hardened Duo", "Text Grid"),
        (
            "nnv-cream-native-hues",
            "ННВ · Крем и цвета",
            "Text Grid Cream",
        ),
        (
            "nnv-muted-two-inks",
            "ННВ · Две краски вполголоса",
            "Text Grid Two Inks",
        ),
        (
            "nnv-cream-mono",
            "ННВ · Крем с одной меткой",
            "Text Grid Mono",
        ),
        (
            HARDENED_COMPACT_THEME_ID,
            "Hardened Compact · 3 rows",
            "Three Rows",
        ),
        (PIXEL_HEARTS_THEME_ID, "Minecraft (Codex)", "Pixel Hearts"),
    ];
    let marker = directory.join(".limitik-theme-names");
    if marker.exists() {
        return Ok(());
    }
    for (id, old, new) in RENAMES {
        let path = directory.join(format!("{id}.json"));
        let Ok(source) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(mut theme) = serde_json::from_str::<ThemeDocument>(&source) else {
            continue;
        };
        // An old stock compact theme is recognized by a fingerprint that
        // includes its name, and already loads as the current bundled theme.
        if theme.id != *id || theme.name != *old || old_stock_compact(&theme)? {
            continue;
        }
        theme.name = (*new).into();
        if *id == PIXEL_HEARTS_THEME_ID {
            use_bundled_hearts(&mut theme, asset_directory)?;
        }
        crate::app_settings::write_json_atomic(&path, &theme)?;
    }
    std::fs::write(marker, b"1").map_err(|error| error.to_string())
}

/// Switch to the redrawn hearts, but only from images the user did not replace.
fn use_bundled_hearts(theme: &mut ThemeDocument, asset_directory: &Path) -> Result<(), String> {
    use sha2::{Digest, Sha256};
    const STOCK: [(&str, usize, [u8; 32]); 2] = [
        (
            "minecraft-empty.png",
            0,
            [
                97, 231, 177, 94, 139, 93, 108, 110, 21, 64, 182, 104, 133, 250, 234, 94, 62, 205,
                149, 19, 58, 204, 41, 123, 64, 60, 1, 41, 116, 217, 113, 180,
            ],
        ),
        (
            "minecraft-full.png",
            1,
            [
                141, 106, 219, 237, 176, 15, 254, 216, 122, 57, 224, 103, 204, 147, 199, 17, 88,
                177, 189, 145, 130, 11, 74, 93, 194, 93, 68, 105, 12, 235, 26, 167,
            ],
        ),
    ];
    fn replace(object: &mut SceneObject, old: &str, new: &str) {
        if let LayerBackground::Image { path, .. } = &mut object.background {
            if path == old {
                *path = new.into();
            }
        }
        for child in &mut object.children {
            replace(child, old, new);
        }
    }
    for (old, index, hash) in STOCK {
        let stock = std::fs::read(asset_directory.join(old))
            .is_ok_and(|bytes| <[u8; 32]>::from(Sha256::digest(bytes)) == hash);
        if !stock {
            continue;
        }
        let (new, bytes) = BUNDLED_THEME_ASSETS[index];
        let path = asset_directory.join(new);
        if !path.exists() {
            std::fs::write(path, bytes).map_err(|error| error.to_string())?;
        }
        for surface in &mut theme.surfaces {
            replace(surface, &format!("assets/{old}"), &format!("assets/{new}"));
        }
    }
    Ok(())
}

pub(super) fn migrate_minecraft_context_menu(theme: &mut ThemeDocument) -> bool {
    if theme.id != PIXEL_HEARTS_THEME_ID {
        return false;
    }
    const LEGACY_ACTION: &str = "show_context_menu(\"classic-test\")";
    const DASHBOARD_V2_ACTION: &str = "show_context_menu(\"dashboard-v2\")";
    fn migrate_object(object: &mut SceneObject) -> bool {
        let mut changed = false;
        if let Some(events) = object.mouse_events.as_mut() {
            if events.right_click.trim() == LEGACY_ACTION {
                events.right_click = DASHBOARD_V2_ACTION.into();
                changed = true;
            }
        }
        for child in &mut object.children {
            changed |= migrate_object(child);
        }
        changed
    }
    let mut changed = false;
    for surface in &mut theme.surfaces {
        changed |= migrate_object(surface);
    }
    changed
}
