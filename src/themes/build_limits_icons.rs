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
    root["width"] = json!("4 + max(1, grid.columns) * 150");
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
                "render": format!("{condition} && !grid.columns"),
                "x": "9", "y": y, "width": "136", "height": "15",
                "mouse_events": {"click": "show_dashboard()"},
                "content": text(caption, "center", &palette["label"])
            }));
        }
        for &(provider, windows) in GROUPS {
            let service = provider.rsplit('.').next().unwrap();
            for &window in windows {
                let key = format!("{provider}.{window}");
                let slot = format!("grid.{key}");
                let kind = match window {
                    "model.fable" => "fable",
                    "five_hour" => "session",
                    other => other,
                };
                let row = format!("{service}-{kind}");
                let fill = palette
                    .get("fill")
                    .unwrap_or_else(|| &palette[if kind == "fable" { "fable" } else { service }]);
                let value = &palette["value"];
                let timer = palette.get("timer").unwrap_or(value);
                let reading = |template: &str, align: &str| {
                    let mut content = text(template, align, value);
                    content["font_size"] = json!("13");
                    content["weight"] = json!("semibold");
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
                let layer = |part: &str, x: f64, width: u32| {
                    // The tilde flags old readings. Keep the service and gauge legible.
                    let dim = match part {
                        "segments" => 82,
                        "mark" if kind != "fable" && service != "external" => 82,
                        _ if mode == "dark" => 95,
                        _ => 97,
                    };
                    let id = match part {
                        "segments" | "value" => format!("{row}-{part}-{mode}"),
                        _ => format!("{part}-{row}-{mode}"),
                    };
                    json!({
                        "id": id, "name": format!("{row} {part} ({mode})"),
                        "render": render, "visibility": format!("if({stale}, {dim}, 100)"),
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
                let mut bar = layer("segments", 43.0, 27);
                bar["y"] = json!(format!("{slot}.y + 1"));
                bar["height"] = json!("11");
                bar["content"] = spec["segments"].clone();
                bar["content"]["value"] = json!(format!("{key}.display"));
                bar["content"]["fill"] = json!({"color": fill});
                bar["content"]["track"] = json!({"color": palette["track"]});
                layers.push(bar);
                if kind == "credits" {
                    let mut balance = layer("value", 75.0, 75);
                    balance["content"] = reading(&format!("${{{key}.balance:0.00}}"), "left");
                    layers.push(balance);
                    continue;
                }
                let mut badge = layer("value", 72.0, 33);
                badge["content"] = reading(&format!("{{{key}.display:percent}}"), "right");
                badge["content"]["font_size"] = json!(format!("if({key}.display >= 99.5, 12, 13)"));
                layers.push(badge);
                let mut marker = layer("stale", 105.5, 8);
                marker["render"] = json!(format!("{render} && ({stale})"));
                marker["content"] = text("~", "center", timer);
                marker["content"]["font_size"] = json!("10");
                layers.push(marker);
                // A missing reset has no timestamp. A known reset that just
                // elapsed has a timestamp and zero seconds remaining.
                for (part, comparison, format) in [
                    ("time", "<", "duration_grid"),
                    ("days", ">=", "duration_grid_days"),
                ] {
                    let mut time = layer(part, 111.0, 36);
                    // Reserve extra separation only for a stale reading's tilde.
                    time["x"] = json!(format!("{slot}.x + if({stale}, 114, 111)"));
                    time["render"] = json!(format!(
                        "{render} && {key}.reset.unix > 0 && {key}.reset.seconds {comparison} 86400"
                    ));
                    time["content"] =
                        text(&format!("{{{key}.reset.seconds:{format}}}"), "left", timer);
                    if part == "time" {
                        time["content"]["font_size"] = json!("13");
                    }
                    layers.push(time);
                }
            }
        }
    }
    root["children"] = Value::Array(layers);
    theme
}
