use crate::icon_rows::GROUPS;
use serde_json::{json, Value};

// Expand once to ordinary editable Studio layers. Inherit Classic's placement,
// mouse actions and tray roots without duplicating the tray definitions.
pub fn theme(variant: Option<&str>) -> Value {
    let spec: Value = serde_json::from_str(include_str!("limits-icons.template.json")).unwrap();
    let mut theme: Value = serde_json::from_str(include_str!("classic-usage-widget.json")).unwrap();
    theme["id"] = json!("limits-icons");
    theme["name"] = spec["name"].clone();
    let root = &mut theme["surfaces"][0];
    root["name"] = spec["description"].clone();
    root["width"] = json!("4 + max(1, cells.columns) * 150");
    let mut layers = Vec::new();
    if variant.is_none() {
        layers.push(spec["divider"].clone());
    }
    for (mode, condition) in [("dark", "system.dark"), ("light", "!system.dark")] {
        let palette = &variant.map_or(&spec, |key| &spec[key])[mode];
        if variant.is_some() {
            let mut divider = spec["divider"].clone();
            divider["id"] = json!(format!("divider-{mode}"));
            divider["render"] = json!(condition);
            divider["background"]["colour"]["color"] = palette["line"].clone();
            layers.push(divider);
        }
        let text = |template: &str, align: &str, color: &Value| {
            let mut content = spec["text"].clone();
            content["template"] = json!(template);
            content["align"] = json!(align);
            content["color"] = json!({"color": color});
            content
        };
        for (part, y, caption) in [
            ("empty", "7", "{i18n.no_readings}"),
            ("settings", "24", "{i18n.settings} →"),
        ] {
            layers.push(json!({
                "id": format!("{part}-{mode}"), "name": part,
                "render": format!("{condition} && !cells.columns"),
                "x": "9", "y": y, "width": "136", "height": "15",
                "mouse_events": {"click": "show_dashboard()"},
                "content": text(caption, "center", &palette["label"])
            }));
        }
        for &(provider, windows) in GROUPS {
            let service = provider.rsplit('.').next().unwrap();
            for &window in windows {
                let key = format!("{provider}.{window}");
                let slot = format!("cells.{key}");
                let kind = match window {
                    "model.fable" => "fable",
                    "five_hour" => "session",
                    other => other,
                };
                let row = format!("{service}-{kind}");
                let ink = if variant.is_some() {
                    palette
                } else {
                    &palette[if kind == "fable" { "fable" } else { service }]
                };
                let value = &ink["value"];
                // Segoe UI has no medium face, so Windows draws "medium" as regular.
                // Use the real semibold with softened edges, between the two.
                let reading = |template: &str, align: &str| {
                    let mut content = text(template, align, value);
                    content["font_family"] = json!("Segoe UI Semibold");
                    content["weight"] = json!("semibold");
                    content["contrast"] = json!("1.35");
                    content
                };
                let stale = match kind {
                    "fable" => "claude.stale || claude.model.fable.stale".to_string(),
                    _ if service == "external" => {
                        "antigravity.stale || antigravity.external.stale".into()
                    }
                    _ => format!("{provider}.stale"),
                };
                let render = format!("{condition} && {slot}.visible");
                // Only these rows are held for a new login without a reading.
                let can_wait = matches!(key.as_str(), "claude.session" | "claude.weekly");
                let known_reading = if can_wait {
                    format!("{render} && !{slot}.waiting")
                } else {
                    render.clone()
                };
                let layer = |part: &str, x: f64, width: u32| {
                    // The tilde flags old readings. Keep the service and gauge legible.
                    // Missing resets are quieter on dark taskbars only. Service
                    // colours have no contrast to spare on light ones.
                    let (dim, full) = match part {
                        "segments" => (82, 100),
                        "mark" if kind != "fable" && service != "external" => (82, 100),
                        "unknown" if mode == "dark" => (72, 75),
                        _ if mode == "dark" => (95, 100),
                        _ => (97, 100),
                    };
                    let id = match part {
                        "segments" | "value" => format!("{row}-{part}-{mode}"),
                        _ => format!("{part}-{row}-{mode}"),
                    };
                    json!({
                        "id": id, "name": format!("{row} {part} ({mode})"),
                        "render": render, "visibility": format!("if({stale}, {dim}, {full})"),
                        "x": format!("{slot}.x + {x}"), "y": format!("{slot}.y"),
                        "width": width.to_string(), "height": "13"
                    })
                };
                // Align the narrow F optically with the right edge of the logos.
                let mut icon = layer("mark", if kind == "fable" { 11.0 } else { 7.0 }, 13);
                if kind == "fable" {
                    icon["content"] = text("F", "center", &palette["label"]);
                } else if service == "external" {
                    icon["width"] = json!("17");
                    icon["content"] = text("Ext", "left", &palette["label"]);
                    icon["content"]["font_size"] = json!("10");
                } else {
                    // Keep the old OpenAI paths intact for saved Studio copies.
                    let asset = if service == "codex" {
                        "codex-filled"
                    } else {
                        service
                    };
                    let prefix = if variant == Some("mono") { "mono-" } else { "" };
                    icon["background"] = json!({"type": "image", "fit": "contain",
                        "path": format!("assets/{prefix}limits-icons-{asset}-{mode}.png")});
                }
                layers.push(icon);
                let label = match kind {
                    "credits" => "$".to_string(),
                    "fable" => "{i18n.weekly_window}".into(),
                    "session" if service == "cursor" => "{i18n.cursor_auto_window}".into(),
                    _ => format!("{{{provider}.{kind}.label}}"),
                };
                let mut period = if service == "external" {
                    layer("period", 26.0, 17)
                } else {
                    layer("period", 24.0, 19)
                };
                period["content"] = text(&label, "left", &palette["label"]);
                if service == "cursor" && kind == "session" {
                    period["content"]["font_size"] = json!("8");
                } else if service == "external" || service == "cursor" {
                    period["content"]["font_size"] = json!("10");
                } else if kind == "weekly" {
                    period["content"]["font_size"] =
                        json!(format!("if({provider}.weekly.label == '30d', 10, 12)"));
                }
                layers.push(period);
                let mut bar = layer("segments", 43.0, 29);
                bar["y"] = json!(format!("{slot}.y + 1"));
                bar["height"] = json!("11");
                bar["content"] = spec["segments"].clone();
                bar["content"]["value"] = json!(if can_wait {
                    format!("if({slot}.waiting, 0, {key}.display)")
                } else {
                    format!("{key}.display")
                });
                bar["content"]["fill"] = json!({"color": ink.get("fill").unwrap_or(value)});
                bar["content"]["track"] = json!({"color": palette["track"]});
                layers.push(bar);
                if kind == "credits" {
                    let mut balance = layer("value", 75.0, 75);
                    balance["content"] = reading(&format!("${{{key}.balance:0.00}}"), "left");
                    layers.push(balance);
                    continue;
                }
                // Anchor both numbers to the separator. Shorter times leave
                // the extra space between columns, outside the reading.
                if can_wait {
                    let mut missing = layer("missing", 75.0, 30);
                    missing["render"] = json!(format!("{render} && {slot}.waiting"));
                    missing["content"] = reading("--", "right");
                    layers.push(missing);
                }
                let mut badge = layer("value", 75.0, 30);
                badge["render"] = json!(known_reading);
                badge["content"] = reading(&format!("{{{key}.display:percent}}"), "right");
                layers.push(badge);
                let mut dot = layer("dot", 105.0, 8);
                dot["render"] = json!(format!("{known_reading} && !({stale})"));
                dot["content"] = reading("·", "center");
                layers.push(dot);
                let mut marker = layer("stale", 105.5, 8);
                marker["render"] = json!(format!("{render} && ({stale})"));
                marker["content"] = text("~", "center", value);
                // Leave breathing room beside 100% at fractional scales.
                marker["content"]["font_size"] = json!("10");
                layers.push(marker);
                let left = format!("{key}.reset.seconds");
                let known = format!("{render} && {key}.reset.unix > 0");
                let mut time = layer("time", 113.0, 34);
                time["render"] = json!(format!("{known} && {left} > 0 && {left} < 86400"));
                time["content"] = reading(&format!("{{{left}:duration_grid}}"), "left");
                layers.push(time);
                // Set the unit apart so its stem cannot read as another digit.
                // Right-align the number to keep that gap whatever its width. Two
                // pixels survive rounding in both column phases at 125%.
                let mut days = layer("days", 111.0, 18);
                days["width"] = json!(format!("if({left} >= 864000, 15, 18)"));
                days["render"] = json!(format!("{known} && {left} >= 86400"));
                days["content"] = reading(&format!("{{{left}:duration_grid_days}}"), "right");
                let mut unit = layer("unit", 131.0, 14);
                unit["x"] = json!(format!("{slot}.x + if({left} >= 864000, 128, 131)"));
                unit["render"] = days["render"].clone();
                unit["content"] = reading("{i18n.day_suffix}", "left");
                layers.push(days);
                layers.push(unit);
                // A known reset that has passed keeps its timestamp. A missing
                // one has none. Wider than the timer for translations of "now";
                // the only one that still cannot fit falls back to English.
                let mut elapsed = layer("now", 113.0, 41);
                elapsed["render"] = json!(format!("{known} && {left} <= 0"));
                let now = "{if(i18n.now == 'maintenant', 'now', i18n.now)}";
                elapsed["content"] = reading(now, "left");
                layers.push(elapsed);
                let mut unknown = layer("unknown", 113.0, 31);
                unknown["render"] = json!(format!("{known_reading} && {key}.reset.unix <= 0"));
                unknown["content"] = reading("--", "left");
                layers.push(unknown);
            }
        }
    }
    root["children"] = Value::Array(layers);
    theme
}
