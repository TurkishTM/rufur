use crate::backends::DeviceFontRenderer;
use crate::cli::{GameModePreference, OpenUrlMode};
use crate::gui::locale::{is_rtl, title_text};
use crate::gui::{ThemePreference, available_languages, optional_text, text};
use crate::log::FilenamePattern;
use crate::preferences::{GlobalPreferences, storage::StorageBackend};
use cpal::traits::{DeviceTrait, HostTrait};
use egui::{Align2, Button, Checkbox, ComboBox, DragValue, Ui, Widget, Window};
use ruffle_render_wgpu::backend::create_wgpu_instance;
use ruffle_render_wgpu::clap::{GraphicsBackend, PowerPreference};
use std::borrow::Cow;
use std::sync::Arc;
use unic_langid::LanguageIdentifier;

pub struct PreferencesDialog {
    available_backends: wgpu::Backends,
    preferences: GlobalPreferences,

    graphics_backend: GraphicsBackend,
    graphics_backend_readonly: bool,
    graphics_backend_changed: bool,

    power_preference: PowerPreference,
    power_preference_readonly: bool,
    power_preference_changed: bool,

    gamemode_preference: GameModePreference,
    gamemode_preference_readonly: bool,
    gamemode_preference_changed: bool,

    language: LanguageIdentifier,
    language_changed: bool,

    output_device: Option<String>,
    available_output_devices: Vec<String>,
    output_device_changed: bool,

    enable_openh264: bool,
    enable_openh264_changed: bool,
    openh264_license_visible: bool,

    recent_limit: usize,
    recent_limit_changed: bool,

    log_filename_pattern: FilenamePattern,
    log_filename_pattern_changed: bool,

    storage_backend: StorageBackend,
    storage_backend_readonly: bool,
    storage_backend_changed: bool,

    theme_preference: ThemePreference,
    theme_preference_changed: bool,

    open_url_mode: OpenUrlMode,
    open_url_mode_readonly: bool,
    open_url_mode_changed: bool,

    ime_enabled: Option<bool>,
    ime_enabled_changed: bool,

    device_font_renderer: Option<DeviceFontRenderer>,
    device_font_renderer_changed: bool,
}

/// Column widths and direction shared by every settings row.
#[derive(Clone, Copy)]
struct RowLayout {
    rtl: bool,
    label_width: f32,
    value_width: f32,
}

/// One settings row: a label cell and a control cell, each given an exact width
/// so the rows span the dialog instead of shrinking into a corner.
///
/// egui lays a horizontal row out left to right, so in a right-to-left locale
/// the control has to be added first for the pair to read right to left.
fn preference_row(
    ui: &mut Ui,
    layout: RowLayout,
    label: impl FnOnce(&mut Ui),
    control: impl FnOnce(&mut Ui),
) {
    let mut label = Some(label);
    let mut control = Some(control);
    // Controls start immediately next to the label column, so the Arabic
    // dialog mirrors the English one: labels in a column at one edge, controls
    // straight after them, and whatever is left over beyond.
    let control_align = if layout.rtl {
        egui::Align::Max
    } else {
        egui::Align::Min
    };
    ui.horizontal_top(|ui| {
        let mut draw_label = |ui: &mut Ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(layout.label_width, 0.0),
                egui::Layout::top_down(egui::Align::Max),
                |ui| {
                    ui.set_min_width(layout.label_width);
                    ui.set_max_width(layout.label_width);
                    if let Some(label) = label.take() {
                        label(ui);
                    }
                },
            );
        };
        let mut draw_control = |ui: &mut Ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(layout.value_width, 0.0),
                egui::Layout::top_down(control_align),
                |ui| {
                    ui.set_min_width(layout.value_width);
                    ui.set_max_width(layout.value_width);
                    if let Some(control) = control.take() {
                        control(ui);
                    }
                },
            );
        };
        if layout.rtl {
            draw_control(ui);
            draw_label(ui);
        } else {
            draw_label(ui);
            draw_control(ui);
        }
    });
}

impl PreferencesDialog {
    pub fn new(preferences: GlobalPreferences, window: Option<Arc<winit::window::Window>>) -> Self {
        let available_backends = find_available_graphics_backends(window);

        let audio_host = cpal::default_host();
        let mut available_output_devices = Vec::new();
        if let Ok(devices) = audio_host.output_devices() {
            for device in devices {
                if let Ok(name) = device.name() {
                    available_output_devices.push(name);
                }
            }
        }

        Self {
            available_backends,
            graphics_backend: preferences.graphics_backends(),
            graphics_backend_readonly: preferences.cli.graphics.is_some(),
            graphics_backend_changed: false,

            power_preference: preferences.graphics_power_preference(),
            power_preference_readonly: preferences.cli.power.is_some(),
            power_preference_changed: false,

            gamemode_preference: preferences.gamemode_preference(),
            gamemode_preference_readonly: preferences.cli.gamemode.is_some(),
            gamemode_preference_changed: false,

            language: preferences.language(),
            language_changed: false,

            output_device: preferences.output_device_name(),
            available_output_devices,
            output_device_changed: false,

            enable_openh264: preferences.openh264_enabled(),
            enable_openh264_changed: false,
            openh264_license_visible: false,

            recent_limit: preferences.recent_limit(),
            recent_limit_changed: false,

            log_filename_pattern: preferences.log_filename_pattern(),
            log_filename_pattern_changed: false,

            storage_backend: preferences.storage_backend(),
            storage_backend_readonly: preferences.cli.storage.is_some(),
            storage_backend_changed: false,

            theme_preference: preferences.theme_preference(),
            theme_preference_changed: false,

            open_url_mode: preferences.open_url_mode(),
            open_url_mode_readonly: preferences.cli.open_url_mode.is_some(),
            open_url_mode_changed: false,

            ime_enabled: preferences.ime_enabled(),
            ime_enabled_changed: false,

            device_font_renderer: preferences.device_font_renderer(),
            device_font_renderer_changed: false,

            preferences,
        }
    }

    pub fn show(&mut self, locale: &LanguageIdentifier, egui_ctx: &egui::Context) -> bool {
        let mut keep_open = true;
        let mut should_close = false;
        let locked_text = text(locale, "preference-locked-by-cli");
        // Follow the window instead of a fixed box: 60% of the window, clamped.
        let window_width = egui_ctx.content_rect().width();
        let width = (window_width * 0.6).clamp(420.0, 680.0);

        Window::new(title_text(locale, "preferences-dialog"))
            .open(&mut keep_open)
            .anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .collapsible(false)
            .resizable(false)
            .default_width(width)
            .min_width(width)
            .max_width(width)
            .show(egui_ctx, |ui| {
                let layout = RowLayout {
                    rtl: is_rtl(locale),
                    label_width: 190.0,
                    value_width: (ui.available_width() - 190.0 - ui.spacing().item_spacing.x)
                        .max(160.0),
                };
                ui.vertical_centered_justified(|ui| {
                    self.show_graphics_preferences(locale, &locked_text, ui, layout);

                    if cfg!(target_os = "linux") {
                        self.show_gamemode_preferences(locale, &locked_text, ui, layout);
                    }

                    self.show_open_url_mode_preferences(locale, &locked_text, ui, layout);

                    self.show_ime_preferences(locale, ui, layout);

                    if cfg!(target_os = "linux") {
                        self.show_font_renderer_preferences(locale, ui, layout);
                    }

                    self.show_language_preferences(locale, ui, layout);

                    self.show_theme_preferences(locale, ui, layout);

                    self.show_audio_preferences(locale, ui, layout);

                    self.show_video_preferences(egui_ctx, locale, ui, layout);

                    self.show_log_preferences(locale, ui, layout);

                    self.show_storage_preferences(locale, &locked_text, ui, layout);

                    self.show_misc_preferences(locale, ui, layout);

                    if self.restart_required() {
                        ui.colored_label(
                            ui.style().visuals.error_fg_color,
                            "A restart is required to apply the selected changes",
                        );
                    }

                    ui.horizontal(|ui| {
                        // The save button goes at the end of the reading direction.
                        let save_layout = if layout.rtl {
                            egui::Layout::left_to_right(egui::Align::Center)
                        } else {
                            egui::Layout::right_to_left(egui::Align::Center)
                        };
                        ui.with_layout(save_layout, |ui| {
                            if Button::new(text(locale, "save")).ui(ui).clicked() {
                                self.save();
                                should_close = true;
                            }
                        })
                    });
                });
            });

        keep_open && !should_close
    }

    fn restart_required(&self) -> bool {
        self.graphics_backend != self.preferences.graphics_backends()
            || self.power_preference != self.preferences.graphics_power_preference()
            || self.output_device != self.preferences.output_device_name()
            || self.enable_openh264 != self.preferences.openh264_enabled()
            || self.log_filename_pattern != self.preferences.log_filename_pattern()
            || self.storage_backend != self.preferences.storage_backend()
    }

    fn show_graphics_preferences(
        &mut self,
        locale: &LanguageIdentifier,
        locked_text: &str,
        ui: &mut Ui,
        layout: RowLayout,
    ) {
        preference_row(
            ui,
            layout,
            |ui| {
                ui.label(text(locale, "graphics-backend"));
            },
            |ui| {
                if self.graphics_backend_readonly {
                    ui.label(graphics_backend_name(locale, self.graphics_backend))
                        .on_hover_text(locked_text);
                } else {
                    let previous = self.graphics_backend;
                    ComboBox::from_id_salt("graphics-backend")
                        .selected_text(graphics_backend_name(locale, self.graphics_backend))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.graphics_backend,
                                GraphicsBackend::Default,
                                text(locale, "graphics-backend-default"),
                            );
                            if self.available_backends.contains(wgpu::Backends::VULKAN) {
                                ui.selectable_value(
                                    &mut self.graphics_backend,
                                    GraphicsBackend::Vulkan,
                                    "Vulkan",
                                );
                            }
                            if self.available_backends.contains(wgpu::Backends::METAL) {
                                ui.selectable_value(
                                    &mut self.graphics_backend,
                                    GraphicsBackend::Metal,
                                    "Metal",
                                );
                            }
                            if self.available_backends.contains(wgpu::Backends::DX12) {
                                ui.selectable_value(
                                    &mut self.graphics_backend,
                                    GraphicsBackend::Dx12,
                                    "DirectX 12",
                                );
                            }
                            if self.available_backends.contains(wgpu::Backends::GL) {
                                ui.selectable_value(
                                    &mut self.graphics_backend,
                                    GraphicsBackend::Gl,
                                    "OpenGL",
                                );
                            }
                        });
                    if self.graphics_backend != previous {
                        self.graphics_backend_changed = true;
                    }
                }
            },
        );
        preference_row(
            ui,
            layout,
            |ui| {
                ui.label(text(locale, "graphics-power"));
            },
            |ui| {
                if self.power_preference_readonly {
                    ui.label(graphics_power_name(locale, self.power_preference))
                        .on_hover_text(locked_text);
                } else {
                    let previous = self.power_preference;
                    ComboBox::from_id_salt("graphics-power")
                        .selected_text(graphics_power_name(locale, self.power_preference))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.power_preference,
                                PowerPreference::Low,
                                text(locale, "graphics-power-low"),
                            );
                            ui.selectable_value(
                                &mut self.power_preference,
                                PowerPreference::High,
                                text(locale, "graphics-power-high"),
                            );
                        });
                    if self.power_preference != previous {
                        self.power_preference_changed = true;
                    }
                }
            },
        );
    }

    fn show_language_preferences(
        &mut self,
        locale: &LanguageIdentifier,
        ui: &mut Ui,
        layout: RowLayout,
    ) {
        preference_row(
            ui,
            layout,
            |ui| {
                ui.label(text(locale, "language"));
            },
            |ui| {
                let previous = self.language.clone();
                ComboBox::from_id_salt("language")
                    .selected_text(language_name(&self.language))
                    .show_ui(ui, |ui| {
                        for language in available_languages() {
                            ui.selectable_value(
                                &mut self.language,
                                language.clone(),
                                language_name(language),
                            );
                        }
                    });
                if self.language != previous {
                    self.language_changed = true;
                }
            },
        );
    }

    fn show_theme_preferences(
        &mut self,
        locale: &LanguageIdentifier,
        ui: &mut Ui,
        layout: RowLayout,
    ) {
        preference_row(
            ui,
            layout,
            |ui| {
                ui.label(text(locale, "theme"));
            },
            |ui| {
                let previous = self.theme_preference;
                ComboBox::from_id_salt("theme")
                    .selected_text(theme_preference_name(locale, self.theme_preference))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.theme_preference,
                            ThemePreference::System,
                            theme_preference_name(locale, ThemePreference::System),
                        );
                        ui.selectable_value(
                            &mut self.theme_preference,
                            ThemePreference::Light,
                            theme_preference_name(locale, ThemePreference::Light),
                        );
                        ui.selectable_value(
                            &mut self.theme_preference,
                            ThemePreference::Dark,
                            theme_preference_name(locale, ThemePreference::Dark),
                        );
                    });
                if self.theme_preference != previous {
                    self.theme_preference_changed = true;
                }
            },
        );
    }

    fn show_gamemode_preferences(
        &mut self,
        locale: &LanguageIdentifier,
        locked_text: &str,
        ui: &mut Ui,
        layout: RowLayout,
    ) {
        preference_row(
            ui,
            layout,
            |ui| {
                ui.label(text(locale, "gamemode"))
                    .on_hover_text_at_pointer(text(locale, "gamemode-tooltip"));
            },
            |ui| {
                if self.gamemode_preference_readonly {
                    ui.label(gamemode_preference_name(locale, self.gamemode_preference))
                        .on_hover_text(locked_text);
                } else {
                    let previous = self.gamemode_preference;
                    ComboBox::from_id_salt("gamemode")
                        .selected_text(gamemode_preference_name(locale, self.gamemode_preference))
                        .show_ui(ui, |ui| {
                            let values = [
                                GameModePreference::Default,
                                GameModePreference::On,
                                GameModePreference::Off,
                            ];
                            for value in values {
                                let response = ui.selectable_value(
                                    &mut self.gamemode_preference,
                                    value,
                                    gamemode_preference_name(locale, value),
                                );

                                if let Some(tooltip) = gamemode_preference_tooltip(locale, value) {
                                    response.on_hover_text_at_pointer(tooltip);
                                }
                            }
                        });
                    if self.gamemode_preference != previous {
                        self.gamemode_preference_changed = true;
                    }
                }
            },
        );
    }

    fn show_open_url_mode_preferences(
        &mut self,
        locale: &LanguageIdentifier,
        locked_text: &str,
        ui: &mut Ui,
        layout: RowLayout,
    ) {
        preference_row(
            ui,
            layout,
            |ui| {
                ui.label(text(locale, "open-url-mode"));
            },
            |ui| {
                if self.open_url_mode_readonly {
                    ui.label(open_url_mode_preference_name(locale, self.open_url_mode))
                        .on_hover_text(locked_text);
                } else {
                    let previous: OpenUrlMode = self.open_url_mode;
                    ComboBox::from_id_salt("open-url-mode")
                        .selected_text(open_url_mode_preference_name(locale, self.open_url_mode))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.open_url_mode,
                                OpenUrlMode::Confirm,
                                open_url_mode_preference_name(locale, OpenUrlMode::Confirm),
                            );
                            ui.selectable_value(
                                &mut self.open_url_mode,
                                OpenUrlMode::Allow,
                                open_url_mode_preference_name(locale, OpenUrlMode::Allow),
                            );
                            ui.selectable_value(
                                &mut self.open_url_mode,
                                OpenUrlMode::Deny,
                                open_url_mode_preference_name(locale, OpenUrlMode::Deny),
                            );
                        });
                    if self.open_url_mode != previous {
                        self.open_url_mode_changed = true;
                    }
                }
            },
        );
    }

    fn show_ime_preferences(
        &mut self,
        locale: &LanguageIdentifier,
        ui: &mut Ui,
        layout: RowLayout,
    ) {
        preference_row(
            ui,
            layout,
            |ui| {
                ui.label(format!(
                    "{} {}",
                    text(locale, "ime-enabled"),
                    text(locale, "ime-enabled-experimental")
                ))
                .on_hover_text_at_pointer(text(locale, "ime-enabled-tooltip"));
            },
            |ui| {
                let previous = self.ime_enabled;
                ComboBox::from_id_salt("ime-enabled")
                    .selected_text(ime_enabled_name(locale, self.ime_enabled))
                    .show_ui(ui, |ui| {
                        let values = [None, Some(true), Some(false)];
                        for value in values {
                            ui.selectable_value(
                                &mut self.ime_enabled,
                                value,
                                ime_enabled_name(locale, value),
                            );
                        }
                    });
                if self.ime_enabled != previous {
                    self.ime_enabled_changed = true;
                }
            },
        );
    }

    fn show_font_renderer_preferences(
        &mut self,
        locale: &LanguageIdentifier,
        ui: &mut Ui,
        layout: RowLayout,
    ) {
        preference_row(
            ui,
            layout,
            |ui| {
                ui.label(text(locale, "device-font-renderer"))
                    .on_hover_text_at_pointer(text(locale, "device-font-renderer-tooltip"));
            },
            |ui| {
                let previous = self.device_font_renderer;
                ComboBox::from_id_salt("device-font-renderer")
                    .selected_text(device_font_renderer_name(locale, self.device_font_renderer))
                    .show_ui(ui, |ui| {
                        let values = [
                            None,
                            Some(DeviceFontRenderer::Embedded),
                            Some(DeviceFontRenderer::Freetype),
                        ];
                        for value in values {
                            ui.selectable_value(
                                &mut self.device_font_renderer,
                                value,
                                device_font_renderer_name(locale, value),
                            );
                        }
                    });
                if self.device_font_renderer != previous {
                    self.device_font_renderer_changed = true;
                }
            },
        );
    }

    fn show_audio_preferences(
        &mut self,
        locale: &LanguageIdentifier,
        ui: &mut Ui,
        layout: RowLayout,
    ) {
        preference_row(
            ui,
            layout,
            |ui| {
                ui.label(text(locale, "audio-output-device"));
            },
            |ui| {
                let previous = self.output_device.clone();
                let default = text(locale, "audio-output-device-default");
                ComboBox::from_id_salt("audio-output-device")
                    .selected_text(self.output_device.as_deref().unwrap_or(default.as_ref()))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.output_device, None, default);
                        for device in &self.available_output_devices {
                            ui.selectable_value(
                                &mut self.output_device,
                                Some(device.to_string()),
                                device,
                            );
                        }
                    });
                if self.output_device != previous {
                    self.output_device_changed = true;
                }
            },
        );
    }

    fn show_video_preferences(
        &mut self,
        egui_ctx: &egui::Context,
        locale: &LanguageIdentifier,
        ui: &mut Ui,
        layout: RowLayout,
    ) {
        #[cfg(feature = "external_video")]
        {
            let mut previous = self.enable_openh264;
            preference_row(
                ui,
                layout,
                |ui| {
                    ui.label(text(locale, "enable-openh264"));
                },
                |ui| {
                    previous = self.enable_openh264;
                    ui.add(Checkbox::without_text(&mut self.enable_openh264));
                },
            );
            if self.enable_openh264 != previous {
                self.enable_openh264_changed = true;
            }

            preference_row(
                ui,
                layout,
                |ui| {
                    ui.small("OpenH264 Video Codec provided by Cisco Systems, Inc.");
                },
                |ui| {
                    if ui.small_button(text(locale, "show-license")).clicked() {
                        self.openh264_license_visible = true;
                    }
                },
            );
            let available_size = egui_ctx.content_rect().size();
            egui::Window::new(title_text(locale, "openh264-license"))
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .scroll(true)
                .open(&mut self.openh264_license_visible)
                .min_size(available_size * 0.8)
                .max_size(available_size * 0.9)
                .show(egui_ctx, |ui| {
                    // Source: https://www.openh264.org/BINARY_LICENSE.txt
                    ui.monospace(include_str!("../../../assets/OpenH264-license.txt"));
                });
        }
    }

    fn show_log_preferences(
        &mut self,
        locale: &LanguageIdentifier,
        ui: &mut Ui,
        layout: RowLayout,
    ) {
        preference_row(
            ui,
            layout,
            |ui| {
                ui.label(text(locale, "log-filename-pattern"));
            },
            |ui| {
                let previous = self.log_filename_pattern;
                ComboBox::from_id_salt("log-filename-pattern")
                    .selected_text(filename_pattern_name(locale, self.log_filename_pattern))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.log_filename_pattern,
                            FilenamePattern::SingleFile,
                            filename_pattern_name(locale, FilenamePattern::SingleFile),
                        );
                        ui.selectable_value(
                            &mut self.log_filename_pattern,
                            FilenamePattern::WithTimestamp,
                            filename_pattern_name(locale, FilenamePattern::WithTimestamp),
                        );
                    });
                if self.log_filename_pattern != previous {
                    self.log_filename_pattern_changed = true;
                }
            },
        );
    }

    fn show_storage_preferences(
        &mut self,
        locale: &LanguageIdentifier,
        locked_text: &str,
        ui: &mut Ui,
        layout: RowLayout,
    ) {
        preference_row(
            ui,
            layout,
            |ui| {
                ui.label(text(locale, "storage-backend"));
            },
            |ui| {
                if self.storage_backend_readonly {
                    ui.label(storage_backend_name(locale, self.storage_backend))
                        .on_hover_text(locked_text);
                } else {
                    let previous = self.storage_backend;
                    ComboBox::from_id_salt("storage-backend")
                        .selected_text(storage_backend_name(locale, self.storage_backend))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.storage_backend,
                                StorageBackend::Disk,
                                storage_backend_name(locale, StorageBackend::Disk),
                            );
                            ui.selectable_value(
                                &mut self.storage_backend,
                                StorageBackend::Memory,
                                storage_backend_name(locale, StorageBackend::Memory),
                            );
                        });

                    if self.storage_backend != previous {
                        self.storage_backend_changed = true;
                    }
                }
            },
        );
    }

    fn show_misc_preferences(
        &mut self,
        locale: &LanguageIdentifier,
        ui: &mut Ui,
        layout: RowLayout,
    ) {
        preference_row(
            ui,
            layout,
            |ui| {
                ui.label(text(locale, "recent-limit"));
            },
            |ui| {
                ui.horizontal(|ui| {
                    let previous = self.recent_limit;
                    DragValue::new(&mut self.recent_limit).ui(ui);

                    if self.recent_limit != previous {
                        self.recent_limit_changed = true;
                    }

                    if ui.button(text(locale, "recent-clear")).clicked()
                        && let Err(e) = self.preferences.write_recents(|writer| {
                            writer.clear();
                        })
                    {
                        tracing::warn!("Couldn't update recents: {e}");
                    }
                });
            },
        );
    }

    fn save(&self) {
        if let Err(e) = self.preferences.write_preferences(|preferences| {
            if self.graphics_backend_changed {
                preferences.set_graphics_backend(self.graphics_backend);
            }
            if self.power_preference_changed {
                preferences.set_graphics_power_preference(self.power_preference);
            }
            if self.language_changed {
                preferences.set_language(self.language.clone());
            }
            if self.output_device_changed {
                preferences.set_output_device(self.output_device.clone());
                // [NA] TODO: Inform the running player that the device changed
            }
            if self.enable_openh264_changed {
                preferences.set_enable_openh264(self.enable_openh264);
            }
            if self.log_filename_pattern_changed {
                preferences.set_log_filename_pattern(self.log_filename_pattern);
            }
            if self.storage_backend_changed {
                preferences.set_storage_backend(self.storage_backend);
            }
            if self.recent_limit_changed {
                preferences.set_recent_limit(self.recent_limit);
            }
            if self.theme_preference_changed {
                preferences.set_theme_preference(self.theme_preference);
            }
            if self.gamemode_preference_changed {
                preferences.set_gamemode_preference(self.gamemode_preference);
            }
            if self.open_url_mode_changed {
                preferences.set_open_url_mode(self.open_url_mode);
            }
            if self.ime_enabled_changed {
                preferences.set_ime_enabled(self.ime_enabled);
            }
            if self.device_font_renderer_changed {
                preferences.set_device_font_renderer(self.device_font_renderer);
            }
        }) {
            // [NA] TODO: Better error handling... everywhere in desktop, really
            tracing::error!("Could not save preferences: {e}");
        }
    }
}

fn graphics_backend_name(locale: &LanguageIdentifier, backend: GraphicsBackend) -> Cow<'_, str> {
    match backend {
        GraphicsBackend::Default => text(locale, "graphics-backend-default"),
        GraphicsBackend::Vulkan => Cow::Borrowed("Vulkan"),
        GraphicsBackend::Metal => Cow::Borrowed("Metal"),
        GraphicsBackend::Dx12 => Cow::Borrowed("DirectX 12"),
        GraphicsBackend::Gl => Cow::Borrowed("OpenGL"),
    }
}

fn graphics_power_name(
    locale: &LanguageIdentifier,
    power_preference: PowerPreference,
) -> Cow<'_, str> {
    match power_preference {
        PowerPreference::Low => text(locale, "graphics-power-low"),
        PowerPreference::High => text(locale, "graphics-power-high"),
    }
}

fn language_name(language: &LanguageIdentifier) -> String {
    optional_text(language, "language-name").unwrap_or_else(|| language.to_string())
}

fn theme_preference_name(
    locale: &LanguageIdentifier,
    theme_preference: ThemePreference,
) -> Cow<'_, str> {
    match theme_preference {
        ThemePreference::System => text(locale, "theme-system"),
        ThemePreference::Light => text(locale, "theme-light"),
        ThemePreference::Dark => text(locale, "theme-dark"),
    }
}

fn gamemode_preference_name(
    locale: &LanguageIdentifier,
    gamemode_preference: GameModePreference,
) -> Cow<'_, str> {
    match gamemode_preference {
        GameModePreference::Default => text(locale, "gamemode-default"),
        GameModePreference::On => text(locale, "enable"),
        GameModePreference::Off => text(locale, "disable"),
    }
}

fn gamemode_preference_tooltip(
    locale: &LanguageIdentifier,
    gamemode_preference: GameModePreference,
) -> Option<Cow<'_, str>> {
    Some(match gamemode_preference {
        GameModePreference::Default => text(locale, "gamemode-default-tooltip"),
        _ => return None,
    })
}

fn open_url_mode_preference_name(
    locale: &LanguageIdentifier,
    open_url_mode: OpenUrlMode,
) -> Cow<'_, str> {
    match open_url_mode {
        OpenUrlMode::Allow => text(locale, "open-url-mode-allow"),
        OpenUrlMode::Confirm => text(locale, "open-url-mode-confirm"),
        OpenUrlMode::Deny => text(locale, "open-url-mode-deny"),
    }
}

fn filename_pattern_name(locale: &LanguageIdentifier, pattern: FilenamePattern) -> Cow<'_, str> {
    match pattern {
        FilenamePattern::SingleFile => text(locale, "log-filename-pattern-single-file"),
        FilenamePattern::WithTimestamp => text(locale, "log-filename-pattern-with-timestamp"),
    }
}

fn storage_backend_name(locale: &LanguageIdentifier, backend: StorageBackend) -> Cow<'_, str> {
    match backend {
        StorageBackend::Disk => text(locale, "storage-backend-disk"),
        StorageBackend::Memory => text(locale, "storage-backend-memory"),
    }
}

fn ime_enabled_name(locale: &LanguageIdentifier, ime_enabled: Option<bool>) -> Cow<'_, str> {
    match ime_enabled {
        None => text(locale, "ime-enabled-default"),
        Some(true) => text(locale, "enable"),
        Some(false) => text(locale, "disable"),
    }
}

fn device_font_renderer_name(
    locale: &LanguageIdentifier,
    device_font_renderer: Option<DeviceFontRenderer>,
) -> Cow<'_, str> {
    match device_font_renderer {
        None => text(locale, "device-font-renderer-default"),
        Some(DeviceFontRenderer::Embedded) => text(locale, "device-font-renderer-embedded"),
        Some(DeviceFontRenderer::Freetype) => text(locale, "device-font-renderer-freetype"),
    }
}

fn backend_availability(instance: &wgpu::Instance, backend: wgpu::Backends) -> wgpu::Backends {
    if futures::executor::block_on(instance.enumerate_adapters(backend)).is_empty() {
        wgpu::Backends::empty()
    } else {
        backend
    }
}

fn find_available_graphics_backends(window: Option<Arc<winit::window::Window>>) -> wgpu::Backends {
    let mut available_backends = wgpu::Backends::empty();

    // We have to make a new instance here, as the one created for the entire application may not have
    // all backends enabled. Probe with the same display handle the runtime
    // backend selection uses, so the two paths can't disagree about which
    // backends are usable (the EGL platform is chosen from it, for example).
    let instance = create_wgpu_instance(
        wgpu::Backends::all(),
        wgpu::BackendOptions::default(),
        window.map(|window| Box::new(window) as Box<dyn wgpu::wgt::WgpuHasDisplayHandle>),
    );

    available_backends |= backend_availability(&instance, wgpu::Backends::VULKAN);
    available_backends |= backend_availability(&instance, wgpu::Backends::GL);
    available_backends |= backend_availability(&instance, wgpu::Backends::METAL);
    available_backends |= backend_availability(&instance, wgpu::Backends::DX12);

    available_backends
}
