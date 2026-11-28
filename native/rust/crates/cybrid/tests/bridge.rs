//! A part of the acceptance test AT-40783178.1, for AC-40783178.1: the
//! binary `cybrid bridge`, as the forced command of an agent's key, through
//! the client's ssh endpoint. A fake ssh stands for ssh and sshd: it puts
//! the remote command that the client named in `SSH_ORIGINAL_COMMAND`, as
//! sshd does, and runs the bridge in its place. serve runs the fake of the
//! facade on a socket in the test's own state directory.

use std::error::Error;
use std::fs;
use std::path::PathBuf;

use cybrisvcs::fatline::client::{Client, Endpoint, Ssh};
use cybrisvcs::fatline::testing::{Fake, agent, client_peer, fake_ssh, serving_at, work};
use cybrisvcs::model::calls::Caller;
use cybrisvcs::model::facts::Facts;
use cybrisvcs::model::ids::Sha256;
use cybrisvcs::model::tree::{Receipt, TreePut};
use cybrisvcs::wire::Method;
use cybrisvcs::wire::socket::socket_path;
use testkit::dir::TestDir;

/// The path of cybrid's socket under the test's own state directory, with
/// its directory made.
fn socket_in(dir: &TestDir) -> Result<PathBuf, Box<dyn Error>> {
  let state = dir.path().join("state");
  let path = socket_path(Some(state.as_os_str()), None)?;
  let parent = path.parent().ok_or("the socket's path has no directory")?;
  fs::create_dir_all(parent)?;
  Ok(path)
}

/// A fake ssh that runs the binary `cybrid bridge --identity <identity>` as
/// sshd runs a key's forced command: with the last argument that the client
/// gave, its remote command, in `SSH_ORIGINAL_COMMAND`, and with the test's
/// state directory.
fn bridge_by_ssh(dir: &TestDir, identity: &str) -> Ssh {
  let body = format!(
    "for arg; do last=$arg; done\nexport SSH_ORIGINAL_COMMAND=\"$last\"\nexport XDG_STATE_HOME='{}'\nexec '{}' bridge --identity {identity}",
    dir.path().join("state").display(),
    env!("CARGO_BIN_EXE_cybrid"),
  );
  fake_ssh(dir.path(), &body)
}

#[test]
fn a_call_through_the_ssh_endpoint_gets_the_answer_that_the_same_call_through_the_socket_gets() {
  let dir = TestDir::new("bridge-ssh");
  let path = socket_in(&dir).unwrap();
  let fake = Fake::default();
  let mut direct = None;
  serving_at(&fake, &path, 1, |path| {
    let endpoint = Endpoint::Socket(path.to_owned());
    let mut client = Client::connect(&endpoint, &client_peer()).unwrap();
    direct = Some(client.call_bare::<Facts>(Method::Facts).unwrap());
  })
  .assert_clean();
  fs::remove_file(&path).unwrap();
  let mut through = None;
  serving_at(&fake, &path, 1, |_| {
    let endpoint = Endpoint::Ssh(bridge_by_ssh(&dir, "agent-1"));
    let mut client = Client::connect(&endpoint, &client_peer()).unwrap();
    through = Some(client.call_bare::<Facts>(Method::Facts).unwrap());
  })
  .assert_clean();
  assert!(direct.is_some());
  assert_eq!(through, direct);
  let one = Caller::Agent(agent("agent-1"));
  let callers: Vec<(Method, Caller)> = fake
    .calls()
    .into_iter()
    .map(|call| (call.method, call.caller))
    .collect();
  assert_eq!(
    callers,
    [
      (Method::Hello, Caller::Local),
      (Method::Facts, Caller::Local),
      (Method::Hello, one.clone()),
      (Method::Facts, one),
    ]
  );
}

#[test]
fn a_tree_put_through_the_binary_bridge_reaches_the_host_s_mirror_with_its_data_whole() {
  let dir = TestDir::new("bridge-tree");
  let path = socket_in(&dir).unwrap();
  let fake = Fake::mirrored();
  let data: Vec<u8> = (0..=u8::MAX).collect();
  let size = u64::try_from(data.len()).unwrap();
  let put = TreePut {
    repo: work().workspace.repo,
    bundle: Sha256::of(&data),
    size,
    offset: 0,
    data: data.clone(),
  };
  serving_at(&fake, &path, 1, |_| {
    let endpoint = Endpoint::Ssh(bridge_by_ssh(&dir, "agent-1"));
    let mut client = Client::connect(&endpoint, &client_peer()).unwrap();
    let receipt: Receipt = client.call(Method::TreePut, &put).unwrap();
    assert_eq!(
      receipt,
      Receipt {
        received: size,
        whole: true,
      }
    );
  })
  .assert_clean();
  let reached: Vec<Vec<u8>> = fake.chunks().into_iter().map(|put| put.data).collect();
  assert_eq!(reached, [data]);
}
