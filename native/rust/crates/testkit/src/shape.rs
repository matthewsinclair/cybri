//! The guard of the shape's rules: design section 20 of the build spike
//! (ST1d6c2e2/38ddb56e), in the form that cc signed for AC-38ddb56e.2 on
//! 2026-11-28.
//!
//! [`module_breaches`] reads cybrisvcs's sources:
//!
//! - cybrisvcs has the modules of [`MODULES`], read from its `src/lib.rs`,
//!   and no other. lib.rs declares each module that a rule holds as a file
//!   of its own, `mod <module>;` with `src/<module>.rs` or
//!   `src/<module>/mod.rs`, and not inline or with `#[path]`, so that a
//!   clean answer says that the guard read the code that rustc compiles.
//! - wire names no other module, model names only wire, and lens names only
//!   model and wire. The files of a module are `src/<module>.rs` and each
//!   file under `src/<module>/`. A file names module M when, outside its
//!   comments, it holds a path `crate::M`, or a path `super::…::M` whose
//!   supers climb from the file's own place to the crate's root, or M in a
//!   `use` group of such a path. A module names itself freely. A string is
//!   not read apart, so a path in a string counts. A path to a name at the
//!   root that is not one of the modules, and a glob of the root, count too,
//!   because each one can reach a module that the rule keeps out.
//! - No file of model or wire does I/O, outside each `tests.rs` file and
//!   each inline `#[cfg(test)]` module. [`IO_PATHS`], [`IO_PAIRS`], and
//!   [`IO_MACROS`] say what counts, and a glob or an alias of `std::io`
//!   counts too. The traits and the types of `std::io`, eg `Read` and
//!   `Error`, are no I/O, because a caller gives the stream.
//!
//! [`cywkr_breaches`] reads cywkr's manifest: it has no dependency, no build
//! dependency, and no dependency of a target, and its dev dependencies are
//! testkit alone. [`testing_breaches`] reads one manifest: no entry of its
//! dependencies, by the key cybrisvcs or a key that renames it, and no
//! feature of its own, turns on cybrisvcs's feature `testing`, which only a
//! dev dependency may turn on. It reads the workspace's manifest too, for
//! its `[workspace.dependencies]`.
//!
//! The guard reads text, and it does not compile Rust. Its lexer drops each
//! comment, keeps each string literal whole, and takes no character
//! literal, lifetime, or number as a token, so it needs no grammar of Rust
//! beyond its paths, its `use` trees, its attributes, and its braces.

use std::path::Path;

use crate::{entries, read};

/// The modules of cybrisvcs that the shape's rules name.
pub const MODULES: [&str; 7] = ["model", "wire", "lens", "job", "host", "facade", "fatline"];

/// Each module that a rule holds, and the modules that it may name besides
/// itself.
const MAY_NAME: [(&str, &[&str]); 3] = [
  ("lens", &["model", "wire"]),
  ("model", &["wire"]),
  ("wire", &[]),
];

/// The modules whose code does no I/O.
const NO_IO: [&str; 2] = ["model", "wire"];

/// The starts of paths that do I/O. rustix is a syscall crate that
/// cybrisvcs links, so each path into it counts.
pub const IO_PATHS: [&[&str]; 9] = [
  &["std", "fs"],
  &["std", "net"],
  &["std", "os", "unix", "net"],
  &["std", "os", "unix", "fs"],
  &["std", "os", "unix", "process"],
  &["std", "process"],
  &["std", "env"],
  &["std", "thread"],
  &["rustix"],
];

/// The pairs of segments that do I/O anywhere in a path, eg `io::stdout`.
pub const IO_PAIRS: [[&str; 2]; 5] = [
  ["io", "stdin"],
  ["io", "stdout"],
  ["io", "stderr"],
  ["SystemTime", "now"],
  ["Instant", "now"],
];

/// The macros that do I/O.
pub const IO_MACROS: [&str; 5] = ["print", "println", "eprint", "eprintln", "dbg"];

/// One token of Rust source.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
  /// An identifier or a keyword. A raw identifier has its `r#` dropped.
  Word(String),
  /// The text of a string literal, between its quotes.
  Str(String),
  /// `::`
  Colons,
  /// One other character, eg `{` or `!`.
  Punct(char),
}

/// A token, and the line that it starts on.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Lexed {
  token: Token,
  line: usize,
}

/// The characters of a source, and where the lexer stands in them.
struct Cursor {
  chars: Vec<char>,
  at: usize,
  line: usize,
}

impl Cursor {
  fn peek(&self, ahead: usize) -> Option<char> {
    self.chars.get(self.at + ahead).copied()
  }

  fn bump(&mut self) -> Option<char> {
    let c = self.peek(0)?;
    self.at += 1;
    if c == '\n' {
      self.line += 1;
    }
    Some(c)
  }

  fn bump_while(&mut self, keep: impl Fn(char) -> bool) -> String {
    let mut text = String::new();
    while let Some(c) = self.peek(0) {
      if !keep(c) {
        break;
      }
      text.push(c);
      self.bump();
    }
    text
  }
}

fn is_word_start(c: char) -> bool {
  c.is_alphabetic() || c == '_'
}

fn is_word_char(c: char) -> bool {
  c.is_alphanumeric() || c == '_'
}

/// The tokens of Rust source, without its comments. A comment is no token,
/// a doc comment included, and a block comment can hold another one. A
/// string literal is one token in each of its forms: plain, byte, C, and
/// raw. A character literal, a lifetime, and a number are no token. So the
/// guard needs no grammar of Rust beyond its paths, its `use` trees, its
/// attributes, and its braces.
fn lex(source: &str) -> Vec<Lexed> {
  let mut cur = Cursor {
    chars: source.chars().collect(),
    at: 0,
    line: 1,
  };
  let mut out = Vec::new();
  while let Some(c) = cur.peek(0) {
    let line = cur.line;
    if c.is_whitespace() {
      cur.bump();
    } else if c == '/' && cur.peek(1) == Some('/') {
      cur.bump_while(|c| c != '\n');
    } else if c == '/' && cur.peek(1) == Some('*') {
      block_comment(&mut cur);
    } else if let Some(text) = string_literal(&mut cur) {
      out.push(Lexed {
        token: Token::Str(text),
        line,
      });
    } else if c == '\'' {
      quote(&mut cur);
    } else if is_word_start(c) {
      let mut word = cur.bump_while(is_word_char);
      if word == "r" && cur.peek(0) == Some('#') && cur.peek(1).is_some_and(is_word_start) {
        cur.bump();
        word = cur.bump_while(is_word_char);
      }
      out.push(Lexed {
        token: Token::Word(word),
        line,
      });
    } else if c.is_ascii_digit() {
      cur.bump_while(|c| c.is_ascii_alphanumeric() || c == '_');
    } else if c == ':' && cur.peek(1) == Some(':') {
      cur.bump();
      cur.bump();
      out.push(Lexed {
        token: Token::Colons,
        line,
      });
    } else {
      cur.bump();
      out.push(Lexed {
        token: Token::Punct(c),
        line,
      });
    }
  }
  out
}

/// A block comment, with each comment that it holds.
fn block_comment(cur: &mut Cursor) {
  let mut depth = 0usize;
  while let Some(c) = cur.peek(0) {
    if c == '/' && cur.peek(1) == Some('*') {
      depth += 1;
      cur.bump();
      cur.bump();
    } else if c == '*' && cur.peek(1) == Some('/') {
      depth = depth.saturating_sub(1);
      cur.bump();
      cur.bump();
      if depth == 0 {
        return;
      }
    } else {
      cur.bump();
    }
  }
}

/// The text of the string literal where the cursor stands, or nothing, and
/// the cursor does not move, when no string literal starts there. The lexer
/// calls it only where a token starts, so a prefix letter is no part of a
/// word before it.
fn string_literal(cur: &mut Cursor) -> Option<String> {
  let mut ahead = 0;
  if matches!(cur.peek(ahead), Some('b' | 'c')) {
    ahead += 1;
  }
  let raw = cur.peek(ahead) == Some('r');
  if raw {
    ahead += 1;
  }
  let mut hashes = 0;
  while raw && cur.peek(ahead) == Some('#') {
    hashes += 1;
    ahead += 1;
  }
  if cur.peek(ahead) != Some('"') {
    return None;
  }
  for _ in 0..=ahead {
    cur.bump();
  }
  let mut text = String::new();
  while let Some(c) = cur.bump() {
    if raw {
      if c == '"' && (0..hashes).all(|k| cur.peek(k) == Some('#')) {
        for _ in 0..hashes {
          cur.bump();
        }
        return Some(text);
      }
      text.push(c);
    } else {
      match c {
        '\\' => {
          text.push(c);
          if let Some(escaped) = cur.bump() {
            text.push(escaped);
          }
        }
        '"' => return Some(text),
        _ => text.push(c),
      }
    }
  }
  Some(text)
}

/// A character literal, or a lifetime or a label, from its quote. None of
/// them is a token.
fn quote(cur: &mut Cursor) {
  cur.bump();
  if cur.peek(0) == Some('\\') {
    cur.bump();
    cur.bump();
    cur.bump_while(|c| c != '\'');
    cur.bump();
  } else if cur.peek(1) == Some('\'') {
    cur.bump();
    cur.bump();
  } else {
    cur.bump_while(is_word_char);
  }
}

/// A path that a file holds, with its line and its place.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Held {
  /// The path's segments, eg `["crate", "wire", "Line"]`, with a leading
  /// `::` and the `$` of `$crate` dropped.
  segments: Vec<String>,
  line: usize,
  /// True in a `tests.rs` file and in an inline `#[cfg(test)]` module.
  test: bool,
  /// How deep the module where the path stands is below the crate's root.
  depth: usize,
  /// The name that a `use` gives the path with `as`, if it gives one.
  alias: Option<String>,
}

/// A macro that a file calls, with its line, and whether the call is in
/// test code.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Called {
  name: String,
  line: usize,
  test: bool,
}

/// Where a token stands: its line, whether it is in test code, and how deep
/// its module is below the crate's root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Place {
  line: usize,
  test: bool,
  depth: usize,
}

/// The paths and the macro calls that a reader finds.
#[derive(Debug, Default)]
struct Found {
  paths: Vec<Held>,
  calls: Vec<Called>,
}

/// The path that starts at `tokens[at]`, if one does: the path, when it has
/// more than one segment, and the macro that it calls, if it calls one, each
/// at `place`. The index after the path. It is the one reader of a path, for
/// a file's tokens and for a string's.
fn read_path(tokens: &[Lexed], at: usize, place: Place, found: &mut Found) -> Option<usize> {
  let (segments, next) = path_at(tokens, at)?;
  if let Some(name) = macro_called(tokens, next, &segments) {
    found.calls.push(Called {
      name,
      line: place.line,
      test: place.test,
    });
  }
  if segments.len() > 1 {
    found.paths.push(Held {
      segments,
      line: place.line,
      test: place.test,
      depth: place.depth,
      alias: None,
    });
  }
  Some(next)
}

/// The paths and the macro calls of one file. `depth` is how deep the file's
/// own module is below the crate's root, and `test` is true when the whole
/// file is test code. An inline module goes one deeper, and an inline
/// module with `#[cfg(test)]` is test code. Each string's text is read as
/// source too, for its paths and its macro calls.
fn held(tokens: &[Lexed], depth: usize, test: bool) -> Found {
  let mut found = Found::default();
  let mut braces = 0usize;
  // Each inline module that is open: the depth of braces around it, and
  // whether it is test code.
  let mut open: Vec<(usize, bool)> = Vec::new();
  let mut i = 0;
  while i < tokens.len() {
    let place = Place {
      line: tokens[i].line,
      test: test || open.last().is_some_and(|module| module.1),
      depth: depth + open.len(),
    };
    match &tokens[i].token {
      Token::Word(word) if word == "mod" => {
        if let (Some(Token::Word(_)), Some(Token::Punct('{'))) =
          (token_at(tokens, i + 1), token_at(tokens, i + 2))
        {
          open.push((braces, place.test || preceded_by_cfg_test(tokens, i)));
          braces += 1;
          i += 3;
          continue;
        }
      }
      Token::Word(word)
        if word == "use" && !matches!(token_at(tokens, i + 1), Some(Token::Punct('<'))) =>
      {
        let mut at = i + 1;
        let mut trees = Vec::new();
        use_tree(tokens, &mut at, Vec::new(), &mut trees);
        for (segments, alias) in trees {
          found.paths.push(Held {
            segments,
            line: place.line,
            test: place.test,
            depth: place.depth,
            alias,
          });
        }
        i = at;
        continue;
      }
      Token::Punct('{') => braces += 1,
      Token::Punct('}') => {
        braces = braces.saturating_sub(1);
        if open.last().is_some_and(|module| module.0 == braces) {
          open.pop();
        }
      }
      Token::Str(text) => code_paths(&lex(text), place, &mut found),
      _ => {}
    }
    match read_path(tokens, i, place, &mut found) {
      Some(next) => i = next,
      None => i += 1,
    }
  }
  found
}

/// The paths and the macro calls of tokens with no module or `use` of their
/// own, eg the text of a string, each one at `place`.
fn code_paths(tokens: &[Lexed], place: Place, found: &mut Found) {
  let mut i = 0;
  while i < tokens.len() {
    match read_path(tokens, i, place, found) {
      Some(next) => i = next,
      None => i += 1,
    }
  }
}

fn token_at(tokens: &[Lexed], at: usize) -> Option<&Token> {
  tokens.get(at).map(|lexed| &lexed.token)
}

/// The path that starts at `tokens[at]`, and the index after it: a word, or
/// `$crate`, or `::` and a word, then each `::` and word after it. Nothing
/// when no path starts there.
fn path_at(tokens: &[Lexed], at: usize) -> Option<(Vec<String>, usize)> {
  let mut i = at;
  match token_at(tokens, i)? {
    Token::Punct('$') if matches!(token_at(tokens, i + 1), Some(Token::Word(word)) if word == "crate") => {
      i += 1
    }
    Token::Colons if matches!(token_at(tokens, i + 1), Some(Token::Word(_))) => i += 1,
    Token::Word(_) => {}
    _ => return None,
  }
  let mut segments = Vec::new();
  while let Some(Token::Word(word)) = token_at(tokens, i) {
    segments.push(word.clone());
    i += 1;
    if matches!(token_at(tokens, i), Some(Token::Colons))
      && matches!(token_at(tokens, i + 1), Some(Token::Word(_)))
    {
      i += 1;
    } else {
      break;
    }
  }
  Some((segments, i))
}

/// The macro that a path calls, when a `!` and a delimiter follow it.
fn macro_called(tokens: &[Lexed], after: usize, segments: &[String]) -> Option<String> {
  let bang = matches!(token_at(tokens, after), Some(Token::Punct('!')));
  let opens = matches!(
    token_at(tokens, after + 1),
    Some(Token::Punct('(' | '[' | '{'))
  );
  if bang && opens {
    segments.last().cloned()
  } else {
    None
  }
}

/// Each path of a `use` tree that starts at `tokens[*at]`, whole, with the
/// tree's prefix before it, and the name that `as` gives it, if any. `*at`
/// ends after the tree, and after its `;` at the tree's top.
fn use_tree(
  tokens: &[Lexed],
  at: &mut usize,
  prefix: Vec<String>,
  out: &mut Vec<(Vec<String>, Option<String>)>,
) {
  let top = prefix.is_empty();
  let mut path = prefix;
  if matches!(token_at(tokens, *at), Some(Token::Colons)) {
    *at += 1;
  }
  loop {
    match token_at(tokens, *at) {
      Some(Token::Punct('$')) => *at += 1,
      Some(Token::Word(word)) => {
        path.push(word.clone());
        *at += 1;
        if matches!(token_at(tokens, *at), Some(Token::Colons)) {
          *at += 1;
          continue;
        }
        let mut alias = None;
        if matches!(token_at(tokens, *at), Some(Token::Word(word)) if word == "as") {
          if let Some(Token::Word(name)) = token_at(tokens, *at + 1) {
            alias = Some(name.clone());
          }
          *at += 2;
        }
        out.push((path, alias));
        break;
      }
      Some(Token::Punct('{')) => {
        *at += 1;
        while let Some(token) = token_at(tokens, *at) {
          match token {
            Token::Punct('}') => {
              *at += 1;
              break;
            }
            Token::Punct(',') => *at += 1,
            _ => use_tree(tokens, at, path.clone(), out),
          }
        }
        break;
      }
      Some(Token::Punct('*')) => {
        path.push("*".to_string());
        *at += 1;
        out.push((path, None));
        break;
      }
      _ => {
        if !path.is_empty() {
          out.push((path, None));
        }
        break;
      }
    }
  }
  if top {
    while let Some(token) = token_at(tokens, *at) {
      *at += 1;
      if *token == Token::Punct(';') {
        break;
      }
    }
  }
}

/// The inner tokens of each attribute before the item at `tokens[at]`, the
/// nearest first, past the item's visibility, eg `pub(crate)`.
fn attributes_before(tokens: &[Lexed], at: usize) -> Vec<Vec<&Token>> {
  let mut i = at;
  if i > 0 && tokens[i - 1].token == Token::Punct(')') {
    if let Some(open) = opening(tokens, i - 1, '(', ')')
      && open > 0
      && tokens[open - 1].token == Token::Word("pub".to_string())
    {
      i = open - 1;
    }
  } else if i > 0 && tokens[i - 1].token == Token::Word("pub".to_string()) {
    i -= 1;
  }
  let mut found = Vec::new();
  while i > 0 && tokens[i - 1].token == Token::Punct(']') {
    let Some(open) = opening(tokens, i - 1, '[', ']') else {
      break;
    };
    if open == 0 || tokens[open - 1].token != Token::Punct('#') {
      break;
    }
    found.push(
      tokens[open + 1..i - 1]
        .iter()
        .map(|lexed| &lexed.token)
        .collect(),
    );
    i = open - 1;
  }
  found
}

/// Whether an attribute's inner tokens are exactly `cfg(test)`.
fn is_cfg_test(inner: &[&Token]) -> bool {
  let cfg_test = [
    Token::Word("cfg".to_string()),
    Token::Punct('('),
    Token::Word("test".to_string()),
    Token::Punct(')'),
  ];
  inner.len() == cfg_test.len()
    && inner
      .iter()
      .zip(&cfg_test)
      .all(|(have, want)| *have == want)
}

/// Whether an attribute is `#[path = ...]`.
fn is_path_attribute(inner: &[&Token]) -> bool {
  inner
    .first()
    .is_some_and(|token| **token == Token::Word("path".to_string()))
}

/// Whether the `mod` at `tokens[at]` has the attribute `#[cfg(test)]`, with
/// any other attributes beside it.
fn preceded_by_cfg_test(tokens: &[Lexed], at: usize) -> bool {
  attributes_before(tokens, at)
    .iter()
    .any(|inner| is_cfg_test(inner))
}

/// The index of the `open` that matches the `close` at `tokens[close_at]`.
fn opening(tokens: &[Lexed], close_at: usize, open: char, close: char) -> Option<usize> {
  let mut depth = 0usize;
  let mut i = close_at + 1;
  while i > 0 {
    i -= 1;
    match tokens[i].token {
      Token::Punct(c) if c == close => depth += 1,
      Token::Punct(c) if c == open => {
        depth -= 1;
        if depth == 0 {
          return Some(i);
        }
      }
      _ => {}
    }
  }
  None
}

/// The name at the crate's root that a path reaches, when it reaches the
/// root: the segment after `crate`, or after as many `super` as the path's
/// place is deep.
fn root_name(held: &Held) -> Option<&str> {
  let segments = &held.segments;
  match segments.first().map(String::as_str) {
    Some("crate") => segments.get(1).map(String::as_str),
    Some("super") => {
      let supers = segments
        .iter()
        .take_while(|segment| *segment == "super")
        .count();
      if supers == held.depth {
        segments.get(supers).map(String::as_str)
      } else {
        None
      }
    }
    _ => None,
  }
}

/// Why a path breaks the rule of what `module` may name, if it does.
fn naming_breach(module: &str, may: &[&str], held: &Held) -> Option<String> {
  let name = root_name(held)?;
  if name == module || name == "self" || may.contains(&name) {
    None
  } else if name == "*" {
    Some(format!(
      "{module} names each name at the crate's root, by a glob"
    ))
  } else if MODULES.contains(&name) {
    Some(format!("{module} names {name}"))
  } else {
    Some(format!(
      "{module} names crate::{name}, which is not one of the shape's modules"
    ))
  }
}

/// Why a path does I/O, if it does. A glob of `std::io`, and an alias of
/// it, count, because each one reaches std's handles by a path that the
/// pairs do not hold.
fn io_breach(held: &Held) -> Option<String> {
  let segments: Vec<&str> = held.segments.iter().map(String::as_str).collect();
  if let Some(start) = IO_PATHS.iter().find(|start| segments.starts_with(start)) {
    return Some(start.join("::"));
  }
  if segments == ["std", "io", "*"] {
    return Some("a glob of std::io".to_string());
  }
  let io_itself = segments == ["std", "io"] || segments == ["std", "io", "self"];
  if io_itself && let Some(alias) = held.alias.as_deref().filter(|alias| *alias != "io") {
    return Some(format!("std::io as {alias}"));
  }
  IO_PAIRS
    .iter()
    .find(|pair| segments.windows(2).any(|window| window == pair.as_slice()))
    .map(|pair| pair.join("::"))
}

/// The breaches of the file at `rel`, with each one's line, sorted by line.
fn file_breaches(rel: &str, source: &str, module: &str, depth: usize) -> Vec<String> {
  let tests_file = rel.ends_with("/tests.rs");
  let found = held(&lex(source), depth, tests_file);
  let mut breaches: Vec<(usize, String)> = Vec::new();
  if let Some((_, may)) = MAY_NAME.iter().find(|(name, _)| *name == module) {
    for held in &found.paths {
      if let Some(why) = naming_breach(module, may, held) {
        breaches.push((held.line, why));
      }
    }
  }
  if NO_IO.contains(&module) {
    for held in found.paths.iter().filter(|held| !held.test) {
      if let Some(what) = io_breach(held) {
        breaches.push((held.line, format!("{module} does I/O: {what}")));
      }
    }
    for call in found
      .calls
      .iter()
      .filter(|call| !call.test && IO_MACROS.contains(&call.name.as_str()))
    {
      breaches.push((call.line, format!("{module} does I/O: {}!", call.name)));
    }
  }
  breaches.sort();
  breaches.dedup();
  breaches
    .into_iter()
    .map(|(line, why)| format!("{rel}:{line}: {why}"))
    .collect()
}

/// How a crate root declares a module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Form {
  /// `mod name;`: rustc reads `src/name.rs` or `src/name/mod.rs`.
  File,
  /// `mod name { ... }`, in the root itself.
  Inline,
  /// `#[path = "..."] mod name;`: rustc reads the file that the attribute
  /// names.
  Path,
}

/// The top-level modules that a crate root declares, each with its line and
/// its form.
fn declared_modules(source: &str) -> Vec<(String, usize, Form)> {
  let tokens = lex(source);
  let mut braces = 0usize;
  let mut found = Vec::new();
  for (i, lexed) in tokens.iter().enumerate() {
    match &lexed.token {
      Token::Punct('{') => braces += 1,
      Token::Punct('}') => braces = braces.saturating_sub(1),
      Token::Word(word) if word == "mod" && braces == 0 => {
        match (token_at(&tokens, i + 1), token_at(&tokens, i + 2)) {
          (Some(Token::Word(name)), Some(Token::Punct(';'))) => {
            let path = attributes_before(&tokens, i)
              .iter()
              .any(|inner| is_path_attribute(inner));
            let form = if path { Form::Path } else { Form::File };
            found.push((name.clone(), lexed.line, form));
          }
          (Some(Token::Word(name)), Some(Token::Punct('{'))) => {
            found.push((name.clone(), lexed.line, Form::Inline));
          }
          _ => {}
        }
      }
      _ => {}
    }
  }
  found
}

/// The files of `module` under `src`: `<module>.rs` and each `.rs` file
/// under `<module>/`, sorted, each with its path below `src` and the depth
/// of its own module.
fn module_files(src: &Path, module: &str) -> Vec<(String, usize)> {
  let mut found = Vec::new();
  let file = format!("{module}.rs");
  if src.join(&file).is_file() {
    found.push((file, 1));
  }
  let dir = src.join(module);
  if dir.is_dir() {
    tree_files(&dir, module, &mut found);
  }
  found.sort();
  found
}

/// Each `.rs` file under `dir`, whose path below `src` starts with `rel`.
fn tree_files(dir: &Path, rel: &str, found: &mut Vec<(String, usize)>) {
  for entry in entries(dir) {
    let Some(name) = entry
      .file_name()
      .map(|name| name.to_string_lossy().into_owned())
    else {
      continue;
    };
    let path = format!("{rel}/{name}");
    if entry.is_dir() {
      tree_files(&entry, &path, found);
    } else if name.ends_with(".rs") {
      let parts = path.split('/').count();
      let depth = if name == "mod.rs" { parts - 1 } else { parts };
      found.push((path, depth));
    }
  }
}

/// The modules that a rule of the shape holds, sorted: each one whose names
/// a rule limits, and each one that does no I/O.
pub fn ruled_modules() -> Vec<&'static str> {
  let mut ruled: Vec<&'static str> = MAY_NAME
    .iter()
    .map(|(name, _)| *name)
    .chain(NO_IO)
    .collect();
  ruled.sort_unstable();
  ruled.dedup();
  ruled
}

/// The breaches of the shape's rules in the sources of the crate at
/// `crate_dir`, which is cybrisvcs in the workspace: each one a line,
/// `<path>:<line>: <why>`, with the path below the crate. Each module that a
/// rule holds must be declared as a file of its own, so that a clean answer
/// says that the guard read each one.
pub fn module_breaches(crate_dir: &Path) -> Vec<String> {
  let src = crate_dir.join("src");
  let mut found = Vec::new();
  let declared = declared_modules(&read(&src.join("lib.rs")));
  for (name, line, _) in &declared {
    if !MODULES.contains(&name.as_str()) {
      found.push(format!(
        "src/lib.rs:{line}: cybrisvcs has the module {name}, which the shape's rules do not name"
      ));
    }
  }
  for module in ruled_modules() {
    let files = module_files(&src, module);
    match declared.iter().find(|(name, _, _)| name == module) {
      None => found.push(format!(
        "src/lib.rs: cybrisvcs declares no module {module}, which a rule of the shape holds"
      )),
      Some((_, line, Form::Inline)) => found.push(format!(
        "src/lib.rs:{line}: cybrisvcs declares {module} inline, so the guard cannot read it"
      )),
      Some((_, line, Form::Path)) => found.push(format!(
        "src/lib.rs:{line}: cybrisvcs declares {module} with #[path], so the guard cannot read the file that rustc compiles"
      )),
      Some((_, line, Form::File)) => {
        let root = [format!("{module}.rs"), format!("{module}/mod.rs")];
        if !files.iter().any(|(rel, _)| root.contains(rel)) {
          found.push(format!(
            "src/lib.rs:{line}: cybrisvcs declares {module}, and the guard finds no src/{module}.rs or src/{module}/mod.rs"
          ));
        }
      }
    }
    for (rel, depth) in files {
      let source = read(&src.join(&rel));
      found.extend(file_breaches(&format!("src/{rel}"), &source, module, depth));
    }
  }
  found
}

/// The kinds of a table of dependencies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
  Normal,
  Dev,
  Build,
}

/// One table of dependencies in a manifest: its header, its kind, and each
/// entry, with the entry's key and the rest of its text.
#[derive(Debug, Clone, PartialEq, Eq)]
struct DepTable {
  header: String,
  kind: Kind,
  entries: Vec<(String, String)>,
}

/// The kind of a table's header, and the entry that the header names, when
/// the header is a table of dependencies: `dependencies`, `dev-dependencies`,
/// or `build-dependencies`, for a target or not, the workspace's
/// `[workspace.dependencies]`, and the form `[dependencies.<name>]`.
fn dep_header(header: &str) -> Option<(Kind, Option<String>)> {
  let inner = header.strip_prefix('[')?.strip_suffix(']')?.trim();
  // A target's cfg is quoted, and it can hold a dot.
  let mut plain = String::new();
  let mut quote = None;
  for c in inner.chars() {
    match quote {
      Some(q) if c == q => quote = None,
      Some(_) => {}
      None if c == '"' || c == '\'' => {
        quote = Some(c);
        plain.push('q');
      }
      None => plain.push(c),
    }
  }
  let parts: Vec<&str> = plain.split('.').map(str::trim).collect();
  let start = match parts.first() {
    Some(&"target") => 2,
    Some(&"workspace") => 1,
    _ => 0,
  };
  let kind = match *parts.get(start)? {
    "dependencies" => Kind::Normal,
    "dev-dependencies" => Kind::Dev,
    "build-dependencies" => Kind::Build,
    _ => return None,
  };
  Some((kind, parts.get(start + 1).map(|name| (*name).to_string())))
}

/// Each table of dependencies in a manifest, from the one walk of its
/// tables.
fn dep_tables(manifest: &str) -> Vec<DepTable> {
  let mut found = Vec::new();
  for (header, lines) in crate::sections(manifest) {
    let Some((kind, named)) = dep_header(&header) else {
      continue;
    };
    let mut table = DepTable {
      header,
      kind,
      entries: Vec::new(),
    };
    if let Some(name) = &named {
      table.entries.push((name.clone(), String::new()));
    }
    for line in lines.into_iter().filter(|line| !line.is_empty()) {
      // An entry starts with a bare key and an `=`: `name = ...`, or a
      // dotted key, eg `name.features = [...]`. Any other line goes on with
      // the entry before it, eg a line of an array.
      let key = line.split(['=', '.']).next().unwrap_or_default().trim();
      let starts_entry = named.is_none() && line.contains('=') && is_bare_key(key);
      match table.entries.last_mut() {
        Some((_, text)) if !starts_entry => {
          text.push(' ');
          text.push_str(line);
        }
        _ => {
          let rest = line.get(key.len()..).unwrap_or_default().trim().to_string();
          table.entries.push((key.to_string(), rest));
        }
      }
    }
    found.push(table);
  }
  found
}

/// Whether a key of TOML is bare: letters, digits, `_`, and `-`, and at
/// least one of them.
fn is_bare_key(key: &str) -> bool {
  !key.is_empty()
    && key
      .chars()
      .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// The breaches of cywkr's manifest: each entry of a table of dependencies,
/// but testkit in its dev dependencies.
pub fn cywkr_breaches(manifest: &str) -> Vec<String> {
  let mut found = Vec::new();
  for table in dep_tables(manifest) {
    for (name, _) in &table.entries {
      if !(table.kind == Kind::Dev && name == "testkit") {
        found.push(format!("{} has {name}: cywkr uses only std", table.header));
      }
    }
  }
  found
}

/// Whether the text names the feature testing.
fn names_testing(text: &str) -> bool {
  text.contains("\"testing\"") || text.contains("'testing'")
}

/// Whether an entry's text renames cybrisvcs: its `package` is cybrisvcs.
fn renames_cybrisvcs(rest: &str) -> bool {
  rest.contains("package") && (rest.contains("\"cybrisvcs\"") || rest.contains("'cybrisvcs'"))
}

/// The breaches of one manifest: an entry for cybrisvcs that is not a dev
/// dependency and turns on its feature testing, by the key cybrisvcs or a
/// key that renames it, and a feature of the crate's own that turns it on,
/// eg `"cybrisvcs/testing"`. The workspace's `[workspace.dependencies]` is
/// read too, because each member can take its entry.
pub fn testing_breaches(manifest: &str) -> Vec<String> {
  let mut found = Vec::new();
  let mut keys = vec!["cybrisvcs".to_string()];
  for table in dep_tables(manifest) {
    for (key, rest) in &table.entries {
      if table.kind == Kind::Dev || !(key == "cybrisvcs" || renames_cybrisvcs(rest)) {
        continue;
      }
      if !keys.contains(key) {
        keys.push(key.clone());
      }
      if rest.contains("features") && names_testing(rest) {
        found.push(format!(
          "{} turns on cybrisvcs's feature testing, which only a dev dependency may turn on",
          table.header
        ));
      }
    }
  }
  for lines in crate::tables(manifest, "[features]") {
    for line in lines {
      let turns_on = keys.iter().any(|key| {
        ["/testing", "?/testing"].iter().any(|feature| {
          line.contains(&format!("\"{key}{feature}\""))
            || line.contains(&format!("'{key}{feature}'"))
        })
      });
      if turns_on {
        found.push(format!(
          "[features] turns on cybrisvcs's feature testing: {line}"
        ));
      }
    }
  }
  found
}

/// The breaches of the shape's rules in this workspace, each one a line
/// that starts with the manifest or the crate that it is in.
pub fn shape_breaches() -> Vec<String> {
  let workspace = crate::workspace_dir();
  let crates = workspace.join("crates");
  let mut found: Vec<String> = module_breaches(&crates.join("cybrisvcs"))
    .into_iter()
    .map(|breach| format!("cybrisvcs/{breach}"))
    .collect();
  found.extend(
    cywkr_breaches(&read(&crates.join("cywkr").join("Cargo.toml")))
      .into_iter()
      .map(|breach| format!("cywkr/Cargo.toml: {breach}")),
  );
  found.extend(
    testing_breaches(&read(&workspace.join("Cargo.toml")))
      .into_iter()
      .map(|breach| format!("Cargo.toml: {breach}")),
  );
  for dir in crate::member_dirs() {
    let name = dir
      .file_name()
      .map(|name| name.to_string_lossy().into_owned())
      .unwrap_or_default();
    found.extend(
      testing_breaches(&read(&dir.join("Cargo.toml")))
        .into_iter()
        .map(|breach| format!("{name}/Cargo.toml: {breach}")),
    );
  }
  found
}

#[cfg(test)]
mod tests;
