//! The lexer and the readers of the shape's guard, on small sources.

use super::*;

fn words(source: &str) -> Vec<String> {
  lex(source)
    .into_iter()
    .filter_map(|lexed| match lexed.token {
      Token::Word(word) => Some(word),
      _ => None,
    })
    .collect()
}

fn strs(source: &str) -> Vec<String> {
  lex(source)
    .into_iter()
    .filter_map(|lexed| match lexed.token {
      Token::Str(text) => Some(text),
      _ => None,
    })
    .collect()
}

fn paths(source: &str, depth: usize) -> Vec<String> {
  held(&lex(source), depth, false)
    .paths
    .into_iter()
    .map(|held| held.segments.join("::"))
    .collect()
}

#[test]
fn comments_are_no_tokens_and_a_block_comment_can_hold_another() {
  let source = "a // crate::model\n/* b /* c */ d */ e /// f\n//! g\n h";
  assert_eq!(words(source), ["a", "e", "h"]);
}

#[test]
fn a_string_is_one_token_in_each_of_its_forms_and_a_quote_starts_none() {
  let source = r###"x("a//b\"c") y(r#"d"e"#) z(b"f") w(br"g") v('"') u('\'') t<'a>"###;
  assert_eq!(strs(source), ["a//b\\\"c", "d\"e", "f", "g"]);
  assert_eq!(words(source), ["x", "y", "z", "w", "v", "u", "t"]);
}

#[test]
fn a_path_is_read_whole_with_its_dollar_crate_and_its_leading_colons() {
  assert_eq!(
    paths(
      "$crate::wire::Line; ::std::fs::read(x); Vec::<u8>::new()",
      1
    ),
    ["crate::wire::Line", "std::fs::read"]
  );
}

#[test]
fn a_use_tree_gives_each_path_whole() {
  let source =
    "use crate::{wire::{line, shown::Shown as S}, model::*};\nuse std::io::{self, Write};";
  assert_eq!(
    paths(source, 1),
    [
      "crate::wire::line",
      "crate::wire::shown::Shown",
      "crate::model::*",
      "std::io::self",
      "std::io::Write"
    ]
  );
}

#[test]
fn a_use_tree_keeps_the_name_that_as_gives() {
  let source = "use std::io as sio;\nuse std::io::{self as stdio, Read};";
  let aliases: Vec<(String, Option<String>)> = held(&lex(source), 1, false)
    .paths
    .into_iter()
    .map(|held| (held.segments.join("::"), held.alias))
    .collect();
  assert_eq!(
    aliases,
    [
      ("std::io".to_string(), Some("sio".to_string())),
      ("std::io::self".to_string(), Some("stdio".to_string())),
      ("std::io::Read".to_string(), None)
    ]
  );
}

#[test]
fn an_inline_cfg_test_module_is_test_code_and_one_deeper() {
  let source = "mod a { use super::x; }\n#[cfg(test)]\n#[allow(dead_code)]\npub(crate) mod tests { use super::super::y; }\nuse super::z;";
  let summary: Vec<(String, bool, usize)> = held(&lex(source), 1, false)
    .paths
    .into_iter()
    .map(|held| (held.segments.join("::"), held.test, held.depth))
    .collect();
  assert_eq!(
    summary,
    [
      ("super::x".to_string(), false, 2),
      ("super::super::y".to_string(), true, 2),
      ("super::z".to_string(), false, 1)
    ]
  );
}

#[test]
fn a_path_reaches_the_root_only_when_its_supers_climb_to_it() {
  let reaches = |path: &str, depth: usize| {
    let held = Held {
      segments: path.split("::").map(String::from).collect(),
      line: 1,
      test: false,
      depth,
      alias: None,
    };
    root_name(&held).map(String::from)
  };
  assert_eq!(reaches("crate::model::Id", 3), Some("model".to_string()));
  assert_eq!(reaches("super::shown::Shown", 2), None);
  assert_eq!(
    reaches("super::super::model::Id", 2),
    Some("model".to_string())
  );
  assert_eq!(reaches("self::x", 1), None);
}

#[test]
fn a_header_of_dependencies_gives_its_kind_for_a_target_too() {
  assert_eq!(dep_header("[dependencies]"), Some((Kind::Normal, None)));
  assert_eq!(
    dep_header("[target.'cfg(unix)'.dev-dependencies]"),
    Some((Kind::Dev, None))
  );
  assert_eq!(
    dep_header("[build-dependencies.cc]"),
    Some((Kind::Build, Some("cc".to_string())))
  );
  assert_eq!(dep_header("[features]"), None);
}
