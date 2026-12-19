# Contributing

1. Fork and create a branch.
2. `cargo fmt`, `cargo clippy` and `cargo test` must pass.
3. Save-safety changes need tests that use temporary directories. Never test against real game saves.
4. Keep code self-explanatory; avoid explanatory comments.
5. Open a pull request describing the change and how it was tested.

New game support goes through the `GameAdapter` trait; do not add game-specific logic to the profile or transaction engine.
