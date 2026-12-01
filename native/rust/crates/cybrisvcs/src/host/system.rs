//! The host's own figures for `facts`: its memory, its load, and the disk
//! that holds a path.
//!
//! Each read asks the system at the call. What the system gives is read by
//! pure functions, so a test checks each form that a system gives, on any
//! host. On Linux, the memory and the load come from `/proc/meminfo` and
//! `/proc/loadavg`. On macOS, they come from `sysctl`, by its absolute path
//! and with no environment. On each system, the figures of a disk come from
//! `statvfs` of the path, so they are the figures of the disk that holds it.

use std::fs;
use std::io;
use std::path::Path;
#[cfg(target_os = "macos")]
use std::process::Command;

use crate::model::facts::Disk;

/// The path of `sysctl` on macOS.
#[cfg(target_os = "macos")]
const SYSCTL: &str = "/usr/sbin/sysctl";

/// The memory and the load of the host.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Figures {
  /// The memory, in bytes.
  pub memory_bytes: u64,
  /// The load over the last 1, 5, and 15 minutes.
  pub load: [f64; 3],
}

/// Why the host cannot give one of its figures.
#[derive(Debug, thiserror::Error)]
pub enum SystemError {
  /// A read of the system failed.
  #[error("cannot read {what}: {source}")]
  Read {
    /// What the host read.
    what: &'static str,
    /// Why the read failed.
    #[source]
    source: io::Error,
  },
  /// The system gave a form that the host cannot read.
  #[error("cannot read {what} from {text:?}")]
  Form {
    /// What the host read.
    what: &'static str,
    /// What the system gave.
    text: String,
  },
  /// A program that the host runs for a figure exited with an error.
  #[error("{what} failed ({status}): {stderr}")]
  Failed {
    /// The program.
    what: &'static str,
    /// How it exited.
    status: String,
    /// What it wrote to its stderr.
    stderr: String,
  },
}

/// The cores that jobs can use: the parallelism that the system gives this
/// process.
pub fn cores() -> Result<u32, SystemError> {
  let cores = std::thread::available_parallelism().map_err(read("the cores"))?;
  Ok(u32::try_from(cores.get()).unwrap_or(u32::MAX))
}

/// The memory and the load, as the system gives them now.
#[cfg(target_os = "macos")]
pub fn figures() -> Result<Figures, SystemError> {
  let text = sysctl(&["hw.memsize", "vm.loadavg"])?;
  sysctl_figures(&text).ok_or_else(|| form("sysctl's figures", &text))
}

/// The values of the sysctl variables `names`, one on each line, by
/// `sysctl -n` at its absolute path and with no environment.
#[cfg(target_os = "macos")]
pub fn sysctl(names: &[&str]) -> Result<String, SystemError> {
  let args: Vec<&str> = ["-n"].into_iter().chain(names.iter().copied()).collect();
  run_bare("sysctl", SYSCTL, &args)
}

/// The output of the program at `path`, which `what` names, with `args`
/// and no environment. A program that exits with an error gives its
/// stderr.
#[cfg(target_os = "macos")]
pub fn run_bare(what: &'static str, path: &str, args: &[&str]) -> Result<String, SystemError> {
  let output = Command::new(path)
    .env_clear()
    .args(args)
    .output()
    .map_err(read(what))?;
  if !output.status.success() {
    return Err(SystemError::Failed {
      what,
      status: output.status.to_string(),
      stderr: String::from_utf8_lossy(&output.stderr)
        .trim_end()
        .to_owned(),
    });
  }
  Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The memory and the load, as the system gives them now.
#[cfg(not(target_os = "macos"))]
pub fn figures() -> Result<Figures, SystemError> {
  let meminfo = fs::read_to_string("/proc/meminfo").map_err(read("/proc/meminfo"))?;
  let loadavg = fs::read_to_string("/proc/loadavg").map_err(read("/proc/loadavg"))?;
  Ok(Figures {
    memory_bytes: meminfo_bytes(&meminfo).ok_or_else(|| form("/proc/meminfo", &meminfo))?,
    load: proc_loadavg(&loadavg).ok_or_else(|| form("/proc/loadavg", &loadavg))?,
  })
}

/// The free space and the size of the disk that holds `path`, and where that
/// disk is mounted.
pub fn disk(path: &Path) -> Result<Disk, SystemError> {
  let path = fs::canonicalize(path).map_err(read("the path of the disk"))?;
  let stat = rustix::fs::statvfs(&path).map_err(|errno| SystemError::Read {
    what: "the figures of the disk",
    source: errno.into(),
  })?;
  Ok(Disk {
    mount: mount_of(&path)?,
    free_bytes: stat.f_bavail.saturating_mul(stat.f_frsize),
    total_bytes: stat.f_blocks.saturating_mul(stat.f_frsize),
  })
}

/// Where the disk that holds `path` is mounted, as `statfs` names it.
#[cfg(target_os = "macos")]
fn mount_of(path: &Path) -> Result<String, SystemError> {
  let stat = rustix::fs::statfs(path).map_err(|errno| SystemError::Read {
    what: "the mount of the disk",
    source: errno.into(),
  })?;
  let name: Vec<u8> = stat
    .f_mntonname
    .iter()
    .take_while(|&&byte| byte != 0)
    .map(|&byte| byte.to_ne_bytes()[0])
    .collect();
  Ok(String::from_utf8_lossy(&name).into_owned())
}

/// Where the disk that holds `path` is mounted: the highest directory above
/// `path` that is on the same device.
#[cfg(not(target_os = "macos"))]
fn mount_of(path: &Path) -> Result<String, SystemError> {
  use std::os::unix::fs::MetadataExt;

  let device = |at: &Path| {
    fs::metadata(at)
      .map(|meta| meta.dev())
      .map_err(read("a directory above the disk's path"))
  };
  let own = device(path)?;
  let mut mount = path;
  while let Some(parent) = mount.parent() {
    if device(parent)? != own {
      break;
    }
    mount = parent;
  }
  Ok(mount.display().to_string())
}

/// The figures from `sysctl -n hw.memsize vm.loadavg`: the memory in bytes on
/// the first line, and the load on the second, eg `{ 0.52 0.58 0.59 }`.
pub fn sysctl_figures(text: &str) -> Option<Figures> {
  let mut lines = text.lines();
  let memory_bytes = lines.next()?.trim().parse().ok()?;
  let load = lines.next()?.trim().strip_prefix('{')?.strip_suffix('}')?;
  Some(Figures {
    memory_bytes,
    load: three(load)?,
  })
}

/// The memory from `/proc/meminfo`: its `MemTotal` line, which gives kB.
pub fn meminfo_bytes(text: &str) -> Option<u64> {
  meminfo_field(text, "MemTotal")
}

/// The bytes on the line `key` of `/proc/meminfo`, which gives kB.
pub fn meminfo_field(text: &str, key: &str) -> Option<u64> {
  let line = text.lines().find(|line| {
    line
      .strip_prefix(key)
      .is_some_and(|rest| rest.starts_with(':'))
  })?;
  let mut words = line.split_whitespace().skip(1);
  let kib: u64 = words.next()?.parse().ok()?;
  match words.next()? {
    "kB" => kib.checked_mul(1024),
    _ => None,
  }
}

/// The load from `/proc/loadavg`: its first three numbers.
pub fn proc_loadavg(text: &str) -> Option<[f64; 3]> {
  three(text)
}

/// The first three words of `text`, each a load: a finite number that is not
/// negative.
fn three(text: &str) -> Option<[f64; 3]> {
  let mut words = text.split_whitespace();
  let mut load = [0.0; 3];
  for slot in &mut load {
    let value: f64 = words.next()?.parse().ok()?;
    if !value.is_finite() || value < 0.0 {
      return None;
    }
    *slot = value;
  }
  Some(load)
}

/// A read error of `what`.
fn read(what: &'static str) -> impl FnOnce(io::Error) -> SystemError {
  move |source| SystemError::Read { what, source }
}

/// A form error of `what`, with the text that the system gave.
fn form(what: &'static str, text: &str) -> SystemError {
  SystemError::Form {
    what,
    text: text.to_owned(),
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn sysctl_gives_the_memory_then_the_load() {
    let figures = sysctl_figures("137438953472\n{ 3.39 4.64 4.37 }\n").unwrap();
    assert_eq!(figures.memory_bytes, 137_438_953_472);
    assert_eq!(figures.load, [3.39, 4.64, 4.37]);
  }

  #[test]
  fn a_sysctl_form_that_the_host_cannot_read_gives_nothing() {
    for text in [
      "",
      "137438953472\n",
      "lots\n{ 3.39 4.64 4.37 }\n",
      "137438953472\n3.39 4.64 4.37\n",
      "137438953472\n{ 3.39 4.64 }\n",
      "137438953472\n{ 3.39 -1 4.37 }\n",
      "137438953472\n{ 3.39 NaN 4.37 }\n",
    ] {
      assert_eq!(sysctl_figures(text), None, "{text:?}");
    }
  }

  #[test]
  fn proc_gives_the_memory_in_kib_and_the_load_first() {
    let meminfo = "MemTotal:        3995396 kB\nMemFree:          123456 kB\n";
    assert_eq!(meminfo_bytes(meminfo), Some(3_995_396 * 1024));
    assert_eq!(
      proc_loadavg("0.52 0.58 0.59 1/389 12345\n"),
      Some([0.52, 0.58, 0.59])
    );
  }

  #[test]
  fn a_proc_form_that_the_host_cannot_read_gives_nothing() {
    for meminfo in [
      "",
      "MemFree: 1 kB\n",
      "MemTotal: 1 MB\n",
      "MemTotal: x kB\n",
    ] {
      assert_eq!(meminfo_bytes(meminfo), None, "{meminfo:?}");
    }
    for loadavg in ["", "0.52 0.58\n", "0.52 x 0.59 1/389 12345\n"] {
      assert_eq!(proc_loadavg(loadavg), None, "{loadavg:?}");
    }
  }

  #[test]
  fn this_host_gives_its_cores_memory_load_and_the_disk_of_a_path() {
    assert!(cores().unwrap() >= 1);
    let figures = figures().unwrap();
    assert!(figures.memory_bytes > 0);
    assert!(
      figures
        .load
        .iter()
        .all(|load| load.is_finite() && *load >= 0.0)
    );
    let disk = disk(&std::env::temp_dir()).unwrap();
    assert!(disk.total_bytes > 0 && disk.free_bytes <= disk.total_bytes);
    assert!(disk.mount.starts_with('/'), "{}", disk.mount);
  }
}
