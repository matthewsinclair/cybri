//! The host's policy, and the file that cybrid reads it from.
//!
//! [`Policy`] is what the host takes from its owner: the identities that it
//! takes, what the host's own user gets, the approver and its public key, the
//! secrets, each
//! project and the entry of each of its verbs, each lane, the launcher, and
//! the rules of each job. It gives no right to run a command of the agent's
//! own (hv's decision 4): a task runs only its project's surface with one of
//! the project's verbs.
//!
//! cybrid's daemon mode reads the policy from a file of JSON: see
//! [`parse_for`] for its fields. cybrid cases reads it with the same read
//! ([`crate::host::cases`]). The meaning of each field is cc's, and the
//! shape is ic's. The read refuses a field that it does not know, a key that
//! comes twice in a map, and an item that comes twice in a list, so a value
//! that a person wrote is never dropped. The rules of the read are the
//! file's: a policy that a test builds in code, eg with `/usr/bin/env` as
//! its surface, does not pass through them.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Deserializer};

use crate::host::approval::{Approver, ApproverKey, KeyError};
use crate::host::launch::JobsRunIn;
use crate::host::view::{About, ToolsError};
use crate::host::workspace::Repos;
use crate::job::files::{Program, SpecError, VarError, check_programs, check_task_vars, check_var};
use crate::job::machine::{Rules, ZeroRule};
use crate::model::calls::{Caller, LOCAL};
use crate::model::config::{Config, ProjectConfig, VerbConfig};
use crate::model::event::Millis;
use crate::model::grant::{Ceiling, Widening, Widenings};
use crate::model::ids::{
  HostName, IdentityName, LaneName, RepoName, Rev, SecretName, Sha256, VerbName,
};
use crate::model::lens::LensName;
use crate::model::paths::plain_parts;
use crate::model::refusal::Refusal;
use crate::model::verbs::{ShapeError, VerbSpec};
use crate::model::work::Work;
use crate::wire::{Method, unique};

/// The surface of a project that runs its verbs through devbin. The seal
/// lens can apply to such a project when the policy accepts a manifest of
/// devbin (the host bank's packages 5 and 6).
pub const DEVBIN_SURFACE: &str = "bin/devbin";

/// What the host's policy says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Policy {
  /// The agents' identities that the host takes, each with its grant. The
  /// host's own user is not one of them: it needs no entry, and it can use
  /// each project of the policy, with the rights of [`Policy::local`].
  pub identities: BTreeMap<IdentityName, Grant>,
  /// What the host's own user gets beside each project of the policy. The
  /// local socket cannot tell a person from a task (T1 of the threat
  /// model), so the policy says what a local caller can do.
  pub local: Rights,
  /// The approver, whose signature lets a parked job run, or `None` when the
  /// host takes no grant, and so refuses a work that would wait for one
  /// (`approver_missing`). Its identity is not a key of `identities`: it has
  /// no projects, and the host serves it only hello and the approvals.
  pub approver: Option<Approver>,
  /// Each secret that a verb can get, by its name. Its value is only in its
  /// own file in cybrid's state directory, never in the policy.
  pub secrets: BTreeMap<SecretName, Secret>,
  /// The digest of each devbin that the host accepts: the SHA-256 of the
  /// file lines of its `bin/.devbin/manifest.sha256`
  /// ([`crate::host::devbin::digest`]). At a revision with such a manifest
  /// and files as it says, a project whose surface is `bin/devbin` takes the
  /// seal lens.
  pub devbin_manifests: BTreeSet<Sha256>,
  /// Each project that the host serves.
  pub projects: BTreeMap<RepoName, Project>,
  /// Each lane, with its limits.
  pub lanes: BTreeMap<LaneName, LaneLimits>,
  /// The program that starts each task: cywkr.
  pub launcher: Program,
  /// What the host gives each job.
  pub rules: Rules,
  /// The floor of free space, in bytes, on the disk of the host's state
  /// directory. A first chunk of a bundle whose size would take the free
  /// space below it gets `disk_low`. Only that check reads it: a
  /// workspace's make does not. 0 keeps no floor.
  pub min_free_bytes: u64,
  /// The SOE version of the host: the git revision of the flake that built
  /// its image, which the image's policy declares, or `None` when the host
  /// declares none. cybrid never makes one up. Each job that the host
  /// accepts records it (ST9bc6d82/081d).
  pub soe: Option<Rev>,
}

/// What the host's policy gives one agent identity: the projects that it
/// can use, and its rights. It is the host's own grant, not a grant that an
/// agent hands down (`model::grant`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grant {
  /// The projects that the identity can submit work for and send trees to.
  pub projects: BTreeSet<RepoName>,
  /// What the identity can do in them.
  pub rights: Rights,
}

/// What a caller can do beside its projects: the same for an agent
/// identity and for the host's own user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rights {
  /// The highest class of verb that the caller runs with no approval. A
  /// publish verb always waits for the human's approval.
  pub ceiling: Ceiling,
  /// The secrets that the caller's runs can get, by their names.
  pub secrets: BTreeSet<SecretName>,
  /// The most transfers that the caller holds open at one time.
  pub transfers_at_once: u32,
}

/// One secret of the policy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Secret {
  /// The variable that carries the secret's value in a task.
  pub env: String,
}

/// The limits of one lane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LaneLimits {
  /// How many jobs the lane runs at one time.
  pub jobs_at_once: u32,
  /// The most memory, in bytes, that each job of the lane can use, or
  /// `None` for no limit. Only a host whose jobs run in systemd's user units
  /// can apply a limit.
  pub memory_max_bytes: Option<u64>,
}

/// What the host's policy says of one project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
  /// The lane of a job that names none.
  pub lane: LaneName,
  /// The program that runs a verb in the project's workspace, eg
  /// `bin/devbin`. The policy file's read takes only a path in the
  /// workspace, so cybrid serve runs only the project's own program at the
  /// job's revision. That rule is the read's alone: a policy that code
  /// builds, eg a test's with `/usr/bin/env`, can name any program.
  pub surface: Program,
  /// The verbs that a job of the project can run, each with its entry. A
  /// task runs only the surface with one of them, so the host gives no right
  /// to run a command of the agent's own (hv's decision 4).
  pub verbs: BTreeMap<VerbName, VerbSpec>,
  /// The whole environment of each task, with nothing from cybrid's own:
  /// cymgr starts the launcher with no environment, and cywkr gives the
  /// task only these variables, `TMPDIR`, which the host sets to the task's
  /// own directory, and the variable of each secret that its verb gets.
  pub env: BTreeMap<String, String>,
}

/// A policy that the host cannot use.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PolicyError {
  /// An identity has the name that stands for the host's own user.
  #[error("policy has an identity named {LOCAL}, which stands for host's own user")]
  LocalIdentity,
  /// A project's lane is not a lane of the policy.
  #[error("project {repo}'s lane {lane} is not a lane of the policy")]
  NoLane {
    /// The project.
    repo: RepoName,
    /// The lane.
    lane: LaneName,
  },
  /// An identity's grant names a project that the policy does not have.
  #[error("identity {identity}'s grant names project {repo}, which the policy does not have")]
  NoProject {
    /// The identity.
    identity: IdentityName,
    /// The project.
    repo: RepoName,
  },
  /// The approver has the name that stands for the host's own user.
  #[error("policy's approver is named {LOCAL}, which stands for host's own user")]
  LocalApprover,
  /// The approver is also a key of `identities`.
  #[error("approver {identity} is also an identity: an approver has no projects")]
  ApproverIsIdentity {
    /// The identity.
    identity: IdentityName,
  },
  /// A grant names a secret that the policy does not have. `identity` is
  /// `None` for the host's own user.
  #[error(
    "{}'s grant names secret {secret}, which the policy does not have",
    caller_name(.identity.as_ref())
  )]
  GrantSecret {
    /// The identity, or `None` for the host's own user.
    identity: Option<IdentityName>,
    /// The secret.
    secret: SecretName,
  },
  /// A verb names a secret that the policy does not have.
  #[error("verb {verb} of project {repo} names secret {secret}, which the policy does not have")]
  VerbSecret {
    /// The project.
    repo: RepoName,
    /// The verb.
    verb: VerbName,
    /// The secret.
    secret: SecretName,
  },
  /// A secret's variable breaks the rule of each variable of a task
  /// ([`check_var`]).
  #[error("secret {secret}'s variable {env:?}: {source}")]
  SecretEnv {
    /// The secret.
    secret: SecretName,
    /// The variable.
    env: String,
    /// The rule that it breaks.
    #[source]
    source: VarError,
  },
  /// Two secrets have the same variable.
  #[error("secrets {first} and {second} have the same variable {env}")]
  SecretEnvTwice {
    /// The secret that comes first in the order of names.
    first: SecretName,
    /// The other secret.
    second: SecretName,
    /// The variable.
    env: String,
  },
  /// The variables that a task of a verb gets, from its project's
  /// environment and from its secrets, break the one rule of a task's
  /// variables ([`check_task_vars`]), eg a secret's variable that the
  /// project's environment sets too.
  #[error("verb {verb} of project {repo}: {source}")]
  VerbVars {
    /// The project.
    repo: RepoName,
    /// The verb.
    verb: VerbName,
    /// The rule that they break.
    #[source]
    source: VarError,
  },
  /// A verb gets secrets, and the launcher cannot take them, because its
  /// last word does not name cywkr ([`Program::takes_secrets`]).
  #[error(
    "verb {verb} of project {repo} gets secrets, and only a launcher that ends with cywkr can take them"
  )]
  SecretsLauncher {
    /// The project.
    repo: RepoName,
    /// The verb.
    verb: VerbName,
  },
  /// A verb's lens is one that the host fills itself, or one that the
  /// policy cannot give.
  #[error(
    "verb {verb} of project {repo} has lens {}: the policy gives a verb tap or null",
    .lens.as_str()
  )]
  VerbLens {
    /// The project.
    repo: RepoName,
    /// The verb.
    verb: VerbName,
    /// The lens.
    lens: LensName,
  },
  /// A verb's arguments have a shape that no argument could fit.
  #[error("verb {verb} of project {repo}: {source}")]
  VerbArgs {
    /// The project.
    repo: RepoName,
    /// The verb.
    verb: VerbName,
    /// Why.
    source: ShapeError,
  },
}

/// The name of a caller in an error: the identity, or the host's own user.
fn caller_name(identity: Option<&IdentityName>) -> String {
  identity.map_or_else(
    || "host's own user".to_owned(),
    |identity| format!("identity {identity}"),
  )
}

impl Policy {
  /// How many jobs each lane runs at one time, for the book's admission.
  pub fn jobs_at_once(&self) -> BTreeMap<LaneName, u32> {
    self
      .lanes
      .iter()
      .map(|(lane, limits)| (lane.clone(), limits.jobs_at_once))
      .collect()
  }

  /// Checks the rules that the host needs of its policy: the callers and
  /// their grants, the secrets, and the projects with their verbs.
  pub fn check(&self) -> Result<(), PolicyError> {
    self.check_callers()?;
    self.check_secrets()?;
    self.check_projects()
  }

  /// The identities, the approver, and each grant's projects and secrets.
  fn check_callers(&self) -> Result<(), PolicyError> {
    if self.identities.keys().any(IdentityName::is_local) {
      return Err(PolicyError::LocalIdentity);
    }
    if let Some(approver) = self.approver_identity() {
      if approver.is_local() {
        return Err(PolicyError::LocalApprover);
      }
      if self.identities.contains_key(approver) {
        return Err(PolicyError::ApproverIsIdentity {
          identity: approver.clone(),
        });
      }
    }
    for (identity, grant) in &self.identities {
      if let Some(repo) = grant
        .projects
        .iter()
        .find(|repo| !self.projects.contains_key(*repo))
      {
        return Err(PolicyError::NoProject {
          identity: identity.clone(),
          repo: repo.clone(),
        });
      }
      self.check_grant_secrets(Some(identity), &grant.rights)?;
    }
    self.check_grant_secrets(None, &self.local)
  }

  /// Each secret of a grant is a secret of the policy. `identity` is `None`
  /// for the host's own user.
  fn check_grant_secrets(
    &self,
    identity: Option<&IdentityName>,
    rights: &Rights,
  ) -> Result<(), PolicyError> {
    match rights
      .secrets
      .iter()
      .find(|secret| !self.secrets.contains_key(*secret))
    {
      Some(secret) => Err(PolicyError::GrantSecret {
        identity: identity.cloned(),
        secret: secret.clone(),
      }),
      None => Ok(()),
    }
  }

  /// Each secret's variable keeps the rule of each variable of a task
  /// ([`check_var`]), and is not the variable of another secret.
  fn check_secrets(&self) -> Result<(), PolicyError> {
    let mut seen: BTreeMap<&str, &SecretName> = BTreeMap::new();
    for (secret, Secret { env }) in &self.secrets {
      check_var(env).map_err(|source| PolicyError::SecretEnv {
        secret: secret.clone(),
        env: env.clone(),
        source,
      })?;
      if let Some(first) = seen.insert(env, secret) {
        return Err(PolicyError::SecretEnvTwice {
          first: first.clone(),
          second: secret.clone(),
          env: env.clone(),
        });
      }
    }
    Ok(())
  }

  /// Each project's lane is a lane of the policy, and each verb's entry is
  /// one that the host can use.
  fn check_projects(&self) -> Result<(), PolicyError> {
    for (repo, project) in &self.projects {
      if !self.lanes.contains_key(&project.lane) {
        return Err(PolicyError::NoLane {
          repo: repo.clone(),
          lane: project.lane.clone(),
        });
      }
      for (verb, spec) in &project.verbs {
        self.check_verb(repo, project, verb, spec)?;
      }
    }
    Ok(())
  }

  /// A verb's lens is tap or none, each of its secrets is a secret of the
  /// policy, the variables that its task gets keep the one rule of a task's
  /// variables ([`check_task_vars`]), the launcher can take a verb's
  /// secrets, and its arguments have a shape that an argument can fit.
  fn check_verb(
    &self,
    repo: &RepoName,
    project: &Project,
    verb: &VerbName,
    spec: &VerbSpec,
  ) -> Result<(), PolicyError> {
    if let Some(lens) = spec.lens.filter(|lens| *lens != LensName::Tap) {
      return Err(PolicyError::VerbLens {
        repo: repo.clone(),
        verb: verb.clone(),
        lens,
      });
    }
    if !spec.secrets.is_empty() && !self.launcher.takes_secrets() {
      return Err(PolicyError::SecretsLauncher {
        repo: repo.clone(),
        verb: verb.clone(),
      });
    }
    let mut carried = BTreeMap::new();
    for secret in &spec.secrets {
      let Some(Secret { env }) = self.secrets.get(secret) else {
        return Err(PolicyError::VerbSecret {
          repo: repo.clone(),
          verb: verb.clone(),
          secret: secret.clone(),
        });
      };
      carried.insert(env.clone(), secret.clone());
    }
    check_task_vars(&project.env, &carried).map_err(|source| PolicyError::VerbVars {
      repo: repo.clone(),
      verb: verb.clone(),
      source,
    })?;
    spec.args.check().map_err(|source| PolicyError::VerbArgs {
      repo: repo.clone(),
      verb: verb.clone(),
      source,
    })
  }

  /// The approver's identity, if the host takes a grant.
  fn approver_identity(&self) -> Option<&IdentityName> {
    self.approver.as_ref().map(|approver| &approver.identity)
  }

  /// The approver, when `caller` is it.
  pub fn approver_for(&self, caller: &Caller) -> Option<&Approver> {
    match caller {
      Caller::Approver(identity) => self
        .approver
        .as_ref()
        .filter(|approver| approver.identity == *identity),
      Caller::Local | Caller::Agent(_) => None,
    }
  }

  /// Admits a caller at `hello`, and gives the caller that the host serves.
  /// The host's own user needs no entry. An identity that is the policy's
  /// approver is admitted as [`Caller::Approver`], which the host serves
  /// only hello and the approvals. Each other identity is one of the
  /// policy's identities, or it gets `identity_unknown`.
  pub fn admit(&self, caller: &Caller) -> Result<Caller, Refusal> {
    match caller {
      Caller::Local => Ok(Caller::Local),
      Caller::Agent(identity) | Caller::Approver(identity)
        if self.approver_identity() == Some(identity) =>
      {
        Ok(Caller::Approver(identity.clone()))
      }
      Caller::Agent(identity) if self.identities.contains_key(identity) => Ok(caller.clone()),
      Caller::Agent(identity) | Caller::Approver(identity) => Err(unknown(identity)),
    }
  }

  /// The policy in effect for the caller on the host `host`, as `config`
  /// gives it: the caller's ceiling and the names of its secrets, the
  /// policy's lanes, and each project that the caller can use
  /// ([`Policy::reach`]), with each verb's class, whether a run of it waits
  /// for the human's approval, its lens, the names of its secrets, and the
  /// shape of its arguments. It holds names only. The host's own user can
  /// use each project, with the policy's `local` rights. The approver gets
  /// `approvals_only`, and each other caller with no rights gets what
  /// [`Policy::rights`] gives it.
  pub fn config(&self, caller: &Caller, host: &HostName) -> Result<Config, Refusal> {
    if let Caller::Approver(_) = caller {
      return Err(Refusal::ApprovalsOnly {
        method: Method::Config,
      });
    }
    let rights = self.rights(caller)?;
    let mut projects = BTreeMap::new();
    for repo in self.projects.keys() {
      match self.reach(caller, repo) {
        Ok(project) => {
          projects.insert(repo.clone(), self.project_config(project, rights.ceiling));
        }
        // A project outside the caller's grant is not one that it can use.
        Err(Refusal::NotAllowed { .. }) => {}
        Err(refusal) => return Err(refusal),
      }
    }
    Ok(Config {
      host: host.clone(),
      identity: caller.identity().cloned(),
      ceiling: rights.ceiling,
      secrets: rights.secrets.clone(),
      lanes: self.lanes.keys().cloned().collect(),
      projects,
    })
  }

  /// True when the seal lens can apply to a project: its surface is
  /// devbin's, and the policy accepts at least one of devbin's manifests. A
  /// revision of such a project takes the seal lens when its devbin passes
  /// the pin ([`crate::host::devbin::pin`]).
  pub fn can_seal(&self, project: &Project) -> bool {
    project.surface.path == Path::new(DEVBIN_SURFACE) && !self.devbin_manifests.is_empty()
  }

  /// A project as `config` shows it to a caller whose ceiling is `ceiling`.
  /// The seal lens can apply when [`Policy::can_seal`] says so.
  fn project_config(&self, project: &Project, ceiling: Ceiling) -> ProjectConfig {
    ProjectConfig {
      lane: project.lane.clone(),
      seal_lens: self.can_seal(project),
      verbs: project
        .verbs
        .iter()
        .map(|(verb, spec)| VerbConfig {
          verb: verb.clone(),
          class: spec.class,
          waits: !ceiling.admits(spec.class),
          lens: spec.lens,
          secrets: spec.secrets.clone(),
          args: spec.args.clone(),
        })
        .collect(),
    }
  }

  /// The project that the caller can use. The host's own user can use each
  /// project of the policy, and an agent only a project that its grant
  /// names. For an agent, an identity that the policy does not have gets
  /// `identity_unknown`, and a project that its grant does not name gets
  /// `not_allowed`, whether the policy has the project or not, so an agent
  /// learns nothing of a project outside its grant. The approver can use no
  /// project, so it gets `not_allowed` for each one, and never the rights
  /// of the host's own user. For the host's own user, a project that the
  /// policy does not have gets `repo_unknown`.
  pub fn reach(&self, caller: &Caller, repo: &RepoName) -> Result<&Project, Refusal> {
    if let Some(grant) = self.grant(caller)?
      && !grant.projects.contains(repo)
    {
      return Err(outside());
    }
    self
      .projects
      .get(repo)
      .ok_or_else(|| Refusal::RepoUnknown { repo: repo.clone() })
  }

  /// The lane of a job: the one that its work names, or its project's.
  /// `None` if the work names none and the policy has no such project.
  pub fn lane_of(&self, work: &Work) -> Option<LaneName> {
    match self.projects.get(&work.workspace.repo) {
      Some(project) => Some(lane_in(work, project)),
      None => work.lane.clone(),
    }
  }

  /// Where the policy puts the caller's work: its project and its lane. In
  /// this order, a work whose plan breaks a rule of its form gets
  /// `work_refused`, a project that the caller cannot use gets what
  /// [`Policy::reach`] gives, a task whose verb its project does not list
  /// gets `verb_unknown`, and a lane that the policy does not have gets
  /// `not_allowed`.
  pub fn place(&self, caller: &Caller, work: &Work) -> Result<(&Project, LaneName), Refusal> {
    let plan = work.plan().map_err(|why| Refusal::WorkRefused { why })?;
    let repo = &work.workspace.repo;
    let project = self.reach(caller, repo)?;
    if let Some(task) = plan
      .iter()
      .find(|task| !project.verbs.contains_key(task.verb))
    {
      return Err(Refusal::VerbUnknown {
        repo: repo.clone(),
        verb: task.verb.clone(),
      });
    }
    let lane = lane_in(work, project);
    if !self.lanes.contains_key(&lane) {
      return Err(Refusal::NotAllowed {
        widenings: Widenings(vec![Widening::Lane(lane)]),
      });
    }
    Ok((project, lane))
  }

  /// The policy's decision on the caller's work: the one that a submit and
  /// cybrid's cases both take. `sealed` says that the work's revision takes
  /// the seal lens, which a case, with no revision, never does. The policy
  /// places the work first ([`Policy::place`]). A run of a verb that names a
  /// secret that the caller's rights do not hold gets `not_allowed`, with each
  /// such secret. Then the host fills the lens of each step: a run that names no lens takes the host's lens for its
  /// verb, the seal lens of a sealed revision or else the verb's lens in the
  /// policy, and a run that names another lens gets `lens_mismatch`. Then each
  /// task's arguments, after the `{item}` swap, fit its verb's shape, or the
  /// first that does not gets `args_refused`. The work waits for the human's
  /// grant when a step's verb publishes, or when its class is above the
  /// caller's ceiling, the rule that config shows for each verb. Last, a work
  /// that waits gets `approver_missing` when the policy has no approver,
  /// with the caller's ceiling and each verb that waits, because no grant
  /// can come.
  pub fn decide(
    &self,
    caller: &Caller,
    work: &Work,
    sealed: bool,
  ) -> Result<Placement<'_>, Refusal> {
    let (project, lane) = self.place(caller, work)?;
    let rights = self.rights(caller)?;
    let spec_of = |verb: &VerbName| project.verbs.get(verb).ok_or_else(|| unplaced(verb));
    // A run of a verb that names a secret needs the caller's right to it.
    let mut missing = BTreeSet::new();
    for step in &work.steps {
      let spec = spec_of(&step.does.run().verb)?;
      missing.extend(spec.secrets.difference(&rights.secrets).cloned());
    }
    if !missing.is_empty() {
      return Err(Refusal::NotAllowed {
        widenings: Widenings(missing.into_iter().map(Widening::Secret).collect()),
      });
    }
    let mut lenses = Vec::with_capacity(work.steps.len());
    // Each verb that waits for the human's grant, once each, in step order.
    let mut waiting: Vec<VerbName> = Vec::new();
    for step in &work.steps {
      let run = step.does.run();
      let spec = spec_of(&run.verb)?;
      let lens = if sealed {
        Some(LensName::DevbinSeal)
      } else {
        spec.lens
      };
      match run.lens {
        Some(named) if Some(named) != lens => {
          return Err(Refusal::LensMismatch {
            verb: run.verb.clone(),
            lens,
            named,
          });
        }
        _ => lenses.push(lens),
      }
      if !rights.ceiling.admits(spec.class) && !waiting.contains(&run.verb) {
        waiting.push(run.verb.clone());
      }
    }
    let plan = work.plan().map_err(|why| Refusal::WorkRefused { why })?;
    for task in &plan {
      spec_of(task.verb)?
        .args
        .admit(&task.args)
        .map_err(|misfit| Refusal::ArgsRefused {
          verb: task.verb.clone(),
          task: task.path,
          at: misfit.at,
          why: misfit.why,
        })?;
    }
    // Only the approver signs a grant, so with no approver a work that
    // waits could never start, and its job would stay parked until a cancel.
    if !waiting.is_empty() && self.approver.is_none() {
      return Err(Refusal::ApproverMissing {
        ceiling: rights.ceiling,
        verbs: waiting,
      });
    }
    Ok(Placement {
      project,
      lane,
      lenses,
      waits: !waiting.is_empty(),
    })
  }

  /// The rights of the caller: the policy's `local` for the host's own
  /// user, and its grant's for an agent. Each other caller gets the refusal
  /// that [`Policy::reach`] gives it.
  pub fn rights(&self, caller: &Caller) -> Result<&Rights, Refusal> {
    Ok(
      self
        .grant(caller)?
        .map_or(&self.local, |grant| &grant.rights),
    )
  }

  /// What the caller can use, the one answer for [`Policy::rights`] and
  /// [`Policy::reach`]: `None` for the host's own user, who can use each
  /// project with the policy's `local` rights, and its grant for an agent.
  /// An identity that the policy does not have gets `identity_unknown`, and
  /// the approver, who can use no project, gets `not_allowed`.
  fn grant(&self, caller: &Caller) -> Result<Option<&Grant>, Refusal> {
    match caller {
      Caller::Local => Ok(None),
      Caller::Agent(identity) => self
        .identities
        .get(identity)
        .map(Some)
        .ok_or_else(|| unknown(identity)),
      Caller::Approver(_) => Err(outside()),
    }
  }
}

/// The refusal of a project outside the caller's grant: `not_allowed`, with
/// the repository as its one widening.
fn outside() -> Refusal {
  Refusal::NotAllowed {
    widenings: Widenings(vec![Widening::Repo]),
  }
}

/// The refusal of an identity that the policy does not have.
fn unknown(identity: &IdentityName) -> Refusal {
  Refusal::IdentityUnknown {
    identity: identity.clone(),
  }
}

/// The refusal of a verb that [`Policy::place`] let through, and that the
/// work's project does not list. place checks each verb of the work, so it
/// is a fault of the host.
fn unplaced(verb: &VerbName) -> Refusal {
  Refusal::internal(format_args!("placed verb {verb} is not its project's"))
}

/// Where the policy puts a work, the lens of each of its steps, and if it
/// waits for the human's grant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placement<'p> {
  /// The work's project.
  pub project: &'p Project,
  /// The work's lane.
  pub lane: LaneName,
  /// The lens of each step's run, in the order of the steps, as the host
  /// fills it.
  pub lenses: Vec<Option<LensName>>,
  /// True when a step's verb publishes, or is above the caller's ceiling,
  /// so the job parks until the human's grant (the host bank's package 17).
  /// A policy with no approver never gives it: [`Policy::decide`] refuses
  /// such a work with `approver_missing`.
  pub waits: bool,
}

impl Placement<'_> {
  /// `work` with the lens of each step's run filled as the placement says.
  pub fn fill(&self, mut work: Work) -> Work {
    for (step, lens) in work.steps.iter_mut().zip(&self.lenses) {
      step.does.run_mut().lens = *lens;
    }
    work
  }
}

/// The lane of a work of the project: the one that the work names, or the
/// project's.
fn lane_in(work: &Work, project: &Project) -> LaneName {
  work.lane.clone().unwrap_or_else(|| project.lane.clone())
}

/// What the policy file gives cybrid.
#[derive(Debug, Clone)]
pub struct PolicyFile {
  /// cybrid's state directory.
  pub state_dir: PathBuf,
  /// The most connections that serve holds open at one time.
  pub max_connections: usize,
  /// The host's policy.
  pub policy: Policy,
  /// The host's repository of each project.
  pub repos: Repos,
  /// What the host says of itself: its name, cybrid's version, and its
  /// tools.
  pub about: About,
  /// How cybrid starts each job's cymgr.
  pub jobs_run_in: JobsRunIn,
}

/// Why cybrid cannot take its policy from the file.
#[derive(Debug, thiserror::Error)]
pub enum FileError {
  /// The file cannot be read.
  #[error("cannot read the policy file {path}: {source}")]
  Read {
    /// The file.
    path: PathBuf,
    /// Why the read failed.
    #[source]
    source: io::Error,
  },
  /// The file is not a policy: it is not JSON, a field is missing or not
  /// known, a value does not fit its field, or a key or an item comes twice.
  #[error("policy file is not a policy: {0}")]
  Shape(#[from] serde_json::Error),
  /// The approver's key is not a public key that the host takes.
  #[error("approver.key: {0}")]
  ApproverKey(#[from] KeyError),
  /// A path that must be absolute is not.
  #[error("{what} is {path}, which is not an absolute path")]
  NotAbsolute {
    /// The field.
    what: String,
    /// The path.
    path: PathBuf,
  },
  /// A project's surface is not a path in the workspace.
  #[error(
    "project {repo}'s surface {path} is not a path in the workspace: it must be relative, not empty, and with no .. part"
  )]
  Surface {
    /// The project.
    repo: RepoName,
    /// The surface's path.
    path: PathBuf,
  },
  /// A count is 0, so nothing could run.
  #[error("{what} is 0, and it must be at least 1")]
  Zero {
    /// The field.
    what: String,
  },
  /// The bound of a job is too long to hold in milliseconds.
  #[error("rules.job_bound_s is {seconds}, which is too long")]
  Bound {
    /// The bound, in seconds.
    seconds: u64,
  },
  /// The tools do not fit a result's frame.
  #[error(transparent)]
  Tools(#[from] ToolsError),
  /// A project's programs or environment could not start a task.
  #[error("project {repo}: {source}")]
  Spec {
    /// The project.
    repo: RepoName,
    /// Why.
    #[source]
    source: SpecError,
  },
  /// The policy breaks a rule of the host.
  #[error(transparent)]
  Policy(#[from] PolicyError),
  /// `jobs_run_in` names a way that cybrid does not know.
  #[error(
    "jobs_run_in is {value}, and it takes {}",
    JobsRunIn::ALL.map(JobsRunIn::as_str).join(" or ")
  )]
  JobsRunIn {
    /// The field's value.
    value: String,
  },
  /// `jobs_run_in` is systemd_user on a host that is not Linux.
  #[error(
    "jobs_run_in is {}, and only a Linux host has systemd's user units",
    JobsRunIn::SystemdUser.as_str()
  )]
  NotLinux,
  /// A lane has a memory limit, and the host's jobs do not run in
  /// systemd's user units, which apply it.
  #[error(
    "lanes.{lane}.memory_max_bytes is not null, and only a host whose jobs run in systemd's user units (jobs_run_in {}) can apply it",
    JobsRunIn::SystemdUser.as_str()
  )]
  MemoryLimit {
    /// The lane.
    lane: LaneName,
  },
}

/// The file, as its shape is on disk.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileShape {
  host: HostName,
  state_dir: PathBuf,
  max_connections: usize,
  #[serde(default, deserialize_with = "unique::map")]
  identities: BTreeMap<IdentityName, GrantShape>,
  local: RightsShape,
  #[serde(deserialize_with = "unique::nullable")]
  approver: Option<ApproverShape>,
  #[serde(deserialize_with = "unique::map")]
  secrets: BTreeMap<SecretName, SecretShape>,
  devbin: DevbinShape,
  min_free_bytes: u64,
  #[serde(deserialize_with = "unique::map")]
  lanes: BTreeMap<LaneName, LaneShape>,
  launcher: Program,
  rules: RulesShape,
  #[serde(deserialize_with = "unique::map")]
  tools: BTreeMap<String, String>,
  #[serde(deserialize_with = "unique::map")]
  projects: BTreeMap<RepoName, ProjectShape>,
  #[serde(default, deserialize_with = "not_null")]
  jobs_run_in: Option<String>,
  #[serde(default, deserialize_with = "not_null")]
  soe: Option<Rev>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ApproverShape {
  identity: IdentityName,
  key: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct GrantShape {
  #[serde(deserialize_with = "unique::set")]
  projects: BTreeSet<RepoName>,
  ceiling: Ceiling,
  #[serde(deserialize_with = "unique::set")]
  secrets: BTreeSet<SecretName>,
  transfers_at_once: u32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RightsShape {
  ceiling: Ceiling,
  #[serde(deserialize_with = "unique::set")]
  secrets: BTreeSet<SecretName>,
  transfers_at_once: u32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SecretShape {
  env: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DevbinShape {
  #[serde(deserialize_with = "unique::set")]
  manifests: BTreeSet<Sha256>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LaneShape {
  jobs_at_once: u32,
  #[serde(deserialize_with = "unique::nullable")]
  memory_max_bytes: Option<u64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RulesShape {
  job_bound_s: u64,
  tasks_at_once: u32,
  grace_ms: u64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectShape {
  repository: PathBuf,
  surface: Program,
  #[serde(deserialize_with = "unique::map")]
  verbs: BTreeMap<VerbName, VerbSpec>,
  lane: LaneName,
  #[serde(deserialize_with = "unique::map")]
  env: BTreeMap<String, String>,
}

impl RightsShape {
  /// The rights, with the count that must be at least 1 checked. `what`
  /// names the field in an error.
  fn read(self, what: &str) -> Result<Rights, FileError> {
    at_least_one(&format!("{what}.transfers_at_once"), self.transfers_at_once)?;
    Ok(Rights {
      ceiling: self.ceiling,
      secrets: self.secrets,
      transfers_at_once: self.transfers_at_once,
    })
  }
}

impl GrantShape {
  /// The grant of the identity that `what` names in an error.
  fn read(self, what: &str) -> Result<Grant, FileError> {
    let rights = RightsShape {
      ceiling: self.ceiling,
      secrets: self.secrets,
      transfers_at_once: self.transfers_at_once,
    }
    .read(what)?;
    Ok(Grant {
      projects: self.projects,
      rights,
    })
  }
}

/// The system of the host that a policy is read for, in the words of the
/// facts' `os`. The read has one check of it: only a Linux host has
/// systemd's user units, so only a Linux host takes `jobs_run_in`
/// systemd_user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostOs {
  /// Linux, `linux`.
  Linux,
  /// macOS, `macos`.
  Macos,
}

impl HostOs {
  /// Each system, in the order of its name.
  pub const ALL: [HostOs; 2] = [HostOs::Linux, HostOs::Macos];

  /// The system of this host. cybrid runs on Linux and macOS.
  pub fn this() -> HostOs {
    if cfg!(target_os = "linux") {
      HostOs::Linux
    } else {
      HostOs::Macos
    }
  }

  /// The system's name, as the facts give it.
  pub const fn as_str(self) -> &'static str {
    match self {
      HostOs::Linux => "linux",
      HostOs::Macos => "macos",
    }
  }

  /// The system that `name` names, as the facts give it.
  pub fn parse(name: &str) -> Option<HostOs> {
    HostOs::ALL.into_iter().find(|os| os.as_str() == name)
  }
}

/// Reads the policy file at `path`, as serve on this host reads it.
pub fn read(path: &Path) -> Result<PolicyFile, FileError> {
  read_for(path, HostOs::this())
}

/// Reads the policy file at `path` as serve reads it on a host of `os`,
/// with one read of the whole file, so the path can be a pipe's, eg
/// `/dev/stdin`. cybrid cases takes another system to check a policy for
/// another host, eg kovacs's policy on rhadamanth.
pub fn read_for(path: &Path, os: HostOs) -> Result<PolicyFile, FileError> {
  let text = fs::read_to_string(path).map_err(|source| FileError::Read {
    path: path.to_owned(),
    source,
  })?;
  parse_for(&text, os)
}

/// Reads a policy from the text of its file, as serve on this host reads
/// it: see [`parse_for`].
pub fn parse(text: &str) -> Result<PolicyFile, FileError> {
  parse_for(text, HostOs::this())
}

/// Reads a policy from the text of its file, as serve reads it on a host of
/// `os`. The file is one object:
///
/// - `host`: the host's name, which its facts and each result give.
/// - `state_dir`: the absolute path of cybrid's state directory.
/// - `max_connections`: the most connections that serve holds open.
/// - `identities`: each agent identity that the host takes, by its name,
///   with its grant, as `{"projects": [...], "ceiling": c, "secrets": [...],
///   "transfers_at_once": n}`: the projects that the identity can use, each
///   one a project of `projects`; the highest class of verb that it runs
///   with no approval, `read`, `build`, or `change`; the secrets that its
///   runs can get, each one a key of `secrets`; and the most transfers that
///   it holds open at one time. None if the field is not there.
/// - `local`: what the host's own user gets, as `{"ceiling": c, "secrets":
///   [...], "transfers_at_once": n}`. It needs no projects: it can use each
///   project.
/// - `approver`: who lets a parked job run, as `{"identity": i, "key": k}`,
///   or null when the host takes no grant, and so refuses a work that would
///   wait for one (`approver_missing`). `i` is not a key of `identities`.
///   `k` is the line of the approver's public key file: a type of
///   [`approval::KEY_TYPES`](crate::host::approval::KEY_TYPES), a space, its
///   base64, and nothing or a space and a comment. A grant counts only with
///   that key's signature.
/// - `secrets`: each secret, by its name, as `{"env": v}`: the variable that
///   carries its value in a task. The value is only in the secret's own
///   file in cybrid's state directory. No two secrets have one variable.
/// - `devbin`: `{"manifests": [...]}`, for each devbin that the host accepts
///   the SHA-256, as 64 lowercase hex digits, of the file lines of its
///   `bin/.devbin/manifest.sha256`: each line that is not empty and does not
///   start with `#`, eg
///   `grep -v -e '^#' -e '^$' bin/.devbin/manifest.sha256 | shasum -a 256`.
/// - `min_free_bytes`: the floor of free space, in bytes, on the disk of the
///   state directory, which the first chunk of each bundle checks
///   ([`Policy::min_free_bytes`]). 0 keeps no floor.
/// - `lanes`: each lane, as `{"jobs_at_once": n, "memory_max_bytes": m}`:
///   the most memory, in bytes, that each job of the lane can use, or null
///   for no limit. Only a host whose jobs run in systemd's user units takes
///   a limit.
/// - `launcher`: the program that starts each task (cywkr), as `{"path":
///   <absolute>, "args": [...]}`.
/// - `rules`: what the host gives each job: `job_bound_s`, `tasks_at_once`,
///   and `grace_ms`.
/// - `tools`: the version of each tool that the host has for jobs, by the
///   tool's name.
/// - `projects`: each project, by its name: `repository`, the absolute path
///   of the host's repository of the project; `surface`, the program that
///   runs a verb, as a path in the workspace with its first arguments;
///   `verbs`, each verb that a job can run, with its entry
///   (`model::verbs::VerbSpec`): its `class`, its `lens` (tap or null), its
///   `secrets`, and its `args`; `lane`, the lane of a job that names none;
///   and `env`, the whole environment of each task.
/// - `jobs_run_in`: how cybrid starts each job's cymgr, `session` or
///   `systemd_user`, and session if the field is not there. Only a Linux
///   host takes systemd_user.
/// - `soe`: the SOE version of the host, the full git revision of the flake
///   that built its image ([`Policy::soe`]). The image's module writes it,
///   and writes none for an image built from a tree with changes that are
///   not committed. A short id, a branch, or a tag is refused.
///
/// Each field is required, but for `identities`, `jobs_run_in`, `soe`, and
/// a program's `args`, and each count is at least 1. A field that may be
/// left out is never null.
pub fn parse_for(text: &str, os: HostOs) -> Result<PolicyFile, FileError> {
  let file: FileShape = serde_json::from_str(text)?;
  let jobs_run_in = jobs_run_in(file.jobs_run_in.as_deref(), os == HostOs::Linux)?;
  absolute("state_dir", &file.state_dir)?;
  absolute("launcher.path", &file.launcher.path)?;
  at_least_one("max_connections", file.max_connections)?;
  let job_bound = Millis::of_seconds(file.rules.job_bound_s).ok_or(FileError::Bound {
    seconds: file.rules.job_bound_s,
  })?;
  let rules = Rules {
    job_bound,
    at_once: file.rules.tasks_at_once,
    grace: Millis(file.rules.grace_ms),
  };
  // The rules' one check of a rule of 0, by the file's names of the rules.
  if let Some(zero) = rules.zero() {
    let what = match zero {
      ZeroRule::AtOnce => "rules.tasks_at_once",
      ZeroRule::JobBound => "rules.job_bound_s",
    };
    return Err(FileError::Zero {
      what: what.to_owned(),
    });
  }
  let lanes = lanes(file.lanes, &jobs_run_in)?;
  let mut projects = BTreeMap::new();
  let mut repositories = BTreeMap::new();
  for (repo, shape) in file.projects {
    absolute(&format!("projects.{repo}.repository"), &shape.repository)?;
    if !in_workspace(&shape.surface.path) {
      return Err(FileError::Surface {
        repo,
        path: shape.surface.path,
      });
    }
    if let Err(source) = check_programs(&file.launcher, &shape.surface, &shape.env) {
      return Err(FileError::Spec { repo, source });
    }
    repositories.insert(repo.clone(), shape.repository);
    projects.insert(
      repo,
      Project {
        lane: shape.lane,
        surface: shape.surface,
        verbs: shape.verbs,
        env: shape.env,
      },
    );
  }
  let mut identities = BTreeMap::new();
  for (identity, grant) in file.identities {
    let grant = grant.read(&format!("identities.{identity}"))?;
    identities.insert(identity, grant);
  }
  let secrets = file
    .secrets
    .into_iter()
    .map(|(secret, shape)| (secret, Secret { env: shape.env }))
    .collect();
  let policy = Policy {
    identities,
    local: file.local.read("local")?,
    approver: file
      .approver
      .map(|shape| {
        ApproverKey::parse(&shape.key).map(|key| Approver {
          identity: shape.identity,
          key,
        })
      })
      .transpose()?,
    secrets,
    devbin_manifests: file.devbin.manifests,
    min_free_bytes: file.min_free_bytes,
    projects,
    lanes,
    launcher: file.launcher,
    rules,
    soe: file.soe,
  };
  policy.check()?;
  Ok(PolicyFile {
    state_dir: file.state_dir,
    max_connections: file.max_connections,
    policy,
    repos: Repos::new(repositories),
    about: About::new(file.host, file.tools)?,
    jobs_run_in,
  })
}

/// How cybrid starts each job's cymgr, from the value of `jobs_run_in`: the
/// default way when the field is not there. `linux` says if this host is
/// Linux, because only Linux has systemd's user units.
fn jobs_run_in(value: Option<&str>, linux: bool) -> Result<JobsRunIn, FileError> {
  let Some(value) = value else {
    return Ok(JobsRunIn::default());
  };
  match JobsRunIn::parse(value) {
    Some(JobsRunIn::SystemdUser) if !linux => Err(FileError::NotLinux),
    Some(way) => Ok(way),
    None => Err(FileError::JobsRunIn {
      value: value.to_string(),
    }),
  }
}

/// Each lane's limits, from the file's lanes. A limit of memory needs jobs
/// that run in systemd's user units, which apply it.
fn lanes(
  shapes: BTreeMap<LaneName, LaneShape>,
  jobs_run_in: &JobsRunIn,
) -> Result<BTreeMap<LaneName, LaneLimits>, FileError> {
  let mut lanes = BTreeMap::new();
  for (lane, shape) in shapes {
    at_least_one(&format!("lanes.{lane}.jobs_at_once"), shape.jobs_at_once)?;
    if let Some(bytes) = shape.memory_max_bytes {
      at_least_one(&format!("lanes.{lane}.memory_max_bytes"), bytes)?;
      if !matches!(jobs_run_in, JobsRunIn::SystemdUser) {
        return Err(FileError::MemoryLimit { lane });
      }
    }
    lanes.insert(
      lane,
      LaneLimits {
        jobs_at_once: shape.jobs_at_once,
        memory_max_bytes: shape.memory_max_bytes,
      },
    );
  }
  Ok(lanes)
}

/// Reads the text of a field that the file can leave out, and refuses a
/// null in it. With `#[serde(default)]`, a field that is not there is
/// `None`. So a null that a person wrote is not read as a field that is not
/// there.
fn not_null<'de, D: Deserializer<'de>, T: Deserialize<'de>>(de: D) -> Result<Option<T>, D::Error> {
  T::deserialize(de).map(Some)
}

/// True for a path of a program in the workspace: a plain relative path
/// ([`plain_parts`]) after one leading `./`, which may name the workspace
/// as the place of the path, and with a `/` in it as written. Without a
/// `/`, the launcher looks for the program on PATH and not in the
/// workspace. So the path cannot name a program outside the workspace, or
/// the workspace itself, eg `.`.
fn in_workspace(path: &Path) -> bool {
  let Some(text) = path.to_str() else {
    return false;
  };
  let inside = text.strip_prefix("./").unwrap_or(text);
  text.contains('/') && plain_parts(inside).is_some()
}

fn absolute(what: &str, path: &Path) -> Result<(), FileError> {
  if path.is_absolute() {
    Ok(())
  } else {
    Err(FileError::NotAbsolute {
      what: what.to_owned(),
      path: path.to_owned(),
    })
  }
}

fn at_least_one<N: PartialEq + From<u8> + Copy>(what: &str, count: N) -> Result<(), FileError> {
  if count == N::from(0) {
    Err(FileError::Zero {
      what: what.to_owned(),
    })
  } else {
    Ok(())
  }
}

#[cfg(test)]
pub(crate) mod tests;
