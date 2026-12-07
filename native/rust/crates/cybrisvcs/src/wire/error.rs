//! The error object. Every error names its kind and the step to take next.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::wire::wire_names::wire_names;

wire_names! {
  /// The kinds of error the protocol returns. A program matches on the kind's
  /// name, never on the message. Each kind also has a JSON-RPC code.
  ///
  /// The host side's kinds, from `rev_missing` on, take codes from 1001. Their
  /// meaning, their detail, and their next step are the host side's.
  pub enum ErrorKind {
    /// The line is not JSON.
    ParseError => "parse_error",
    /// The line is JSON, but not a JSON-RPC 2.0 message Cybri takes.
    InvalidRequest => "invalid_request",
    /// No method has that name.
    MethodNotFound => "method_not_found",
    /// The params do not fit the method's shape.
    InvalidParams => "invalid_params",
    /// The host failed in a way the request did not cause.
    Internal => "internal",
    /// A call came before `hello`.
    HelloRequired => "hello_required",
    /// The two sides speak versions that cannot talk.
    ProtoVersion => "proto_version",
    /// The line is longer than either side takes.
    LineTooLong => "line_too_long",
    /// The host has as many connections open as its policy allows.
    Busy => "busy",
    /// The host does not hold the revision for the project.
    RevMissing => "rev_missing",
    /// The host's policy has no project of that name.
    RepoUnknown => "repo_unknown",
    /// The host's policy has no such verb for the project.
    VerbUnknown => "verb_unknown",
    /// The work breaks a rule of its form.
    WorkRefused => "work_refused",
    /// The caller used this request id for other work.
    RequestConflict => "request_conflict",
    /// The grant does not allow the work.
    NotAllowed => "not_allowed",
    /// The caller has no job with that id.
    JobUnknown => "job_unknown",
    /// The job's work plans no task at that path.
    TaskUnknown => "task_unknown",
    /// The host has less free space than its policy needs, so it takes no job.
    DiskLow => "disk_low",
    /// The host's policy has no such identity.
    IdentityUnknown => "identity_unknown",
    /// A chunk of a bundle does not start where the host's copy of that
    /// bundle ends.
    ChunkOutOfOrder => "chunk_out_of_order",
    /// The host does not take the bundle.
    BundleRefused => "bundle_refused",
    /// The host stops, so it ends a wait and takes no new call. Each job
    /// goes on.
    HostStopping => "host_stopping",
    /// A run names a lens that is not the one that the host gives its verb.
    LensMismatch => "lens_mismatch",
    /// Files of the revision's devbin differ from a manifest that the
    /// host's policy accepts.
    ManifestMismatch => "manifest_mismatch",
    /// An argument of a task does not fit its verb's shape.
    ArgsRefused => "args_refused",
    /// The caller is not the policy's approver, so it can neither list nor
    /// grant an approval.
    NotApprover => "not_approver",
    /// The policy's approver called a method other than hello and the
    /// approvals.
    ApprovalsOnly => "approvals_only",
    /// A grant names a digest that is not the digest of the parked job's
    /// work.
    DigestMismatch => "digest_mismatch",
    /// A grant names a job that is not parked.
    NotParked => "not_parked",
    /// The caller holds as many open transfers as its rights allow.
    TransfersBusy => "transfers_busy",
    /// A grant's signature does not verify with the approver's key.
    SignatureRefused => "signature_refused",
    /// The host's policy has no approver, so it takes no work that waits
    /// for the human's grant.
    ApproverMissing => "approver_missing",
  }
}

impl ErrorKind {
  /// The JSON-RPC code. JSON-RPC's own kinds keep its codes. The protocol's
  /// kinds take codes from the range JSON-RPC leaves to servers (-32000 to
  /// -32099). The host side's kinds take positive codes, from 1001. A code
  /// is never used again for another kind: 1013 was lens_unknown, which went
  /// at cybri/0.2, when each lens name became one that the host reads.
  pub const fn code(self) -> i32 {
    match self {
      ErrorKind::ParseError => -32700,
      ErrorKind::InvalidRequest => -32600,
      ErrorKind::MethodNotFound => -32601,
      ErrorKind::InvalidParams => -32602,
      ErrorKind::Internal => -32603,
      ErrorKind::HelloRequired => -32001,
      ErrorKind::ProtoVersion => -32002,
      ErrorKind::LineTooLong => -32003,
      ErrorKind::Busy => -32004,
      ErrorKind::RevMissing => 1001,
      ErrorKind::RepoUnknown => 1002,
      ErrorKind::VerbUnknown => 1003,
      ErrorKind::WorkRefused => 1004,
      ErrorKind::RequestConflict => 1005,
      ErrorKind::NotAllowed => 1006,
      ErrorKind::JobUnknown => 1007,
      ErrorKind::TaskUnknown => 1008,
      ErrorKind::DiskLow => 1009,
      ErrorKind::IdentityUnknown => 1010,
      ErrorKind::ChunkOutOfOrder => 1011,
      ErrorKind::BundleRefused => 1012,
      ErrorKind::HostStopping => 1014,
      ErrorKind::LensMismatch => 1015,
      ErrorKind::ManifestMismatch => 1016,
      ErrorKind::ArgsRefused => 1017,
      ErrorKind::NotApprover => 1018,
      ErrorKind::ApprovalsOnly => 1019,
      ErrorKind::DigestMismatch => 1020,
      ErrorKind::NotParked => 1021,
      ErrorKind::TransfersBusy => 1022,
      ErrorKind::SignatureRefused => 1023,
      ErrorKind::ApproverMissing => 1024,
    }
  }

  /// The kind that has this code, if any.
  pub fn from_code(code: i32) -> Option<ErrorKind> {
    ErrorKind::ALL.into_iter().find(|kind| kind.code() == code)
  }
}

/// The `data` member of an error: its kind, the next step, and any detail.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ErrorData {
  /// What kind of error it is.
  pub kind: ErrorKind,
  /// What to do next, eg "call hello first, then call again".
  pub next: String,
  /// More about the error, in the shape its kind defines. It is boxed, so
  /// that an error stays small to return.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub detail: Option<Box<Value>>,
}

/// The `error` member of a response. Its code always matches its kind, and
/// it always names a next step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "WireError")]
pub struct ErrorObject {
  code: i32,
  message: String,
  data: ErrorData,
}

/// Why an error object from the wire was refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ErrorObjectError {
  /// The code is not the code of the kind it names.
  #[error("code {code} is not the code of kind {kind:?}, which is {}", kind.code())]
  CodeMismatch {
    /// The code on the wire.
    code: i32,
    /// The kind on the wire.
    kind: ErrorKind,
  },
  /// The error names no step to take next.
  #[error("error must name its next step, and this one names none")]
  NoNextStep,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireError {
  code: i32,
  message: String,
  data: ErrorData,
}

impl TryFrom<WireError> for ErrorObject {
  type Error = ErrorObjectError;

  fn try_from(wire: WireError) -> Result<Self, Self::Error> {
    if wire.code != wire.data.kind.code() {
      return Err(ErrorObjectError::CodeMismatch {
        code: wire.code,
        kind: wire.data.kind,
      });
    }
    if wire.data.next.trim().is_empty() {
      return Err(ErrorObjectError::NoNextStep);
    }
    Ok(ErrorObject {
      code: wire.code,
      message: wire.message,
      data: wire.data,
    })
  }
}

impl ErrorObject {
  /// An error of this kind, with what went wrong and what to do next. `next`
  /// must name a step, because a peer refuses an error that names none.
  pub fn new(kind: ErrorKind, message: impl Into<String>, next: impl Into<String>) -> Self {
    ErrorObject {
      code: kind.code(),
      message: message.into(),
      data: ErrorData {
        kind,
        next: next.into(),
        detail: None,
      },
    }
  }

  /// The same error, with a detail in the shape its kind defines.
  pub fn with_detail(mut self, detail: Value) -> Self {
    self.data.detail = Some(Box::new(detail));
    self
  }

  /// The JSON-RPC code.
  pub fn code(&self) -> i32 {
    self.code
  }

  /// What went wrong.
  pub fn message(&self) -> &str {
    &self.message
  }

  /// The kind.
  pub fn kind(&self) -> ErrorKind {
    self.data.kind
  }

  /// What to do next.
  pub fn next(&self) -> &str {
    &self.data.next
  }

  /// The detail, if the error has one.
  pub fn detail(&self) -> Option<&Value> {
    self.data.detail.as_deref()
  }
}

#[cfg(test)]
mod tests {
  use std::collections::HashSet;

  use super::*;

  #[test]
  fn each_kind_has_its_own_code_and_the_code_finds_it() {
    let codes: HashSet<i32> = ErrorKind::ALL.into_iter().map(ErrorKind::code).collect();
    assert_eq!(codes.len(), ErrorKind::ALL.len(), "two kinds share a code");
    for kind in ErrorKind::ALL {
      assert_eq!(ErrorKind::from_code(kind.code()), Some(kind));
    }
  }

  #[test]
  fn kinds_have_snake_case_names_on_the_wire() {
    for kind in ErrorKind::ALL {
      let name = kind.as_str();
      let snake = name
        .split('_')
        .all(|word| !word.is_empty() && word.bytes().all(|b| b.is_ascii_lowercase()));
      assert!(snake, "{name} is not snake_case");
    }
  }

  #[test]
  fn new_sets_the_code_from_the_kind() {
    let error = ErrorObject::new(
      ErrorKind::HelloRequired,
      "facts came before hello",
      "call hello first",
    );
    assert_eq!(error.code(), ErrorKind::HelloRequired.code());
    assert_eq!(error.kind(), ErrorKind::HelloRequired);
    assert_eq!(error.next(), "call hello first");
    assert_eq!(error.detail(), None);
  }

  #[test]
  fn a_detail_comes_back_as_it_went_in() {
    let detail = serde_json::json!({ "repo": "devbin" });
    let error = ErrorObject::new(ErrorKind::RepoUnknown, "m", "n").with_detail(detail.clone());
    assert_eq!(error.detail(), Some(&detail));
  }

  #[test]
  fn a_code_that_does_not_match_its_kind_is_refused() {
    let wire = r#"{"code":-32601,"message":"m","data":{"kind":"hello_required","next":"n"}}"#;
    assert!(
      serde_json::from_str::<ErrorObject>(wire).is_err(),
      "a mismatched code was taken"
    );
  }

  #[test]
  fn an_error_without_a_next_step_is_refused() {
    let named =
      r#"{"code":-32001,"message":"m","data":{"kind":"hello_required","next":"call hello"}}"#;
    assert!(
      serde_json::from_str::<ErrorObject>(named).is_ok(),
      "an error with a next step was refused"
    );
    let unnamed = [
      r#"{"code":-32001,"message":"m","data":{"kind":"hello_required"}}"#,
      r#"{"code":-32001,"message":"m","data":{"kind":"hello_required","next":""}}"#,
      r#"{"code":-32001,"message":"m","data":{"kind":"hello_required","next":" \t"}}"#,
    ];
    for wire in unnamed {
      assert!(
        serde_json::from_str::<ErrorObject>(wire).is_err(),
        "{wire} was taken"
      );
    }
  }
}
