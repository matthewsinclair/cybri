//! The send's own tests: the distances that it asks the host about, the
//! check of each answer, its shape on the wire, and the refusal that it goes
//! on after. Four tests run the send against a host made by hand. One gives
//! a chunk no answer. One takes the whole bundle and then does not hold the
//! commit. Two hold the bundle's first half from an earlier send, and keep
//! the bytes that they take, as a mirror does. The tests of the send through
//! cybrid serve are in cybrid's tests/send.rs.

use std::io::BufReader;
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::thread;

use serde_json::json;

use super::*;
use crate::fatline::lines::{Received, read_message, write_message};
use crate::fatline::serve::refusal_object;
use crate::fatline::testing::{client_peer, host_peer};
use crate::job::testdir::{TestDir, commit, git_ok};
use crate::model::refusal::Refusal;
use crate::wire::envelope::{Id, Message, Response};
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

/// The bundle and its size in the tests of [`goes_on_from`].
const BUNDLE_SIZE: u64 = 10;

fn the_bundle() -> Sha256 {
  Sha256::of(b"bundle")
}

/// The host's refusal of a chunk of `bundle`, as cybrid serve gives it,
/// when the host holds `received` bytes of the bundle.
fn chunk_refusal(bundle: Sha256, received: u64) -> ErrorObject {
  refusal_object(&Refusal::ChunkOutOfOrder { bundle, received })
}

/// A part of the acceptance test AT-81f8306a.40, for AC-81f8306a.24: the
/// send goes on from the byte that the host's `chunk_out_of_order` for its
/// bundle names. It reads the detail that the host's refusal gives.
#[test]
fn a_send_goes_on_from_the_byte_that_the_hosts_refusal_of_its_bundle_names() {
  let middle = BUNDLE_SIZE / 2;
  assert_eq!(
    goes_on_from(
      &chunk_refusal(the_bundle(), middle),
      the_bundle(),
      BUNDLE_SIZE
    ),
    Some(middle)
  );
}

/// A part of the acceptance test AT-81f8306a.40, for AC-81f8306a.24: when
/// the host holds each byte of the bundle, the send goes on from the
/// bundle's size, so no chunk is left to go.
#[test]
fn a_send_goes_on_from_the_bundles_size_when_the_host_holds_each_byte() {
  assert_eq!(
    goes_on_from(
      &chunk_refusal(the_bundle(), BUNDLE_SIZE),
      the_bundle(),
      BUNDLE_SIZE
    ),
    Some(BUNDLE_SIZE)
  );
}

/// A part of the acceptance test AT-81f8306a.40, for AC-81f8306a.24: a
/// `chunk_out_of_order` for another bundle ends the send.
#[test]
fn a_send_does_not_go_on_from_a_refusal_of_another_bundle() {
  let other = Sha256::of(b"other");
  assert_eq!(
    goes_on_from(
      &chunk_refusal(other, BUNDLE_SIZE / 2),
      the_bundle(),
      BUNDLE_SIZE
    ),
    None
  );
}

/// A part of the acceptance test AT-81f8306a.40, for AC-81f8306a.24: a
/// `chunk_out_of_order` that names no byte held ends the send.
#[test]
fn a_send_does_not_go_on_from_a_refusal_that_names_no_byte_held() {
  assert_eq!(
    goes_on_from(&chunk_refusal(the_bundle(), 0), the_bundle(), BUNDLE_SIZE),
    None
  );
}

/// A part of the acceptance test AT-81f8306a.40, for AC-81f8306a.24: a
/// `chunk_out_of_order` that names a byte past the bundle's size ends the
/// send.
#[test]
fn a_send_does_not_go_on_from_a_byte_past_the_bundles_size() {
  assert_eq!(
    goes_on_from(
      &chunk_refusal(the_bundle(), BUNDLE_SIZE + 1),
      the_bundle(),
      BUNDLE_SIZE
    ),
    None
  );
}

/// A part of the acceptance test AT-81f8306a.40, for AC-81f8306a.24: a
/// refusal of another kind ends the send, even when its detail is the one
/// that a `chunk_out_of_order` for the bundle gives.
#[test]
fn a_send_does_not_go_on_from_a_refusal_of_another_kind() {
  let detail = chunk_refusal(the_bundle(), BUNDLE_SIZE / 2)
    .detail()
    .cloned()
    .unwrap();
  let other =
    ErrorObject::new(ErrorKind::BundleRefused, "refused", "send it again").with_detail(detail);
  assert_eq!(goes_on_from(&other, the_bundle(), BUNDLE_SIZE), None);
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
  /// It holds the bundle's first half from an earlier send: it keeps the
  /// first half of the first chunk, and refuses that chunk with
  /// `chunk_out_of_order` at the half's end. It keeps each later chunk that
  /// starts at the end of its copy, and refuses each other one. It holds
  /// the commit when its copy is whole and has the bundle's digest.
  HoldsHalf,
  /// It refuses the first chunk as `HoldsHalf` does. It refuses each later
  /// chunk with `chunk_out_of_order` at the byte after the chunk's start.
  /// That byte is in the bundle, so a send that went on again would take
  /// it.
  HoldsHalfThenRefusesAgain,
}

/// The host's answer to a chunk of `bundle` that it refuses, when it holds
/// `received` bytes of the bundle.
fn out_of_order(id: Id, bundle: Sha256, received: u64) -> Response {
  Response::error(Some(id), chunk_refusal(bundle, received))
}

/// The count of `bytes`, as the wire gives a count of bytes.
fn length(bytes: &[u8]) -> u64 {
  u64::try_from(bytes.len()).unwrap()
}

/// A host that answers `hello`, each `tree.have`, and each chunk as
/// `at_chunk` says. Each `tree.have` gets nothing held, until a host that
/// holds the bundle's first half has the whole bundle. It gives the offset
/// of each chunk that came, until the client's side ends.
fn host(stream: UnixStream, at_chunk: AtChunk) -> Vec<u64> {
  let mut reader = BufReader::new(stream.try_clone().unwrap());
  let mut writer = stream;
  let mut offsets = Vec::new();
  let mut kept: Vec<u8> = Vec::new();
  let mut holds = false;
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
        let asked: TreeHave = request.params_as().unwrap();
        let held = Held {
          held: if holds { asked.revs } else { Vec::new() },
        };
        Some(Response::ok(id, &held).unwrap())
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
            let received = chunk.offset + length(&chunk.data);
            let receipt = Receipt {
              received,
              whole: received == chunk.size,
            };
            Some(Response::ok(id, &receipt).unwrap())
          }
          AtChunk::HoldsHalf | AtChunk::HoldsHalfThenRefusesAgain if first => {
            let half = usize::try_from(chunk.size / 2)
              .unwrap()
              .min(chunk.data.len());
            kept = chunk.data[..half].to_vec();
            Some(out_of_order(id, chunk.bundle, length(&kept)))
          }
          AtChunk::HoldsHalfThenRefusesAgain => {
            Some(out_of_order(id, chunk.bundle, chunk.offset + 1))
          }
          AtChunk::HoldsHalf if chunk.offset != length(&kept) => {
            Some(out_of_order(id, chunk.bundle, length(&kept)))
          }
          AtChunk::HoldsHalf => {
            kept.extend_from_slice(&chunk.data);
            let received = length(&kept);
            let whole = received == chunk.size;
            holds = whole && Sha256::of(&kept) == chunk.bundle;
            Some(Response::ok(id, &Receipt { received, whole }).unwrap())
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

/// The acceptance test AT-81f8306a.41, for AC-81f8306a.24: after an
/// interrupted send, a new send of the same bundle goes on from the byte
/// that `chunk_out_of_order` names, and the host then holds the commit. The
/// host keeps the bytes that it takes, so it holds the commit only when the
/// send gave the bundle's own bytes.
#[test]
fn a_send_of_a_bundle_whose_first_half_the_host_holds_goes_on_from_the_hosts_byte() {
  let one = OneCommit::new("send-goes-on");
  let (sent, offsets) = one.send_to(AtChunk::HoldsHalf);
  let bundle = match sent {
    Ok(Sent {
      bundle: Some(bundle),
    }) => bundle,
    other => panic!("{other:?}"),
  };
  assert_eq!(
    offsets,
    [0, bundle.size / 2],
    "the first chunk, then the rest from the host's byte"
  );
  assert!(one.clean(), "the temporary repository is removed");
}

/// The acceptance test AT-81f8306a.42, for AC-81f8306a.24: the send goes on
/// once, at its first chunk alone, so a `chunk_out_of_order` at a later
/// chunk ends it with that refusal, even when the refusal names a byte in
/// the bundle.
#[test]
fn a_send_goes_on_once_and_a_refusal_of_a_later_chunk_ends_it() {
  let one = OneCommit::new("send-goes-on-once");
  let (sent, offsets) = one.send_to(AtChunk::HoldsHalfThenRefusesAgain);
  assert_eq!(
    offsets.len(),
    2,
    "the first chunk, and one from the host's byte: {offsets:?}"
  );
  match sent {
    Err(SendError::Client(ClientError::Refused(error))) => {
      assert_eq!(error.kind(), ErrorKind::ChunkOutOfOrder);
      assert_eq!(
        error.detail().and_then(|detail| detail.get("received")),
        Some(&json!(offsets[1] + 1)),
        "the host's second refusal"
      );
    }
    other => panic!("{other:?}"),
  }
  assert!(one.clean(), "the temporary repository is removed");
}
