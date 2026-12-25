use crate::gui::locale::is_rtl;
use crate::gui::locale::title_text;
use crate::gui::text;
use chrono::DateTime;
use egui::{Align2, Grid, Image};
use unic_langid::LanguageIdentifier;

/// One row of the About grid.
///
/// egui lays a grid out left to right, so in a right-to-left locale the value
/// has to be added first for the pair to read the way the rest of the app does.
fn about_row(
    ui: &mut egui::Ui,
    rtl: bool,
    label: std::borrow::Cow<'_, str>,
    value: impl FnOnce(&mut egui::Ui),
) {
    if rtl {
        value(ui);
        ui.label(label);
    } else {
        ui.label(label);
        value(ui);
    }
    ui.end_row();
}

const VERGEN_UNKNOWN: &str = "VERGEN_IDEMPOTENT_OUTPUT";

/// Renders the About Rufur dialog.
pub fn show_about_dialog(locale: &LanguageIdentifier, egui_ctx: &egui::Context) -> bool {
    let mut keep_open = true;

    egui::Window::new(title_text(locale, "about-ruffle"))
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .max_width(400.0)
        .open(&mut keep_open)
        .show(egui_ctx, |ui| {
            let rtl = is_rtl(locale);
            ui.vertical_centered(|ui| {
                let logo = if locale.language.as_str() == "ar" {
                    egui::include_image!("../../../assets/about_logo_ar.png")
                } else {
                    egui::include_image!("../../../assets/about_logo.png")
                };
                ui.add(Image::new(logo).max_width(350.0));
                Grid::new("about_ruffle_version_info")
                    .striped(true)
                    .show(ui, |ui| {
                        about_row(ui, rtl, text(locale, "about-ruffle-version"), |ui| {
                            ui.label(env!("RUFUR_VERSION"));
                        });

                        about_row(ui, rtl, text(locale, "about-ruffle-channel"), |ui| {
                            ui.label(env!("CFG_RELEASE_CHANNEL"));
                        });

                        let build_time = env!("VERGEN_BUILD_TIMESTAMP");
                        if build_time != VERGEN_UNKNOWN {
                            about_row(ui, rtl, text(locale, "about-ruffle-build-time"), |ui| {
                                ui.label(
                                    DateTime::parse_from_rfc3339(build_time)
                                        .map(|t| t.format("%c").to_string())
                                        .unwrap_or_else(|_| build_time.to_string()),
                                );
                            });
                        }

                        let sha = env!("VERGEN_GIT_SHA");
                        if sha != VERGEN_UNKNOWN {
                            about_row(ui, rtl, text(locale, "about-ruffle-commit-ref"), |ui| {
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
                            });
                        }

                        let commit_time = env!("VERGEN_GIT_COMMIT_TIMESTAMP");
                        if sha != VERGEN_UNKNOWN {
                            about_row(ui, rtl, text(locale, "about-ruffle-commit-time"), |ui| {
                                ui.label(
                                    DateTime::parse_from_rfc3339(commit_time)
                                        .map(|t| t.format("%c").to_string())
                                        .unwrap_or_else(|_| commit_time.to_string()),
                                );
                            });
                        }

                        about_row(ui, rtl, text(locale, "about-ruffle-build-features"), |ui| {
                            // The feature list is long and ragged. Keep it in a
                            // short scrollable block so the dialog stays compact
                            // instead of growing a wall of wrapped text.
                            egui::ScrollArea::vertical()
                                .max_height(64.0)
                                .auto_shrink([false, true])
                                .show(ui, |ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(env!("VERGEN_CARGO_FEATURES").replace(',', ", "));
                                    });
                                });
                        });
                    });

                ui.horizontal(|ui| {
                    ui.hyperlink_to(
                        text(locale, "about-ruffle-visit-github"),
                        "https://github.com/TurkishTM/rufur/",
                    );
                    ui.shrink_width_to_current();
                });
            })
        });

    keep_open
}
