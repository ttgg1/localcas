//! App-level routing for Formula Workbench calculations. Synthetic request ids
//! keep inline formula evaluations out of history/session state and route their
//! results back to the selected formula workbench.

use crate::cas::BackendResult;

use super::browser::FormulaCalculationRequest;
use super::{compiled_from_lowered, LocalCasApp};

/// Synthetic request-id base kept apart from history entry ids and plot
/// resample ids.
pub(super) const FORMULA_REQUEST_ID_BASE: u64 = 1 << 62;

/// Mapping for one workbench calculation request currently in flight.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FormulaCalculationRoute {
    pub request_id: u64,
    pub formula_id: String,
    pub token: u64,
}

fn diagnostics_message(diagnostics: Vec<crate::mathlang::diagnostics::Diagnostic>) -> String {
    let message = diagnostics
        .into_iter()
        .map(|diagnostic| match diagnostic.hint {
            Some(hint) => format!("{} ({hint})", diagnostic.message),
            None => diagnostic.message,
        })
        .collect::<Vec<_>>()
        .join("; ");
    if message.trim().is_empty() {
        "could not lower formula expression".to_string()
    } else {
        message
    }
}

impl LocalCasApp {
    pub(super) fn submit_formula_calculation(&mut self, request: FormulaCalculationRequest) {
        let FormulaCalculationRequest {
            formula_id,
            token,
            input,
        } = request;
        let lowered = match self.lower_input_active(&input) {
            Ok(lowered) => lowered,
            Err(diagnostics) => {
                self.browser.apply_formula_workbench_error(
                    &formula_id,
                    token,
                    diagnostics_message(diagnostics),
                );
                return;
            }
        };
        let compiled = compiled_from_lowered(lowered);
        if compiled.kind != crate::mathlang::CalculationKind::Expression {
            self.browser.apply_formula_workbench_error(
                &formula_id,
                token,
                "Formula workbench expression must evaluate to a single scalar value.".to_string(),
            );
            return;
        }
        let request_id = self.next_formula_request_id;
        self.next_formula_request_id = self.next_formula_request_id.wrapping_add(1);
        if self.next_formula_request_id == 0 {
            self.next_formula_request_id = FORMULA_REQUEST_ID_BASE;
        }
        self.formula_calculation_routes.insert(
            request_id,
            FormulaCalculationRoute {
                request_id,
                formula_id,
                token,
            },
        );
        let backend_request =
            crate::cas::request_from_compiled(request_id, &compiled, None, None, None);
        self.bridge.submit(backend_request);
    }

    pub(super) fn apply_formula_calculation_outcome(
        &mut self,
        route: FormulaCalculationRoute,
        outcome: Result<BackendResult, String>,
    ) {
        match outcome {
            Ok(result) if result.ok => {
                let text = result.text.unwrap_or_default();
                let latex = result.latex.filter(|value| !value.trim().is_empty());
                let stdout = result.stdout;
                let display_text = if !text.trim().is_empty() {
                    text
                } else if let Some(latex) = latex.as_deref() {
                    latex.to_string()
                } else {
                    stdout
                };
                let _ = self.browser.apply_formula_workbench_success(
                    &route.formula_id,
                    route.token,
                    display_text,
                    latex,
                );
            }
            Ok(result) => {
                let error_label = self.registry.error_label(self.active_backend);
                let message = result
                    .error
                    .map(|error| error.message)
                    .filter(|message| !message.trim().is_empty())
                    .unwrap_or_else(|| error_label.to_string());
                let _ = self.browser.apply_formula_workbench_error(
                    &route.formula_id,
                    route.token,
                    message,
                );
            }
            Err(message) => {
                let _ = self.browser.apply_formula_workbench_error(
                    &route.formula_id,
                    route.token,
                    message,
                );
            }
        }
    }

    pub(super) fn apply_formula_calculation_cancelled(&mut self, route: FormulaCalculationRoute) {
        let _ = self.browser.apply_formula_workbench_error(
            &route.formula_id,
            route.token,
            "Formula calculation cancelled.".to_string(),
        );
    }

    pub(super) fn cancel_formula_calculations_on_backend_switch(&mut self) {
        let routes = std::mem::take(&mut self.formula_calculation_routes);
        for route in routes.into_values() {
            self.apply_formula_calculation_cancelled(route);
        }
    }
}

#[cfg(test)]
#[path = "formula_integration_tests.rs"]
mod tests;
