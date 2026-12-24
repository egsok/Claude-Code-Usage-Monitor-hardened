use super::*;
use crate::app_settings::IconGridPalette;
use crate::models::CreditsSection;

fn icons() -> ThemeDocument {
    let mut theme: ThemeDocument =
        serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/limits-icons.json"))).unwrap();
    theme.prepare_runtime();
    theme
}

fn credits() -> CreditsSection {
    CreditsSection {
        percentage: 25.0,
        remaining: 24.1,
        total: 40.83,
    }
}

#[test]
fn empty_grid_opens_settings_and_never_covers_a_reading() {
    let (now, usage) = compact_readings();
    let theme = icons();
    let runtime =
        ThemeRuntime::new(true, true, true).with_language(LanguageId::from_code("ru").unwrap());
    let surface = &theme.surfaces[0];
    for dark in [true, false] {
        FIXED_RENDER.set(Some((now, dark)));
        let canvas = Canvas::default();
        let ctx = DataContext::from_usage_with_runtime(None, &canvas, runtime);
        let (layers, warnings) =
            resolve_objects_for(surface, &canvas, &surface.children, None, runtime);
        assert!(warnings.is_empty(), "{warnings:?}");
        for (y, caption) in [(12., "Нет данных"), (30., "Настройки →")] {
            let id = hit_test_mouse_event(&theme, 0, 60., y, None, runtime).unwrap();
            let layer = layers.iter().find(|l| l.source.id == id).unwrap();
            let SceneContent::Text { template, .. } = &layer.source.content else {
                panic!()
            };
            assert_eq!(format_template(template, &ctx), caption);
            assert_eq!(
                layer.source.mouse_events.as_ref().unwrap().click,
                "show_dashboard()"
            );
        }
        let (live, _) =
            resolve_objects_for(surface, &canvas, &surface.children, Some(&usage), runtime);
        assert!(!live
            .iter()
            .any(|l| l.source.id.starts_with("settings-") || l.source.id.starts_with("empty-")));
        let image = render_theme_surface_with_runtime_at_scale(&theme, 0, None, runtime, 1.5);
        save_preview(&image, dark, &format!("empty-{dark}"));
        FIXED_RENDER.set(None);
    }
}

#[test]
fn packs_complete_services_into_three_rows_and_keeps_overflow() {
    let (now, base) = compact_readings();
    let theme = icons();
    let claude = ProviderId::Claude;
    let codex = ProviderId::Codex;
    let gemini = ProviderId::Antigravity;
    for (case, enabled, expected) in [
        ("solo", (true, false, false), "cw"),
        ("fable", (true, false, false), "cwf"),
        ("pair", (true, true, false), "cw7"),
        ("three", (true, true, true), "cw gh7"),
        ("full", (true, true, true), "cwf gh7"),
        ("two-each", (true, true, true), "cw gh 57"),
        ("balance", (false, true, false), "57$"),
        ("month", (false, true, false), "7"),
        ("overflow", (true, true, false), "cwf b7"),
        ("external", (false, false, true), "ghe"),
        ("external-only", (false, false, true), "e"),
    ] {
        let mut usage = base.clone();
        let mut c = base.get(claude).unwrap().clone();
        let mut q = base.get(codex).unwrap().clone();
        let mut ag = base.get(gemini).unwrap().clone();
        if !matches!(case, "fable" | "full" | "overflow") {
            c.limits.clear();
        }
        if matches!(case, "two-each" | "balance") {
            q.session = c.session.clone();
        }
        if case == "balance" {
            q.credits = Some(credits());
        }
        if case == "overflow" {
            c.credits = Some(credits());
        }
        if case == "month" {
            q.weekly_label = Some("30d".into());
            q.weekly.resets_at = None;
        }
        ag.external_pool = Some(Box::new(UsageData {
            weekly: UsageSection {
                available: true,
                percentage: 33.0,
                resets_at: None,
            },
            ..Default::default()
        }));
        usage.insert(claude, c);
        usage.insert(codex, q);
        usage.insert(gemini, ag);
        let runtime = ThemeRuntime::new(enabled.0, enabled.1, enabled.2).with_antigravity_pools(
            case != "external-only",
            case.starts_with("external"),
            1.0,
        );
        for dark in [true, false] {
            FIXED_RENDER.set(Some((now, dark)));
            let runtime = runtime.with_countdown(!dark);
            let (width, height) = resolve_surface_size(&theme, 0, Some(&usage), runtime);
            assert_eq!(
                (width, height),
                (4 + 150 * expected.split_whitespace().count() as u32, 46),
                "{case}"
            );
            let canvas = Canvas {
                width,
                height,
                ..Default::default()
            };
            let root = &theme.surfaces[0];
            let (layers, warnings) =
                resolve_objects_for(root, &canvas, &root.children, Some(&usage), runtime);
            assert!(warnings.is_empty(), "{case}: {warnings:?}");
            let context = DataContext::from_usage_with_runtime(Some(&usage), &canvas, runtime);
            let find = |prefix: &str| {
                layers
                    .iter()
                    .find(|l| l.source.id.starts_with(prefix))
                    .unwrap_or_else(|| panic!("{case}: missing {prefix}"))
            };
            let label = |prefix: &str| {
                let SceneContent::Text { template, .. } = &find(prefix).source.content else {
                    panic!()
                };
                format_template(template, &context)
            };
            let mut columns = vec![String::new(); (width / 150) as usize];
            let mut bottoms = vec![0.0; columns.len()];
            for layer in &layers {
                let SceneContent::Progress { segments, .. } = &layer.source.content else {
                    continue;
                };
                assert_eq!(*segments, 5);
                assert_eq!(layer.height, 11.0);
                let col = (layer.x / 150.0) as usize;
                assert_eq!(layer.x, 43.0 + 150.0 * col as f64);
                assert_eq!(layer.width, 29.0);
                assert!(layer.y >= bottoms[col] && layer.y + layer.height <= 46.0);
                bottoms[col] = layer.y + layer.height;
                let row = layer.source.id.split_once("-segments-").unwrap().0;
                let mark = find(&format!("mark-{row}-"));
                let period = find(&format!("period-{row}-"));
                let origin = 150.0 * col as f64;
                assert_eq!(
                    mark.x - origin,
                    if row == "claude-fable" { 11. } else { 7. }
                );
                if !row.starts_with("external-") {
                    assert_eq!(period.x - origin, 24.);
                }
                columns[col].push(match row {
                    "claude-session" => 'c',
                    "claude-weekly" => 'w',
                    "claude-fable" => 'f',
                    "claude-credits" => 'b',
                    "gemini-session" => 'g',
                    "gemini-weekly" => 'h',
                    "external-weekly" => 'e',
                    "codex-session" => '5',
                    "codex-weekly" => '7',
                    "codex-credits" => '$',
                    _ => panic!("{row}"),
                });
            }
            assert_eq!(columns.join(" "), expected, "{case}");
            if std::env::var_os("LIMITS_ICON_SNAPSHOTS").is_some() {
                let image = render_theme_surface_with_runtime_at_scale(
                    &theme,
                    0,
                    Some(&usage),
                    runtime,
                    1.5,
                );
                assert!(image.warnings.is_empty(), "{:?}", image.warnings);
                save_preview(&image, dark, &format!("{case}-{dark}"));
            }
            if case == "month" {
                assert_eq!(label("period-codex-weekly"), "30d");
                assert_eq!(label("unknown-codex-weekly"), "--");
                assert_eq!(label("dot-codex-weekly"), "·");
                assert!(!layers.iter().any(|l| l.source.id.starts_with("time-")
                    || l.source.id.starts_with("days-")
                    || l.source.id.starts_with("now-")));
            }
            if case == "balance" {
                assert_eq!(label("codex-credits-value"), "$24.10");
            }
            if case.starts_with("external") {
                assert_eq!(label("mark-external-weekly"), "Ext");
                assert_eq!(
                    label("external-weekly-value"),
                    if dark { "33%" } else { "67%" }
                );
            }
            FIXED_RENDER.set(None);
        }
    }
}

fn all_readings() -> (std::time::SystemTime, AppUsageData) {
    let (now, mut usage) = compact_readings();
    let window = |percentage, hours: u64| UsageSection {
        available: true,
        percentage,
        resets_at: Some(now + Duration::from_secs(hours * 3600 + 30)),
    };
    let month = |percentage| UsageData {
        weekly: window(percentage, 28 * 24),
        weekly_label: Some("30d".into()),
        monthly: Some(window(percentage, 28 * 24)),
        ..Default::default()
    };
    usage.insert(
        ProviderId::OpenCode,
        UsageData {
            session: window(9.0, 3),
            ..month(65.0)
        },
    );
    usage.insert(
        ProviderId::Cursor,
        UsageData {
            session: window(18.0, 42),
            weekly: window(94.0, 42),
            weekly_label: Some("API".into()),
            ..Default::default()
        },
    );
    usage.insert(
        ProviderId::Grok,
        UsageData {
            credits: Some(credits()),
            ..month(100.0)
        },
    );
    usage.insert(ProviderId::Copilot, month(37.0));
    (now, usage)
}

#[test]
fn all_provider_subsets_show_each_reported_window_once() {
    let (now, data) = all_readings();
    let theme = icons();
    let root = &theme.surfaces[0];
    let rows = [
        (ProviderId::Claude, 3),
        (ProviderId::Antigravity, 2),
        (ProviderId::Codex, 1),
        (ProviderId::OpenCode, 2),
        (ProviderId::Cursor, 2),
        (ProviderId::Grok, 2),
        (ProviderId::Copilot, 1),
    ];
    FIXED_RENDER.set(Some((now, true)));
    for mask in 1..(1 << rows.len()) {
        let providers = ProviderSet::from_enabled(
            rows.iter()
                .enumerate()
                .filter(|(i, _)| mask & (1 << i) != 0)
                .map(|(_, item)| item.0),
        );
        let runtime = ThemeRuntime::from_providers(providers);
        let (width, height) = resolve_surface_size(&theme, 0, Some(&data), runtime);
        let canvas = Canvas {
            width,
            height,
            ..Default::default()
        };
        let (layers, warnings) =
            resolve_objects_for(root, &canvas, &root.children, Some(&data), runtime);
        assert!(warnings.is_empty(), "{warnings:?}");
        let bars: Vec<_> = layers
            .iter()
            .filter(|l| matches!(l.source.content, SceneContent::Progress { .. }))
            .collect();
        for (provider, count) in rows {
            let key = if provider == ProviderId::Antigravity {
                "gemini"
            } else {
                provider.descriptor().key
            };
            assert_eq!(
                bars.iter()
                    .filter(|bar| bar.source.id.starts_with(key))
                    .count(),
                if providers.contains(provider) {
                    count
                } else {
                    0
                },
                "{mask} {key}"
            );
        }
        for (i, bar) in bars.iter().enumerate() {
            assert!(bar.x + bar.width <= width as f64 && bar.y + bar.height <= height as f64);
            assert!(bars[..i]
                .iter()
                .all(|other| other.x != bar.x || (other.y - bar.y).abs() >= bar.height));
        }
        if providers.len() == 1 {
            assert_eq!((width, height), (154, 46));
        }
    }
    FIXED_RENDER.set(None);
}

#[test]
fn seven_service_labels_icons_and_scaling() {
    check_seven_services(icons(), "");
}

#[test]
fn graphite_preserves_service_icons_and_scaling() {
    let mut theme = icons();
    theme.apply_icon_grid_palette(IconGridPalette::Graphite);
    assert!(theme.validate().is_empty());
    check_seven_services(theme, "graphite-");
}

#[test]
fn full_graphite_is_neutral_in_both_modes_and_keeps_the_layout() {
    let mut mono = icons();
    mono.apply_icon_grid_palette(IconGridPalette::FullGraphite);
    assert!(mono.validate().is_empty());
    check_text_contrast(&mono, "-light", 215.0);
    check_text_contrast(&mono, "-dark", 32.0);
    check_seven_services(mono.clone(), "mono-");
    check_taskbar_modes(mono, "mono-");
}

#[test]
fn studio_thumbnail_sizes_match_selection_handles_including_hidden_layers() {
    let theme = icons();
    let (now, data) = compact_readings();
    let runtime = ThemeRuntime::new(true, true, true);
    FIXED_RENDER.set(Some((now, true)));
    let root = &theme.surfaces[0];
    let sizes = scene_preview_sizes(root, Some(&data), runtime);
    assert_eq!(sizes.len(), root.children.len());
    assert!(sizes.iter().any(Option::is_none));
    assert!(sizes.iter().any(Option::is_some));
    for (i, size) in sizes.iter().enumerate() {
        assert_eq!(
            *size,
            resolve_object_bounds_with_runtime(&theme, 0, i, Some(&data), runtime)
                .map(|(_, _, w, h)| (w, h))
        );
    }
    FIXED_RENDER.set(None);
}

fn check_seven_services(theme: ThemeDocument, prefix: &str) {
    let (now, data) = all_readings();
    let runtime = ThemeRuntime::from_providers(ProviderSet::from_enabled(ProviderId::ALL));
    let canvas = Canvas {
        width: 754,
        height: 46,
        ..Default::default()
    };
    let root = &theme.surfaces[0];
    for dark in [false, true] {
        FIXED_RENDER.set(Some((now, dark)));
        let (layers, warnings) =
            resolve_objects_for(root, &canvas, &root.children, Some(&data), runtime);
        assert!(warnings.is_empty(), "{warnings:?}");
        let ctx = DataContext::from_usage_with_runtime(Some(&data), &canvas, runtime);
        for (id, expected) in [
            ("time-claude-session", "4:07"),
            ("time-gemini-session", "0:45"),
            ("days-gemini-weekly", "4.7"),
            ("unit-gemini-weekly", "d"),
            ("days-copilot-weekly", "28"),
            ("period-opencode-session", "5h"),
            ("period-opencode-weekly", "30d"),
            ("period-cursor-session", "Auto"),
            ("period-cursor-weekly", "API"),
            ("period-grok-weekly", "30d"),
            ("grok-credits-value", "$24.10"),
            ("period-copilot-weekly", "30d"),
            ("copilot-weekly-value", "37%"),
        ] {
            let entry = layers.iter().find(|l| l.source.id.starts_with(id)).unwrap();
            let SceneContent::Text { template, .. } = &entry.source.content else {
                panic!()
            };
            assert_eq!(format_template(template, &ctx), expected);
        }
        for service in ["opencode", "cursor", "grok", "copilot"] {
            let mark = layers
                .iter()
                .find(|l| l.source.id.starts_with(&format!("mark-{service}-")))
                .unwrap();
            let LayerBackground::Image { path, .. } = &mark.source.background else {
                panic!()
            };
            let mode = if dark { "dark" } else { "light" };
            let variant = if prefix == "mono-" { "mono-" } else { "" };
            assert_eq!(
                path,
                &format!("assets/{variant}limits-icons-{service}-{mode}.png")
            );
        }
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let image =
                render_theme_surface_with_runtime_at_scale(&theme, 0, Some(&data), runtime, scale);
            assert!(image.warnings.is_empty(), "{:?}", image.warnings);
            assert_eq!(
                (image.width, image.height),
                (
                    (754.0 * scale).round() as u32,
                    (46.0 * scale).round() as u32
                )
            );
            if prefix == "mono-" {
                assert!(
                    image
                        .pixels
                        .iter()
                        .all(|p| (p & 255) == ((p >> 8) & 255) && (p & 255) == ((p >> 16) & 255)),
                    "colored pixel in full graphite"
                );
            }
            save_preview(&image, dark, &format!("{prefix}all-{dark}-{scale}"));
        }
        FIXED_RENDER.set(None);
    }
}

#[test]
fn long_periods_leave_visible_space_before_the_gauge() {
    let (now, data) = all_readings();
    let runtime = ThemeRuntime::from_providers(ProviderSet::from_enabled(ProviderId::ALL));
    // Isolate the labels so a progress bar cannot hide an overflowing glyph.
    let mut labels = icons();
    labels.surfaces[0]
        .children
        .retain(|layer| layer.id.starts_with("period-"));
    let mut wide = labels.clone();
    for layer in &mut wide.surfaces[0].children {
        layer.width.0.push_str(" + 10");
    }
    for dark in [true, false] {
        FIXED_RENDER.set(Some((now, dark)));
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let render = |theme| {
                render_theme_surface_with_runtime_at_scale(theme, 0, Some(&data), runtime, scale)
            };
            let image = render(&labels);
            assert!(image.warnings.is_empty(), "{:?}", image.warnings);
            assert!(
                image.pixels == render(&wide).pixels,
                "period clipped at {scale}x"
            );
            for col in 0..5 {
                let gauge = ((150 * col + 43) as f64 * scale).round() as usize;
                let mut rows = image.pixels.chunks_exact(image.width as usize);
                assert!(
                    rows.all(|row| row[gauge - 1] == 0),
                    "no gap before gauge in column {col} at {scale}x"
                );
            }
        }
        FIXED_RENDER.set(None);
    }
}

#[test]
fn text_keeps_contrast_even_with_stale_readings() {
    check_text_contrast(&icons(), "-dark", 32.0);
    // Include the darker light-grey background observed on a translucent taskbar.
    check_text_contrast(&icons(), "-light", 243.0);
    check_text_contrast(&icons(), "-light", 215.0);
    let mut graphite = icons();
    graphite.apply_icon_grid_palette(IconGridPalette::Graphite);
    check_text_contrast(&graphite, "-light", 215.0);
    check_text_contrast(&graphite, "-dark", 32.0);
}

fn check_text_contrast(theme: &ThemeDocument, mode: &str, bg: f64) {
    fn linear(channel: f64) -> f64 {
        let c = channel / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }
    let (_, mut data) = all_readings();
    for provider in ProviderId::ALL {
        let mut usage = data.get(provider).unwrap().clone();
        usage.stale = true;
        data.insert(provider, usage);
    }
    let context = DataContext::from_usage_with_runtime(
        Some(&data),
        &Canvas::default(),
        ThemeRuntime::from_providers(ProviderSet::from_enabled(ProviderId::ALL)),
    );
    for layer in &theme.surfaces[0].children {
        if !layer.id.ends_with(mode) {
            continue;
        }
        let SceneContent::Text { color, .. } = &layer.content else {
            continue;
        };
        let ink = parse_color(&color.color).unwrap();
        let alpha = evaluate(&layer.visibility.0, &context).unwrap() / 100.0;
        let mix = |v: u8| linear((f64::from(v) * alpha + bg * (1.0 - alpha)).round());
        let luminance = 0.2126 * mix(ink.r) + 0.7152 * mix(ink.g) + 0.0722 * mix(ink.b);
        assert!(
            (linear(bg).max(luminance) + 0.05) / (linear(bg).min(luminance) + 0.05) >= 4.5,
            "{}",
            layer.id
        );
    }
}

#[test]
fn stale_rows_dim_in_place_and_both_taskbar_modes_render() {
    check_taskbar_modes(icons(), "");
}

#[test]
fn graphite_dims_stale_rows_in_both_taskbar_modes() {
    let mut theme = icons();
    theme.apply_icon_grid_palette(IconGridPalette::Graphite);
    check_taskbar_modes(theme, "graphite-");
}

fn check_taskbar_modes(theme: ThemeDocument, prefix: &str) {
    let (now, mut usage) = compact_readings();
    let mut c = usage.get(ProviderId::Claude).unwrap().clone();
    c.limits[0].usage.resets_at = Some(now + Duration::from_secs(86_399));
    usage.insert(ProviderId::Claude, c);
    // Widen away from the fixed separator to expose any GDI clipping.
    let mut wide = theme.clone();
    for layer in &mut wide.surfaces[0].children {
        if layer.id.starts_with("time-claude-fable-") {
            layer.width.0.push_str(" + 12");
        } else if layer.id.starts_with("claude-fable-value-") {
            layer.x.0.push_str(" - 12");
            layer.width.0.push_str(" + 12");
        }
    }
    let runtime = ThemeRuntime::new(true, true, true);
    let canvas = Canvas {
        width: 304,
        height: 46,
        ..Default::default()
    };
    let root = &theme.surfaces[0];
    for stale in [false, true] {
        let mut c = usage.get(ProviderId::Claude).unwrap().clone();
        c.stale = stale;
        usage.insert(ProviderId::Claude, c);
        for dark in [true, false] {
            FIXED_RENDER.set(Some((now, dark)));
            let (layers, warnings) =
                resolve_objects_for(root, &canvas, &root.children, Some(&usage), runtime);
            assert!(warnings.is_empty(), "{warnings:?}");
            let ctx = DataContext::from_usage_with_runtime(Some(&usage), &canvas, runtime);
            for (id, expected, x) in [
                ("claude-fable-value", "100%", 75.),
                ("stale-claude-fable", "~", 105.5),
                ("time-claude-fable", "23:59", 113.),
                ("time-codex-weekly", "10:10", 263.),
            ] {
                let item = layers.iter().find(|l| l.source.id.starts_with(id)).unwrap();
                let SceneContent::Text { template, .. } = &item.source.content else {
                    panic!()
                };
                assert_eq!(format_template(template, &ctx), expected);
                assert_eq!(item.x, x);
            }
            assert!(!layers
                .iter()
                .any(|l| l.source.id.starts_with("dot-claude-fable")));
            for (id, x, y, dim) in [
                ("claude-session", 75., 1., stale),
                ("claude-fable", 75., 31., true),
                ("codex-weekly", 225., 31., false),
            ] {
                let layer = layers
                    .iter()
                    .find(|l| l.source.id.starts_with(&format!("{id}-value-")))
                    .unwrap();
                assert_eq!((layer.x, layer.y), (x, y));
                assert_eq!(layer.opacity < 1., dim);
                assert!(
                    layer.opacity >= 0.9,
                    "{id} text too faint: {}",
                    layer.opacity
                );
                for part in [format!("mark-{id}-"), format!("{id}-segments-")] {
                    let item = layers
                        .iter()
                        .find(|l| l.source.id.starts_with(&part))
                        .unwrap();
                    assert_eq!(item.opacity < 1., dim);
                    assert!(item.opacity >= 0.8, "{part} too faint: {}", item.opacity);
                }
            }
            for scale in [1.0, 1.25, 1.5, 2.0] {
                let image = render_theme_surface_with_runtime_at_scale(
                    &theme,
                    0,
                    Some(&usage),
                    runtime,
                    scale,
                );
                assert!(image.warnings.is_empty(), "{:?}", image.warnings);
                assert_eq!(
                    (image.width, image.height),
                    (
                        (304.0 * scale).round() as u32,
                        (46.0 * scale).round() as u32
                    )
                );
                save_preview(&image, dark, &format!("{prefix}{dark}-{stale}-{scale}"));
                if dark && !stale {
                    // The tilde must stay distinct from both numbers at 125%,
                    // where rounding either way can close a one-pixel gap.
                    let px = |x: f64| (x * scale).round() as usize;
                    let occupied = |x: usize| {
                        (px(31.)..px(44.))
                            .any(|y| image.pixels[y * image.width as usize + x] >> 24 > 32u32)
                    };
                    let center = px(109.5);
                    assert!(
                        (px(104.)..center).any(|x| !occupied(x)),
                        "100% touches ~ at {scale}x"
                    );
                    assert!(
                        (center..px(114.)).any(|x| !occupied(x)),
                        "~ touches time at {scale}x"
                    );
                    let reference = render_theme_surface_with_runtime_at_scale(
                        &wide,
                        0,
                        Some(&usage),
                        runtime,
                        scale,
                    );
                    assert!(reference.warnings.is_empty());
                    assert!(
                        image.pixels == reference.pixels,
                        "100% or 23:59 clipped or misaligned at {scale}x"
                    );
                }
            }
            FIXED_RENDER.set(None);
        }
    }
}

fn example_readings() -> (std::time::SystemTime, AppUsageData) {
    let (now, mut data) = compact_readings();
    let mut claude = data.get(ProviderId::Claude).unwrap().clone();
    claude.session.percentage = 43.;
    claude.session.resets_at = Some(now - Duration::from_secs(60));
    claude.weekly.percentage = 58.;
    claude.limits[0].usage.percentage = 27.;
    claude.limits[0].stale = false;
    let later = |hours: u64| Some(now + Duration::from_secs(hours * 3600 + 30));
    claude.weekly.resets_at = later(68);
    claude.limits[0].usage.resets_at = later(68);
    data.insert(ProviderId::Claude, claude);
    let mut gemini = data.get(ProviderId::Antigravity).unwrap().clone();
    gemini.session.percentage = 0.;
    gemini.session.resets_at = Some(now + Duration::from_secs(4 * 3600 + 54 * 60));
    gemini.weekly.percentage = 1.;
    gemini.weekly.resets_at = later(156);
    data.insert(ProviderId::Antigravity, gemini);
    let mut codex = data.get(ProviderId::Codex).unwrap().clone();
    codex.weekly.percentage = 67.;
    codex.weekly.resets_at = later(108);
    data.insert(ProviderId::Codex, codex);
    (now, data)
}

#[test]
fn grid_distinguishes_elapsed_resets_hours_and_days() {
    let (now, data) = example_readings();
    check_reset_states(
        "after",
        now,
        &data,
        &[
            ("now-claude-session", "now"),
            ("days-claude-weekly", "2.8"),
            ("unit-claude-weekly", "d"),
            ("time-gemini-session", "4:54"),
            ("days-gemini-weekly", "6.5"),
            ("days-codex-weekly", "4.5"),
        ],
    );
}

#[test]
fn grid_separates_missing_from_elapsed_resets_even_when_stale() {
    let (now, mut data) = example_readings();
    let after = |seconds| Some(now + Duration::from_secs(seconds));
    let mut claude = data.get(ProviderId::Claude).unwrap().clone();
    claude.stale = true;
    claude.weekly.resets_at = None;
    claude.limits[0].usage.percentage = 100.;
    claude.limits[0].usage.resets_at = after(86_399);
    data.insert(ProviderId::Claude, claude);
    let mut gemini = data.get(ProviderId::Antigravity).unwrap().clone();
    gemini.session.resets_at = None;
    gemini.weekly.resets_at = after(384_480);
    data.insert(ProviderId::Antigravity, gemini);
    let mut codex = data.get(ProviderId::Codex).unwrap().clone();
    codex.weekly_label = Some("30d".into());
    codex.weekly.resets_at = after(28 * 86_400 + 30);
    data.insert(ProviderId::Codex, codex);
    check_reset_states(
        "states",
        now,
        &data,
        &[
            ("now-claude-session", "now"),
            ("stale-claude-session", "~"),
            ("unknown-claude-weekly", "--"),
            ("stale-claude-weekly", "~"),
            ("time-claude-fable", "23:59"),
            ("unknown-gemini-session", "--"),
            ("dot-gemini-session", "·"),
            ("days-gemini-weekly", "4.4"),
            ("days-codex-weekly", "28"),
        ],
    );
}

/// Every row must show exactly one reset state, in the same ink and weight as
/// its percentage. Saves each palette, mode and scale for visual comparison.
fn check_reset_states(
    name: &str,
    now: std::time::SystemTime,
    data: &AppUsageData,
    expected: &[(&str, &str)],
) {
    let runtime = ThemeRuntime::new(true, true, true);
    let canvas = Canvas {
        width: 304,
        height: 46,
        ..Default::default()
    };
    for (prefix, palette) in [
        ("", IconGridPalette::ServiceColors),
        ("graphite-", IconGridPalette::Graphite),
        ("mono-", IconGridPalette::FullGraphite),
    ] {
        let mut theme = icons();
        theme.apply_icon_grid_palette(palette);
        let root = &theme.surfaces[0];
        for dark in [true, false] {
            FIXED_RENDER.set(Some((now, dark)));
            let (layers, warnings) =
                resolve_objects_for(root, &canvas, &root.children, Some(data), runtime);
            assert!(warnings.is_empty(), "{warnings:?}");
            let ctx = DataContext::from_usage_with_runtime(Some(data), &canvas, runtime);
            let shown = |id: &str| layers.iter().any(|l| l.source.id.starts_with(id));
            let content = |id: &str| {
                let layer = layers.iter().find(|l| l.source.id.starts_with(id));
                &layer.unwrap().source.content
            };
            let ink = |id: &str| {
                let SceneContent::Text { color, weight, .. } = content(id) else {
                    panic!("{id}")
                };
                (color.color.clone(), *weight)
            };
            let opacity = |id: &str| {
                let layer = layers.iter().find(|l| l.source.id.starts_with(id));
                layer.unwrap().opacity
            };
            for &(id, value) in expected {
                let SceneContent::Text { template, .. } = content(id) else {
                    panic!("{id}")
                };
                assert_eq!(format_template(template, &ctx), value, "{id}");
            }
            for row in [
                "claude-session",
                "claude-weekly",
                "claude-fable",
                "gemini-session",
                "gemini-weekly",
                "codex-weekly",
            ] {
                let id = |part: &str| format!("{part}-{row}-");
                let states: Vec<_> = ["time", "days", "now", "unknown"]
                    .into_iter()
                    .filter(|&part| shown(&id(part)))
                    .collect();
                assert_eq!(states.len(), 1, "{row}: {states:?}");
                assert_eq!(shown(&id("unit")), states[0] == "days", "{row}");
                assert_ne!(shown(&id("dot")), shown(&id("stale")), "{row}");
                let value = ink(&format!("{row}-value-"));
                assert_eq!(value.1, FontWeight::Semibold, "{row}");
                assert_eq!(ink(&id(states[0])), value, "{row}");
                if states[0] == "days" {
                    assert_eq!(ink(&id("unit")), value, "{row}");
                    assert_eq!(opacity(&id("unit")), opacity(&id("days")), "{row}");
                }
            }
            for scale in [1., 1.25, 1.5, 2.] {
                let image = render_theme_surface_with_runtime_at_scale(
                    &theme,
                    0,
                    Some(data),
                    runtime,
                    scale,
                );
                assert!(image.warnings.is_empty(), "{:?}", image.warnings);
                save_preview(&image, dark, &format!("{name}-{prefix}{dark}-{scale}"));
            }
            FIXED_RENDER.set(None);
        }
    }
}

#[test]
fn day_unit_keeps_a_steady_gap_after_the_number() {
    let (now, mut data) = example_readings();
    let runtime = ThemeRuntime::new(true, true, true);
    let theme = icons();
    FIXED_RENDER.set(Some((now, true)));
    for (shown, seconds) in [("6.5", 561_630), ("4.4", 384_480), ("28", 2_419_230)] {
        let mut claude = data.get(ProviderId::Claude).unwrap().clone();
        claude.weekly.resets_at = Some(now + Duration::from_secs(seconds));
        data.insert(ProviderId::Claude, claude);
        let mut gemini = data.get(ProviderId::Antigravity).unwrap().clone();
        gemini.weekly.resets_at = Some(now + Duration::from_secs(seconds));
        data.insert(ProviderId::Antigravity, gemini);
        // At 125% odd and even columns round to different pixels.
        for (row, column, scale) in [1., 1.25, 1.5, 2.]
            .into_iter()
            .flat_map(|scale| [("claude", 0., scale), ("gemini", 150., scale)])
        {
            // Rasterize one part at a time to find the columns it inks.
            let ink = |part: &str| {
                let mut only = theme.clone();
                only.surfaces[0]
                    .children
                    .retain(|l| l.id == format!("{part}-{row}-weekly-dark"));
                let image = render_theme_surface_with_runtime_at_scale(
                    &only,
                    0,
                    Some(&data),
                    runtime,
                    scale,
                );
                let width = image.width as usize;
                let columns: Vec<_> = (0..width)
                    .filter(|x| {
                        image
                            .pixels
                            .iter()
                            .skip(*x)
                            .step_by(width)
                            .any(|p| *p >> 24 > 32u32)
                    })
                    .collect();
                (columns[0], columns[columns.len() - 1])
            };
            let (dot, number, unit) = (ink("dot"), ink("days"), ink("unit"));
            let before = (number.0 as f64 - dot.1 as f64 - 1.) / scale;
            let gap = (unit.0 as f64 - number.1 as f64 - 1.) / scale;
            // Visible with --nocapture. Gaps are in logical pixels.
            println!("{row} {shown} at {scale}x: {before:.2} before, {gap:.2} to unit");
            assert!(before >= 1., "{row} {shown} touches the dot at {scale}x");
            assert!(
                (1.0..=4.0).contains(&gap),
                "{row} {shown} unit gap is {gap:.2} at {scale}x"
            );
            // The next column's icon starts at 157.
            assert!((unit.1 as f64 + 1.) / scale - column <= 154.);
        }
    }
    FIXED_RENDER.set(None);
}

#[test]
fn grid_timers_fit_all_languages_and_scales() {
    let (now, mut data) = compact_readings();
    let mut theme = icons();
    theme.surfaces[0].children.retain(|layer| {
        ["time", "days", "unit", "now"]
            .iter()
            .any(|part| layer.id.starts_with(&format!("{part}-claude-")))
    });
    let mut wide = theme.clone();
    for layer in &mut wide.surfaces[0].children {
        if layer.id.starts_with("days-") {
            layer.x.0.push_str(" - 12");
            layer.width.0.push_str(" + 12");
        } else {
            layer.width.0.push_str(" + 36");
        }
    }
    FIXED_RENDER.set(Some((now, true)));
    for weekly in [9 * 86_400 + 23 * 3600, 28 * 86_400] {
        let mut claude = data.get(ProviderId::Claude).unwrap().clone();
        claude.session.resets_at = Some(now);
        claude.weekly.resets_at = Some(now + Duration::from_secs(weekly));
        claude.limits[0].usage.resets_at = Some(now + Duration::from_secs(86_399));
        data.insert(ProviderId::Claude, claude);
        for language in LanguageId::ALL {
            let runtime = ThemeRuntime::new(true, true, true).with_language(language);
            for scale in [1., 1.25, 1.5, 2.] {
                let render = |doc| {
                    render_theme_surface_with_runtime_at_scale(doc, 0, Some(&data), runtime, scale)
                };
                let normal = render(&theme);
                let reference = render(&wide);
                assert!(normal.warnings.is_empty() && reference.warnings.is_empty());
                assert!(
                    normal.pixels == reference.pixels,
                    "timer clipped for {} at {scale}x",
                    language.code()
                );
            }
        }
    }
    FIXED_RENDER.set(None);
}

/// A tracked Claude account without a reading, beside live Codex and Gemini.
fn without_claude_reading(
    error: Option<crate::poller::PollError>,
) -> (std::time::SystemTime, AppUsageData) {
    let (now, base) = compact_readings();
    let mut data: AppUsageData = base
        .iter()
        .filter(|(provider, _)| *provider != ProviderId::Claude)
        .map(|(provider, usage)| (provider, usage.clone()))
        .collect();
    data.accounts.push(crate::models::AccountUsage {
        provider: ProviderId::Claude,
        profile: Default::default(),
        source_signature: "fixture".into(),
        source_path: None,
        usage: None,
        error,
        selected: true,
    });
    (now, data)
}

#[test]
fn claude_keeps_its_rows_while_a_new_login_has_no_reading() {
    use crate::poller::PollError;
    let mut graphite = icons();
    graphite.apply_icon_grid_palette(IconGridPalette::Graphite);
    let mut mono = icons();
    mono.apply_icon_grid_palette(IconGridPalette::FullGraphite);
    for (palette, theme) in [("colour", icons()), ("graphite", graphite), ("mono", mono)] {
        let root = &theme.surfaces[0];
        for (case, error, enabled, selected, waits) in [
            ("pending", None, true, true, true),
            ("failed", Some(PollError::RequestFailed), true, true, true),
            ("busy", Some(PollError::HttpStatus(429)), true, true, true),
            ("expired", Some(PollError::TokenExpired), true, true, true),
            (
                "signed-out",
                Some(PollError::NoCredentials),
                true,
                true,
                false,
            ),
            (
                "disabled",
                Some(PollError::RequestFailed),
                false,
                true,
                false,
            ),
            ("other", Some(PollError::RequestFailed), true, false, false),
        ] {
            let (now, mut data) = without_claude_reading(error);
            data.accounts[0].selected = selected;
            for (dark, countdown) in [(true, false), (true, true), (false, false), (false, true)] {
                FIXED_RENDER.set(Some((now, dark)));
                let runtime = ThemeRuntime::new(enabled, true, true).with_countdown(countdown);
                let (width, height) = resolve_surface_size(&theme, 0, Some(&data), runtime);
                let canvas = Canvas {
                    width,
                    height,
                    ..Default::default()
                };
                let (layers, warnings) =
                    resolve_objects_for(root, &canvas, &root.children, Some(&data), runtime);
                assert!(warnings.is_empty(), "{case}: {warnings:?}");
                let context = DataContext::from_usage_with_runtime(Some(&data), &canvas, runtime);
                let claude: Vec<_> = layers
                    .iter()
                    .filter(|l| l.source.id.contains("claude-"))
                    .collect();
                assert_eq!(!claude.is_empty(), waits, "{case}");
                // Old saved copies draw 0% for any visible row, so their
                // variables must keep hiding a service without a reading.
                assert_eq!(context.get("grid.claude.session.visible"), Some(0.0));
                assert_eq!(context.get("grid.columns"), Some(1.0));
                if waits {
                    let mut ids: Vec<_> = claude
                        .iter()
                        .map(|l| l.source.id.rsplit_once('-').unwrap().0)
                        .collect();
                    ids.sort_unstable();
                    assert_eq!(
                        ids,
                        [
                            "claude-session-segments",
                            "claude-weekly-segments",
                            "mark-claude-session",
                            "mark-claude-weekly",
                            "missing-claude-session",
                            "missing-claude-weekly",
                            "period-claude-session",
                            "period-claude-weekly",
                        ],
                        "{case}"
                    );
                    for layer in claude {
                        match &layer.source.content {
                            SceneContent::Text { template, .. }
                                if layer.source.id.starts_with("missing-") =>
                            {
                                assert_eq!(format_template(template, &context), "--");
                            }
                            SceneContent::Progress { value, .. } => {
                                assert_eq!(evaluate(&value.0, &context).unwrap(), 0.0);
                            }
                            _ => {}
                        }
                    }
                }
                for scale in [1.0, 1.25, 1.5, 2.0] {
                    let image = render_theme_surface_with_runtime_at_scale(
                        &theme,
                        0,
                        Some(&data),
                        runtime,
                        scale,
                    );
                    assert!(image.warnings.is_empty(), "{:?}", image.warnings);
                    if case == "failed" && !countdown {
                        save_preview(&image, dark, &format!("waiting-{palette}-{dark}-{scale}"));
                    }
                }
                FIXED_RENDER.set(None);
            }
        }
    }
}

fn save_preview(image: &RenderedTheme, dark: bool, name: &str) {
    if let Some(dir) = std::env::var_os("LIMITS_ICON_SNAPSHOTS") {
        let preview = image::RgbImage::from_fn(image.width, image.height, |x, y| {
            let p = image.pixels[(y * image.width + x) as usize];
            let bg = (255 - (p >> 24)) * if dark { 32 } else { 243 } / 255;
            image::Rgb([
                ((p >> 16 & 255) + bg) as u8,
                ((p >> 8 & 255) + bg) as u8,
                ((p & 255) + bg) as u8,
            ])
        });
        preview
            .save(PathBuf::from(dir).join(format!("icons-{name}.png")))
            .unwrap();
    }
}
