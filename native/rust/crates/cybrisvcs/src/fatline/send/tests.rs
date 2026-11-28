//! The send's own tests: the distances that it asks the host about, the
//! check of each answer, and its shape on the wire. Two tests run the send
//! against a host made by hand: one gives a chunk no answer, and one takes
//! the whole bundle and then does not hold the commit. The tests of the
//! send through cybrid serve are in cybrid's tests/send.rs.

use std::io::BufReader;
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::thread;

use serde_json::json;

use super::*;
use crate::fatline::lines::{Received, read_message, write_message};
use crate::fatline::testing::{client_peer, host_peer};
use crate::job::testdir::{TestDir, commit, git_ok};
use crate::wire::envelope::{Message, Response};
use crate::wire::hello::{Hello, answer};
use crate::wire::version::CURRENT;

/// The deepest history whose distances the test reads.
const DEEPEST: usize = 300;

#[test]
fn the_send_asks_about_each_power_of_two_up_to_the_root_and_about_the_root_itself() {
  assert_eq!(distances(0), Vec::<usize>::new(), "a root has no ancestor");
  for depth in 1..=DEEPEST {
    let got = distances(depth);
    assert!(
      got.windows(2).all(|pair| pair[0] < pair[1]),
      "nearest first, each once, at {depth}: {got:?}"
    );
    assert_eq!(got.last(), Some(&depth), "the root, at {depth}: {got:?}");
    assert!(
      got
        .iter()
        .all(|distance| distance.is_power_of_two() || *distance == depth),
      "a power of two or the root, at {depth}: {got:?}"
    );
    let powers = (0..usize::BITS)
      .map(|power| 1_usize << power)
      .take_while(|distance| *distance <= depth);
    for power in powers {
      assert!(got.contains(&power), "{power} at {depth}: {got:?}");
    }
  }
}

#[test]
fn an_answer_follows_its_chunk_only_with_the_bytes_to_its_end_and_with_whole_at_the_last_alone() {
  let bundle = Sha256::of(b"bundle");
  let size = 10;
  let middle = size / 2;
  let answered =
    |received, whole, offset, end| follows(&Receipt { received, whole }, bundle, offset, end, size);
  assert!(answered(middle, false, 0, middle).is_ok(), "a first chunk");
  assert!(answered(size, true, middle, size).is_ok(), "the last chunk");
  for (received, whole, offset, end) in [
    (middle - 1, false, 0, middle),
    (middle + 1, false, 0, middle),
    (middle, true, 0, middle),
    (size, false, middle, size),
    (size - 1, true, middle, size),
  ] {
    let refused = answered(received, whole, offset, end);
    assert!(
      matches!(refused, Err(SendError::Receipt { .. })),
      "{received} bytes held, whole {whole}, for {offset}..{end}: {refused:?}"
    );
  }
}

#[test]
fn a_send_is_on_the_wire_as_its_bundle_with_its_digest_size_and_base_or_as_null() {
  let digest = Sha256::of(b"bundle");
  let base = Rev::parse(&"a".repeat(40)).unwrap();
  let size = 4096;
  assert_eq!(
    serde_json::to_value(Sent { bundle: None }).unwrap(),
    json!({ "bundle": null })
  );
  assert_eq!(
    serde_json::to_value(Sent {
      bundle: Some(SentBundle {
        digest,
        size,
        base: Some(base.clone()),
      }),
    })
    .unwrap(),
    json!({ "bundle": { "digest": digest.to_string(), "size": size, "base": base.as_str() } })
  );
  assert_eq!(
    serde_json::to_value(Sent {
      bundle: Some(SentBundle {
        digest,
        size,
        base: None,
      }),
    })
    .unwrap(),
    json!({ "bundle": { "digest": digest.to_string(), "size": size, "base": null } })
  );
  for unknown in [
    json!({ "bundle": null, "sent": true }),
    json!({ "bundle": { "digest": digest.to_string(), "size": size, "base": null, "chunks": 1 } }),
  ] {
    assert!(
      serde_json::from_value::<Sent>(unknown.clone()).is_err(),
      "{unknown}"
    );
  }
}

/// What the hand-made host does with each chunk.
#[derive(Debug, Clone, Copy)]
enum AtChunk {
  /// It gives the first chunk no answer: it ends its side of the stream,
  /// and reads on.
  EndsItsSide,
  /// It answers each chunk as a mirror does, with the bytes that it holds
  /// and whole at the last, and then it still holds nothing.
  TakesItAndHoldsNothing,
}

/// A host that answers `hello`, each `tree.have` with nothing held, and each
/// chunk as `at_chunk` says. It gives the offset of each chunk that came,
/// until the client's side ends.
fn host(stream: UnixStream, at_chunk: AtChunk) -> Vec<u64> {
  let mut reader = BufReader::new(stream.try_clone().unwrap());
  let mut writer = stream;
  let mut offsets = Vec::new();
  loop {
    let request = match read_message(&mut reader).unwrap() {
      Received::Message(Message::Request(request)) => request,
      Received::End => return offsets,
      other => panic!("the host read {other:?}"),
    };
    let id = request.id().clone();
    let answer_line = match request.known_method() {
      Some(Method::Hello) => {
        let hello: Hello = request.params_as().unwrap();
        let served = [Method::Hello, Method::TreeHave, Method::TreePut];
        let ok = answer(CURRENT, &host_peer(), &served, &hello).unwrap();
        Some(Response::ok(id, &ok).unwrap())
      }
      Some(Method::TreeHave) => {
        let none = Held { held: Vec::new() };
        Some(Response::ok(id, &none).unwrap())
      }
      Some(Method::TreePut) => {
        let chunk: TreePut = request.params_as().unwrap();
        let first = offsets.is_empty();
        offsets.push(chunk.offset);
        match at_chunk {
          AtChunk::EndsItsSide => {
            if first {
              writer.shutdown(Shutdown::Write).unwrap();
            }
            None
          }
          AtChunk::TakesItAndHoldsNothing => {
            let received = chunk.offset + u64::try_from(chunk.data.len()).unwrap();
            let receipt = Receipt {
              received,
              whole: received == chunk.size,
            };
            Some(Response::ok(id, &receipt).unwrap())
          }
        }
      }
      other => panic!("the host read a call of {other:?}"),
    };
    if let Some(response) = answer_line {
      write_message(&mut writer, &Message::Response(response)).unwrap();
    }
  }
}

/// A repository in a test directory of its own, with one commit of one
/// small file, so its bundle is one chunk, and an empty directory for the
/// send's temporary repository.
struct OneCommit {
  dir: TestDir,
  repository: PathBuf,
  scratch: PathBuf,
  rev: Rev,
}

impl OneCommit {
  fn new(name: &str) -> OneCommit {
    let dir = TestDir::new(name);
    let repository = dir.path().join("repository");
    let scratch = dir.path().join("scratch");
    fs::create_dir(&repository).unwrap();
    fs::create_dir(&scratch).unwrap();
    git_ok(&repository, &["init", "--quiet"]);
    let rev = commit(&repository, "a-file");
    OneCommit {
      dir,
      repository,
      scratch,
      rev,
    }
  }

  /// Sends the commit to a hand-made host that does `at_chunk`, and gives
  /// what the send gave and the offsets of the chunks that came.
  fn send_to(&self, at_chunk: AtChunk) -> (Result<Sent, SendError>, Vec<u64>) {
    let (ours, theirs) = UnixStream::pair().unwrap();
    let host = thread::spawn(move || host(theirs, at_chunk));
    let mut client = Client::over(ours, &client_peer()).unwrap();
    let repo = RepoName::parse("devbin").unwrap();
    let sent = send_in(
      &mut client,
      &repo,
      &self.rev,
      &self.repository,
      &self.scratch,
    );
    drop(client);
    (sent, host.join().unwrap())
  }

  /// True if the send left no temporary file.
  fn clean(&self) -> bool {
    assert!(self.dir.path().is_dir());
    fs::read_dir(&self.scratch).unwrap().next().is_none()
  }
}

#[test]
fn a_chunk_whose_answer_does_not_come_ends_the_send_with_the_clients_error_and_no_second_attempt() {
  let one = OneCommit::new("send-unanswered");
  let (sent, offsets) = one.send_to(AtChunk::EndsItsSide);
  assert!(
    matches!(sent, Err(SendError::Client(ClientError::Closed))),
    "{sent:?}"
  );
  assert_eq!(
    offsets,
    [0],
    "the first chunk went, from the bundle's start, and no second attempt"
  );
  assert!(one.clean(), "the temporary repository is removed");
}

#[test]
fn a_host_that_takes_the_whole_bundle_and_then_does_not_hold_the_commit_fails_the_send() {
  let one = OneCommit::new("send-not-held");
  let (sent, offsets) = one.send_to(AtChunk::TakesItAndHoldsNothing);
  match sent {
    Err(SendError::NotHeld { rev, .. }) => assert_eq!(rev, one.rev),
    other => panic!("{other:?}"),
  }
  assert_eq!(offsets, [0], "the bundle went whole, in its one chunk");
  assert!(one.clean(), "the temporary repository is removed");
}
