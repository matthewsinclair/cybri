//! Facts: what a host says about itself.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::model::event::Timestamp;
use crate::model::ids::{HostName, LaneName, Rev};
use crate::model::lens::LensName;

/// What `facts` returns: the host at one time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Facts {
  /// The host.
  pub host: HostName,
  /// When the host read these facts, by its own clock.
  pub at: Timestamp,
  /// The system, eg `macos` or `linux`.
  pub os: String,
  /// The machine, eg `aarch64`.
  pub arch: String,
  /// The cores that jobs can use.
  pub cores: u32,
  /// The memory, in bytes.
  pub memory_bytes: u64,
  /// The load over the last 1, 5, and 15 minutes.
  pub load: [f64; 3],
  /// Each disk that holds the host's stores.
  pub disks: Vec<Disk>,
  /// Each lane and how much of it is in use.
  pub lanes: Vec<Lane>,
  /// The version of each tool that the host has for jobs, by the tool's
  /// name. Each result records the versions that its job used.
  pub tools: BTreeMap<String, String>,
  /// Each lens that the host reads, in the order of [`LensName`].
  pub lenses: Vec<LensName>,
  /// The version of cybrid.
  pub cybrid: String,
  /// The SOE version of the host: the git revision of the flake that built
  /// its image, as the host's policy declares it, or null when the host
  /// declares none.
  pub soe: Option<Rev>,
}

/// One disk that holds the host's stores.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Disk {
  /// Where it is mounted.
  pub mount: String,
  /// The free space, in bytes.
  pub free_bytes: u64,
  /// The size, in bytes.
  pub total_bytes: u64,
}

/// One lane of the host.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Lane {
  /// The lane.
  pub lane: LaneName,
  /// How many jobs the lane admits at one time.
  pub capacity: u32,
  /// The most memory, in bytes, that each job of the lane can use, or null
  /// for no limit.
  pub memory_max_bytes: Option<u64>,
  /// How many jobs it holds now.
  pub in_use: u32,
}

#[cfg(test)]
mod tests;
