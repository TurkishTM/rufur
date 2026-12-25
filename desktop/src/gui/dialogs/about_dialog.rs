use crate::gui::locale::is_rtl;
use crate::gui::locale::title_text;
use crate::gui::text;
use chrono::DateTime;
use egui::{Align2, Image};
use unic_langid::LanguageIdentifier;

/// One row of the About grid.
///
/// Each cell is given an exact width and the value cell takes whatever the
/// dialog has left, so the rows span the dialog instead of shrinking into a
/// corner. The label column is fixed and aligned to its outer edge.
///
/// egui lays a horizontal row out left to right, so in a right-to-left locale
/// the value has to be added first for the pair to read the way the rest of the
/// app does.
fn about_row(
    ui: &mut egui::Ui,
    rtl: bool,
    label_width: f32,
    value_width: f32,
    label: std::borrow::Cow<'_, str>,
    value: impl FnOnce(&mut egui::Ui),
) {
    let mut value = Some(value);
    let value_align = if rtl {
        egui::Align::Max
    } else {
        egui::Align::Min
    };
    ui.horizontal_top(|ui| {
        let mut draw_value = |ui: &mut egui::Ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(value_width, 0.0),
                egui::Layout::top_down(value_align),
                |ui| {
                    ui.set_min_width(value_width);
                    ui.set_max_width(value_width);
                    if let Some(value) = value.take() {
                        value(ui);
                    }
                },
            );
        };
        let draw_label = |ui: &mut egui::Ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(label_width, 0.0),
                egui::Layout::top_down(egui::Align::Max),
                |ui| {
                    ui.set_min_width(label_width);
                    ui.set_max_width(label_width);
                    ui.label(label.clone());
                },
            );
        };
        if rtl {
            draw_value(ui);
            draw_label(ui);
        } else {
            draw_label(ui);
            draw_value(ui);
        }
    });
}

const VERGEN_UNKNOWN: &str = "VERGEN_IDEMPOTENT_OUTPUT";

/// Renders the About Rufur dialog.
pub fn show_about_dialog(locale: &LanguageIdentifier, egui_ctx: &egui::Context) -> bool {
    let mut keep_open = true;

    // Follow the window instead of a fixed box: 60% of the window, clamped.
    let window_width = egui_ctx.content_rect().width();
    let width = (window_width * 0.6).clamp(420.0, 680.0);
    // A 150 px label column; the value column takes everything the dialog has
    // left, so the rows span it instead of shrinking into a corner.
    let label_column = 150.0;

    egui::Window::new(title_text(locale, "about-ruffle"))
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .default_width(width)
        .min_width(width)
        .max_width(width)
        .open(&mut keep_open)
        .show(egui_ctx, |ui| {
            let rtl = is_rtl(locale);
            let value_width =
                (ui.available_width() - label_column - ui.spacing().item_spacing.x).max(160.0);
            ui.vertical_centered(|ui| {
                let logo = if locale.language.as_str() == "ar" {
                    egui::include_image!("../../../assets/about_logo_ar.png")
                } else {
                    egui::include_image!("../../../assets/about_logo.png")
                };
                ui.add(Image::new(logo).max_width((width - 60.0).min(350.0)));

                about_row(
                    ui,
                    rtl,
                    label_column,
                    value_width,
                    text(locale, "about-ruffle-version"),
                    |ui| {
                        ui.label(env!("RUFUR_VERSION"));
                    },
                );

                about_row(
                    ui,
                    rtl,
                    label_column,
                    value_width,
                    text(locale, "about-ruffle-channel"),
                    |ui| {
                        ui.label(env!("CFG_RELEASE_CHANNEL"));
                    },
                );

                let build_time = env!("VERGEN_BUILD_TIMESTAMP");
                if build_time != VERGEN_UNKNOWN {
                    about_row(
                        ui,
                        rtl,
                        label_column,
                        value_width,
                        text(locale, "about-ruffle-build-time"),
                        |ui| {
                            ui.label(
                                DateTime::parse_from_rfc3339(build_time)
                                    .map(|t| t.format("%c").to_string())
                                    .unwrap_or_else(|_| build_time.to_string()),
                            );
                        },
                    );
                }

                let sha = env!("VERGEN_GIT_SHA");
                if sha != VERGEN_UNKNOWN {
                    about_row(
                        ui,
                        rtl,
                        label_column,
                        value_width,
                        text(locale, "about-ruffle-commit-ref"),
                        |ui| {
                            // The full hash is 40 characters and made the dialog wider
                            // than an 800x600 window. Show a short hash, keep the full
                            // one on the link and in the hover text.
                            let short =
                                &sha[..sha.char_indices().nth(7).map_or(sha.len(), |(i, _)| i)];
                            ui.hyperlink_to(
                                short,
                                format!("https://github.com/TurkishTM/rufur/commit/{sha}"),
                            )
                            .on_hover_text(sha);
                        },
                    );
                }

                let commit_time = env!("VERGEN_GIT_COMMIT_TIMESTAMP");
                if sha != VERGEN_UNKNOWN {
                    about_row(
                        ui,
                        rtl,
                        label_column,
                        value_width,
                        text(locale, "about-ruffle-commit-time"),
                        |ui| {
                            ui.label(
                                DateTime::parse_from_rfc3339(commit_time)
                                    .map(|t| t.format("%c").to_string())
                                    .unwrap_or_else(|_| commit_time.to_string()),
                            );
                        },
                    );
                }

                about_row(
                    ui,
                    rtl,
                    label_column,
                    value_width,
                    text(locale, "about-ruffle-build-features"),
                    |ui| {
                        // Let the row wrap and grow. It used to sit in a short scroll
                        // block, which bounded the label's width and truncated the
                        // list with an ellipsis.
                        ui.add(
                            egui::Label::new(env!("VERGEN_CARGO_FEATURES").replace(',', ", "))
                                .wrap(),
                        );
                    },
                );

                ui.hyperlink_to(
                    text(locale, "about-ruffle-visit-github"),
                    "https://github.com/TurkishTM/rufur/",
                );
            })
        });

    keep_open
}
