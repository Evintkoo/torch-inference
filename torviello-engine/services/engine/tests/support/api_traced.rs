// Copyright (c) 2026 Torviello.
//! A real traced `TorchScript` module built in the test, for tests that need a
//! model whose output differs from the bundled one.

/// A real traced `TorchScript` module: `build` maps the model input to its output.
#[must_use]
pub fn traced(example: &[i64], build: impl Fn(&tch::Tensor) -> tch::Tensor) -> Vec<u8> {
    let input = tch::Tensor::zeros(example, (tch::Kind::Float, tch::Device::Cpu));
    let module = tch::CModule::create_by_tracing("Traced", "forward", &[input], &mut |inputs| {
        vec![build(&inputs[0])]
    })
    .expect("trace");
    let path = std::env::temp_dir().join(format!("torviello-traced-{}.pt", uuid::Uuid::new_v4()));
    module.save(&path).expect("save");
    let bytes = std::fs::read(&path).expect("read");
    std::fs::remove_file(path).expect("cleanup");
    bytes
}
