//! Disclosure triangles that point the way the locale reads.
//!
//! egui paints the collapsed triangle pointing right, which in a right to left
//! locale points away from the text. The icon painter below mirrors it, and the
//! helper returns the stock header unchanged for every other locale.

use egui::{CollapsingHeader, IntoAtoms, Response, Ui, epaint::Shape};
use unic_langid::LanguageIdentifier;

use crate::gui::locale::is_rtl;

/// egui's own triangle, rotated the other way: a collapsed section points left
/// and an open one points down, so the tip follows the reading direction.
fn left_icon(ui: &mut Ui, openness: f32, response: &Response) {
    let visuals = ui.style().interact(response);
    let rect = egui::Rect::from_center_size(response.rect.center(), response.rect.size() * 0.75);
    let rect = rect.expand(visuals.expansion);
    // Stock egui turns from -90 degrees to 0; this turns from +90 to 0.
    let rotation = (1.0 - openness) * core::f32::consts::TAU * 0.25;
    ui.painter().add(Shape::rotated_triangle(
        rect,
        rotation,
        visuals.fg_stroke.color,
    ));
}

/// A collapsible section whose triangle points the way the locale reads.
pub fn collapsing_header<'a>(
    locale: &LanguageIdentifier,
    title: impl IntoAtoms<'a>,
) -> CollapsingHeader<'a> {
    let header = CollapsingHeader::new(title);
    if is_rtl(locale) {
        header.icon(left_icon)
    } else {
        header
    }
}
