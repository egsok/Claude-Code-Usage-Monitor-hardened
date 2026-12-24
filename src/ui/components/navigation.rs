use eframe::egui;
use lucide_icons::Icon as LucideIcon;

use crate::ui::components::icon::paint_centered_icon;
use crate::ui::theme::{
    accent, accent_soft, logo_track, menu_hover, menu_text, muted, section_border,
    selected_menu_fill, GITHUB_MARK_GLYPH, WORDMARK_GLYPH,
};
use crate::ui::tokens::{CONTROL_HEIGHT, DEFAULT_MENU_WIDTH};

pub(crate) const ITEM_HEIGHT: f32 = 36.0;

pub(crate) const FOOTER_HEIGHT: f32 = 46.0;
/// Left edge of the wordmark and version, right of the three bars.
pub(crate) const FOOTER_TEXT_LEFT: f32 = 37.0;
/// The version button pads its text by this much; undo it to align the text.
pub(crate) const VERSION_PADDING: f32 = 5.0;
pub(crate) const GITHUB_LINK_SIZE: f32 = 24.0;
const GITHUB_MARK_SIZE: f32 = 18.0;

/// Product mark, wordmark and version, with a small repository link beside them.
pub(crate) fn brand_footer(ui: &mut egui::Ui, url: &str, version: impl FnOnce(&mut egui::Ui)) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), FOOTER_HEIGHT),
        egui::Sense::hover(),
    );
    // Optical centre of the wordmark and version taken together.
    let middle = rect.center().y - 2.5;
    paint_product_mark(ui.painter(), egui::pos2(rect.left(), middle - 13.5));
    let text_left = rect.left() + FOOTER_TEXT_LEFT;
    ui.painter().text(
        egui::pos2(text_left, rect.top() + 18.0),
        egui::Align2::LEFT_BOTTOM,
        WORDMARK_GLYPH,
        egui::FontId::new(16.0, egui::FontFamily::Name("lucide".into())),
        menu_text(),
    );
    let github = egui::Rect::from_center_size(
        egui::pos2(rect.right() - GITHUB_LINK_SIZE / 2.0, middle),
        egui::Vec2::splat(GITHUB_LINK_SIZE),
    );
    let version_rect = egui::Rect::from_min_max(
        egui::pos2(text_left - VERSION_PADDING, rect.bottom() - CONTROL_HEIGHT),
        egui::pos2(github.left(), rect.bottom()),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(version_rect), version);
    ui.scope_builder(egui::UiBuilder::new().max_rect(github), |ui| {
        github_link(ui, url)
    });
}

const CHANNEL_NAME: &str = "Нейросеть\nне виновата";
/// An invite of its own, so joins from the app can be told apart.
const CHANNEL_URL: &str = "https://t.me/+nMWoYp3PfsVjZDM6";

/// Whose app this is: a bordered link to the author's channel.
pub(crate) fn channel_link(ui: &mut egui::Ui, tooltip: &str) {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 48.0), egui::Sense::click());
    let hovered = response.hovered() || response.has_focus();
    ui.painter().rect(
        rect,
        4.0,
        if hovered {
            menu_hover()
        } else {
            egui::Color32::TRANSPARENT
        },
        egui::Stroke::new(
            1.0,
            if hovered {
                accent_soft()
            } else {
                section_border()
            },
        ),
        egui::StrokeKind::Inside,
    );
    paint_centered_icon(
        ui,
        egui::Rect::from_center_size(
            egui::pos2(rect.left() + 19.0, rect.center().y),
            egui::Vec2::splat(16.0),
        ),
        LucideIcon::Send,
        16.0,
        accent_soft(),
    );
    ui.painter().text(
        egui::pos2(rect.left() + FOOTER_TEXT_LEFT, rect.center().y),
        egui::Align2::LEFT_CENTER,
        CHANNEL_NAME,
        egui::FontId::proportional(14.0),
        menu_text(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Link,
            ui.is_enabled(),
            CHANNEL_NAME.replace('\n', " "),
        )
    });
    let response = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tooltip);
    if response.clicked() && !crate::native_interop::open_web_url(None, CHANNEL_URL) {
        crate::diagnose::log("unable to open the Telegram channel link");
    }
}

/// The app icon's three bars without its light plate, for the dark window.
fn paint_product_mark(painter: &egui::Painter, origin: egui::Pos2) {
    const WIDTH: f32 = 28.0;
    const HEIGHT: f32 = 7.0;
    const STEP: f32 = 10.0;
    for (row, (fill, color)) in [(22.0, menu_text()), (11.0, accent()), (17.0, menu_text())]
        .into_iter()
        .enumerate()
    {
        let min = origin + egui::vec2(0.0, row as f32 * STEP);
        painter.rect_filled(
            egui::Rect::from_min_size(min, egui::vec2(WIDTH, HEIGHT)),
            2.0,
            logo_track(),
        );
        painter.rect_filled(
            egui::Rect::from_min_size(min, egui::vec2(fill, HEIGHT)),
            egui::CornerRadius {
                nw: 2,
                sw: 2,
                ne: 0,
                se: 0,
            },
            color,
        );
    }
}

const ITEM_TEXT_LEFT: f32 = 18.0;
const ITEM_TEXT_RIGHT: f32 = 8.0;
const ITEM_FONT_SIZE: f32 = 16.0;

/// Sidebar width that fits every title in the current language.
pub(crate) fn menu_width<const N: usize>(ui: &egui::Ui, titles: [&str; N]) -> f32 {
    let widest = titles
        .into_iter()
        .map(|title| {
            ui.painter()
                .layout_no_wrap(
                    title.to_owned(),
                    egui::FontId::proportional(ITEM_FONT_SIZE),
                    menu_text(),
                )
                .size()
                .x
        })
        .fold(0.0, f32::max);
    // The sidebar frame adds 8 points on each side.
    (widest + ITEM_TEXT_LEFT + ITEM_TEXT_RIGHT + 16.0)
        .ceil()
        .max(DEFAULT_MENU_WIDTH)
}

pub(crate) fn navigation_item(ui: &mut egui::Ui, selected: bool, title: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), ITEM_HEIGHT),
        egui::Sense::click(),
    );
    let fill = if selected {
        selected_menu_fill()
    } else if response.hovered() {
        menu_hover()
    } else {
        egui::Color32::TRANSPARENT
    };
    if fill != egui::Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, 4.0, fill);
    }
    if selected {
        let marker_clip =
            egui::Rect::from_min_max(rect.min, egui::pos2(rect.left() + 6.0, rect.bottom()));
        ui.painter()
            .with_clip_rect(marker_clip)
            .rect_filled(rect, 4.0, accent());
    }
    ui.painter().text(
        egui::pos2(rect.left() + ITEM_TEXT_LEFT, rect.center().y),
        egui::Align2::LEFT_CENTER,
        title,
        egui::FontId::proportional(ITEM_FONT_SIZE),
        menu_text(),
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn github_link(ui: &mut egui::Ui, url: &str) -> egui::Response {
    github_link_with(ui, url, |url| {
        crate::native_interop::open_web_url(None, url)
    })
}

fn github_link_with(
    ui: &mut egui::Ui,
    url: &str,
    open: impl FnOnce(&str) -> bool,
) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(egui::Vec2::splat(GITHUB_LINK_SIZE), egui::Sense::click());
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        GITHUB_MARK_GLYPH,
        egui::FontId::new(GITHUB_MARK_SIZE, egui::FontFamily::Name("lucide".into())),
        if response.hovered() {
            menu_text()
        } else {
            muted()
        },
    );
    let response = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(url);
    if response.clicked() && !open(url) {
        crate::diagnose::log("unable to open dashboard GitHub link");
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn github_click_calls_the_browser_opener_directly() {
        let context = egui::Context::default();
        crate::ui::theme::configure_style(&context, crate::localization::LanguageId::English);
        let url = "https://github.com/CodeZeno/Claude-Code-Usage-Monitor";
        let mut center = egui::Pos2::ZERO;
        let mut opened = Vec::new();
        for pressed in [None, Some(true), Some(false)] {
            let mut input = egui::RawInput::default();
            if let Some(pressed) = pressed {
                input.events = vec![
                    egui::Event::PointerMoved(center),
                    egui::Event::PointerButton {
                        pos: center,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ];
            }
            let mut output = context.run_ui(input, |ui| {
                center = github_link_with(ui, url, |url| {
                    opened.push(url.to_string());
                    true
                })
                .rect
                .center();
            });
            // This route must not depend on egui's optional OpenUrl backend.
            assert!(output.platform_output.commands.is_empty());
            output.textures_delta.clear();
        }
        assert_eq!(opened, [url]);
    }

    #[test]
    fn sidebar_widens_for_long_titles_only() {
        let context = egui::Context::default();
        crate::ui::theme::configure_style(
            &context,
            crate::localization::LanguageId::from_code("ru").unwrap(),
        );
        let mut widths = [0.0; 2];
        let mut output = context.run_ui(egui::RawInput::default(), |ui| {
            widths = ["Settings", "Контекстные меню"].map(|title| menu_width(ui, [title]));
        });
        output.textures_delta.clear();
        assert_eq!(widths[0], DEFAULT_MENU_WIDTH);
        assert!(widths[1] > DEFAULT_MENU_WIDTH);
    }

    /// Check that the footer's size resolves to a real glyph as well.
    #[test]
    fn github_mark_glyph_rasterizes_from_the_lucide_family() {
        let context = egui::Context::default();
        crate::ui::theme::configure_style(&context, crate::localization::LanguageId::English);
        let font = egui::FontId::new(GITHUB_MARK_SIZE, egui::FontFamily::Name("lucide".into()));

        let mut glyph = None;
        let mut output = context.run_ui(egui::RawInput::default(), |ui| {
            let galley = ui.ctx().fonts_mut(|fonts| {
                fonts.layout_no_wrap(GITHUB_MARK_GLYPH.to_string(), font.clone(), menu_text())
            });
            glyph = galley.rows[0].glyphs.first().copied();
        });
        output.textures_delta.clear();

        let glyph = glyph.expect("the lucide family produced no glyph for the GitHub mark");
        assert!(glyph.advance_width > 0.0, "the mark has no advance width");
        assert!(!glyph.uv_rect.is_nothing(), "the mark rasterized blank");
    }
}
