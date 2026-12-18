use crate::mathlang::{compile, CalculationKind};
use crate::sage::{EvalKind, EvalRequest};

use super::preview;
use super::{HistoryEntry, LocalCasApp};

/// Recall a previous non-empty input from history.
///
/// `cursor` is the index into `entries` of the currently recalled entry, or
/// `None` before recall starts. Pressing up moves toward older entries and
/// pressing down moves toward newer entries. Entries with blank input are
/// skipped. Returns the new cursor and recalled text, or `None` when there is
/// nothing to recall in that direction.
pub fn recall_history(
    entries: &[HistoryEntry],
    cursor: Option<usize>,
    up: bool,
) -> Option<(usize, String)> {
    let nonempty: Vec<usize> = entries
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| (!entry.input.trim().is_empty()).then_some(index))
        .collect();
    if nonempty.is_empty() {
        return None;
    }
    let index = match (cursor, up) {
        (None, true) => *nonempty.last()?,
        (None, false) => return None,
        (Some(cursor), true) => *nonempty.iter().rev().find(|&&index| index < cursor)?,
        (Some(cursor), false) => *nonempty.iter().find(|&&index| index > cursor)?,
    };
    Some((index, entries[index].input.clone()))
}

impl LocalCasApp {
    pub(super) fn input_card(&mut self, ui: &mut egui::Ui) {
        egui::Frame::group(ui.style())
            .inner_margin(egui::Margin::symmetric(12, 10))
            .fill(ui.visuals().faint_bg_color)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());

                preview::show_input_preview(ui, &mut self.renderer, &self.input);
                ui.add_space(6.0);

                let response = ui.add(
                    egui::TextEdit::singleline(&mut self.input)
                        .id(egui::Id::unique("localcas-input"))
                        .font(egui::TextStyle::Monospace)
                        .hint_text("Type a calculation…")
                        .desired_width(f32::INFINITY)
                        .margin(egui::Margin::symmetric(8, 6)),
                );

                if response.changed() {
                    self.history_cursor = None;
                    self.refresh_diagnostics();
                }

                let (enter_pressed, escape_pressed, up_pressed, down_pressed) = ui.input(|i| {
                    (
                        i.key_pressed(egui::Key::Enter),
                        i.key_pressed(egui::Key::Escape),
                        i.key_pressed(egui::Key::ArrowUp),
                        i.key_pressed(egui::Key::ArrowDown),
                    )
                });
                let entered = response.lost_focus() && enter_pressed;
                let focused = response.has_focus();
                let mut refocus = false;

                if entered {
                    self.submit_input();
                    refocus = true;
                } else if escape_pressed {
                    self.clear_input();
                    refocus = true;
                } else if focused && (up_pressed || down_pressed) {
                    let up = up_pressed && !down_pressed;
                    if let Some((cursor, recalled)) =
                        recall_history(&self.session.entries, self.history_cursor, up)
                    {
                        self.history_cursor = Some(cursor);
                        self.input = recalled;
                        self.refresh_diagnostics();
                    }
                    refocus = true;
                }

                if let Some(diagnostic) = self.diagnostics.first() {
                    ui.add_space(2.0);
                    ui.weak(diagnostic.message.as_str());
                    if let Some(hint) = &diagnostic.hint {
                        ui.weak(hint.as_str());
                    }
                }

                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.weak("Enter evaluate · Tab complete · F1 help · Esc clear");
                    ui.weak("Up/Down history");
                });

                if refocus || self.focus_input {
                    response.request_focus();
                    self.focus_input = false;
                }
            });
    }

    fn refresh_diagnostics(&mut self) {
        self.diagnostics = if self.input.trim().is_empty() {
            Vec::new()
        } else {
            match compile(&self.input) {
                Ok(_) => Vec::new(),
                Err(diagnostics) => diagnostics,
            }
        };
    }

    fn clear_input(&mut self) {
        self.input.clear();
        self.diagnostics.clear();
        self.history_cursor = None;
    }

    fn submit_input(&mut self) {
        let trimmed = self.input.trim().to_string();
        if trimmed.is_empty() {
            self.diagnostics.clear();
            return;
        }
        match compile(&trimmed) {
            Ok(compiled) => {
                let id = self.session.next_id;
                let plot_path = if compiled.kind == CalculationKind::Plot {
                    Some(
                        self.plot_dir
                            .join(format!("{id}.png"))
                            .to_string_lossy()
                            .into_owned(),
                    )
                } else {
                    None
                };
                let (kind, name) = match &compiled.kind {
                    CalculationKind::Expression => (EvalKind::Expression, None),
                    CalculationKind::Assignment { name } => {
                        (EvalKind::Assignment, Some(name.clone()))
                    }
                    CalculationKind::Plot => (EvalKind::Plot, None),
                    CalculationKind::RawSage => (EvalKind::Raw, None),
                };

                self.session.push_pending(id, trimmed, &compiled);
                self.bridge.submit(EvalRequest {
                    id,
                    kind,
                    code: compiled.sage_code,
                    name,
                    plot_path,
                });
                self.clear_input();
            }
            Err(diagnostics) => {
                self.diagnostics = diagnostics;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{HistoryEntry, Outcome};
    use crate::mathlang::CalculationKind;

    fn entry_with_input(id: u64, input: &str) -> HistoryEntry {
        HistoryEntry {
            id,
            input: input.to_string(),
            latex: None,
            sage_display: String::new(),
            kind: CalculationKind::Expression,
            outcome: Outcome::Value {
                latex: None,
                text: String::new(),
                stdout: String::new(),
            },
            created_at_secs: id,
        }
    }

    #[test]
    fn recall_history_cycles_nonempty_inputs() {
        let entries = vec![
            entry_with_input(1, "a = 5"),
            entry_with_input(2, "int x dx"),
            entry_with_input(3, " "),
            entry_with_input(4, "sin(x)"),
        ];
        assert_eq!(
            recall_history(&entries, None, true),
            Some((3, "sin(x)".into()))
        );
        assert_eq!(
            recall_history(&entries, Some(3), true),
            Some((1, "int x dx".into()))
        );
        assert_eq!(
            recall_history(&entries, Some(1), true),
            Some((0, "a = 5".into()))
        );
        assert_eq!(
            recall_history(&entries, Some(0), false),
            Some((1, "int x dx".into()))
        );
        assert_eq!(recall_history(&entries, Some(3), false), None);
        assert_eq!(recall_history(&[], None, true), None);
    }
}
