//! A combo box whose indicator sits on the side the locale reads from.
//!
//! egui's combo box pins its indicator to the button's right edge and does not
//! consult the layout direction, so in a right-to-left row the indicator ended
//! up between the value and the label column. The widget here keeps egui's
//! button and popup, which is where hover-open, click-outside and keyboard
//! traversal live, and only moves the indicator: the default painter is
//! replaced by one that draws the same triangle at the button's leading edge,
//! and the value carries a little padding so the triangle has room.

use egui::{ComboBox, Rect, Ui, WidgetText, epaint::Shape, vec2};
use unic_langid::LanguageIdentifier;

use crate::gui::locale::is_rtl;

/// The stock combo box, with the indicator moved to the leading edge in a
/// right-to-left locale. Left to right locales get egui's own widget untouched.
pub fn combo_box(
    ui: &mut Ui,
    locale: &LanguageIdentifier,
    id_salt: &str,
    selected: impl Into<WidgetText>,
    contents: impl FnOnce(&mut Ui),
) {
    let combo = ComboBox::from_id_salt(id_salt);
    combo_box_impl(ui, locale, combo, selected.into(), contents);
}

/// The same widget where the caller already holds an [`egui::IdSalt`].
pub fn combo_box_salted(
    ui: &mut Ui,
    locale: &LanguageIdentifier,
    id_salt: egui::IdSalt,
    selected: impl Into<WidgetText>,
    contents: impl FnOnce(&mut Ui),
) {
    let combo = ComboBox::from_id_salt(id_salt);
    combo_box_impl(ui, locale, combo, selected.into(), contents);
}

fn combo_box_impl(
    ui: &mut Ui,
    locale: &LanguageIdentifier,
    combo: ComboBox<'_>,
    selected: WidgetText,
    contents: impl FnOnce(&mut Ui),
) {
    if !is_rtl(locale) {
        combo.selected_text(selected).show_ui(ui, contents);
        return;
    }

    // The value carries the same margin on both sides: the left margin is where
    // the indicator goes, the right one is egui's own icon slot, which this
    // widget leaves empty so the two sides read as padding rather than a hole.
    let padded = format!("     {}", selected.text());
    let response = combo
        .selected_text(padded)
        .icon(|_, _, _, _| {})
        .show_ui(ui, contents)
        .response;
    let button = response.rect;
    let centre = button.left_center() + vec2(10.0, 0.0);
    let triangle = Rect::from_center_size(centre, vec2(8.0, 5.0));
    ui.painter().add(Shape::rotated_triangle(
        triangle,
        0.0,
        ui.visuals().widgets.inactive.fg_stroke.color,
    ));
}
