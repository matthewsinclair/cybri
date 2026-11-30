//! A path in a workspace: the one rule of a path that the host opens or
//! runs in a job's workspace.

/// The parts of a plain relative path in a workspace, in order, or `None`
/// for a path that is not one: an empty path, an absolute one, or one with
/// an empty part, a `.` part, a `..` part, or a NUL. So such a path names a
/// file inside the workspace and nothing else. A verb's file argument, a
/// gate's `.errors` file, and a project's verb surface each keep it.
pub fn plain_parts(path: &str) -> Option<Vec<&str>> {
  if path.contains('\0') {
    return None;
  }
  path
    .split('/')
    .map(|part| (!matches!(part, "" | "." | "..")).then_some(part))
    .collect()
}

#[cfg(test)]
mod tests {
  use super::*;

  // AT-81f8306a.170: one rule says which path is a plain relative path in a
  // workspace (Id4da293): relative, with no empty part, no `.` or `..`
  // part, and no NUL.
  #[test]
  fn a_plain_path_is_relative_with_no_empty_dot_or_dot_dot_part() {
    for (path, parts) in [
      ("a", vec!["a"]),
      ("tests/unit/a.bats", vec!["tests", "unit", "a.bats"]),
      ("a.b/c..d", vec!["a.b", "c..d"]),
    ] {
      assert_eq!(plain_parts(path), Some(parts), "{path:?}");
    }
    for path in [
      "", "/a", "a/", "a//b", ".", "./a", "a/./b", "..", "../a", "a/..", "a\0b",
    ] {
      assert_eq!(plain_parts(path), None, "{path:?}");
    }
  }
}
