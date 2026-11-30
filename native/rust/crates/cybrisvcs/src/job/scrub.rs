//! The scrubber: it takes each secret's value, in each encoded form that it
//! knows, out of a task's output before any read (the host bank's package 16,
//! insight 7).
//!
//! The forms of a value are its bytes; its first [`PREFIX_MIN`] bytes, when
//! it has as many; its form inside a JSON string, escaped once and twice; its
//! URL encoding, with `%XX` in capitals and in small letters, and with a space
//! as `%20` or `+`; and its base64 in the standard and the URL alphabet, at
//! each of the three places that it can take in a longer string. A form under
//! [`VALUE_MIN`] bytes is left out, because it would match too much. Each
//! match becomes `[secret <name>]`.
//!
//! The scrubber reads a chunk at a time, and holds back the end of each chunk
//! so that a match that crosses two chunks is found.

use std::collections::BTreeMap;
use std::fmt;
use std::io::{self, BufWriter, Write};
use std::path::Path;

use base64::Engine;
use base64::engine::general_purpose::{STANDARD_NO_PAD, URL_SAFE_NO_PAD};

use crate::job::run::replace_durably;
use crate::job::seal::for_each_chunk;
use crate::job::secrets::VALUE_MIN;
use crate::model::ids::SecretName;

/// Reads the file at `path` a chunk at a time, as [`for_each_chunk`] does,
/// scrubbed as a file that may still grow when there is a scrubber.
pub fn chunks(scrubber: Option<&Scrubber>, path: &Path, each: impl FnMut(&[u8])) -> io::Result<()> {
  match scrubber {
    Some(scrubber) => scrubber.read_growing(path, each),
    None => for_each_chunk(path, each),
  }
}

/// What a pass of the scrubber is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Last {
  /// More bytes come.
  More,
  /// The last bytes of a whole text.
  Whole,
  /// The last bytes so far of a file that may still grow.
  Growing,
}

/// The bytes of a value's start that are matched alone, when the value has as
/// many or more.
pub const PREFIX_MIN: usize = 32;

/// The forms of the values of a task's secrets. Its `Debug` says how many
/// forms it holds, never what they are.
#[derive(Clone)]
pub struct Scrubber {
  /// Each form with the mark that takes its place, the longer forms first.
  forms: Vec<(Vec<u8>, String)>,
  /// The bytes of the longest form.
  longest: usize,
  /// True for each byte that starts some form.
  first: [bool; 256],
}

impl fmt::Debug for Scrubber {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_struct("Scrubber")
      .field("forms", &self.forms.len())
      .finish()
  }
}

impl Scrubber {
  /// The scrubber of the values of these secrets.
  pub fn new<'a>(secrets: impl IntoIterator<Item = (&'a SecretName, &'a [u8])>) -> Scrubber {
    let mut marked = BTreeMap::new();
    for (name, value) in secrets {
      let mark = format!("[secret {name}]");
      for form in forms(value) {
        if form.len() >= VALUE_MIN {
          marked.insert(form, mark.clone());
        }
      }
    }
    let mut forms: Vec<(Vec<u8>, String)> = marked.into_iter().collect();
    forms.sort_by_key(|(form, _)| std::cmp::Reverse(form.len()));
    let longest = forms.first().map_or(0, |(form, _)| form.len());
    let mut first = [false; 256];
    for (form, _) in &forms {
      if let Some(&byte) = form.first() {
        first[usize::from(byte)] = true;
      }
    }
    Scrubber {
      forms,
      longest,
      first,
    }
  }

  /// Calls `each` with the scrubbed bytes of the file at `path`, which may
  /// still grow, a piece at a time, in order. It holds back an end that could
  /// be the start of a form, so no view shows part of a value.
  pub fn read_growing(&self, path: &Path, each: impl FnMut(&[u8])) -> io::Result<()> {
    self.read(path, Last::Growing, each)
  }

  fn read(&self, path: &Path, last: Last, mut each: impl FnMut(&[u8])) -> io::Result<()> {
    let mut held = Vec::new();
    let mut out = Vec::new();
    for_each_chunk(path, |chunk| {
      held.extend_from_slice(chunk);
      self.pass(&mut held, &mut out, Last::More);
      each(&out);
      out.clear();
    })?;
    self.pass(&mut held, &mut out, last);
    each(&out);
    Ok(())
  }

  /// Writes the file at `path` again with each form taken out, by
  /// `replace_durably`: a new file beside it, which then takes its name, so
  /// no read finds part of it, and a crash leaves the old file or the new one
  /// whole, never the old one with the new one's seal.
  pub fn rewrite(&self, path: &Path) -> io::Result<()> {
    let mut name = path.as_os_str().to_owned();
    name.push(".scrubbed");
    replace_durably(path, Path::new(&name), |file| {
      let mut into = BufWriter::new(file);
      let mut written = Ok(());
      self.read(path, Last::Whole, |piece| {
        if written.is_ok() {
          written = into.write_all(piece);
        }
      })?;
      written?;
      into.flush()
    })
  }

  /// The bytes of a whole text, scrubbed.
  pub fn scrub(&self, text: &[u8]) -> Vec<u8> {
    let mut held = text.to_vec();
    let mut out = Vec::new();
    self.pass(&mut held, &mut out, Last::Whole);
    out
  }

  /// Moves the bytes of `held` to `out`, with each form's mark in its place.
  /// Before the last pass, it holds back the bytes that a form could still
  /// cross. At the last pass of a file that may still grow, it drops an end
  /// that could be the start of a form.
  fn pass(&self, held: &mut Vec<u8>, out: &mut Vec<u8>, last: Last) {
    let back = match last {
      Last::More => self.longest.saturating_sub(1),
      Last::Whole | Last::Growing => 0,
    };
    let end = held.len().saturating_sub(back);
    let mut at = 0;
    while at < end {
      let rest = &held[at..];
      let forms = self.first[usize::from(rest[0])].then_some(&self.forms);
      if let Some((form, mark)) =
        forms.and_then(|forms| forms.iter().find(|(form, _)| rest.starts_with(form)))
      {
        out.extend_from_slice(mark.as_bytes());
        at += form.len();
        continue;
      }
      let starts = forms.is_some_and(|forms| {
        forms
          .iter()
          .any(|(form, _)| form.len() > rest.len() && form.starts_with(rest))
      });
      if last == Last::Growing && starts {
        at = held.len();
        break;
      }
      out.push(rest[0]);
      at += 1;
    }
    held.drain(..at.min(held.len()));
  }
}

/// Each form of a value, whatever its length.
fn forms(value: &[u8]) -> Vec<Vec<u8>> {
  let mut forms = vec![value.to_vec()];
  if value.len() >= PREFIX_MIN {
    forms.push(value[..PREFIX_MIN].to_vec());
  }
  if let Ok(text) = std::str::from_utf8(value) {
    let once = in_json(text);
    forms.push(in_json(&once).into_bytes());
    forms.push(once.into_bytes());
  }
  for (space, capitals) in [("%20", true), ("%20", false), ("+", true), ("+", false)] {
    forms.push(in_url(value, space, capitals).into_bytes());
  }
  for offset in 0..3 {
    let mut shifted = vec![0; offset];
    shifted.extend_from_slice(value);
    let start = (offset * 8).div_ceil(6);
    let end = shifted.len() * 8 / 6;
    for encoded in [
      STANDARD_NO_PAD.encode(&shifted),
      URL_SAFE_NO_PAD.encode(&shifted),
    ] {
      if let Some(part) = encoded.as_bytes().get(start..end) {
        forms.push(part.to_vec());
      }
    }
  }
  forms
}

/// The text as it reads inside a JSON string.
fn in_json(text: &str) -> String {
  let quoted = serde_json::Value::from(text).to_string();
  quoted[1..quoted.len() - 1].to_owned()
}

/// The value as a URL holds it: each byte but an unreserved one as `%XX`,
/// and a space as `space`.
fn in_url(value: &[u8], space: &str, capitals: bool) -> String {
  let mut url = String::with_capacity(value.len());
  for &byte in value {
    match byte {
      b' ' => url.push_str(space),
      byte if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) => {
        url.push(char::from(byte));
      }
      byte if capitals => url.push_str(&format!("%{byte:02X}")),
      byte => url.push_str(&format!("%{byte:02x}")),
    }
  }
  url
}

#[cfg(test)]
mod tests;
