use super::*;
use crate::app::scheme::{apply_visuals, scheme_by_id};

#[test]
fn selected_card_stroke_uses_scheme_selection_fill() {
    egui::__run_test_ui(|ui| {
        let scheme = scheme_by_id("dark_laboratory");
        apply_visuals(ui.ctx(), &scheme);
        let stroke = selected_card_stroke(ui.visuals());
        assert_eq!(stroke.color, ui.visuals().selection.bg_fill);
    });
}

#[test]
fn rail_row_height_fits_worst_case_compact_content() {
    // Frame margins + input label + input preview + separator + result
    // preview + action row + compact failure line + vertical item spacing +
    // wrapped Next steps row + wrapped error quick-fix row.
    let worst_case = 20.0
        + 18.0
        + 60.0
        + 8.0
        + 100.0
        + 26.0
        + 16.0
        + 6.0 * 3.0
        + RAIL_NEXT_STEPS_WORST_CASE_HEIGHT
        + RAIL_ERROR_QUICK_FIX_WORST_CASE_HEIGHT;
    assert!(
        RAIL_HISTORY_ROW_HEIGHT >= worst_case,
        "rail row {RAIL_HISTORY_ROW_HEIGHT} cannot fit worst-case content {worst_case}"
    );
    assert!(RAIL_HISTORY_ROW_HEIGHT - 20.0 >= worst_case - 20.0);
}
