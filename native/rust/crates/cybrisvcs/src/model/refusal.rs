//! Refusals: why the host does not do what a call asks.
//!
//! Each function of the trait that the facade implements gives a typed
//! refusal. serve puts it on the wire as the error object of its kind, with
//! its message, its next step, and its fields as the detail. The host gives
//! these refusals itself, so this type is the one home of the host's
//! refusals. cc owns what each refusal means and its next step, and ic owns
//! its shape on the wire.

use serde::Serialize;

use crate::model::LensName;
use crate::model::calls::{APPROVER_HOST_FLAG, APPROVER_KEY_FLAG};
use crate::model::grant::{Ceiling, Widenings};
use crate::model::ids::{
  IdentityName, JobId, RepoName, RequestId, Rev, Sha256, TaskPath, VerbName,
};
use crate::model::state::JobState;
use crate::model::tree::BundleError;
use crate::model::verbs::ArgsWhy;
use crate::model::work::WorkError;
use crate::wire::{ErrorKind, Method};

/// The next step of an `internal` error, whether the host gives it
/// ([`Refusal::Internal`]) or the bridge does.
pub const INTERNAL_NEXT: &str =
  "call again once, and if the host fails again, tell the host's owner";

/// Why the host does not do what a call asks. Each variant is one error
/// kind of the host's side, or `internal`. Its fields go on the wire as the
/// error's detail, an object with no tag, because the kind names the
/// variant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error)]
#[serde(untagged)]
pub enum Refusal {
  /// The host does not hold the revision for the project.
  #[error("host does not hold {rev} of {repo}")]
  RevMissing {
    /// The project.
    repo: RepoName,
    /// The revision.
    rev: Rev,
  },
  /// The host's policy has no project of that name.
  #[error("host's policy has no project {repo}")]
  RepoUnknown {
    /// The project.
    repo: RepoName,
  },
  /// The host's policy has no such verb for the project.
  #[error("host's policy has no verb {verb} for {repo}")]
  VerbUnknown {
    /// The project.
    repo: RepoName,
    /// The verb.
    verb: VerbName,
  },
  /// A run names a lens that is not the one that the host gives its verb.
  /// The host fills each run's lens, so a run can leave it out.
  #[error(
    "run of verb {verb} names lens {}, and host gives that verb {}",
    .named.as_str(),
    lens_text(*.lens)
  )]
  LensMismatch {
    /// The verb.
    verb: VerbName,
    /// The lens that the host gives the verb, or null for none.
    lens: Option<LensName>,
    /// The lens that the run names.
    named: LensName,
  },
  /// The revision's `bin/.devbin/manifest.sha256` is one that the host's
  /// policy accepts, and files of the revision differ from it, so the host
  /// runs no task of it.
  #[error("revision's devbin differs from its manifest in {files} of its files, first {file}")]
  ManifestMismatch {
    /// The path of the first file that differs, in the manifest's order, or
    /// the whole line when that line is not a file's line or comes after the
    /// most lines that the host reads (`host::devbin::LINES_MAX`).
    file: String,
    /// How many files differ.
    files: u64,
  },
  /// An argument of a task does not fit its verb's shape in the policy,
  /// after the `{item}` swap. The detail names the task by its path, so it
  /// echoes no text of the work back.
  #[error(
    "task {task} of verb {verb} has an argument at index {at} that does not fit the verb's shape: {}",
    args_why_text(*.why)
  )]
  ArgsRefused {
    /// The verb.
    verb: VerbName,
    /// The task, eg `2`, or `1.3` for item 3 of step 1.
    task: TaskPath,
    /// The argument's index in the task's arguments. For `value_missing` it
    /// is the option's own index, and for `too_few_values` it is the count
    /// of the arguments.
    at: usize,
    /// Why it does not fit.
    why: ArgsWhy,
  },
  /// The work breaks a rule of its form.
  #[error("work breaks a rule of its form: {why}")]
  WorkRefused {
    /// The rule that the work breaks.
    why: WorkError,
  },
  /// The caller used this request id for other work.
  #[error("request {request} was used for other work, which is job {job}")]
  RequestConflict {
    /// The request id.
    request: RequestId,
    /// The job that has the request id. It is always the caller's own.
    job: JobId,
  },
  /// The grant does not allow the work.
  #[error("work asks for more than its grant gives, in {} way(s)", .widenings.0.len())]
  NotAllowed {
    /// Each way in which the work asks for more than the grant gives.
    widenings: Widenings,
  },
  /// The caller has no job with that id. An agent has only the jobs that it
  /// submitted.
  #[error("host has no job {job} for this caller")]
  JobUnknown {
    /// The job.
    job: JobId,
  },
  /// The job's work plans no task at that path.
  #[error("job {job} has no task {task}")]
  TaskUnknown {
    /// The job.
    job: JobId,
    /// The task.
    task: TaskPath,
  },
  /// The host has less free space than its policy needs: a first chunk of
  /// a bundle whose size would take the free space below the policy's floor
  /// gets it.
  #[error("host has {free_bytes} bytes free, and its policy needs {need_bytes}")]
  DiskLow {
    /// The free space, in bytes.
    free_bytes: u64,
    /// The free space that the policy needs, in bytes.
    need_bytes: u64,
  },
  /// The host's policy has no such identity.
  #[error("host's policy has no identity {identity}")]
  IdentityUnknown {
    /// The identity.
    identity: IdentityName,
  },
  /// A chunk of a bundle does not start where the host's copy of that
  /// bundle ends. A transfer that the host dropped holds no bytes.
  #[error("host holds {received} bytes of bundle {bundle}, and chunk starts elsewhere")]
  ChunkOutOfOrder {
    /// The bundle.
    bundle: Sha256,
    /// The bytes of the bundle that the host holds, from its start. The
    /// next chunk starts here.
    received: u64,
  },
  /// The host does not take the bundle, and keeps none of its bytes.
  #[error("host does not take bundle {bundle}: {why}")]
  BundleRefused {
    /// The bundle.
    bundle: Sha256,
    /// Why the host does not take it.
    why: BundleError,
  },
  /// The host stops, on SIGTERM or SIGINT. It ends each wait in progress,
  /// and it takes no call that comes after the stop began. Each job goes
  /// on, and the next cybrid on the host finds it. The detail is an empty
  /// object, because the call that the stop ends names all that its caller
  /// needs to call again.
  #[error("host stops, so it takes no more calls")]
  HostStopping {},
  /// The caller is not the policy's approver, so it can neither list nor
  /// grant an approval. The detail is an empty object: the caller's own
  /// identity is the one fact, and the caller knows it.
  #[error("only the host's approver lists and grants approvals")]
  NotApprover {},
  /// The policy's approver called a method other than hello and the
  /// approvals, which are all that the host serves it.
  #[error("approver calls only hello and approvals, and {} is neither", .method.as_str())]
  ApprovalsOnly {
    /// The method that the approver called.
    method: Method,
  },
  /// A grant names a digest that is not the digest of the parked job's
  /// work. The detail names the job alone, so a wrong digest shows nothing
  /// of the right one.
  #[error("grant of job {job} names a digest that is not its work's")]
  DigestMismatch {
    /// The job.
    job: JobId,
  },
  /// A grant names a job that is not parked.
  #[error("job {job} is not parked")]
  NotParked {
    /// The job.
    job: JobId,
    /// Where the job stands.
    state: JobState,
  },
  /// The first chunk of a new transfer comes from a caller that holds as
  /// many open transfers as its rights allow (T8 of the threat model).
  #[error("caller holds {open} open transfers, and its rights allow {most} at one time")]
  TransfersBusy {
    /// The caller's open transfers.
    open: u32,
    /// The most that its rights allow at one time.
    most: u32,
  },
  /// A grant's signature does not verify with the approver's key over the
  /// host's name, the job, and the digest of its work, in the grant's
  /// namespace. The job stays parked.
  #[error(
    "grant's signature does not verify with approver's key over this host, job {job}, and its digest"
  )]
  SignatureRefused {
    /// The job.
    job: JobId,
  },
  /// The host's policy has no approver, and a step of the work waits for
  /// the human's grant: its verb publishes, or its class is above the
  /// caller's ceiling. Only the approver signs a grant, so none can come,
  /// and the host takes no such work, where a host with an approver parks
  /// it. The detail names the ceiling and each verb that waits.
  #[error(
    "host's policy has no approver to grant {} verb(s) above caller's ceiling: {}",
    .verbs.len(),
    verbs_text(.verbs)
  )]
  ApproverMissing {
    /// The caller's ceiling.
    ceiling: Ceiling,
    /// Each verb of the work that waits for a grant, once each, in the
    /// order of the steps.
    verbs: Vec<VerbName>,
  },
  /// The host failed in a way that the call did not cause.
  #[error("host failed: {what}")]
  Internal {
    /// What failed. It never holds a secret's value.
    what: String,
  },
}

impl Refusal {
  /// The refusal for a failure of the host that the call did not cause,
  /// with what failed.
  pub fn internal(error: impl std::fmt::Display) -> Refusal {
    Refusal::Internal {
      what: error.to_string(),
    }
  }

  /// The error kind on the wire.
  pub fn kind(&self) -> ErrorKind {
    match self {
      Refusal::RevMissing { .. } => ErrorKind::RevMissing,
      Refusal::RepoUnknown { .. } => ErrorKind::RepoUnknown,
      Refusal::VerbUnknown { .. } => ErrorKind::VerbUnknown,
      Refusal::LensMismatch { .. } => ErrorKind::LensMismatch,
      Refusal::ManifestMismatch { .. } => ErrorKind::ManifestMismatch,
      Refusal::ArgsRefused { .. } => ErrorKind::ArgsRefused,
      Refusal::WorkRefused { .. } => ErrorKind::WorkRefused,
      Refusal::RequestConflict { .. } => ErrorKind::RequestConflict,
      Refusal::NotAllowed { .. } => ErrorKind::NotAllowed,
      Refusal::JobUnknown { .. } => ErrorKind::JobUnknown,
      Refusal::TaskUnknown { .. } => ErrorKind::TaskUnknown,
      Refusal::DiskLow { .. } => ErrorKind::DiskLow,
      Refusal::IdentityUnknown { .. } => ErrorKind::IdentityUnknown,
      Refusal::ChunkOutOfOrder { .. } => ErrorKind::ChunkOutOfOrder,
      Refusal::BundleRefused { .. } => ErrorKind::BundleRefused,
      Refusal::HostStopping {} => ErrorKind::HostStopping,
      Refusal::NotApprover {} => ErrorKind::NotApprover,
      Refusal::ApprovalsOnly { .. } => ErrorKind::ApprovalsOnly,
      Refusal::DigestMismatch { .. } => ErrorKind::DigestMismatch,
      Refusal::NotParked { .. } => ErrorKind::NotParked,
      Refusal::TransfersBusy { .. } => ErrorKind::TransfersBusy,
      Refusal::SignatureRefused { .. } => ErrorKind::SignatureRefused,
      Refusal::ApproverMissing { .. } => ErrorKind::ApproverMissing,
      Refusal::Internal { .. } => ErrorKind::Internal,
    }
  }

  /// The step to take next.
  pub fn next(&self) -> String {
    match self {
      Refusal::RevMissing { rev, .. } => format!(
        "send {rev} with {}, then submit again",
        Method::TreePut.as_str()
      ),
      Refusal::RepoUnknown { .. } => "name a project that the host's policy has".to_owned(),
      Refusal::VerbUnknown { repo, .. } => format!("name a verb that {repo} defines"),
      Refusal::LensMismatch { verb, .. } => {
        format!("leave the lens of the run of {verb} out, and the host gives it the verb's lens")
      }
      Refusal::ManifestMismatch { .. } => format!(
        "commit devbin's files as its install wrote them, send the revision with {}, then submit again",
        Method::TreePut.as_str()
      ),
      Refusal::ArgsRefused { verb, .. } => format!(
        "fit each argument of {verb} to its shape, as {} shows it, then submit again",
        Method::Config.as_str()
      ),
      Refusal::WorkRefused { .. } => {
        "change the work as the detail says, then submit again".to_owned()
      }
      Refusal::RequestConflict { job, .. } => {
        format!("send new work with a new request id, or send the work of job {job} again")
      }
      Refusal::NotAllowed { .. } => {
        "ask for no more than the grant gives: the detail names each way".to_owned()
      }
      Refusal::JobUnknown { .. } => format!(
        "name a job that {} gave this caller",
        Method::Submit.as_str()
      ),
      Refusal::TaskUnknown { job, .. } => format!(
        "name a task of job {job}, as {} lists them",
        Method::Status.as_str()
      ),
      Refusal::DiskLow { .. } => {
        "call again when the host has more free space, or use another host".to_owned()
      }
      Refusal::IdentityUnknown { .. } => {
        "connect with an identity that the host's policy names".to_owned()
      }
      Refusal::ChunkOutOfOrder { bundle, received } => {
        format!("send the chunk of bundle {bundle} that starts at byte {received}")
      }
      Refusal::BundleRefused { bundle, why } => bundle_next(bundle, why),
      Refusal::HostStopping {} => {
        "each job goes on: connect again when cybrid is back on this host, and call again"
          .to_owned()
      }
      Refusal::NotApprover {} => {
        "ask the human to grant it, with the approver's key on the human's machine".to_owned()
      }
      Refusal::ApprovalsOnly { .. } => format!(
        "call {} or {}, or connect with an agent's key",
        Method::ApprovalsList.as_str(),
        Method::ApprovalsGrant.as_str()
      ),
      Refusal::DigestMismatch { job } => format!(
        "call {} again, and grant job {job} with the digest that it shows",
        Method::ApprovalsList.as_str()
      ),
      Refusal::NotParked { .. } => format!(
        "call {} for the jobs that wait for a grant",
        Method::ApprovalsList.as_str()
      ),
      Refusal::SignatureRefused { .. } => format!(
        "grant again with the approver's {APPROVER_KEY_FLAG}, and with {APPROVER_HOST_FLAG} as \
         the name of this host in its policy"
      ),
      Refusal::TransfersBusy { .. } => {
        "finish an open transfer, or wait until an idle one goes, then send the first chunk again"
          .to_owned()
      }
      Refusal::ApproverMissing { .. } => format!(
        "submit only verbs that {} shows with waits false, or use a host that has an approver",
        Method::Config.as_str()
      ),
      Refusal::Internal { .. } => INTERNAL_NEXT.to_owned(),
    }
  }
}

/// The text of a lens in a refusal's message: its name, or "no lens".
fn lens_text(lens: Option<LensName>) -> &'static str {
  lens.map_or("no lens", LensName::as_str)
}

/// The words of why an argument does not fit, in a refusal's message.
fn args_why_text(why: ArgsWhy) -> &'static str {
  match why {
    ArgsWhy::OptionUnknown => "it starts with - and is not an option of the verb",
    ArgsWhy::ValueMissing => "option takes a value, and no argument comes after it",
    ArgsWhy::Dash => "option's value starts with -",
    ArgsWhy::ValueType => "value does not fit its type",
    ArgsWhy::TooManyValues => "verb takes no more values",
    ArgsWhy::TooFewValues => "verb takes more values than came",
  }
}

/// The verbs in a refusal's message, in their order.
fn verbs_text(verbs: &[VerbName]) -> String {
  let names: Vec<String> = verbs.iter().map(VerbName::to_string).collect();
  names.join(", ")
}

/// The step to take next for a bundle that the host does not take, by why.
fn bundle_next(bundle: &Sha256, why: &BundleError) -> String {
  match why {
    BundleError::SizeChanged { .. } => {
      format!("send bundle {bundle} again from its start, with its size in each chunk")
    }
    BundleError::NotItsDigest => {
      "send the bundle again from its start, named by the SHA-256 of the bytes that you send"
        .to_owned()
    }
    BundleError::NotABundle { .. } => {
      "make the bundle again with git bundle create, and send it from its start".to_owned()
    }
    BundleError::MissingBase { .. } => format!(
      "call {}, make the bundle again on a base that the host holds, and send it from its start",
      Method::TreeHave.as_str()
    ),
  }
}

/// One refusal of each kind, for tests.
#[cfg(test)]
pub(crate) fn one_of_each() -> Vec<Refusal> {
  use crate::model::grant::Widening;
  use crate::model::ids::LaneName;

  let repo = RepoName::parse("devbin").unwrap();
  let job = JobId::parse("j1").unwrap();
  vec![
    Refusal::RevMissing {
      repo: repo.clone(),
      rev: Rev::parse(&"a".repeat(40)).unwrap(),
    },
    Refusal::RepoUnknown { repo: repo.clone() },
    Refusal::VerbUnknown {
      repo,
      verb: VerbName::parse("test bats").unwrap(),
    },
    Refusal::LensMismatch {
      verb: VerbName::parse("test bats").unwrap(),
      lens: None,
      named: LensName::Tap,
    },
    Refusal::ManifestMismatch {
      file: "bin/.devbin/lib/runlog".to_owned(),
      files: 1,
    },
    Refusal::ArgsRefused {
      verb: VerbName::parse("test bats").unwrap(),
      task: TaskPath::Item { step: 1, item: 3 },
      at: 0,
      why: ArgsWhy::OptionUnknown,
    },
    Refusal::WorkRefused {
      why: WorkError::NoItems { step: 1 },
    },
    Refusal::RequestConflict {
      request: RequestId::parse("r1").unwrap(),
      job: job.clone(),
    },
    Refusal::NotAllowed {
      widenings: Widenings(vec![
        Widening::Repo,
        Widening::Lane(LaneName::parse("heavy").unwrap()),
      ]),
    },
    Refusal::JobUnknown { job: job.clone() },
    Refusal::TaskUnknown {
      job,
      task: TaskPath::Item { step: 1, item: 2 },
    },
    Refusal::DiskLow {
      free_bytes: 1 << 20,
      need_bytes: 1 << 30,
    },
    Refusal::IdentityUnknown {
      identity: IdentityName::parse("agent-1").unwrap(),
    },
    Refusal::ChunkOutOfOrder {
      bundle: Sha256::of(b"bundle"),
      received: 0,
    },
    Refusal::BundleRefused {
      bundle: Sha256::of(b"bundle"),
      why: BundleError::NotItsDigest,
    },
    Refusal::HostStopping {},
    Refusal::NotApprover {},
    Refusal::ApprovalsOnly {
      method: Method::Submit,
    },
    Refusal::DigestMismatch {
      job: JobId::parse("j2").unwrap(),
    },
    Refusal::NotParked {
      job: JobId::parse("j3").unwrap(),
      state: JobState::Running,
    },
    Refusal::TransfersBusy { open: 2, most: 2 },
    Refusal::SignatureRefused {
      job: JobId::parse("j4").unwrap(),
    },
    Refusal::ApproverMissing {
      ceiling: Ceiling::Read,
      verbs: vec![VerbName::parse("test bats").unwrap()],
    },
    Refusal::Internal {
      what: "the job store could not be read".to_owned(),
    },
  ]
}

#[cfg(test)]
mod tests {
  use std::collections::BTreeSet;

  use serde_json::json;

  use super::*;

  #[test]
  fn each_kind_of_the_hosts_side_and_internal_has_one_refusal() {
    let codes: Vec<i32> = one_of_each()
      .iter()
      .map(|refusal| refusal.kind().code())
      .collect();
    let distinct: BTreeSet<i32> = codes.iter().copied().collect();
    assert_eq!(distinct.len(), codes.len(), "two refusals share a kind");
    // The host side's kinds take positive codes.
    let want: BTreeSet<i32> = ErrorKind::ALL
      .into_iter()
      .filter(|kind| kind.code() > 0 || *kind == ErrorKind::Internal)
      .map(ErrorKind::code)
      .collect();
    assert_eq!(distinct, want);
  }

  #[test]
  fn each_refusal_has_a_message_a_next_step_and_an_object_for_its_detail() {
    for refusal in one_of_each() {
      assert!(
        !refusal.to_string().trim().is_empty(),
        "{refusal:?} has no message"
      );
      assert!(
        !refusal.next().trim().is_empty(),
        "{refusal:?} names no next step"
      );
      let detail = serde_json::to_value(&refusal).unwrap();
      assert!(detail.is_object(), "{refusal:?} has the detail {detail}");
    }
  }

  #[test]
  fn each_why_of_a_refused_bundle_has_a_next_step_of_its_own() {
    let bundle = Sha256::of(b"bundle");
    let steps: Vec<String> = crate::model::tree::one_of_each_why()
      .into_iter()
      .map(|why| Refusal::BundleRefused { bundle, why }.next())
      .collect();
    let distinct: BTreeSet<&String> = steps.iter().collect();
    assert_eq!(
      distinct.len(),
      steps.len(),
      "two whys share a step: {steps:?}"
    );
  }

  #[test]
  fn the_detail_is_the_fields_with_no_tag() {
    let refusal = Refusal::TaskUnknown {
      job: JobId::parse("j1").unwrap(),
      task: TaskPath::Item { step: 1, item: 2 },
    };
    assert_eq!(
      serde_json::to_value(refusal).unwrap(),
      json!({ "job": "j1", "task": "1.2" })
    );
  }

  #[test]
  fn a_refused_chunk_or_bundle_names_the_bundle_in_its_detail() {
    let bundle = Sha256::of(b"bundle");
    let out_of_order = Refusal::ChunkOutOfOrder {
      bundle,
      received: 4,
    };
    assert_eq!(
      serde_json::to_value(out_of_order).unwrap(),
      json!({ "bundle": bundle, "received": 4 })
    );
    let refused = Refusal::BundleRefused {
      bundle,
      why: BundleError::SizeChanged { first: 1, size: 2 },
    };
    assert_eq!(
      serde_json::to_value(refused).unwrap(),
      json!({ "bundle": bundle, "why": { "size_changed": { "first": 1, "size": 2 } } })
    );
  }

  // AT-81f8306a.22: the refusals of the approvals have the kinds and the
  // codes of ic's table, 1018 to 1021, and signature_refused 1023, and their details: not_approver an
  // empty object, approvals_only the method, digest_mismatch the job with
  // no digest, and not_parked the job and its state (C17).
  #[test]
  fn the_refusals_of_the_approvals_have_their_codes_and_their_details() {
    let job = JobId::parse("j1").unwrap();
    for (refusal, code, detail) in [
      (Refusal::NotApprover {}, 1018, json!({})),
      (
        Refusal::ApprovalsOnly {
          method: Method::Submit,
        },
        1019,
        json!({"method": "submit"}),
      ),
      (
        Refusal::DigestMismatch { job: job.clone() },
        1020,
        json!({"job": "j1"}),
      ),
      (
        Refusal::NotParked {
          job,
          state: JobState::Queued,
        },
        1021,
        json!({"job": "j1", "state": "queued"}),
      ),
      (
        Refusal::SignatureRefused {
          job: JobId::parse("j1").unwrap(),
        },
        1023,
        json!({"job": "j1"}),
      ),
    ] {
      assert_eq!(
        ErrorKind::from_code(code),
        Some(refusal.kind()),
        "{refusal:?}"
      );
      assert_eq!(serde_json::to_value(&refusal).unwrap(), detail);
    }
  }

  // I5b9d15a: a host whose policy has no approver refuses a work that waits
  // with approver_missing, code 1024. Its detail is the caller's ceiling and
  // each verb that waits, once each, in the order of the steps.
  #[test]
  fn a_host_with_no_approver_refuses_with_its_code_the_ceiling_and_the_verbs() {
    let refusal = Refusal::ApproverMissing {
      ceiling: Ceiling::Read,
      verbs: vec![
        VerbName::parse("release").unwrap(),
        VerbName::parse("test bats").unwrap(),
      ],
    };
    assert_eq!(ErrorKind::from_code(1024), Some(refusal.kind()));
    assert_eq!(
      serde_json::to_value(&refusal).unwrap(),
      json!({"ceiling": "read", "verbs": ["release", "test bats"]})
    );
    assert_eq!(
      refusal.to_string(),
      "host's policy has no approver to grant 2 verb(s) above caller's ceiling: release, test bats"
    );
  }

  #[test]
  fn a_host_that_stops_gives_an_empty_object_as_the_detail() {
    assert_eq!(
      serde_json::to_value(Refusal::HostStopping {}).unwrap(),
      json!({})
    );
  }

  #[test]
  fn the_next_step_of_a_refused_chunk_names_the_byte_where_the_next_chunk_starts() {
    let bundle = Sha256::of(b"bundle");
    let next = Refusal::ChunkOutOfOrder {
      bundle,
      received: 4,
    }
    .next();
    assert!(
      next.contains(&bundle.to_string()) && next.contains("byte 4"),
      "{next}"
    );
  }
}
