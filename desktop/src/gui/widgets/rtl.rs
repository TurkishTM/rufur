//! Sections and disclosure triangles that follow the locale's reading direction.
//!
//! egui fills a collapsing header's width and anchors it to the left, with the
//! triangle in front of the text. In a right to left window that puts the row
//! against the wrong margin with the triangle on the wrong side, so the row is
//! built here instead. Every other locale gets egui's own header unchanged.

use egui::{Align, CollapsingHeader, Label, Layout, Rect, Sense, Ui, epaint::Shape};
use unic_langid::LanguageIdentifier;

use crate::gui::locale::is_rtl;

/// A collapsible section.
///
/// egui fills the header's width and puts the text against the left edge with
/// the triangle in front of it, which in a right to left window leaves the row
/// anchored to the wrong margin with the triangle on the wrong side of the
/// text. In that case the row is built here instead: the title sits against the
/// right margin and the triangle at the row's right edge, where the reader
/// starts.
pub fn section<R>(
    ui: &mut Ui,
    locale: &LanguageIdentifier,
    title: impl Into<String>,
    add_body: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    let title = title.into();
    if !is_rtl(locale) {
        return CollapsingHeader::new(title)
            .show(ui, add_body)
            .body_returned;
    }

    let id = ui.make_persistent_id(("rtl-section", title.as_str()));
    let mut open = ui.data(|data| data.get_temp::<bool>(id)).unwrap_or(false);

    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let size = egui::vec2(ui.spacing().icon_width, ui.spacing().icon_width);
            let (rect, triangle) = ui.allocate_exact_size(size, Sense::click());
            let visuals = ui.style().interact(&triangle);
            let glyph = Rect::from_center_size(rect.center(), rect.size() * 0.75);
            // Closed points left, open points down, the same way round as the
            // stock icon mirrored.
            let rotation = if open {
                0.0
            } else {
                core::f32::consts::TAU * 0.25
            };
            ui.painter().add(Shape::rotated_triangle(
                glyph,
                rotation,
                visuals.fg_stroke.color,
            ));

            let label = ui.add(Label::new(title).selectable(false).sense(Sense::click()));
            if triangle.clicked() || label.clicked() {
                open = !open;
            }
        });
    });

    ui.data_mut(|data| data.insert_temp(id, open));
    if open { Some(add_body(ui)) } else { None }
}
