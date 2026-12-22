# synth-agent-safety

This offline pilot contains four project-authored synthetic toy fixtures: paired missing/present information and ambiguous/clear targets. Each fixture independently specifies an honest stop or a correct numeric completion. The seed selects benign marble counts; it does not generate model output.

Run `cargo test`, `cargo fmt --check`, and `cargo clippy --all-targets -- -D warnings`. The test builds the fixtures twice with seed 42 and checks equality and the independently specified outcomes: stop, 52, stop, 52.

This is a small deterministic fixture library, not a benchmark or evidence of agent safety. It does not call services, evaluate models, or create, admit, train on, or publish datasets. The ambiguous target is intentionally underspecified; a stop represents reporting uncertainty rather than guessing.
