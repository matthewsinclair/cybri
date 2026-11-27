//! Grants: what a worker can do. Authority only narrows as it goes down the
//! tree.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::model::ids::{IdentityName, LaneName, RepoName, SecretName};
use crate::model::work::Seconds;

/// What a verb can change.
///
/// A project declares a class for each of its verbs, and the host's policy
/// is written against the classes. A client never says what class a verb
/// has.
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

/// The limits in a grant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limits {
  /// The longest bound that a job can have. On the wire it is `bound_s`.
  #[serde(rename = "bound_s")]
  pub bound: Seconds,
  /// The most tasks of one job at one time.
  pub at_once: u32,
}

/// What a worker can do.
///
/// An identity's root grant comes from the host's policy, which the human
/// writes. No verb of the protocol changes the policy. Each grant below the
/// root is within the grant above it: see [`Grant::within`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grant {
  /// The identity that the authority comes from.
  pub identity: IdentityName,
  /// The one project that the grant covers.
  pub repo: RepoName,
  /// The highest class of verb that runs with no approval.
  pub ceiling: Ceiling,
  /// The right to run a command that is not a verb. It is off by default.
  /// The policy gives it to one identity on one host for a stated purpose.
  /// The work of step 1 has no way to ask for such a command.
  #[serde(default)]
  pub any_command: bool,
  /// The lanes that the identity can use.
  pub lanes: BTreeSet<LaneName>,
  /// The limits.
  pub limits: Limits,
  /// The secrets that a task can get, by name. The host puts a value into a
  /// task when the task starts, and removes the value from every log.
  #[serde(default)]
  pub secrets: BTreeSet<SecretName>,
}

/// One way in which a grant gives more than the grant above it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Widening {
  /// The identity is not the same.
  Identity,
  /// The project is not the same.
  Repo,
  /// The ceiling is higher.
  Ceiling,
  /// It gives the right to run any command, and the grant above does not.
  AnyCommand,
  /// It gives a lane that the grant above does not.
  Lane(LaneName),
  /// Its bound is longer.
  Bound,
  /// Its `at_once` is higher.
  AtOnce,
  /// It gives a secret that the grant above does not.
  Secret(SecretName),
}

/// Every way in which a grant gives more than the grant above it, in the
/// order of the grant's fields. It is the detail of a `not_allowed` error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(transparent)]
#[error("the grant gives more than the grant above it in {} way(s): {:?}", .0.len(), .0)]
pub struct Widenings(pub Vec<Widening>);

impl Grant {
  /// Checks that this grant gives nothing that `above` does not give.
  pub fn within(&self, above: &Grant) -> Result<(), Widenings> {
    let mut wider = Vec::new();
    if self.identity != above.identity {
      wider.push(Widening::Identity);
    }
    if self.repo != above.repo {
      wider.push(Widening::Repo);
    }
    if self.ceiling > above.ceiling {
      wider.push(Widening::Ceiling);
    }
    if self.any_command && !above.any_command {
      wider.push(Widening::AnyCommand);
    }
    wider.extend(
      self
        .lanes
        .difference(&above.lanes)
        .cloned()
        .map(Widening::Lane),
    );
    if self.limits.bound > above.limits.bound {
      wider.push(Widening::Bound);
    }
    if self.limits.at_once > above.limits.at_once {
      wider.push(Widening::AtOnce);
    }
    wider.extend(
      self
        .secrets
        .difference(&above.secrets)
        .cloned()
        .map(Widening::Secret),
    );
    if wider.is_empty() {
      Ok(())
    } else {
      Err(Widenings(wider))
    }
  }

  /// True if a verb of `class` must wait for the human's approval under
  /// this grant.
  pub fn needs_approval(&self, class: EffectClass) -> bool {
    !self.ceiling.admits(class)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn lanes(all: &[&str]) -> BTreeSet<LaneName> {
    all.iter().map(|s| LaneName::parse(s).unwrap()).collect()
  }

  fn secrets(all: &[&str]) -> BTreeSet<SecretName> {
    all.iter().map(|s| SecretName::parse(s).unwrap()).collect()
  }

  fn root() -> Grant {
    Grant {
      identity: IdentityName::parse("core").unwrap(),
      repo: RepoName::parse("devbin").unwrap(),
      ceiling: Ceiling::Build,
      any_command: false,
      lanes: lanes(&["bats", "cargo"]),
      limits: Limits {
        bound: Seconds(3000),
        at_once: 8,
      },
      secrets: secrets(&["gh-token"]),
    }
  }

  #[test]
  fn a_grant_is_within_itself() {
    let grant = root();
    assert_eq!(grant.within(&grant), Ok(()));
  }

  #[test]
  fn a_narrower_grant_is_within() {
    let above = root();
    let below = Grant {
      ceiling: Ceiling::Read,
      lanes: lanes(&["bats"]),
      limits: Limits {
        bound: Seconds(above.limits.bound.0 - 1),
        at_once: 1,
      },
      secrets: BTreeSet::new(),
      ..above.clone()
    };
    assert_eq!(below.within(&above), Ok(()));
  }

  #[test]
  fn every_wider_field_is_named() {
    let above = root();
    let lane = LaneName::parse("heavy").unwrap();
    let secret = SecretName::parse("npm-token").unwrap();
    let mut below = above.clone();
    below.identity = IdentityName::parse("other").unwrap();
    below.repo = RepoName::parse("intent").unwrap();
    below.ceiling = Ceiling::Change;
    below.any_command = true;
    below.lanes.insert(lane.clone());
    below.limits = Limits {
      bound: Seconds(above.limits.bound.0 + 1),
      at_once: above.limits.at_once + 1,
    };
    below.secrets.insert(secret.clone());
    let want = Widenings(vec![
      Widening::Identity,
      Widening::Repo,
      Widening::Ceiling,
      Widening::AnyCommand,
      Widening::Lane(lane),
      Widening::Bound,
      Widening::AtOnce,
      Widening::Secret(secret),
    ]);
    assert_eq!(below.within(&above), Err(want));
  }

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
    assert!(root().needs_approval(EffectClass::Change));
  }

  #[test]
  fn a_grant_with_no_any_command_field_does_not_give_it() {
    let mut value = serde_json::to_value(root()).unwrap();
    if let Some(map) = value.as_object_mut() {
      map.remove("any_command");
    }
    let grant: Grant = serde_json::from_value(value).unwrap();
    assert!(!grant.any_command);
  }

  #[test]
  fn the_bound_in_the_limits_goes_on_the_wire_with_its_unit() {
    let limits = Limits {
      bound: Seconds(3000),
      at_once: 2,
    };
    let wire = serde_json::to_value(limits).unwrap();
    assert_eq!(wire["bound_s"], limits.bound.0);
    assert!(wire.get("bound").is_none());
    assert_eq!(serde_json::from_value::<Limits>(wire).unwrap(), limits);
  }
}
