//! The parts of a grant that the protocol names: the class of a verb, the
//! ceiling of a grant, and the ways in which a call asks for more than its
//! grant gives. The one grant is the host's policy's (`host::policy`): each
//! identity's projects, its ceiling, its secrets, and its transfers.

use serde::{Deserialize, Serialize};

use crate::model::ids::{LaneName, SecretName};

/// What a verb can change.
///
/// The host's policy gives each verb of a project its class, and the
/// policy's ceilings are written against the classes. A client never says
/// what class a verb has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffectClass {
  /// It changes nothing.
  Read,
  /// It builds or tests. It changes only its own workspace.
  Build,
  /// It changes a real tree or the host.
  Change,
  /// It reaches a remote, a registry, or a release.
  Publish,
}

/// The highest class of verb that a grant runs with no approval.
///
/// There is no publish ceiling. A publish verb always waits for the human's
/// approval, and so does each verb above the ceiling. The host does not
/// refuse such a verb: it waits with the exact command shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ceiling {
  /// Verbs that change nothing.
  Read,
  /// Verbs that build or test, and the class below.
  Build,
  /// Verbs that change a real tree or the host, and the classes below.
  Change,
}

impl Ceiling {
  /// True if a verb of `class` runs under this ceiling with no approval.
  pub fn admits(self, class: EffectClass) -> bool {
    let top = match self {
      Self::Read => EffectClass::Read,
      Self::Build => EffectClass::Build,
      Self::Change => EffectClass::Change,
    };
    class <= top
  }
}

/// One way in which a call asks for more than its grant gives. The host
/// names a project, a lane, or a secret that the grant does not give
/// (`host::policy`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Widening {
  /// The call names an identity that is not the grant's.
  Identity,
  /// The call names a project that the grant does not give.
  Repo,
  /// The call needs a ceiling above the grant's.
  Ceiling,
  /// The call asks to run a command that is not a verb, which the grant
  /// does not give.
  AnyCommand,
  /// The call names a lane that the grant does not give.
  Lane(LaneName),
  /// The call asks for a longer bound than the grant gives.
  Bound,
  /// The call asks for more tasks at one time than the grant gives.
  AtOnce,
  /// The call names a secret that the grant does not give.
  Secret(SecretName),
}

/// Every way in which a call asks for more than its grant gives. It is the
/// detail of a `not_allowed` error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(transparent)]
#[error("the call asks for more than its grant gives in {} way(s): {:?}", .0.len(), .0)]
pub struct Widenings(pub Vec<Widening>);

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_publish_verb_always_waits_for_approval() {
    for ceiling in [Ceiling::Read, Ceiling::Build, Ceiling::Change] {
      assert!(!ceiling.admits(EffectClass::Publish), "{ceiling:?}");
    }
  }

  #[test]
  fn a_ceiling_admits_its_own_class_and_the_classes_below() {
    assert!(Ceiling::Build.admits(EffectClass::Read));
    assert!(Ceiling::Build.admits(EffectClass::Build));
    assert!(!Ceiling::Build.admits(EffectClass::Change));
  }
}
