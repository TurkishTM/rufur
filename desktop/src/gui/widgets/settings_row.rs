//! The label/control row shared by the settings dialog and the open dialog's
//! option sections.
//!
//! Every row is two cells: a label column and a control column. In a
//! right-to-left locale the cells are added in the opposite order and both get
//! an exact width, so the label sits at the right edge, the control starts
//! immediately to its left and the leftover space stays at the far left. That
//! makes the Arabic dialog an exact mirror of the English one.

use egui::{Align, Layout, Ui, vec2};
use unic_langid::LanguageIdentifier;

/// Column widths and direction shared by every settings row.
#[derive(Clone, Copy)]
pub struct RowLayout {
    pub rtl: bool,
    pub label_width: f32,
    pub value_width: f32,
}

/// One settings dialog row: a label cell and a control cell, each given an
/// exact width so the rows span the dialog instead of shrinking into a corner.
///
/// egui lays a horizontal row out left to right, so in a right-to-left locale
/// the control has to be added first for the pair to read right to left.
pub fn preference_row(
    ui: &mut Ui,
    layout: RowLayout,
    label: impl FnOnce(&mut Ui),
    control: impl FnOnce(&mut Ui),
) {
    let mut label = Some(label);
    let mut control = Some(control);
    let control_align = if layout.rtl { Align::Max } else { Align::Min };
    // The label column sits at the outer edge of the row: the right in a
    // right-to-left locale, the left in a left-to-right one. Without this the
    // label was right-aligned in English too, hard against the control column,
    // which is not how an English settings dialog reads.
    let label_align = if layout.rtl { Align::Max } else { Align::Min };
    ui.horizontal_top(|ui| {
        let mut draw_label = |ui: &mut Ui| {
            ui.allocate_ui_with_layout(
                vec2(layout.label_width, 0.0),
                Layout::top_down(label_align),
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
                vec2(layout.value_width, 0.0),
                Layout::top_down(control_align),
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

/// A fixed-width cell whose contents hug its right edge.
fn cell(ui: &mut Ui, width: f32, content: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(vec2(width, 0.0), Layout::top_down(Align::Max), |ui| {
        ui.set_min_width(width);
        ui.set_max_width(width);
        // A control wider than its cell (a combo box with a long value) would
        // otherwise paint past the cell and leave a clipped fragment floating
        // in the space beyond it. Clip horizontally only: the cell is allocated
        // with no height and grows as its content is added.
        let clip = ui.clip_rect();
        let left = ui.max_rect().left();
        ui.set_clip_rect(egui::Rect::from_x_y_ranges(
            left..=(left + width),
            clip.y_range(),
        ));
        content(ui);
    });
}

/// Add one row's two cells. Left to right locales get the stock order and
/// stock sizing, so nothing about them changes.
pub fn row_cells(
    ui: &mut Ui,
    layout: RowLayout,
    label: impl FnOnce(&mut Ui),
    control: impl FnOnce(&mut Ui),
) {
    if !layout.rtl {
        label(ui);
        control(ui);
        return;
    }
    let mut label = Some(label);
    let mut control = Some(control);
    cell(ui, layout.value_width, |ui| {
        if let Some(control) = control.take() {
            control(ui);
        }
    });
    cell(ui, layout.label_width, |ui| {
        if let Some(label) = label.take() {
            label(ui);
        }
    });
}

/// One row of the open dialog's option sections: a translated label and its
/// control, ending the grid row.
pub fn setting_row(
    ui: &mut Ui,
    layout: RowLayout,
    locale: &LanguageIdentifier,
    label_id: &str,
    control: impl FnOnce(&mut Ui),
) {
    row_cells(
        ui,
        layout,
        |ui| {
            ui.label(crate::gui::text(locale, label_id));
        },
        control,
    );
    ui.end_row();
}
