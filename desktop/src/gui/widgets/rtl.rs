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

    let row = section_row(ui, &title, open);
    if row.toggled {
        open = !open;
    }

    ui.data_mut(|data| data.insert_temp(id, open));
    if open { Some(add_body(ui)) } else { None }
}

/// One right-to-left section header: the triangle against the right edge and
/// the title to its left. Returns the rects so the placement can be tested.
fn section_row(ui: &mut Ui, title: &str, open: bool) -> SectionRow {
    let mut row = SectionRow::default();
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let size = egui::vec2(ui.spacing().icon_width, ui.spacing().icon_width);
            let (rect, triangle) = ui.allocate_exact_size(size, Sense::click());
            row.triangle = rect;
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
            row.title = label.rect;
            row.toggled = triangle.clicked() || label.clicked();
        });
    });
    row
}

struct SectionRow {
    triangle: Rect,
    title: Rect,
    toggled: bool,
}

impl Default for SectionRow {
    fn default() -> Self {
        Self {
            triangle: Rect::NOTHING,
            title: Rect::NOTHING,
            toggled: false,
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn draw_row(locale: &str, width: f32) -> (Rect, Rect, f32) {
        let locale: LanguageIdentifier = locale.parse().unwrap();
        let mut out = (Rect::NOTHING, Rect::NOTHING, 0.0);
        egui::__run_test_ui(|ui| {
            ui.set_width(width);
            if is_rtl(&locale) {
                let row = section_row(ui, "إعدادات الشبكة", false);
                out = (row.triangle, row.title, ui.min_rect().right());
            } else {
                let shown = CollapsingHeader::new("Network settings").show(ui, |_| {});
                let rect = shown.header_response.rect;
                out = (Rect::NOTHING, rect, ui.min_rect().right());
            }
        });
        out
    }

    #[test]
    fn a_section_row_starts_at_the_right_margin_in_a_right_to_left_locale() {
        let (triangle, title, right) = draw_row("ar-SA", 400.0);
        assert!(
            triangle.left() >= title.right(),
            "the triangle belongs on the right of its title: triangle {triangle:?}, title {title:?}"
        );
        assert!(
            (right - triangle.right()).abs() <= 1.0,
            "the row should end at the right margin: row ends at {right}, triangle at {triangle:?}"
        );
    }

    #[test]
    fn a_section_row_is_untouched_in_a_left_to_right_locale() {
        let (_, title, _) = draw_row("en-US", 400.0);
        assert!(
            title.left() < 40.0,
            "a left to right header keeps its title against the left edge: {title:?}"
        );
    }
}
