//! Config: the policy in effect for the caller, as `config` returns it.
//!
//! The answer holds names only: no secret's value, no digest, no path, and
//! no address. It holds only the projects of the caller's grant, so an agent
//! learns nothing of another project. The meaning is cc's, and the shape is
//! ic's.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::model::grant::{Ceiling, EffectClass};
use crate::model::ids::{HostName, IdentityName, LaneName, RepoName, SecretName, VerbName};
use crate::model::lens::LensName;
use crate::model::verbs::ArgsShape;

/// What `config` returns: the policy in effect for the caller.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
  /// The host.
  pub host: HostName,
  /// The caller's identity, or null for the host's own user.
  pub identity: Option<IdentityName>,
  /// The highest class of verb that the caller runs with no approval.
  pub ceiling: Ceiling,
  /// The names of the secrets that the caller's runs can get.
  pub secrets: BTreeSet<SecretName>,
  /// The lanes of the host's policy.
  pub lanes: Vec<LaneName>,
  /// Each project of the caller's grant, by its name.
  pub projects: BTreeMap<RepoName, ProjectConfig>,
}

/// One project in the answer of `config`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectConfig {
  /// The lane of a job that names none.
  pub lane: LaneName,
  /// True when the host can give a verb of the project the seal lens: the
  /// project's surface is `bin/devbin`, and the policy accepts at least one
  /// manifest.
  pub seal_lens: bool,
  /// Each verb of the project, in the order of the verbs' names.
  pub verbs: Vec<VerbConfig>,
}

/// One verb in the answer of `config`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VerbConfig {
  /// The verb.
  pub verb: VerbName,
  /// The verb's effect class.
  pub class: EffectClass,
  /// True when a run of the verb waits for the human's approval under the
  /// caller's ceiling. A host whose policy has no approver refuses a submit
  /// of such a run with `approver_missing`.
  pub waits: bool,
  /// The lens that the policy gives the verb, or null for none. The answer
  /// of a submit names each run's lens as the host filled it.
  pub lens: Option<LensName>,
  /// The names of the secrets that each task of the verb gets.
  pub secrets: BTreeSet<SecretName>,
  /// The shape of the verb's arguments.
  pub args: ArgsShape,
}
