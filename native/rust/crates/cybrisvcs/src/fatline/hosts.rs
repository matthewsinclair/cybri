//! The host list: a file that a person writes, which names each host by its
//! name and its endpoint, and the local clone of each project. `cybri mcp`
//! and `cybri-top` read it here, its one home (STaeb93a7).
//!
//! The list gives no right. It says which hosts a client can reach, and how.
//! A file that a person writes refuses a host or a clone named twice, so it
//! loses no entry. An ssh host names its destination, its key, and its known
//! hosts file, as [`Ssh`] reads them, and never ssh's program.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::fatline::client::{Endpoint, Ssh};
use crate::model::ids::RepoName;
use crate::wire::unique;

/// The host list, as a client reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostList {
  /// Each host's endpoint, by its name in the list.
  pub hosts: BTreeMap<String, Endpoint>,
  /// The local clone of each project, by the project's name.
  pub clones: BTreeMap<RepoName, PathBuf>,
}

/// Why a host list cannot be read. The words name no path: the caller
/// names the file.
#[derive(Debug, thiserror::Error)]
pub enum HostsError {
  /// The file cannot be read.
  #[error("{0}")]
  Unread(String),
  /// The text is not a host list.
  #[error("{0}")]
  Shape(String),
  /// The list names no host.
  #[error("it names no host")]
  NoHost,
}

/// The host list, as the human writes it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ListShape {
  #[serde(deserialize_with = "unique::map")]
  hosts: BTreeMap<String, HostShape>,
  #[serde(default, deserialize_with = "unique::map")]
  clones: BTreeMap<RepoName, PathBuf>,
}

/// A host of the list: a socket, or a cybrid through ssh.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum HostShape {
  Socket(PathBuf),
  Ssh(Ssh),
}

/// Reads the host list from its text: a pure function.
pub fn parse(text: &[u8]) -> Result<HostList, HostsError> {
  let list: ListShape =
    serde_json::from_slice(text).map_err(|error| HostsError::Shape(error.to_string()))?;
  if list.hosts.is_empty() {
    return Err(HostsError::NoHost);
  }
  let hosts = list
    .hosts
    .into_iter()
    .map(|(name, host)| {
      let endpoint = match host {
        HostShape::Socket(path) => Endpoint::Socket(path),
        HostShape::Ssh(ssh) => Endpoint::Ssh(ssh),
      };
      (name, endpoint)
    })
    .collect();
  Ok(HostList {
    hosts,
    clones: list.clones,
  })
}

/// Reads the host list from the file at `path`.
pub fn read(path: &Path) -> Result<HostList, HostsError> {
  let text = fs::read(path).map_err(|error| HostsError::Unread(error.to_string()))?;
  parse(&text)
}
