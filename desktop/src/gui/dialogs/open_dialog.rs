use crate::custom_event::RuffleEvent;
use crate::gui::widgets::path_or_url_field::PathOrUrlField;
use crate::gui::widgets::settings_row::{RowLayout, row_cells, setting_row};
use crate::gui::{FilePicker, LocalizableText, text};
use crate::player::LaunchOptions;
use egui::{Align2, Button, Checkbox, Grid, Layout, Slider, TextEdit, Ui, Widget, Window, emath};
use ruffle_core::backend::navigator::SocketMode;
use ruffle_core::config::Letterbox;
use ruffle_core::{
    DEFAULT_PLAYER_VERSION, LoadBehavior, NEWEST_PLAYER_VERSION, PlayerRuntime, StageAlign,
    StageScaleMode,
};
use ruffle_frontend_utils::content::ContentDescriptor;
use ruffle_render::quality::StageQuality;
use std::borrow::Cow;
use std::ops::RangeInclusive;
use std::time::Duration;
use unic_langid::LanguageIdentifier;
use url::Url;
use winit::event_loop::EventLoopProxy;

pub struct OpenDialog {
    options: LaunchOptions,
    event_loop: EventLoopProxy<RuffleEvent>,

    // These are outside of PlayerOptions as it can be an invalid value (ie URL) during typing,
    // and we don't want to clear the value if the user, ie, toggles the checkbox.
    spoof_url: OptionalField<UrlField>,
    referer: OptionalField<UrlField>,
    cookie: OptionalField<CookieField>,
    base_url: OptionalField<UrlField>,
    proxy_url: OptionalField<UrlField>,
    path: PathOrUrlField,

    framerate: f64,
    framerate_enabled: bool,

    script_timeout: OptionalField<DurationField>,
    tcp_connections: OptionalField<EnumDropdownField<SocketMode>>,
    quality: OptionalField<EnumDropdownField<StageQuality>>,
    align: OptionalField<FieldWithCheckbox<EnumDropdownField<StageAlign>>>,
    scale_mode: OptionalField<FieldWithCheckbox<EnumDropdownField<StageScaleMode>>>,
    load_behavior: OptionalField<EnumDropdownField<LoadBehavior>>,
    letterbox: OptionalField<EnumDropdownField<Letterbox>>,
    player_version: OptionalField<NumberField<u8>>,
    player_runtime: OptionalField<EnumDropdownField<PlayerRuntime>>,
    dummy_external_interface: OptionalField<BooleanDropdownField>,
    upgrade_to_https: OptionalField<BooleanDropdownField>,
}

/// Label and control widths for one option section of the open dialog.
///
/// The section grids keep their 40 px column gap, so the control column gives
/// that up in a right-to-left locale where the cells are swapped.
fn section_rows(ui: &Ui, locale: &LanguageIdentifier, window_width: f32) -> RowLayout {
    // The rows are sized from the dialog's own width, not from whatever width
    // the section's ui reports: a body that reports more room than the window
    // has lets the control column run off the frame and be clipped there.
    let content = ui.available_width().min((window_width - 16.0).max(180.0));
    let label_width = (content * 0.5).clamp(90.0, 190.0);
    let value_width = (content - label_width - 8.0).max(100.0);
    RowLayout {
        rtl: crate::gui::locale::is_rtl(locale),
        label_width,
        value_width,
    }
}

impl OpenDialog {
    pub fn new(
        defaults: LaunchOptions,
        default_content: Option<ContentDescriptor>,
        picker: FilePicker,
        event_loop: EventLoopProxy<RuffleEvent>,
    ) -> Self {
        let spoof_url = OptionalField::new(
            defaults.player.spoof_url.as_ref().map(Url::to_string),
            UrlField::new("https://example.org/game.swf"),
        );
        let referer = OptionalField::new(
            defaults.player.referer.as_ref().map(Url::to_string),
            UrlField::new("https://example.org"),
        );
        let cookie = OptionalField::new(
            defaults.player.cookie.clone(),
            CookieField::new("value1=cookie1; value2=cookie2"),
        );
        let base_url = OptionalField::new(
            defaults.player.base.as_ref().map(Url::to_string),
            UrlField::new("https://example.org"),
        );
        let proxy_url = OptionalField::new(
            defaults.proxy.as_ref().map(Url::to_string),
            UrlField::new("socks5://localhost:8080"),
        );
        let path = PathOrUrlField::new(
            default_content,
            LocalizableText::LocalizedText("open-dialog-path"),
            picker,
        );
        let script_timeout = OptionalField::new(
            defaults
                .player
                .max_execution_duration
                .as_ref()
                .map(Duration::as_secs_f64),
            DurationField::new(1.0..=600.0, 30.0),
        );
        let tcp_connections = OptionalField::new(
            defaults.tcp_connections,
            EnumDropdownField::new(
                SocketMode::Ask,
                vec![SocketMode::Allow, SocketMode::Ask, SocketMode::Deny],
                Box::new(|value, locale| match value {
                    SocketMode::Allow => text(locale, "tcp-connections-allow"),
                    SocketMode::Ask => text(locale, "tcp-connections-ask"),
                    SocketMode::Deny => text(locale, "tcp-connections-deny"),
                }),
            ),
        );
        let quality = OptionalField::new(
            defaults.player.quality,
            EnumDropdownField::new(
                StageQuality::High,
                vec![
                    StageQuality::Low,
                    StageQuality::Medium,
                    StageQuality::High,
                    StageQuality::Best,
                    StageQuality::High8x8,
                    StageQuality::High8x8Linear,
                    StageQuality::High16x16,
                    StageQuality::High16x16Linear,
                ],
                Box::new(|value, locale| match value {
                    StageQuality::Low => text(locale, "quality-low"),
                    StageQuality::Medium => text(locale, "quality-medium"),
                    StageQuality::High => text(locale, "quality-high"),
                    StageQuality::Best => text(locale, "quality-best"),
                    StageQuality::High8x8 => text(locale, "quality-high8x8"),
                    StageQuality::High8x8Linear => text(locale, "quality-high8x8linear"),
                    StageQuality::High16x16 => text(locale, "quality-high16x16"),
                    StageQuality::High16x16Linear => text(locale, "quality-high16x16linear"),
                }),
            ),
        );
        let align = OptionalField::new(
            defaults
                .player
                .align
                .map(|a| (a, defaults.player.force_align.unwrap_or_default())),
            FieldWithCheckbox::new(
                EnumDropdownField::new(
                    StageAlign::default(),
                    vec![
                        StageAlign::default(),
                        StageAlign::TOP,
                        StageAlign::BOTTOM,
                        StageAlign::LEFT,
                        StageAlign::RIGHT,
                        StageAlign::TOP | StageAlign::LEFT,
                        StageAlign::TOP | StageAlign::RIGHT,
                        StageAlign::BOTTOM | StageAlign::LEFT,
                        StageAlign::BOTTOM | StageAlign::RIGHT,
                    ],
                    Box::new(|value, locale| match value {
                        StageAlign::TOP => text(locale, "align-top"),
                        StageAlign::BOTTOM => text(locale, "align-bottom"),
                        StageAlign::LEFT => text(locale, "align-left"),
                        StageAlign::RIGHT => text(locale, "align-right"),
                        _ => {
                            if value == StageAlign::TOP | StageAlign::LEFT {
                                text(locale, "align-top-left")
                            } else if value == StageAlign::TOP | StageAlign::RIGHT {
                                text(locale, "align-top-right")
                            } else if value == StageAlign::BOTTOM | StageAlign::LEFT {
                                text(locale, "align-bottom-left")
                            } else if value == StageAlign::BOTTOM | StageAlign::RIGHT {
                                text(locale, "align-bottom-right")
                            } else {
                                text(locale, "align-center")
                            }
                        }
                    }),
                ),
                LocalizableText::LocalizedText("align-force"),
                false,
            ),
        );
        let scale_mode = OptionalField::new(
            defaults
                .player
                .scale
                .map(|a| (a, defaults.player.force_scale.unwrap_or_default())),
            FieldWithCheckbox::new(
                EnumDropdownField::new(
                    StageScaleMode::default(),
                    vec![
                        StageScaleMode::NoScale,
                        StageScaleMode::ShowAll,
                        StageScaleMode::ExactFit,
                        StageScaleMode::NoBorder,
                    ],
                    Box::new(|value, locale| match value {
                        StageScaleMode::NoScale => text(locale, "scale-mode-noscale"),
                        StageScaleMode::ShowAll => text(locale, "scale-mode-showall"),
                        StageScaleMode::ExactFit => text(locale, "scale-mode-exactfit"),
                        StageScaleMode::NoBorder => text(locale, "scale-mode-noborder"),
                    }),
                )
                .with_tooltips(Box::new(|value, locale| match value {
                    StageScaleMode::NoScale => Some(text(locale, "scale-mode-noscale-tooltip")),
                    StageScaleMode::ShowAll => Some(text(locale, "scale-mode-showall-tooltip")),
                    StageScaleMode::ExactFit => Some(text(locale, "scale-mode-exactfit-tooltip")),
                    StageScaleMode::NoBorder => Some(text(locale, "scale-mode-noborder-tooltip")),
                })),
                LocalizableText::LocalizedText("scale-mode-force"),
                false,
            )
            .with_checkbox_tooltip(LocalizableText::LocalizedText("scale-mode-force-tooltip")),
        );
        let load_behavior = OptionalField::new(
            defaults.player.load_behavior,
            EnumDropdownField::new(
                LoadBehavior::Streaming,
                vec![
                    LoadBehavior::Streaming,
                    LoadBehavior::Delayed,
                    LoadBehavior::Blocking,
                ],
                Box::new(|value, locale| match value {
                    LoadBehavior::Streaming => text(locale, "load-behavior-streaming"),
                    LoadBehavior::Delayed => text(locale, "load-behavior-delayed"),
                    LoadBehavior::Blocking => text(locale, "load-behavior-blocking"),
                }),
            ),
        );
        let letterbox = OptionalField::new(
            defaults.player.letterbox,
            EnumDropdownField::new(
                Letterbox::On,
                vec![Letterbox::On, Letterbox::Fullscreen, Letterbox::Off],
                Box::new(|value, locale| match value {
                    Letterbox::On => text(locale, "letterbox-on"),
                    Letterbox::Fullscreen => text(locale, "letterbox-fullscreen"),
                    Letterbox::Off => text(locale, "letterbox-off"),
                }),
            ),
        );
        let player_version = OptionalField::new(
            defaults.player.player_version,
            NumberField::new(1..=NEWEST_PLAYER_VERSION, DEFAULT_PLAYER_VERSION),
        );
        let player_runtime = OptionalField::new(
            defaults.player.player_runtime,
            EnumDropdownField::new(
                PlayerRuntime::default(),
                vec![PlayerRuntime::FlashPlayer, PlayerRuntime::AIR],
                Box::new(|value, locale| match value {
                    PlayerRuntime::FlashPlayer => text(locale, "player-runtime-flash"),
                    PlayerRuntime::AIR => text(locale, "player-runtime-air"),
                }),
            ),
        );
        let dummy_external_interface = OptionalField::new(
            defaults.player.dummy_external_interface,
            BooleanDropdownField::new(
                false,
                Box::new(|value, locale| match value {
                    true => text(locale, "enable"),
                    false => text(locale, "disable"),
                }),
            ),
        );
        let upgrade_to_https = OptionalField::new(
            defaults.player.upgrade_to_https,
            BooleanDropdownField::new(
                false,
                Box::new(|value, locale| match value {
                    true => text(locale, "enable"),
                    false => text(locale, "disable"),
                }),
            ),
        );

        Self {
            options: defaults,
            event_loop,
            spoof_url,
            referer,
            cookie,
            base_url,
            proxy_url,
            path,
            framerate: 30.0,
            framerate_enabled: false,
            script_timeout,
            tcp_connections,
            quality,
            align,
            scale_mode,
            load_behavior,
            letterbox,
            player_version,
            player_runtime,
            dummy_external_interface,
            upgrade_to_https,
        }
    }

    pub fn content_descriptor(&self) -> Option<ContentDescriptor> {
        self.path.result()
    }

    pub fn options(&self) -> &LaunchOptions {
        &self.options
    }

    fn start(&mut self) -> bool {
        if self.framerate_enabled {
            self.options.player.frame_rate = Some(self.framerate);
        } else {
            self.options.player.frame_rate = None;
        }

        if let Some(result) = self.path.result() {
            let mut launch_options = self.options.clone();
            launch_options.custom_title = None;
            if self
                .event_loop
                .send_event(RuffleEvent::Open(result, Box::new(launch_options)))
                .is_ok()
            {
                return true;
            }
        }

        false
    }

    pub fn show(&mut self, locale: &LanguageIdentifier, egui_ctx: &egui::Context) -> bool {
        let mut keep_open = true;
        let mut should_close = false;
        let mut is_valid = true;

        // The options column was pinned to 200 px; take a share of the window
        // instead so the path field and its labels get the room they need.
        // A right-to-left control column has to hold the widest control in the
        // option sections: a combo box needs about 160 px and a number with its
        // slider about 206 px. The dialog was drawing at its full 420 px but the
        // columns were computed from 0.35 of the window, which at 800 px left
        // the control column at 124 px and cut both. So in a right-to-left
        // locale the dialog asks for the width it actually uses, as far as the
        // window allows; a left-to-right dialog keeps the width it always had.
        let window_width = egui_ctx.content_rect().width();
        let width = if crate::gui::locale::is_rtl(locale) {
            // 460 rather than 420: the widest control in the option rows asks
            // for 246 px and the label column for 190, so a 420 px frame left
            // the last control in each row outside the dialog.
            (window_width - 8.0).clamp(220.0, 460.0)
        } else {
            (window_width * 0.35).clamp(220.0, 420.0)
        };

        // With every section open the dialog is taller than a 600 px window,
        // and the title bar ended up against the top edge with the buttons cut
        // off the bottom. The body scrolls once it no longer fits, so the frame
        // and the buttons stay on screen at any window height.
        let window_height = egui_ctx.content_rect().height();
        let max_height = (window_height - 40.0).max(180.0);
        let max_body = (max_height - 96.0).max(120.0);

        Window::new(text(locale, "open-dialog"))
            .open(&mut keep_open)
            .anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .collapsible(false)
            .default_width(width)
            .min_width(width)
            .max_width(width)
            .max_height(max_height)
            .show(egui_ctx, |ui| {
                // The window sizes itself to the body and the body's height
                // depends on the window, so one frame cannot settle it: measure
                // the body, use the measurement on the next frame and keep
                // repainting until it stops changing. Without this the dialog
                // stayed at the height of its first frame and the last section
                // was cut off in a locale whose text is taller.
                let height_id = ui.make_persistent_id("open-dialog-body-height");
                let measured = ui
                    .data(|data| data.get_temp::<f32>(height_id))
                    .unwrap_or(max_body);
                let out = egui::ScrollArea::vertical()
                    .max_height(measured.min(max_body))
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        // Nothing in the option sections may paint outside the dialog's
                        // frame: a control wider than its cell used to leave a clipped
                        // fragment floating beyond the edge.
                        let clip = egui::Rect::from_x_y_ranges(
                            ui.max_rect().x_range(),
                            ui.clip_rect().y_range(),
                        );
                        ui.vertical_centered_justified(|ui| {
                            Grid::new("open-file-options")
                                .num_columns(1)
                                .striped(true)
                                .show(ui, |ui| {
                                    is_valid &= self.path.ui(locale, ui).result().is_some();
                                    ui.end_row();
                                });
                        });

                        if let Some(network_valid) = crate::gui::widgets::rtl::section(
                            ui,
                            locale,
                            text(locale, "network-settings"),
                            |ui| self.network_settings(locale, ui, width, clip),
                        ) {
                            is_valid &= network_valid;
                        }

                        crate::gui::widgets::rtl::section(
                            ui,
                            locale,
                            text(locale, "player-settings"),
                            |ui| self.player_settings(locale, ui, width, clip),
                        );

                        crate::gui::widgets::rtl::section(
                            ui,
                            locale,
                            text(locale, "movie-parameters"),
                            |ui| self.movie_parameters(locale, ui, width, clip),
                        );
                    });

                if (out.content_size.y - measured).abs() > 0.5 {
                    ui.data_mut(|data| data.insert_temp(height_id, out.content_size.y));
                    ui.ctx().request_repaint();
                }
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add_enabled(is_valid, Button::new(text(locale, "start")))
                            .clicked()
                        {
                            should_close = self.start();
                        }
                    })
                });
            });

        keep_open && !should_close
    }

    fn network_settings(
        &mut self,
        locale: &LanguageIdentifier,
        ui: &mut Ui,
        window_width: f32,
        clip: egui::Rect,
    ) -> bool {
        // Intersected with the clip already in force: handing the ui a clip
        // wider than the one it has expands its max rect, which is what grew
        // the whole dialog past the width it asked for.
        ui.set_clip_rect(clip.intersect(ui.clip_rect()));
        let mut is_valid = true;

        let layout = section_rows(ui, locale, window_width);
        // The Arabic rows carry their own 40 px gap in the column widths, so
        // the grid does not need one.
        let gap = if layout.rtl { 8.0 } else { 40.0 };
        Grid::new("open-file-network-options")
            .num_columns(2)
            .striped(true)
            .spacing([gap, 4.0])
            .show(ui, |ui| {
                setting_row(ui, layout, locale, "custom-base-url", |ui| {
                    is_valid &= self
                        .base_url
                        .ui(ui, &mut self.options.player.base, locale)
                        .is_valid();
                });

                setting_row(ui, layout, locale, "spoof-swf-url", |ui| {
                    is_valid &= self
                        .spoof_url
                        .ui(ui, &mut self.options.player.spoof_url, locale)
                        .is_valid();
                });

                setting_row(ui, layout, locale, "referer-url", |ui| {
                    is_valid &= self
                        .referer
                        .ui(ui, &mut self.options.player.referer, locale)
                        .is_valid();
                });

                setting_row(ui, layout, locale, "cookie", |ui| {
                    is_valid &= self
                        .cookie
                        .ui(ui, &mut self.options.player.cookie, locale)
                        .is_valid();
                });

                setting_row(ui, layout, locale, "proxy", |ui| {
                    is_valid &= self
                        .proxy_url
                        .ui(ui, &mut self.options.proxy, locale)
                        .is_valid();
                });

                setting_row(ui, layout, locale, "upgrade-http", |ui| {
                    self.upgrade_to_https
                        .ui(ui, &mut self.options.player.upgrade_to_https, locale);
                });

                setting_row(ui, layout, locale, "tcp-connections", |ui| {
                    self.tcp_connections
                        .ui(ui, &mut self.options.tcp_connections, locale);
                });

                setting_row(ui, layout, locale, "load-behavior", |ui| {
                    self.load_behavior
                        .ui(ui, &mut self.options.player.load_behavior, locale);
                });
            });

        is_valid
    }

    fn player_settings(
        &mut self,
        locale: &LanguageIdentifier,
        ui: &mut Ui,
        window_width: f32,
        clip: egui::Rect,
    ) {
        // Intersected with the clip already in force: handing the ui a clip
        // wider than the one it has expands its max rect, which is what grew
        // the whole dialog past the width it asked for.
        ui.set_clip_rect(clip.intersect(ui.clip_rect()));
        let layout = section_rows(ui, locale, window_width);
        let gap = if layout.rtl { 8.0 } else { 40.0 };
        Grid::new("open-file-player-options")
            .num_columns(2)
            .striped(true)
            .spacing([gap, 4.0])
            .show(ui, |ui| {
                setting_row(ui, layout, locale, "max-execution-duration", |ui| {
                    self.script_timeout.ui(
                        ui,
                        &mut self.options.player.max_execution_duration,
                        locale,
                    );
                });

                setting_row(ui, layout, locale, "quality", |ui| {
                    self.quality
                        .ui(ui, &mut self.options.player.quality, locale);
                });

                setting_row(ui, layout, locale, "letterbox", |ui| {
                    self.letterbox
                        .ui(ui, &mut self.options.player.letterbox, locale);
                });

                setting_row(ui, layout, locale, "align", |ui| {
                    let mut align = self
                        .options
                        .player
                        .align
                        .map(|a| (a, self.options.player.force_align.unwrap_or_default()));
                    self.align.ui(ui, &mut align, locale);
                    match align {
                        Some((align, force)) => {
                            self.options.player.align = Some(align);
                            self.options.player.force_align = Some(force);
                        }
                        None => {
                            self.options.player.align = None;
                            self.options.player.force_align = None;
                        }
                    }
                });

                setting_row(ui, layout, locale, "scale-mode", |ui| {
                    let mut scale_mode = self
                        .options
                        .player
                        .scale
                        .map(|a| (a, self.options.player.force_scale.unwrap_or_default()));
                    self.scale_mode.ui(ui, &mut scale_mode, locale);
                    match scale_mode {
                        Some((scale, force)) => {
                            self.options.player.scale = Some(scale);
                            self.options.player.force_scale = Some(force);
                        }
                        None => {
                            self.options.player.scale = None;
                            self.options.player.force_scale = None;
                        }
                    }
                });

                setting_row(ui, layout, locale, "dummy-external-interface", |ui| {
                    self.dummy_external_interface.ui(
                        ui,
                        &mut self.options.player.dummy_external_interface,
                        locale,
                    );
                });

                setting_row(ui, layout, locale, "player-version", |ui| {
                    self.player_version
                        .ui(ui, &mut self.options.player.player_version, locale);
                });

                setting_row(ui, layout, locale, "player-runtime", |ui| {
                    self.player_runtime
                        .ui(ui, &mut self.options.player.player_runtime, locale);
                });

                setting_row(ui, layout, locale, "custom-framerate", |ui| {
                    ui.horizontal(|ui| {
                        Checkbox::without_text(&mut self.framerate_enabled).ui(ui);
                        ui.add_enabled_ui(self.framerate_enabled, |ui| {
                            ui.add_sized(
                                ui.available_size(),
                                Slider::new(&mut self.framerate, 0.0..=100.0)
                                    .clamping(egui::SliderClamping::Never)
                                    .suffix(text(locale, "custom-framerate-suffix")),
                            );
                        });
                    });
                });
            });
    }

    fn movie_parameters(
        &mut self,
        locale: &LanguageIdentifier,
        ui: &mut Ui,
        window_width: f32,
        clip: egui::Rect,
    ) {
        // Intersected with the clip already in force: handing the ui a clip
        // wider than the one it has expands its max rect, which is what grew
        // the whole dialog past the width it asked for.
        ui.set_clip_rect(clip.intersect(ui.clip_rect()));
        // Every other button row in the app is laid out from the right, so this
        // one is too in a right-to-left locale; left to right keeps the row
        // where it has always been.
        let row_layout = if crate::gui::locale::is_rtl(locale) {
            egui::Layout::right_to_left(egui::Align::Center)
        } else {
            egui::Layout::left_to_right(egui::Align::Center)
        };
        // A layout change on the vertical ui would hand the row the whole
        // remaining height, so the row is wrapped in a horizontal one first.
        ui.horizontal(|ui| {
            ui.with_layout(row_layout, |ui| {
                if ui
                    .button(text(locale, "open-dialog-add-parameter"))
                    .clicked()
                {
                    self.options
                        .player
                        .parameters
                        .push((Default::default(), Default::default()));
                }

                if ui
                    .add_enabled(
                        !self.options.player.parameters.is_empty(),
                        Button::new(text(locale, "open-dialog-remove-parameters")),
                    )
                    .clicked()
                {
                    self.options.player.parameters.clear();
                }
            });
        });

        // The key is the row's label cell and the value its control cell, so
        // the pair reads key-then-value in either direction.
        let mut layout = section_rows(ui, locale, window_width);
        if layout.rtl {
            layout.value_width = (layout.value_width - 5.0).max(100.0);
        }
        Grid::new("open-file-params")
            .num_columns(2)
            .spacing([5.0, 4.0])
            .min_col_width(100.0)
            .striped(true)
            .show(ui, |ui| {
                self.options.player.parameters.retain_mut(|(key, value)| {
                    let mut keep = true;
                    row_cells(
                        ui,
                        layout,
                        |ui| {
                            ui.text_edit_singleline(key);
                        },
                        |ui| {
                            ui.horizontal(|ui| {
                                ui.text_edit_singleline(value);
                                if ui
                                    .button("🗑")
                                    .on_hover_text(text(locale, "open-dialog-remove-parameter"))
                                    .clicked()
                                {
                                    keep = false;
                                }
                            });
                        },
                    );
                    ui.end_row();
                    keep
                });
            });
    }
}

trait InnerField {
    type Value;
    type Result;

    fn value_if_missing(&self) -> Self::Value;

    fn ui(&self, ui: &mut Ui, value: &mut Self::Value, error: bool, locale: &LanguageIdentifier);

    fn value_to_result(&self, value: &Self::Value) -> Result<Self::Result, ()>;
}

struct UrlField {
    hint: &'static str,
}

impl UrlField {
    pub fn new(hint: &'static str) -> Self {
        Self { hint }
    }
}

impl InnerField for UrlField {
    type Value = String;
    type Result = Url;

    fn value_if_missing(&self) -> Self::Value {
        String::new()
    }

    fn ui(&self, ui: &mut Ui, value: &mut Self::Value, error: bool, _locale: &LanguageIdentifier) {
        TextEdit::singleline(value)
            .hint_text(self.hint)
            .text_color_opt(if error {
                Some(ui.style().visuals.error_fg_color)
            } else {
                None
            })
            .ui(ui);
    }

    fn value_to_result(&self, value: &Self::Value) -> Result<Self::Result, ()> {
        Url::parse(value).map_err(|_| ())
    }
}

struct CookieField {
    hint: &'static str,
}

impl CookieField {
    pub fn new(hint: &'static str) -> Self {
        Self { hint }
    }
}

impl InnerField for CookieField {
    type Value = String;
    type Result = String;

    fn value_if_missing(&self) -> Self::Value {
        String::new()
    }

    fn ui(&self, ui: &mut Ui, value: &mut Self::Value, error: bool, _locale: &LanguageIdentifier) {
        TextEdit::singleline(value)
            .hint_text(self.hint)
            .text_color_opt(if error {
                Some(ui.style().visuals.error_fg_color)
            } else {
                None
            })
            .ui(ui);
    }

    fn value_to_result(&self, value: &Self::Value) -> Result<Self::Result, ()> {
        Ok(value.clone())
    }
}

struct DurationField {
    range: RangeInclusive<f64>,
    default_seconds: f64,
}

impl DurationField {
    pub fn new(range: RangeInclusive<f64>, default_seconds: f64) -> Self {
        Self {
            range,
            default_seconds,
        }
    }
}

impl InnerField for DurationField {
    type Value = f64;
    type Result = Duration;

    fn value_if_missing(&self) -> Self::Value {
        self.default_seconds
    }

    fn ui(&self, ui: &mut Ui, value: &mut Self::Value, _error: bool, locale: &LanguageIdentifier) {
        Slider::new(value, self.range.clone())
            .suffix(text(locale, "max-execution-duration-suffix"))
            .ui(ui);
    }

    fn value_to_result(&self, value: &Self::Value) -> Result<Self::Result, ()> {
        Ok(if value.is_finite() {
            Duration::from_secs_f64(*value)
        } else {
            Duration::MAX
        })
    }
}

struct NumberField<T: emath::Numeric> {
    range: RangeInclusive<T>,
    default: T,
}

impl<T: emath::Numeric> NumberField<T> {
    pub fn new(range: RangeInclusive<T>, default: T) -> Self {
        Self { range, default }
    }
}

impl<T: emath::Numeric> InnerField for NumberField<T> {
    type Value = T;
    type Result = T;

    fn value_if_missing(&self) -> Self::Value {
        self.default
    }

    fn ui(&self, ui: &mut Ui, value: &mut Self::Value, _error: bool, _locale: &LanguageIdentifier) {
        Slider::new(value, self.range.clone()).ui(ui);
    }

    fn value_to_result(&self, value: &Self::Value) -> Result<Self::Result, ()> {
        Ok(*value)
    }
}

type ValueToTextFn<T> = dyn Fn(T, &LanguageIdentifier) -> Cow<'static, str>;
type ValueToOptTextFn<T> = dyn Fn(T, &LanguageIdentifier) -> Option<Cow<'static, str>>;

struct EnumDropdownField<T: Copy> {
    id_salt: egui::IdSalt,
    default: T,
    value_to_name: Box<ValueToTextFn<T>>,
    value_to_tooltip: Box<ValueToOptTextFn<T>>,
    possible_values: Vec<T>,
}

impl<T: Copy> EnumDropdownField<T> {
    pub fn new(default: T, possible_values: Vec<T>, value_to_name: Box<ValueToTextFn<T>>) -> Self {
        Self {
            id_salt: egui::IdSalt::new(rand::random::<u64>()),
            default,
            value_to_name,
            possible_values,
            value_to_tooltip: Box::new(|_, _| None),
        }
    }

    pub fn with_tooltips(mut self, value_to_tooltip: Box<ValueToOptTextFn<T>>) -> Self {
        self.value_to_tooltip = value_to_tooltip;
        self
    }
}

impl<T: Copy + PartialEq> InnerField for EnumDropdownField<T> {
    type Value = T;
    type Result = T;

    fn value_if_missing(&self) -> Self::Value {
        self.default
    }

    fn ui(&self, ui: &mut Ui, value: &mut Self::Value, _error: bool, locale: &LanguageIdentifier) {
        crate::gui::widgets::combo::combo_box_salted(
            ui,
            locale,
            self.id_salt,
            (self.value_to_name)(*value, locale),
            |ui| {
                for possible_value in &self.possible_values {
                    let response = ui.selectable_value(
                        value,
                        *possible_value,
                        (self.value_to_name)(*possible_value, locale),
                    );

                    if let Some(tooltip) = (self.value_to_tooltip)(*possible_value, locale) {
                        response.on_hover_text_at_pointer(tooltip);
                    }
                }
            },
        );
    }

    fn value_to_result(&self, value: &Self::Value) -> Result<Self::Result, ()> {
        Ok(*value)
    }
}

struct BooleanDropdownField {
    id_salt: egui::IdSalt,
    default: bool,
    value_to_name: Box<ValueToTextFn<bool>>,
}

impl BooleanDropdownField {
    pub fn new(default: bool, value_to_name: Box<ValueToTextFn<bool>>) -> Self {
        Self {
            id_salt: egui::IdSalt::new(rand::random::<u64>()),
            default,
            value_to_name,
        }
    }
}

impl InnerField for BooleanDropdownField {
    type Value = bool;
    type Result = bool;

    fn value_if_missing(&self) -> Self::Value {
        self.default
    }

    fn ui(&self, ui: &mut Ui, value: &mut Self::Value, _error: bool, locale: &LanguageIdentifier) {
        crate::gui::widgets::combo::combo_box_salted(
            ui,
            locale,
            self.id_salt,
            (self.value_to_name)(*value, locale),
            |ui| {
                ui.selectable_value(value, false, (self.value_to_name)(false, locale));
                ui.selectable_value(value, true, (self.value_to_name)(true, locale));
            },
        );
    }

    fn value_to_result(&self, value: &Self::Value) -> Result<Self::Result, ()> {
        Ok(*value)
    }
}

struct FieldWithCheckbox<T: InnerField> {
    field: T,
    checkbox_label: LocalizableText,
    checkbox_default: bool,
    tooltip_label: Option<LocalizableText>,
}

impl<T: InnerField> FieldWithCheckbox<T> {
    pub fn new(field: T, checkbox_label: LocalizableText, checkbox_default: bool) -> Self {
        Self {
            field,
            checkbox_label,
            checkbox_default,
            tooltip_label: None,
        }
    }

    pub fn with_checkbox_tooltip(mut self, tooltip_label: LocalizableText) -> Self {
        self.tooltip_label = Some(tooltip_label);
        self
    }
}

impl<T: InnerField> InnerField for FieldWithCheckbox<T> {
    type Value = (T::Value, bool);
    type Result = (T::Result, bool);

    fn value_if_missing(&self) -> Self::Value {
        (self.field.value_if_missing(), self.checkbox_default)
    }

    fn ui(&self, ui: &mut Ui, value: &mut Self::Value, error: bool, locale: &LanguageIdentifier) {
        // Opt out of the parent's justified layout. Otherwise the field takes up the full width,
        // the checkbox overflows it, and the window keeps growing.
        ui.horizontal(|ui| {
            self.field.ui(ui, &mut value.0, error, locale);
            let response = ui.checkbox(&mut value.1, self.checkbox_label.localize(locale));
            if let Some(ref tooltip_label) = self.tooltip_label {
                response.on_hover_text_at_pointer(tooltip_label.localize(locale));
            }
        });
    }

    fn value_to_result(&self, value: &Self::Value) -> Result<Self::Result, ()> {
        Ok((self.field.value_to_result(&value.0)?, value.1))
    }
}

struct OptionalField<Inner: InnerField> {
    value: Inner::Value,
    error: bool,
    enabled: bool,
    inner: Inner,
}

impl<Inner: InnerField> OptionalField<Inner> {
    pub fn new(default: Option<Inner::Value>, inner: Inner) -> Self {
        if let Some(default) = default {
            Self {
                value: default,
                error: false,
                enabled: true,
                inner,
            }
        } else {
            Self {
                value: inner.value_if_missing(),
                error: false,
                enabled: false,
                inner,
            }
        }
    }

    pub fn ui(
        &mut self,
        ui: &mut Ui,
        result: &mut Option<Inner::Result>,
        locale: &LanguageIdentifier,
    ) -> &mut Self {
        ui.horizontal(|ui| {
            Checkbox::without_text(&mut self.enabled).ui(ui);
            ui.add_enabled_ui(self.enabled, |ui| {
                let layout = Layout::centered_and_justified(ui.layout().main_dir());
                ui.allocate_ui_with_layout(ui.available_size(), layout, |ui| {
                    self.inner.ui(ui, &mut self.value, self.error, locale);
                });
            });
        });

        if self.enabled {
            match self.inner.value_to_result(&self.value) {
                Ok(value) => {
                    *result = Some(value);
                    self.error = false;
                }
                Err(()) => {
                    self.error = true;
                }
            }
        } else {
            *result = None;
            self.error = false;
        }

        self
    }

    pub fn is_valid(&self) -> bool {
        !self.error
    }
}
