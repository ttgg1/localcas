#[path = "constants.rs"]
mod constants_ui;
#[path = "examples.rs"]
mod examples_ui;
#[path = "formulas.rs"]
mod formulas_ui;
#[path = "guide.rs"]
mod guide_ui;
mod state;

use crate::render::{MathRenderer, MathStyle};

pub use state::{
    constant_copy_payloads, insert_constant_action, insert_formula_action, load_example_action,
    load_guide_example_action, BrowserAction, BrowserState, BrowserTab, ConstantCopyPayloads,
    ConstantsLoadState, FormulaCalculationRequest, FormulaEditor, GuideSectionSelection,
};

#[cfg(test)]
use crate::app::typst::TypstOutcome;
#[cfg(test)]
use crate::formulas::{self, formula_insert_input, Formula, FormulaVariable};
#[cfg(test)]
use crate::help::examples::{self, ExampleCategory};
#[cfg(test)]
use std::path::PathBuf;
#[cfg(test)]
use {
    constants_ui::{constant_detail_ui, constant_row},
    examples_ui::example_row,
    formulas_ui::{formula_detail_ui, formula_row, reconcile_typst_outcome},
    guide_ui::guide_section_row,
};

const FORMULA_TYPST_ID: u64 = 1;
const TYPST_CONVERTING_STATUS: &str = "Converting formula to Typst…";
const EXAMPLE_ROW_HEIGHT: f32 = 96.0;
const FORMULA_ROW_HEIGHT: f32 = 52.0;
const CONSTANT_ROW_HEIGHT: f32 = 68.0;
const GUIDE_ROW_HEIGHT: f32 = 56.0;

/// Shared no-results state used by every browser tab. Returns `true` when
/// the user clicks the Clear filters action; callers reset their tab filters.
pub(super) fn no_results_ui(ui: &mut egui::Ui, message: &str) -> bool {
    ui.add_space(8.0);
    ui.add(egui::Label::new(egui::RichText::new(message).weak()).wrap());
    ui.add_space(4.0);
    ui.button("Clear filters").clicked()
}

/// Render the non-modal, resizable Examples, Formulas, Constants & Guide browser.
///
/// Pure state changes and actions are collected in [`BrowserAction`]; the
/// caller applies input loading to the main editor after the frame.
pub fn browser_window_ui(
    ctx: &egui::Context,
    state: &mut BrowserState,
    renderer: &mut MathRenderer,
    math_style: &MathStyle,
) -> BrowserAction {
    let mut action = BrowserAction::default();
    if !state.open {
        return action;
    }
    for outcome in state.typst.poll(ctx) {
        formulas_ui::reconcile_typst_outcome(&mut state.status_message, &outcome);
    }
    let mut open = true;
    egui::Window::new("Examples, Formulas, Constants & Guide")
        .id(egui::Id::unique("localcas-browser-window"))
        .open(&mut open)
        .resizable(true)
        .collapsible(false)
        .default_size([1080.0, 660.0])
        .min_size([720.0, 440.0])
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut state.tab, BrowserTab::Examples, "Examples");
                ui.selectable_value(&mut state.tab, BrowserTab::Formulas, "Formulas");
                ui.selectable_value(&mut state.tab, BrowserTab::Constants, "Constants");
                ui.selectable_value(&mut state.tab, BrowserTab::Guide, "Guide");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if state.tab == BrowserTab::Formulas
                        && state.editor.is_none()
                        && ui
                            .button("Add formula")
                            .on_hover_text("Create a custom formula saved in formulas.json")
                            .clicked()
                    {
                        state.begin_add_formula();
                    }
                });
            });
            ui.separator();

            match state.tab {
                BrowserTab::Examples => examples_ui::example_tab_ui(ui, state, &mut action),
                BrowserTab::Formulas => {
                    if state.editor.is_some() {
                        let editor_action = {
                            let editor = state.editor.as_mut().expect("editor is present");
                            formulas_ui::editor_ui(ui, editor, renderer, math_style)
                        };
                        if editor_action.cancel {
                            state.cancel_editor();
                        } else if editor_action.save {
                            state.save_editor();
                        }
                    } else {
                        formulas_ui::formula_tab_ui(ui, state, renderer, math_style, &mut action);
                    }
                }
                BrowserTab::Constants => {
                    constants_ui::constants_tab_ui(ui, state, renderer, math_style, &mut action);
                }
                BrowserTab::Guide => {
                    guide_ui::guide_tab_ui(ui, state, &mut action);
                }
            }
        });
    if !open || action.close {
        state.open = false;
        state.cancel_delete_formula();
    }
    action
}

#[cfg(test)]
mod tests;
