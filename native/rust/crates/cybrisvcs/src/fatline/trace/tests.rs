//! The tests of the trace: each line that passes goes to the trace after
//! its mark, whole and in the order that it passed, and the stream gets its
//! bytes as they are. A line longer than the trace keeps is cut, and says
//! how many more bytes it had. A trace that cannot be written fails the
//! stream. With no trace, a tee is under each client, so each test of a
//! client checks that path. The tests of a traced client are in
//! fatline/client/tests.rs, and the test of cybri's `--trace` is in cybrid's
//! tests.

use std::thread;

use super::*;
use crate::fatline::testing::Kept;

/// A sink that takes no byte, as a full disk does.
struct Full;

impl Write for Full {
  fn write(&mut self, _: &[u8]) -> io::Result<usize> {
    Err(io::Error::other("the disk is full"))
  }

  fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }
}

#[test]
fn each_line_that_passes_goes_to_the_trace_after_its_mark_whole_and_in_its_order() {
  let kept = Kept::default();
  let trace = Trace::to(kept.clone());
  let (ours, mut host) = UnixStream::pair().unwrap();
  let mut sent = Tee::new(ours.try_clone().unwrap(), Some(trace.clone()), SENT);
  let mut read = Tee::new(ours, Some(trace), READ);
  // A line that the client writes in two pieces is one line of the trace.
  let request = [&b"{\"id\":1,"[..], &b"\"method\":\"facts\"}\n"[..]];
  for piece in request {
    sent.write_all(piece).unwrap();
  }
  let mut got = vec![0; request.concat().len()];
  host.read_exact(&mut got).unwrap();
  assert_eq!(got, request.concat());
  // Two lines in one piece are two lines of the trace, and a line in two
  // pieces is one.
  let answers = [&b"{\"id\":1}\n{\"id\":"[..], &b"2}\n"[..]];
  for piece in answers {
    host.write_all(piece).unwrap();
    let mut got = vec![0; piece.len()];
    read.read_exact(&mut got).unwrap();
    assert_eq!(got, piece);
  }
  // The marks are the trace's shape, which a reader of the trace reads.
  assert_eq!(
    String::from_utf8(kept.bytes()).unwrap(),
    "> {\"id\":1,\"method\":\"facts\"}\n< {\"id\":1}\n< {\"id\":2}\n"
  );
}

#[test]
fn a_trace_that_cannot_be_written_fails_the_stream_and_says_why() {
  let (ours, _host) = UnixStream::pair().unwrap();
  let mut sent = Tee::new(ours, Some(Trace::to(Full)), SENT);
  let error = sent.write_all(b"{\"id\":1}\n").unwrap_err();
  assert!(
    error.to_string().contains("cannot write the trace"),
    "{error}"
  );
}

#[test]
fn a_line_longer_than_the_trace_keeps_is_cut_and_says_how_many_more_bytes_it_had() {
  let kept = Kept::default();
  let (ours, mut host) = UnixStream::pair().unwrap();
  let mut sent = Tee::new(ours, Some(Trace::to(kept.clone())), SENT);
  // A long line, a line of the most bytes that the trace keeps, and a short
  // line, in pieces that end on neither side of a line's limit.
  let long = vec![b'a'; 3 * KEPT_BYTES + 5];
  let whole = vec![b'b'; KEPT_BYTES];
  let mut stream = Vec::new();
  for line in [&long[..], &whole[..], &b"{}"[..]] {
    stream.extend_from_slice(line);
    stream.push(b'\n');
  }
  // The host reads on a thread of its own, so a write does not wait for a
  // full buffer.
  let reader = thread::spawn(move || {
    let mut got = Vec::new();
    host.read_to_end(&mut got).unwrap();
    got
  });
  for piece in stream.chunks(KEPT_BYTES - 1) {
    sent.write_all(piece).unwrap();
  }
  drop(sent);
  let got = reader.join().unwrap();
  assert!(
    got == stream,
    "the host got {} bytes of the {} that went",
    got.len(),
    stream.len()
  );
  let mut want = SENT.to_vec();
  want.extend_from_slice(&long[..KEPT_BYTES]);
  want.extend_from_slice(format!(" [{} more bytes]\n", 2 * KEPT_BYTES + 5).as_bytes());
  for line in [&whole[..], &b"{}"[..]] {
    want.extend_from_slice(SENT);
    want.extend_from_slice(line);
    want.push(b'\n');
  }
  let traced = kept.bytes();
  assert!(
    traced == want,
    "the trace has {} bytes, and {} are due, and it ends with {:?}",
    traced.len(),
    want.len(),
    String::from_utf8_lossy(&traced[traced.len().saturating_sub(40)..])
  );
}
