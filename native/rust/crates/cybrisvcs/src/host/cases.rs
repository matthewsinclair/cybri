//! Cases: a file of expected decisions of the host's policy, and the
//! policy's decision on each one, with no serve (insight 10 of the note on
//! FleetLayer, the host bank's package 12).
//!
//! A case is a work as a client sends it, the caller that sends it, and the
//! decision that the case expects of the policy before any revision is
//! read: placed, with the lane, the lens of each step, and if the job waits
//! for the human's grant, or refused, with the kind of the refusal as the
//! wire names it. The policy decides each
//! case with [`Policy::decide`], the decision that a submit takes. So a case
//! that holds says what a submit of its work gets from the policy, up to
//! the revision. The cases read no revision, so a case's rev is any commit
//! id of the right form, and each lens is the policy's lens of its step's
//! verb.
//!
//! The file is one object, `{"cases": [...]}`. Each case is an object with
//! four keys:
//!
//! - `name`: one line of printable text, of 1 to [`NAME_MAX`] bytes, which
//!   no other case of the file has;
//! - `identity`: the caller, an identity of the policy, or null for the
//!   host's own user, as the answer of `config` names it;
//! - `work`: the work, as a client sends it;
//! - `expect`: `{"placed": {"lane": <lane>, "lenses": [<lens or null>, ...],
//!   "waits": <true or false>}}`, with one lens for each step, or
//!   `{"refused": <kind>}`, eg `verb_unknown` or `not_allowed`.
//!
//! The read refuses a key that it does not know, a name that comes twice,
//! and a file with no case, so an empty file never passes. cybrid cases
//! prints the line of each case ([`Checked::line`]) and then the count of
//! the cases that hold ([`summary`]).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::host::policy::{HostOs, Policy};
use crate::model::calls::Caller;
use crate::model::ids::{IdentityName, LaneName};
use crate::model::lens::LensName;
use crate::model::work::{SentError, Work};
use crate::wire::ErrorKind;
use crate::wire::unique;
use crate::wire::untrusted::holds_hidden;

/// The most bytes of a case's name.
pub const NAME_MAX: usize = 256;

/// A decision of the policy on a work, before any revision is read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Decision {
  /// The policy places the work.
  Placed(Placed),
  /// The policy refuses the work, with a refusal of this kind.
  Refused(ErrorKind),
}

/// Where the policy places a work: its lane, the lens of each step, and if
/// the job waits for the human's grant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Placed {
  /// The lane of the work.
  pub lane: LaneName,
  /// The lens of each step's run, in the order of the steps, as the host
  /// fills it, or null for no lens.
  pub lenses: Vec<Option<LensName>>,
  /// True when a step's verb publishes, or is above the caller's ceiling,
  /// so the job parks until the human's grant.
  pub waits: bool,
}

/// One case of a file of cases.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Case {
  /// The case's name: one line of printable text, which no other case of
  /// its file has.
  pub name: String,
  /// The caller that sends the work.
  pub caller: Caller,
  /// The work, as a client sends it.
  pub work: Work,
  /// The decision that the case expects of the policy.
  pub expect: Decision,
}

/// A file of cases, in the order of the file. It has at least one case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cases(Vec<Case>);

/// A case, and the policy's decision on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked<'c> {
  /// The case.
  pub case: &'c Case,
  /// The policy's decision on the case's work.
  pub got: Decision,
}

/// Why a file is not a file of cases.
#[derive(Debug, thiserror::Error)]
pub enum CasesError {
  /// The file is not JSON of the file's shape, or a key is not known.
  #[error("the file is not a file of cases: {0}")]
  Shape(#[from] serde_json::Error),
  /// A case's name is not one line of printable text of 1 to
  /// [`NAME_MAX`] bytes.
  #[error(
    "the name of the case at index {at} is not one line of printable text of 1 to {} bytes",
    NAME_MAX
  )]
  Name {
    /// The index of the case in the file, from 0.
    at: usize,
  },
  /// Two cases have the same name.
  #[error("two cases have the name {name}")]
  NameTwice {
    /// The name.
    name: String,
  },
  /// A case's work is not a work as a client sends it.
  #[error("the work of the case {name} is not a work: {source}")]
  Work {
    /// The case's name.
    name: String,
    /// Why the work is not a work.
    #[source]
    source: SentError,
  },
  /// The file has no case, so it can never pass.
  #[error("the file has no case")]
  NoCase,
}

/// Why the line of a case could not be made: a decision did not go into
/// JSON.
#[derive(Debug, thiserror::Error)]
#[error("cannot write a decision as JSON: {0}")]
pub struct LineError(#[from] serde_json::Error);

/// The file's shape on disk.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileShape {
  cases: Vec<CaseShape>,
}

/// A case's shape on disk. Each key is required: the identity is null for
/// the host's own user, never a key that is not there. The work is read as
/// the edge of a request reads it ([`Work::read_sent`]).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CaseShape {
  name: String,
  #[serde(deserialize_with = "unique::nullable")]
  identity: Option<IdentityName>,
  work: Value,
  expect: Decision,
}

impl Cases {
  /// Reads a file of cases from its text.
  pub fn parse(text: &str) -> Result<Cases, CasesError> {
    let file: FileShape = serde_json::from_str(text)?;
    let mut names = BTreeSet::new();
    let mut cases = Vec::with_capacity(file.cases.len());
    for (at, shape) in file.cases.into_iter().enumerate() {
      if !is_name(&shape.name) {
        return Err(CasesError::Name { at });
      }
      if !names.insert(shape.name.clone()) {
        return Err(CasesError::NameTwice { name: shape.name });
      }
      let work = Work::read_sent(&shape.work).map_err(|source| CasesError::Work {
        name: shape.name.clone(),
        source,
      })?;
      cases.push(Case {
        name: shape.name,
        caller: Caller::named(shape.identity),
        work,
        expect: shape.expect,
      });
    }
    if cases.is_empty() {
      return Err(CasesError::NoCase);
    }
    Ok(Cases(cases))
  }

  /// The cases, in the order of the file.
  pub fn cases(&self) -> &[Case] {
    &self.0
  }

  /// The policy's decision on each case, in the order of the file.
  pub fn check(&self, policy: &Policy) -> Vec<Checked<'_>> {
    self
      .0
      .iter()
      .map(|case| Checked {
        case,
        got: decision(policy, &case.caller, &case.work),
      })
      .collect()
  }
}

impl Checked<'_> {
  /// True when the policy's decision is the one that the case expects.
  pub fn holds(&self) -> bool {
    self.case.expect == self.got
  }

  /// The line that cybrid cases prints for the case: `ok: <name>`, or
  /// `miss: <name>: want <decision>, got <decision>`, each decision as
  /// JSON on one line, in the form of the file's `expect`.
  pub fn line(&self) -> Result<String, LineError> {
    let name = &self.case.name;
    if self.holds() {
      return Ok(format!("ok: {name}"));
    }
    Ok(format!(
      "miss: {name}: want {}, got {}",
      serde_json::to_string(&self.case.expect)?,
      serde_json::to_string(&self.got)?
    ))
  }
}

/// The policy's decision on `work` from `caller`, as a case names it. The
/// policy admits the caller first, as the host does at `hello`
/// ([`Policy::admit`]), so an identity that the policy does not have gets
/// `identity_unknown`, and the approver is the approver. serve refuses the
/// approver each method but hello and the approvals before any decision,
/// so the policy's own refusal of its work, `not_allowed`, is the one that
/// a case of it gets.
pub fn decision(policy: &Policy, caller: &Caller, work: &Work) -> Decision {
  let decided = policy
    .admit(caller)
    .and_then(|admitted| policy.decide(&admitted, work, false));
  match decided {
    Ok(placed) => Decision::Placed(Placed {
      lane: placed.lane,
      lenses: placed.lenses,
      waits: placed.waits,
    }),
    Err(refusal) => Decision::Refused(refusal.kind()),
  }
}

/// The lines that cybrid cases prints for `checked`, with the policy read
/// for a host of `os`: the line of each case ([`Checked::line`]), in the
/// order of the file, and last the summary ([`summary`]).
pub fn report(checked: &[Checked<'_>], os: HostOs) -> Result<Vec<String>, LineError> {
  let mut lines = checked
    .iter()
    .map(Checked::line)
    .collect::<Result<Vec<_>, _>>()?;
  lines.push(summary(checked, os));
  Ok(lines)
}

/// The last line that cybrid cases prints: how many of the cases hold, and
/// the system of the host that the policy was read for.
pub fn summary(checked: &[Checked<'_>], os: HostOs) -> String {
  let held = checked.iter().filter(|each| each.holds()).count();
  format!(
    "{held} of {} cases hold, read for {}",
    checked.len(),
    os.as_str()
  )
}

/// True for a case's name: 1 to [`NAME_MAX`] bytes, with no control or
/// hidden character, so it is one line of printable text.
fn is_name(text: &str) -> bool {
  !text.is_empty() && text.len() <= NAME_MAX && !holds_hidden(text)
}

#[cfg(test)]
mod tests;
