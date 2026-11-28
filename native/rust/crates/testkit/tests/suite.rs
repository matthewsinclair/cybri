//! testkit's one integration-test target (IN-RS-TEST-003).
//!
//! Each file under `tests/` is a module of this target, declared here by
//! `#[path]`. With `autotests = false`, cargo makes no target for a file by
//! itself, so a file that is not declared here is never compiled. The sweep
//! fails on such a file in any crate of the workspace.

// The sweep's declaration is load-bearing. Dropped from the suite, the sweep
// is never compiled and reports nothing. Do not tidy it away.
#[path = "sweep.rs"]
mod sweep;

// The controls run the checks on planted crates, and assert what each check
// finds.
#[path = "controls.rs"]
mod controls;

// The guard of the shape's rules (design section 20) over this workspace,
// and its controls.
#[path = "shape.rs"]
mod shape;
