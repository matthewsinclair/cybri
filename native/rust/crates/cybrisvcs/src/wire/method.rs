//! The method names, and who may call each method.
//!
//! An agent sends a method and its params, never a command line. A verb
//! that a project defines travels as the params of `submit`.

use crate::wire::wire_names::wire_names;

wire_names! {
  /// A method of the protocol.
  pub enum Method {
    /// The handshake: each side's version, and the methods that the host
    /// serves for the caller.
    Hello => "hello",
    /// The host's facts: system, cores, memory, load, disk, lanes, and tool
    /// versions.
    Facts => "facts",
    /// The policy in effect for this identity: its projects, its verbs, its
    /// lanes, and the names of its secrets. It never gives a secret's value.
    Config => "config",
    /// Send work. The same request id gives the same job.
    Submit => "submit",
    /// Block until a job changes state, or a bound passes.
    Wait => "wait",
    /// A job's tree of tasks: state, exit, and time taken.
    Status => "status",
    /// A job's verdict and what it rests on, cut to a budget.
    Result => "result",
    /// Lines of a job's or a task's log, through a lens, cut to a budget.
    Logs => "logs",
    /// Kill a job's whole process group.
    Cancel => "cancel",
    /// The jobs that the caller may see, with what they, the host, and
    /// cybrid use.
    Jobs => "jobs",
    /// Which of these revisions does the host hold?
    TreeHave => "tree.have",
    /// One chunk of a git bundle.
    TreePut => "tree.put",
    /// The approvals that wait for the human.
    ApprovalsList => "approvals.list",
    /// The human grants an approval, with a key that no agent holds.
    ApprovalsGrant => "approvals.grant",
  }
}

/// Who may call a method.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
  /// An agent calls it, and the MCP server offers it as a tool.
  Agent,
  /// The client calls it for itself: the handshake, and sending a tree.
  Client,
  /// Only the human calls it. It is never a tool.
  Human,
}

impl Method {
  /// Who may call the method.
  pub const fn reach(self) -> Reach {
    match self {
      Method::Facts
      | Method::Config
      | Method::Submit
      | Method::Wait
      | Method::Status
      | Method::Result
      | Method::Logs
      | Method::Cancel
      | Method::Jobs => Reach::Agent,
      Method::Hello | Method::TreeHave | Method::TreePut => Reach::Client,
      Method::ApprovalsList | Method::ApprovalsGrant => Reach::Human,
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn names_are_lower_case_words_joined_by_dots() {
    for method in Method::ALL {
      let name = method.as_str();
      let words_ok = name
        .split('.')
        .all(|word| !word.is_empty() && word.bytes().all(|b| b.is_ascii_lowercase()));
      assert!(words_ok, "{name} is not lower case words joined by dots");
    }
  }

  #[test]
  fn only_the_human_reaches_the_approvals() {
    for method in [Method::ApprovalsList, Method::ApprovalsGrant] {
      assert_eq!(
        method.reach(),
        Reach::Human,
        "{} reaches more than the human",
        method.as_str()
      );
    }
  }
}
