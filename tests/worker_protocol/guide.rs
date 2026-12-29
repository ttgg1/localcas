use crate::support::*;
use localcas::help::all_guide_examples;
use localcas::mathlang::CalculationKind;
use localcas::sage::protocol::{EvalKind, Request};

#[test]
fn all_guide_examples_evaluate_sequentially_in_one_worker() {
    let examples = all_guide_examples();
    assert!(
        examples.len() >= 26,
        "expected at least two examples per guide topic, got {}",
        examples.len()
    );

    let mut worker = Worker::spawn();
    let dir = std::env::temp_dir().join(format!("localcas-guide-worker-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);

    for (index, example) in examples.iter().enumerate() {
        let compiled = localcas::mathlang::compile(&example.input).unwrap_or_else(|diags| {
            panic!(
                "guide example {} `{}` failed to compile: {diags:?}",
                example.id, example.input
            )
        });
        let (kind, name) = match &compiled.kind {
            CalculationKind::Expression => (EvalKind::Expression, None),
            CalculationKind::Assignment { name } | CalculationKind::Constant { name } => {
                (EvalKind::Assignment, Some(name.clone()))
            }
            CalculationKind::Plot => (EvalKind::Plot, None),
            CalculationKind::RawSage => (EvalKind::Raw, None),
        };
        let plot_path = (kind == EvalKind::Plot).then(|| {
            let path = dir.join(format!("guide-plot-{index}.png"));
            let _ = std::fs::remove_file(&path);
            path
        });
        let plot_params = (kind == EvalKind::Plot)
            .then(|| {
                localcas::plot::plot_spec_from_input(&example.input, &[])
                    .ok()
                    .map(|spec| spec.parameter_defaults())
            })
            .flatten()
            .filter(|params| !params.is_empty());
        let response = worker.send(&Request::Eval {
            id: 40000u64 + index as u64,
            kind,
            code: compiled.sage_code.clone(),
            name,
            plot_path: plot_path
                .as_ref()
                .map(|path| path.to_string_lossy().into_owned()),
            plot_style: None,
            plot_params,
            replay: false,
        });
        let outcome = expect_result(response);
        assert!(
            outcome.ok,
            "guide example {} `{}` (sage `{}`) failed in worker: {:?}",
            example.id, example.input, compiled.sage_code, outcome.error
        );
        if let Some(path) = plot_path {
            assert_eq!(
                outcome.image_path.as_deref(),
                Some(path.to_string_lossy().as_ref()),
                "guide plot example {} did not report image path",
                example.id
            );
            assert!(
                path.is_file(),
                "guide plot example {} did not write an image",
                example.id
            );
            let bytes = std::fs::read(&path).expect("guide plot image readable");
            assert!(
                bytes.starts_with(&[0x89, b'P', b'N', b'G']),
                "guide plot example {} did not produce PNG magic bytes",
                example.id
            );
        }
    }

    let _ = std::fs::remove_dir_all(&dir);
}
