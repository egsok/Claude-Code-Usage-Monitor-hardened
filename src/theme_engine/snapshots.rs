//! Offscreen regression for the three-provider taskbar. Only synthetic data.
use super::*;
use crate::models::{UsageData, UsageLimit, UsageSection};
use std::time::UNIX_EPOCH;

mod limits_icons;

fn compact_readings() -> (std::time::SystemTime, AppUsageData) {
    let now = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
    let window = |percentage, minutes: u64| UsageSection {
        available: true,
        percentage,
        resets_at: Some(now + Duration::from_secs(minutes * 60 + 30)),
    };
    let usage = AppUsageData::from_iter([
        (
            ProviderId::Claude,
            UsageData {
                session: window(73.0, 247),
                weekly: window(55.0, 598),
                limits: vec![UsageLimit {
                    key: "weekly_scoped_fable".into(),
                    kind: "weekly_scoped".into(),
                    model: Some("Fable".into()),
                    usage: window(100.0, 599),
                    stale: true,
                    ..Default::default()
                }],
                ..Default::default()
            },
        ),
        (
            ProviderId::Codex,
            UsageData {
                weekly: window(21.0, 610),
                ..Default::default()
            },
        ),
        (
            ProviderId::Antigravity,
            UsageData {
                session: window(12.0, 45),
                weekly: window(82.0, 6840),
                ..Default::default()
            },
        ),
    ]);
    (now, usage)
}

#[test]
fn duo_themes_keep_weekly_codex_below_gemini_until_it_needs_two_rows() {
    let (now, base) = compact_readings();
    let library = tempfile::tempdir().unwrap();
    let themes = library.path();
    ensure_bundled_editable_themes(themes, &themes.join("assets")).unwrap();
    for id in [
        "hardened-duo",
        "nnv-cream-native-hues",
        "nnv-muted-two-inks",
        "nnv-cream-mono",
    ] {
        let theme = load_theme(&themes.join(format!("{id}.json"))).unwrap();
        assert_eq!(theme.id, id);
        assert!(!theme.is_builtin());
        for (case, stacked) in [
            ("three", true),
            ("pair", true),
            ("no-fable", true),
            ("5h", false),
            ("credits", false),
            ("no-week", false),
            ("no-gemini", false),
            ("external", false),
        ] {
            let mut usage = base.clone();
            let mut codex = usage.get(ProviderId::Codex).unwrap().clone();
            let mut runtime = ThemeRuntime::new(case != "pair", true, case != "no-gemini");
            match case {
                "5h" => codex.session.available = true,
                "credits" => {
                    codex.credits = Some(crate::models::CreditsSection {
                        percentage: 25.0,
                        remaining: 24.1,
                        total: 40.83,
                    })
                }
                "no-week" => codex.weekly = UsageSection::default(),
                "no-fable" => {
                    let mut claude = usage.get(ProviderId::Claude).unwrap().clone();
                    claude.limits.clear();
                    usage.insert(ProviderId::Claude, claude);
                }
                "external" => runtime = runtime.with_antigravity_pools(false, true, 1.0),
                _ => {}
            }
            usage.insert(ProviderId::Codex, codex);
            for dark in [true, false] {
                FIXED_RENDER.set(Some((now, dark)));
                let rendered = render_theme_surface_with_runtime(&theme, 0, Some(&usage), runtime);
                if id.starts_with("nnv-") {
                    // Leave the taskbar visible between rows and around the widget.
                    for &y in if stacked {
                        &[0, 15, 30, 45][..]
                    } else {
                        &[0, 45][..]
                    } {
                        let start = y * rendered.width as usize;
                        assert!(
                            rendered.pixels[start + 4..start + rendered.width as usize]
                                .iter()
                                .all(|p| p >> 24 == 0),
                            "{id} {case} row {y}"
                        );
                    }
                }
                let canvas = Canvas {
                    width: rendered.width,
                    height: rendered.height,
                    ..Default::default()
                };
                let root = &theme.surfaces[0];
                let (layers, warnings) =
                    resolve_objects_for(root, &canvas, &root.children, Some(&usage), runtime);
                assert!(
                    rendered.warnings.is_empty() && warnings.is_empty(),
                    "{id} {case} {:?} {warnings:?}",
                    rendered.warnings
                );
                let find = |prefix: &str| layers.iter().find(|o| o.source.id.starts_with(prefix));
                assert_eq!(
                    find("duo-codex-weekly-value").is_some(),
                    stacked,
                    "{id} {case}"
                );
                assert_eq!(
                    find("codex-weekly-value").is_some(),
                    !stacked,
                    "{id} {case}"
                );
                assert_eq!(find("codex-session-value").is_some(), case == "5h");
                assert_eq!(find("codex-credits-value").is_some(), case == "credits");
                if stacked {
                    assert!(rendered.width <= 310);
                    let g5 = find("duo-antigravity-session-value").unwrap();
                    let g7 = find("duo-antigravity-weekly-value").unwrap();
                    let c7 = find("duo-codex-weekly-value").unwrap();
                    assert!(
                        g5.x == g7.x
                            && g7.x == c7.x
                            && g5.y + g5.height <= g7.y
                            && g7.y + g7.height <= c7.y
                    );
                    assert!(c7.x + c7.width <= rendered.width as f64 && c7.y + c7.height <= 46.0);
                    if case != "pair" {
                        assert_eq!(find("claude-session-value").unwrap().y, g5.y);
                        assert_eq!(find("claude-weekly-value").unwrap().y, g7.y);
                        assert!(find("claude-weekly-value").unwrap().x < g7.x);
                        if case == "three" {
                            assert_eq!(find("claude-fable-value").unwrap().y, c7.y);
                        }
                    }
                }
                if stacked {
                    // At 150% the native font rounds "Gem 7d" past 41 DIP.
                    assert!(find("duo-antigravity-weekly-label").unwrap().width >= 48.0);
                }
                FIXED_RENDER.set(None);
            }
        }
    }
}

#[test]
fn compact_png_matches_bars_and_countdowns_in_both_appearances() {
    let (now, usage) = compact_readings();
    let runtime = ThemeRuntime::new(true, true, true);
    let theme = load_theme(Path::new("tests/fixtures/hardened-2.23.6-compact.json")).unwrap();
    for (dark, name) in [(true, "dark"), (false, "light")] {
        FIXED_RENDER.set(Some((now, dark)));
        let rendered = render_theme_surface_with_runtime(&theme, 0, Some(&usage), runtime);
        let canvas = Canvas {
            width: rendered.width,
            height: rendered.height,
            ..Default::default()
        };
        let root = &theme.surfaces[0];
        let (layers, warnings) =
            resolve_objects_for(root, &canvas, &root.children, Some(&usage), runtime);
        let context = DataContext::from_usage_with_runtime(Some(&usage), &canvas, runtime);
        FIXED_RENDER.set(None);
        assert!(rendered.warnings.is_empty() && warnings.is_empty());
        assert_eq!((rendered.width, rendered.height), (369, 46));
        let image = image::RgbImage::from_fn(rendered.width, rendered.height, |x, y| {
            let p = rendered.pixels[(y * rendered.width + x) as usize];
            let bg = (255 - (p >> 24)) * if dark { 32 } else { 245 } / 255;
            image::Rgb([
                ((p >> 16 & 255) + bg) as u8,
                ((p >> 8 & 255) + bg) as u8,
                ((p & 255) + bg) as u8,
            ])
        });
        let path = format!("tests/fixtures/compact-{name}.png");
        let reference = image::open(path).unwrap().to_rgb8();
        assert_eq!(image.dimensions(), reference.dimensions());
        // GDI rasterization varies with the installed font. Check text as
        // strings and the remaining geometry and colours pixel for pixel.
        let mut text = Vec::new();
        let mut mask = vec![false; rendered.pixels.len()];
        for layer in layers {
            if let SceneContent::Text { template, .. } = &layer.source.content {
                text.push(format_template(template, &context));
                for y in layer.y as u32..(layer.y + layer.height) as u32 {
                    for x in layer.x as u32..(layer.x + layer.width) as u32 {
                        mask[(y * rendered.width + x) as usize] = true;
                    }
                }
            }
        }
        for expected in [
            "73% · 4:07",
            "100% · 9:59~",
            "21% · 10h",
            "12% · 45m",
            "82% · 4.7d",
        ] {
            assert!(text.iter().any(|s| s == expected), "{text:?}");
        }
        for (i, (actual, expected)) in image.pixels().zip(reference.pixels()).enumerate() {
            if !mask[i] {
                assert_eq!(actual, expected, "{name} pixel {i}");
            }
        }
    }
}
