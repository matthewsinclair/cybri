//! The memory peak of a job's unit.
//!
//! When a job runs in a transient unit of the user's systemd of its own
//! (`jobs_run_in` systemd_user), cymgr reads the peak of its unit's cgroup
//! at its end, when each task has ended, and writes it in the job's
//! directory ([`JobDir::memory_peak`]). So the record of the peak needs no
//! systemd-run and no journal, and a restart of cybrid does not lose it
//! (Ic9bb1eb). cymgr writes it while it holds the job's lock, so a host
//! that waits for the lock finds it.
//!
//! cymgr reads the peak only when its own cgroup is the job's unit. In a
//! session, and on a host with no cgroup v2, eg macOS, it reads nothing and
//! writes nothing.

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::job::files::{JobDir, unit_name};
use crate::job::run::write_durably;
use crate::model::ids::JobId;

/// Where the host mounts cgroup v2.
pub const CGROUP_ROOT: &str = "/sys/fs/cgroup";

/// The cgroups of this process.
const OWN_CGROUPS: &str = "/proc/self/cgroup";

/// The file in a cgroup that holds the most bytes of memory that the
/// cgroup used.
const PEAK: &str = "memory.peak";

/// The directory of the job `job`'s unit under `root`, where cgroup v2 is
/// mounted, from `cgroups`, the text of a process's `cgroup` file in
/// `/proc`: the cgroup on its line for cgroup v2, `0::<path>`. Nothing when
/// that cgroup is not the job's unit, `cymgr-<job id>.service`, or when the
/// text has no line for cgroup v2. The one rule by which cymgr and the host
/// find a job's unit.
pub fn unit_cgroup(cgroups: &str, root: &Path, job: &JobId) -> Option<PathBuf> {
  let cgroup = cgroups.lines().find_map(|line| line.strip_prefix("0::"))?;
  let unit = format!("{}.service", unit_name(job));
  let own = Path::new(cgroup).file_name()? == OsStr::new(&unit);
  own.then(|| root.join(cgroup.trim_start_matches('/')))
}

/// The `memory.peak` file of the job `job`'s unit ([`unit_cgroup`]).
pub fn peak_file(cgroups: &str, root: &Path, job: &JobId) -> Option<PathBuf> {
  Some(unit_cgroup(cgroups, root, job)?.join(PEAK))
}

/// The bytes in `text`, the text of a `memory.peak` file. Nothing for text
/// that is not a count of bytes, or for 0, which no unit that ran a job
/// has.
pub fn peak_bytes(text: &str) -> Option<u64> {
  text.trim().parse().ok().filter(|&bytes| bytes > 0)
}

/// Writes the peak of the job `job`'s unit in the job's directory `dir`,
/// when this process runs in the job's unit. A peak that cymgr cannot read
/// or write puts a line in cymgr's log, and the job's directory then has no
/// peak.
pub fn record_peak(dir: &JobDir, job: &JobId) {
  match fs::read_to_string(OWN_CGROUPS) {
    Ok(cgroups) => record_peak_from(dir, job, &cgroups, Path::new(CGROUP_ROOT)),
    Err(error) if error.kind() == io::ErrorKind::NotFound => {}
    Err(error) => eprintln!("cymgr: cannot read {OWN_CGROUPS}: {error}"),
  }
}

/// [`record_peak`], with `cgroups` as the text of `/proc/self/cgroup`, and
/// cgroup v2 at `root`.
fn record_peak_from(dir: &JobDir, job: &JobId, cgroups: &str, root: &Path) {
  let Some(file) = peak_file(cgroups, root, job) else {
    return;
  };
  let text = match fs::read_to_string(&file) {
    Ok(text) => text,
    Err(error) => {
      eprintln!(
        "cymgr: cannot read the memory peak {}: {error}",
        file.display()
      );
      return;
    }
  };
  let Some(bytes) = peak_bytes(&text) else {
    eprintln!(
      "cymgr: the memory peak {} holds no count of bytes: {:?}",
      file.display(),
      text.trim()
    );
    return;
  };
  let path = dir.memory_peak();
  if let Err(error) = write_durably(&path, bytes.to_string().as_bytes()) {
    eprintln!(
      "cymgr: cannot write the memory peak {}: {error}",
      path.display()
    );
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::job::testdir::TestDir;

  /// The cgroup of the unit of the job `job`, under the user's manager.
  fn unit_cgroup(job: &JobId) -> String {
    format!(
      "/user.slice/user-1000.slice/user@1000.service/app.slice/{}.service",
      unit_name(job)
    )
  }

  // AT-0d4c4793.55: the peak's file is the memory.peak of the cgroup on the
  // cgroup v2 line, and only when that cgroup is the job's own unit: not
  // cybrid's unit, not another job's unit, and not on a host with cgroup v1
  // alone (Ic9bb1eb).
  #[test]
  fn the_peak_is_read_only_from_the_job_s_own_unit_on_cgroup_v2() {
    let job = JobId::parse("1764300000000-1").unwrap();
    let other = JobId::parse("1764300000000-2").unwrap();
    let root = Path::new("/sys/fs/cgroup");
    let cgroup = unit_cgroup(&job);

    let own = format!("0::{cgroup}\n");
    let want = root.join(cgroup.trim_start_matches('/')).join(PEAK);
    assert_eq!(peak_file(&own, root, &job), Some(want));

    let session = "0::/user.slice/user-1000.slice/user@1000.service/app.slice/cybri.service\n";
    let elsewhere = format!("0::{}\n", unit_cgroup(&other));
    let v1 = format!("12:memory:{cgroup}\n");
    for cgroups in [session, elsewhere.as_str(), v1.as_str(), ""] {
      assert_eq!(peak_file(cgroups, root, &job), None, "{cgroups:?}");
    }
  }

  // AT-0d4c4793.56: a peak is a count of bytes above 0 (Ic9bb1eb).
  #[test]
  fn a_peak_is_a_count_of_bytes_above_0() {
    assert_eq!(peak_bytes("8589934592\n"), Some(8_589_934_592));
    for text in ["0\n", "max\n", "", "-1"] {
      assert_eq!(peak_bytes(text), None, "{text:?}");
    }
  }

  // AT-0d4c4793.57: cymgr writes the peak of its own unit in the job's
  // directory. A unit whose cgroup has no memory.peak, eg on a kernel
  // before it, gives no peak, and so does a cgroup that is not the job's
  // (Ic9bb1eb).
  #[test]
  fn cymgr_writes_its_unit_s_peak_in_the_job_s_directory_and_nothing_without_one() {
    let dir = TestDir::new("peak-write");
    let root = dir.path().join("cgroup");
    let job = JobId::parse("1764300000000-1").unwrap();
    let cgroup = unit_cgroup(&job);
    let cgroups = format!("0::{cgroup}\n");
    let unit = root.join(cgroup.trim_start_matches('/'));
    fs::create_dir_all(&unit).unwrap();
    let job_dir = JobDir::new(dir.path().join("job"));
    fs::create_dir_all(job_dir.root()).unwrap();

    record_peak_from(&job_dir, &job, &cgroups, &root);
    assert!(
      !job_dir.memory_peak().exists(),
      "a peak with no memory.peak"
    );

    let other = JobId::parse("1764300000000-2").unwrap();
    let peak = 4096_u64;
    fs::write(unit.join(PEAK), format!("{peak}\n")).unwrap();
    record_peak_from(&job_dir, &other, &cgroups, &root);
    assert!(
      !job_dir.memory_peak().exists(),
      "a peak of another job's unit"
    );

    record_peak_from(&job_dir, &job, &cgroups, &root);
    assert_eq!(
      fs::read_to_string(job_dir.memory_peak()).unwrap(),
      peak.to_string()
    );
  }
}
