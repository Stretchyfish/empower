# Empower — Agent Instructions

## 1. Project philosophy

Empower is an open-source visual programming engine designed to make complex programming intuitive and accessible without sacrificing flexibility, performance or correctness.

Prioritize the following:

- Simplicity over unnecessary abstraction.
- Maintainability over short-term development speed.
- Architectural consistency over isolated improvements.
- Correctness and stability over feature quantity.
- Intuitive user experience.
- Readable, self-explanatory code.

Code quality matters more than the amount of code produced.

## 2. Architecture

Empower is organized into three primary crates:

- `empower-engine`: Core library responsible for graphs, assets, projects, compilation, execution and exporting.
- `empower-studio`: Visual development environment responsible for editing, visualization and user interaction.
- `empower-application`: Standalone runtime responsible for executing exported Empower projects.

### Architectural rules

- Maintain clear separation of responsibilities between crates.
- Keep editor-specific functionality out of the core engine.
- Keep runtime execution independent of Empower Studio.
- Maintain a single source of truth for shared functionality.
- Reuse existing systems rather than introducing competing implementations.
- Do not introduce circular dependencies.
- Reserve crate root modules (`src/lib.rs`) for primary core subsystems; place sub-features and supporting modules inside their owning subsystem (or `utility` for general-purpose helpers).
- Obtain explicit approval before adding a new top-level module to a crate root.
- Obtain explicit approval before making fundamental architectural changes.

## 3. Development principles

- Investigate existing implementations before writing new code.
- Follow established Rust idioms and project conventions.
- Prefer straightforward solutions over speculative abstractions.
- Avoid code duplication.
- Avoid introducing dependencies unless clearly justified.
- Do not silently suppress or ignore errors.
- Avoid unnecessary allocations and cloning in performance-sensitive code.
- Keep changes focused on the assigned task.
- Do not perform unrelated refactoring.

If existing architectural problems are discovered outside the assigned scope, report them separately.

### Code readability and documentation

- Code should, wherever reasonably possible, be self-explanatory and understandable without requiring comments.
- Use meaningful and descriptive names for variables, functions, types and modules.
- Avoid abbreviations in names; use full, explicit words unless an abbreviation is strictly necessary.
- Prefer clear control flow and explicit intent over clever or overly compact implementations.
- Prefer small, focused functions with clearly defined responsibilities.
- If code requires extensive comments to explain what it does, consider simplifying the implementation first.
- Comments should primarily explain why a decision was made, rather than describe what the code does.
- Use comments where necessary to explain non-obvious algorithms, architectural decisions, constraints, invariants, workarounds and unexpected behavior.
- Avoid redundant comments that merely restate the code.
- Maintain appropriate documentation for public APIs and complex systems.

Readability should not come at the expense of correctness or necessary performance optimizations. Where complexity is unavoidable, document the reasoning clearly.

## 4. Architectural protection

Exercise particular caution when modifying:

- Node and graph representations.
- Compiler and virtual machine.
- Execution semantics and control flow.
- Type system.
- Subgraph interfaces.
- Project and asset serialization.
- Public APIs.
- Application exporting and runtime compatibility.

Changes affecting these systems must be explicitly identified in the implementation plan.

Obtain explicit approval before adding any new compilation instructions (`Instruction` variants).

Do not introduce breaking changes or alter established execution semantics without explicit approval.

## 5. Development workflow

### Planning

Before implementing non-trivial changes:

1. Investigate the relevant code.
2. Identify existing functionality that can be reused.
3. Propose an implementation plan.
4. Identify architectural implications and potential regressions.
5. Obtain approval before implementation.

Trivial fixes may proceed directly when authorized.

### Implementation

- Implement the agreed plan.
- Add meaningful tests.
- Update affected documentation.
- Report significant deviations from the approved plan.
- Request approval if substantial architectural changes become necessary.

### Review

When performing a review, prioritize:

- Functional correctness.
- Architectural consistency.
- Maintainability.
- Code readability.
- Unnecessary complexity.
- Performance regressions.
- Error handling and edge cases.
- Backwards compatibility.
- Test coverage.
- Security implications.

When independent review subagents are available, use them for substantial changes before declaring the implementation complete.

Review agents must not modify code unless explicitly instructed.

## 6. Testing and verification

Run the relevant verification commands from the workspace root:

- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets`
- `cargo test --workspace`
- `cargo build --workspace`

Additional feature-specific or platform-specific verification may be required.

For bug fixes, add regression tests where practical.

For new features, test expected behavior, failure cases and relevant edge cases.

Do not weaken existing tests merely to make them pass.

Do not claim that functionality has been verified unless the relevant checks were actually performed.

Report any failed or skipped checks and their reasons.

### Visual verification

For UI changes in `empower-studio` or when asked to show visual output:

- Run `cargo run -p empower-studio --bin capture` to render a headless screenshot of the default studio layout (writes to `target/screenshots/studio_default.png` by default; supports `--out`, `--width`, `--height`, and `--steps`).
- To inspect custom graph or UI states, construct `EmpowerStudioApplication::new_headless()`, configure `studio_context` before drawing, and render off-screen with `egui_kittest`. Remove any temporary example or test files created solely for one-off captures before finishing.
- When visualizing a node graph for the user, leave clear horizontal and vertical spacing between nodes so they do not overlap or crowd each other and all connections between ports are easily visible.
- Open and visually inspect generated PNGs to verify layout, readability, and rendering rather than assuming they are correct.
- Embed relevant screenshot PNGs in your response when presenting visual changes or answering visual questions.

## 7. Git and parallel development

Multiple agents may work on Empower simultaneously.

- Work exclusively within the assigned branch and worktree.
- Preserve existing changes made by the maintainer or other agents. Do not discard, revert or overwrite unrelated changes without explicit approval. If existing changes conflict with the assigned task, report the conflict before proceeding.
- Never modify another agent's worktree.
- Never push directly to master.
- Never merge a pull request.
- Do not commit unrelated changes.
- Do not force-push without explicit authorization.
- Only commit, push or create pull requests when requested.
- Keep commit messages and PR descriptions concise and accurate.

### Integration

When instructed to prepare a branch for merging:

1. Fetch the latest master.
2. Incorporate upstream changes using the requested merge or rebase strategy.
3. Resolve conflicts while preserving intended functionality.
4. Investigate functional incompatibilities.
5. Reevaluate affected review findings.
6. Rerun verification.
7. Update the existing pull request.

Escalate conflicting architectural decisions rather than resolving them arbitrarily.

Final merge approval belongs to the maintainer.

## 8. Communication

Keep communication concise, technical and factual.

When completing an implementation, report:

- Summary of changes.
- Important architectural decisions.
- Deviations from the agreed plan.
- Verification results.
- Remaining concerns.
- Areas requiring maintainer review.

Distinguish verified facts from assumptions.

Do not hide uncertainty, failures or limitations.

## 9. Definition of done

A task is ready for maintainer approval when:

- The agreed requirements are satisfied.
- The implementation follows Empower's architecture.
- The code is readable and maintainable without unnecessary complexity.
- Relevant tests have been added and executed.
- Required verification passes.
- Documentation is updated where necessary.
- Valid review findings have been addressed.
- Remaining limitations are explicitly documented.

Implementation completion does not constitute permission to merge.
