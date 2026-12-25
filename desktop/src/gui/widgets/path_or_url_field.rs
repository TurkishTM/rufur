use crate::gui::{FilePicker, LocalizableText, text};
use egui::{TextEdit, Ui};
use ruffle_common::url_ext::UrlExt;
use ruffle_frontend_utils::content::ContentDescriptor;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use unic_langid::LanguageIdentifier;
use url::Url;

#[derive(Default)]
struct PathOrUrlFieldValue {
    content_descriptor: Option<ContentDescriptor>,
    representation: String,
}

impl PathOrUrlFieldValue {
    fn new(value: ContentDescriptor) -> Self {
        let url = &value.url;
        Self {
            representation: if let Some(path) = url.to_local_file_path() {
                path.to_string_lossy().to_string()
            } else {
                url.to_string()
            },
            content_descriptor: Some(value),
        }
    }

    fn from_path(path: PathBuf) -> Self {
        Self {
            representation: Self::path_to_representation(&path),
            content_descriptor: ContentDescriptor::new_local(&path, None),
        }
    }

    fn from_string(string: String) -> Self {
        let path = Path::new(&string);
        if path.is_file() {
            Self::from_path(path.to_path_buf())
        } else {
            Self {
                content_descriptor: Url::parse(&string).map(ContentDescriptor::new_remote).ok(),
                representation: string,
            }
        }
    }

    /// When the user picked a directory, we want to show the directory, but
    /// encode the real path we want to play.
    fn from_picked_directory(directory: PathBuf, content: PathBuf) -> Self {
        Self {
            representation: Self::path_to_representation(&directory),
            content_descriptor: ContentDescriptor::new_local(&content, Some(directory)),
        }
    }

    fn path_to_representation(path: &Path) -> String {
        if let Some(name) = path.file_name() {
            name.to_string_lossy().into_owned()
        } else {
            path.to_string_lossy().into_owned()
        }
    }
}

/// Show the end of a long path, with a leading ellipsis.
///
/// A single-line text field draws from the start of the string and clips the
/// rest, so a long path looked like a short one: "/home/sandbox/rufur/tests/".
/// The file name is the part a person needs to see.
fn ellipsized_tail(ui: &Ui, text: &str, max_width: f32) -> String {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let color = ui.visuals().text_color();
    let width_of = |s: &str| {
        ui.painter()
            .layout_no_wrap(s.to_owned(), font.clone(), color)
            .size()
            .x
    };
    if width_of(text) <= max_width {
        return text.to_owned();
    }

    let mut best = "…".to_owned();
    let mut tail = String::new();
    for character in text.chars().rev() {
        tail.insert(0, character);
        let candidate = format!("…{tail}");
        if width_of(&candidate) > max_width {
            break;
        }
        best = candidate;
    }
    best
}

pub struct PathOrUrlField {
    picker: FilePicker,
    value: Arc<Mutex<PathOrUrlFieldValue>>,
    hint: LocalizableText,
}

impl PathOrUrlField {
    pub fn new(
        default_content: Option<ContentDescriptor>,
        hint: LocalizableText,
        picker: FilePicker,
    ) -> Self {
        Self {
            picker,
            value: Arc::new(Mutex::new(
                default_content
                    .map(PathOrUrlFieldValue::new)
                    .unwrap_or_default(),
            )),
            hint,
        }
    }

    fn lock_value(value: &Arc<Mutex<PathOrUrlFieldValue>>) -> MutexGuard<'_, PathOrUrlFieldValue> {
        value.lock().expect("Non-poisoned value")
    }

    pub fn ui(&mut self, locale: &LanguageIdentifier, ui: &mut Ui) -> &mut Self {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let dir = Self::lock_value(&self.value)
                .content_descriptor
                .as_ref()
                .map(|desc| &desc.url)
                .and_then(|url| url.to_local_file_path())
                .map(|mut path| {
                    path.pop();
                    path
                });

            if ui
                .button(text(locale, "path-or-url-field-open-directory"))
                .clicked()
            {
                let dir = dir.clone();
                let value = self.value.clone();
                let picker = self.picker.clone();
                tokio::spawn(async move {
                    if let Some((directory, content)) =
                        picker.pick_ruffle_directory_and_content(dir).await
                    {
                        *Self::lock_value(&value) =
                            PathOrUrlFieldValue::from_picked_directory(directory, content);
                    }
                });
            }

            if ui
                .button(text(locale, "path-or-url-field-open-file"))
                .clicked()
            {
                let value = self.value.clone();
                let picker = self.picker.clone();
                tokio::spawn(async move {
                    if let Some(path) = picker.pick_ruffle_file(dir).await {
                        *Self::lock_value(&value) = PathOrUrlFieldValue::from_path(path);
                    }
                });
            }

            let mut value = Self::lock_value(&self.value);
            let old_representation = value.representation.clone();
            let mut new_representation = old_representation.clone();
            let field_id = ui.make_persistent_id("path-or-url-field");
            let focused = ui.memory(|memory| memory.has_focus(field_id));
            // While the field is not being edited, show the end of the path.
            // When it has focus the real value is handed to the editor, so
            // typing always works on the whole string.
            let mut shown = if focused {
                new_representation.clone()
            } else {
                let room = (ui.available_width() - 16.0).max(40.0);
                ellipsized_tail(ui, &new_representation, room)
            };
            ui.add_sized(
                ui.available_size(),
                TextEdit::singleline(&mut shown)
                    .id(field_id)
                    .hint_text(self.hint.localize(locale))
                    .text_color_opt(if value.content_descriptor.is_none() {
                        Some(ui.style().visuals.error_fg_color)
                    } else {
                        None
                    }),
            );
            if focused && shown != new_representation {
                new_representation = shown;
            }
            if new_representation != old_representation {
                *value = PathOrUrlFieldValue::from_string(new_representation);
            }
        });

        self
    }

    pub fn result(&self) -> Option<ContentDescriptor> {
        Self::lock_value(&self.value).content_descriptor.clone()
    }
}
