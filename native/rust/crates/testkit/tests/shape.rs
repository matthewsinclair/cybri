//! `AT-38ddb56e.1` / `AC-38ddb56e.1`: the guard of the shape's rules (design
//! section 20) over this workspace, and its controls. Each control plants
//! one breach, or a thing that is no breach, in a directory of its own, and
//! asserts the exact list that the guard gives. The line of each breach is
//! found in the planted text.

use testkit::dir::{TestDir, write};
use testkit::shape::{cywkr_breaches, module_breaches, ruled_modules, testing_breaches};

/// The crate root of a planted cybrisvcs, with six of the shape's modules.
const LIB: &str =
  "pub mod fatline;\npub mod host;\npub mod job;\npub mod lens;\npub mod model;\npub mod wire;\n";

/// A planted cybrisvcs: its `src/lib.rs`, each file given by its path below
/// `src/` and its text, and an empty root file for each ruled module whose
/// root file the files do not give, as cybrisvcs has one for each.
fn planted(name: &str, lib: &str, files: &[(&str, &str)]) -> TestDir {
  let dir = planted_exactly(name, lib, files);
  for module in ruled_modules() {
    let roots = [format!("{module}.rs"), format!("{module}/mod.rs")];
    if !files
      .iter()
      .any(|(path, _)| roots.iter().any(|root| root == path))
    {
      write(&dir.path().join("src").join(&roots[0]), "");
    }
  }
  dir
}

/// A planted cybrisvcs with its `src/lib.rs` and the files given, and no
/// other file.
fn planted_exactly(name: &str, lib: &str, files: &[(&str, &str)]) -> TestDir {
  let dir = TestDir::new(&format!("shape-{name}"));
  write(&dir.path().join("src").join("lib.rs"), lib);
  for (path, text) in files {
    write(&dir.path().join("src").join(path), text);
  }
  dir
}

/// The line of the text, from 1, that holds the needle.
fn line_of(text: &str, needle: &str) -> usize {
  text
    .lines()
    .position(|line| line.contains(needle))
    .map(|at| at + 1)
    .unwrap_or_else(|| panic!("no line holds {needle}"))
}

#[test]
fn this_workspace_keeps_the_shapes_rules() {
  let found = testkit::shape::shape_breaches();
  assert!(
    found.is_empty(),
    "the shape's rules are broken:\n{}",
    found.join("\n")
  );
}

#[test]
fn a_module_that_the_rules_do_not_name_fails_the_guard() {
  let lib = format!("{LIB}pub mod extra;\n");
  let dir = planted("extra-module", &lib, &[]);
  assert_eq!(
    module_breaches(dir.path()),
    [format!(
      "src/lib.rs:{}: cybrisvcs has the module extra, which the shape's rules do not name",
      line_of(&lib, "extra")
    )]
  );
}

#[test]
fn a_file_of_wire_that_names_another_module_fails_the_guard() {
  let text = "//! wire.\n\nuse crate::model::Id;\n";
  let dir = planted("wire-names-model", LIB, &[("wire.rs", text)]);
  assert_eq!(
    module_breaches(dir.path()),
    [format!(
      "src/wire.rs:{}: wire names model",
      line_of(text, "crate::model")
    )]
  );
}

#[test]
fn supers_that_climb_to_the_root_name_a_module_and_fewer_name_the_module_itself() {
  let text = "use super::shown::Shown;\nuse super::super::job::Run;\n";
  let dir = planted("wire-supers", LIB, &[("wire/line.rs", text)]);
  assert_eq!(
    module_breaches(dir.path()),
    [format!(
      "src/wire/line.rs:{}: wire names job",
      line_of(text, "job")
    )]
  );
}

#[test]
fn a_use_group_names_each_module_in_it() {
  let text = "use crate::{wire::Line, lens::Tap};\n";
  let dir = planted("model-group", LIB, &[("model.rs", text)]);
  assert_eq!(
    module_breaches(dir.path()),
    [format!(
      "src/model.rs:{}: model names lens",
      line_of(text, "lens")
    )]
  );
}

#[test]
fn lens_names_model_and_wire_and_no_other_module() {
  let text = "use crate::model::Counts;\nuse crate::wire::Line;\nfn f() -> crate::job::Run {\n  todo!()\n}\n";
  let dir = planted("lens-names-job", LIB, &[("lens/tap.rs", text)]);
  assert_eq!(
    module_breaches(dir.path()),
    [format!(
      "src/lens/tap.rs:{}: lens names job",
      line_of(text, "crate::job")
    )]
  );
}

#[test]
fn a_path_in_a_string_counts_and_a_path_in_a_comment_does_not() {
  let text = "//! [`crate::fatline`] and crate::host.\n/* crate::job */\nuse crate::wire::shown;\nconst A: &str = \"crate::model::Id\";\n";
  let dir = planted("wire-string", LIB, &[("wire/budget.rs", text)]);
  assert_eq!(
    module_breaches(dir.path()),
    [format!(
      "src/wire/budget.rs:{}: wire names model",
      line_of(text, "\"crate::model")
    )]
  );
}

#[test]
fn a_glob_of_the_root_and_a_name_at_the_root_fail_the_guard() {
  let text = "use super::*;\nuse crate::Helper;\n";
  let dir = planted("wire-glob", LIB, &[("wire.rs", text)]);
  assert_eq!(
    module_breaches(dir.path()),
    [
      format!(
        "src/wire.rs:{}: wire names each name at the crate's root, by a glob",
        line_of(text, "super::*")
      ),
      format!(
        "src/wire.rs:{}: wire names crate::Helper, which is not one of the shape's modules",
        line_of(text, "Helper")
      )
    ]
  );
}

#[test]
fn a_file_of_model_that_does_io_fails_the_guard_and_a_function_named_stdout_does_not() {
  let text = "use std::{env, io::Read};\nfn a() {\n  let _ = std::fs::read(\"x\");\n}\nfn b() {\n  let _ = std::io::stdout();\n}\nfn c() {\n  let _ = std::time::Instant::now();\n}\nfn d() {\n  println!(\"x\");\n}\nfn stdout() {}\n";
  let dir = planted("model-io", LIB, &[("model/run.rs", text)]);
  let at = |needle: &str| line_of(text, needle);
  assert_eq!(
    module_breaches(dir.path()),
    [
      format!(
        "src/model/run.rs:{}: model does I/O: std::env",
        at("std::{env")
      ),
      format!(
        "src/model/run.rs:{}: model does I/O: std::fs",
        at("std::fs")
      ),
      format!(
        "src/model/run.rs:{}: model does I/O: io::stdout",
        at("io::stdout")
      ),
      format!(
        "src/model/run.rs:{}: model does I/O: Instant::now",
        at("Instant")
      ),
      format!(
        "src/model/run.rs:{}: model does I/O: println!",
        at("println")
      )
    ]
  );
}

/// A test module's `use super::*` reaches its own module, not the root, so
/// it names nothing: cc's note when it signed the rules.
#[test]
fn test_code_of_wire_may_do_io_and_other_code_may_not() {
  let tests = "use super::*;\nuse std::fs;\n";
  let wire = "#[cfg(test)]\nmod checks {\n  use std::fs;\n}\n#[cfg(not(test))]\nmod live {\n  use std::net;\n}\n";
  let dir = planted(
    "wire-test-io",
    LIB,
    &[("wire/tests.rs", tests), ("wire.rs", wire)],
  );
  assert_eq!(
    module_breaches(dir.path()),
    [format!(
      "src/wire.rs:{}: wire does I/O: std::net",
      line_of(wire, "std::net")
    )]
  );
}

#[test]
fn a_dependency_of_cywkr_fails_the_guard_and_testkit_in_its_dev_dependencies_does_not() {
  let manifest = "[package]\nname = \"cywkr\"\n\n[dependencies]\nserde = \"1\"\n\n[target.'cfg(unix)'.dependencies]\nlibc = \"0.2\"\n\n[build-dependencies]\ncc = \"1\"\n\n[dev-dependencies]\ntestkit = { path = \"../testkit\" }\ntempfile = \"3\"\n";
  assert_eq!(
    cywkr_breaches(manifest),
    [
      "[dependencies] has serde: cywkr uses only std",
      "[target.'cfg(unix)'.dependencies] has libc: cywkr uses only std",
      "[build-dependencies] has cc: cywkr uses only std",
      "[dev-dependencies] has tempfile: cywkr uses only std"
    ]
  );
}

#[test]
fn an_empty_table_of_dependencies_is_no_breach() {
  let manifest = "[dependencies]\n\n[lints.rust]\nunsafe_code = \"forbid\"\n";
  assert_eq!(cywkr_breaches(manifest), Vec::<String>::new());
}

#[test]
fn turning_on_cybrisvcs_testing_outside_the_dev_dependencies_fails_the_guard() {
  let manifest = "[dependencies]\ncybrisvcs = { path = \"../cybrisvcs\", features = [\"testing\"] }\n\n[dependencies.other]\npath = \"x\"\n\n[build-dependencies.cybrisvcs]\npath = \"../cybrisvcs\"\nfeatures = [\n  \"testing\",\n]\n\n[target.'cfg(unix)'.dependencies]\ncybrisvcs.features = ['testing']\n\n[dev-dependencies]\ncybrisvcs = { path = \"../cybrisvcs\", features = [\"testing\"] }\n\n[features]\ndefault = [\"cybrisvcs/testing\"]\n";
  let why = "turns on cybrisvcs's feature testing, which only a dev dependency may turn on";
  assert_eq!(
    testing_breaches(manifest),
    [
      format!("[dependencies] {why}"),
      format!("[build-dependencies.cybrisvcs] {why}"),
      format!("[target.'cfg(unix)'.dependencies] {why}"),
      "[features] turns on cybrisvcs's feature testing: default = [\"cybrisvcs/testing\"]"
        .to_string()
    ]
  );
}

#[test]
fn a_ruled_module_declared_inline_or_with_path_fails_the_guard() {
  let lib = LIB
    .replace(
      "pub mod wire;\n",
      "pub mod wire {\n  use crate::job::Run;\n}\n",
    )
    .replace(
      "pub mod lens;\n",
      "#[path = \"filters.rs\"]\npub mod lens;\n",
    );
  let dir = planted("inline-and-path", &lib, &[]);
  assert_eq!(
    module_breaches(dir.path()),
    [
      format!(
        "src/lib.rs:{}: cybrisvcs declares lens with #[path], so the guard cannot read the file that rustc compiles",
        line_of(&lib, "pub mod lens")
      ),
      format!(
        "src/lib.rs:{}: cybrisvcs declares wire inline, so the guard cannot read it",
        line_of(&lib, "pub mod wire")
      )
    ]
  );
}

#[test]
fn a_ruled_module_with_no_file_or_no_declaration_fails_the_guard() {
  let lib = LIB.replace("pub mod model;\n", "");
  let dir = planted_exactly("no-file", &lib, &[("lens.rs", ""), ("wire/line.rs", "")]);
  assert_eq!(
    module_breaches(dir.path()),
    [
      "src/lib.rs: cybrisvcs declares no module model, which a rule of the shape holds".to_string(),
      format!(
        "src/lib.rs:{}: cybrisvcs declares wire, and the guard finds no src/wire.rs or src/wire/mod.rs",
        line_of(&lib, "pub mod wire")
      )
    ]
  );
}

#[test]
fn rustix_and_the_unix_modules_of_std_for_files_and_processes_are_io() {
  let text = "use rustix::fs::open;\nuse std::os::unix::fs::symlink;\nfn f() {\n  let _ = std::os::unix::process::parent_id();\n}\nuse std::os::unix::ffi::OsStrExt;\n";
  let dir = planted("wire-rustix", LIB, &[("wire/sys.rs", text)]);
  assert_eq!(
    module_breaches(dir.path()),
    [
      format!(
        "src/wire/sys.rs:{}: wire does I/O: rustix",
        line_of(text, "rustix")
      ),
      format!(
        "src/wire/sys.rs:{}: wire does I/O: std::os::unix::fs",
        line_of(text, "unix::fs")
      ),
      format!(
        "src/wire/sys.rs:{}: wire does I/O: std::os::unix::process",
        line_of(text, "unix::process")
      )
    ]
  );
}

#[test]
fn a_glob_or_an_alias_of_std_io_is_io_and_its_self_is_not() {
  let text = "use std::io::*;\nuse std::io as sio;\nuse std::io::{self, Read};\n";
  let dir = planted("model-io-glob", LIB, &[("model/codec.rs", text)]);
  assert_eq!(
    module_breaches(dir.path()),
    [
      format!(
        "src/model/codec.rs:{}: model does I/O: a glob of std::io",
        line_of(text, "io::*")
      ),
      format!(
        "src/model/codec.rs:{}: model does I/O: std::io as sio",
        line_of(text, "sio")
      )
    ]
  );
}

#[test]
fn a_renamed_cybrisvcs_and_the_workspaces_own_dependencies_are_read() {
  let manifest = "[dependencies]\nsvcs = { package = \"cybrisvcs\", path = \"../cybrisvcs\", features = [\"testing\"] }\n\n[ features ]\nt = [\"svcs/testing\"]\n\n[workspace.dependencies]\ncybrisvcs = { path = \"crates/cybrisvcs\", features = [\"testing\"] }\n";
  let why = "turns on cybrisvcs's feature testing, which only a dev dependency may turn on";
  assert_eq!(
    testing_breaches(manifest),
    [
      format!("[dependencies] {why}"),
      format!("[workspace.dependencies] {why}"),
      "[features] turns on cybrisvcs's feature testing: t = [\"svcs/testing\"]".to_string()
    ]
  );
}
