//! Lines on a stream: one message on each line, within the line limit.
//!
//! The reader holds no more of a line than the limit lets through. It reads
//! a line over the limit to its newline and drops it, so the next read
//! starts at the next line, and the stream stays in step.

use std::io::{self, BufRead, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

use rustix::io::Errno;

use crate::wire::Message;
use crate::wire::line::{DecodeError, EncodeError, check_line_len, decode_line, encode_line};

/// What one read of a line gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LineRead {
  /// A line, without its newline. A last line with no newline is a line
  /// too.
  Line(Vec<u8>),
  /// A line over the limit. The reader read it to its newline, and dropped
  /// it.
  TooLong {
    /// The line's length, its newline included, whether or not it came.
    len: usize,
  },
  /// The stream ended where a line would start.
  End,
}

/// Reads one line from the stream. It holds at most the bytes of a line
/// that the limit lets through, and makes a read again when the stream says
/// that a read was interrupted. A read error that says that the peer closed
/// the stream is the end of the stream.
pub fn read_line<R: BufRead>(reader: &mut R) -> io::Result<LineRead> {
  let mut line = Vec::new();
  // The bytes of the line so far, its newline not counted.
  let mut len = 0usize;
  loop {
    let buffer = match reader.fill_buf() {
      Ok(buffer) => buffer,
      Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
      Err(error) if peer_closed(&error) => &[],
      Err(error) => return Err(error),
    };
    if buffer.is_empty() {
      return Ok(if len == 0 {
        LineRead::End
      } else {
        ended(line, len)
      });
    }
    let newline = buffer.iter().position(|byte| *byte == b'\n');
    let part = &buffer[..newline.unwrap_or(buffer.len())];
    len = len.saturating_add(part.len());
    // Past the limit, the bytes are counted and dropped.
    if check_line_len(len).is_ok() {
      line.extend_from_slice(part);
    }
    let used = part.len() + usize::from(newline.is_some());
    reader.consume(used);
    if newline.is_some() {
      return Ok(ended(line, len));
    }
  }
}

/// The read of a whole line of `len` bytes, its newline not counted.
fn ended(line: Vec<u8>, len: usize) -> LineRead {
  match check_line_len(len) {
    Ok(()) => LineRead::Line(line),
    Err(len) => LineRead::TooLong { len },
  }
}

/// What one read of a message gives.
#[derive(Debug)]
pub enum Received {
  /// A message.
  Message(Message),
  /// A line that is not a message that Cybri takes, or a line over the
  /// limit.
  Refused(DecodeError),
  /// The stream ended where a line would start.
  End,
}

/// Reads one line from the stream, and the message on it.
pub fn read_message<R: BufRead>(reader: &mut R) -> io::Result<Received> {
  Ok(match read_line(reader)? {
    LineRead::Line(line) => match decode_line(&line) {
      Ok(message) => Received::Message(message),
      Err(error) => Received::Refused(error),
    },
    LineRead::TooLong { len } => Received::Refused(DecodeError::TooLong { len }),
    LineRead::End => Received::End,
  })
}

/// True for the error of a read whose wait passed with no byte. Unix gives
/// `WouldBlock` for it, and other systems can give `TimedOut`. Each wait of
/// fatline on a read of a stream asks this, so a wait that passed is never
/// taken for a failure of the stream.
pub(crate) fn timed_out(error: &io::Error) -> bool {
  matches!(
    error.kind(),
    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
  )
}

/// True for the error that says that the peer closed the stream. A write to
/// a closed stream gives `BrokenPipe`. When the peer closed with bytes of
/// ours unread, Linux gives `ConnectionReset` once, and macOS gives the end
/// of the stream. [`read_line`] takes such an error as the end, so a closed
/// stream reads the same on both: the client says that the stream closed,
/// serve does not report a client that closed, and the bridge does not end
/// with a failure. The client and the bridge ask this for a write that
/// failed, too.
pub(crate) fn peer_closed(error: &io::Error) -> bool {
  matches!(
    error.kind(),
    io::ErrorKind::BrokenPipe | io::ErrorKind::ConnectionReset
  )
}

/// True for the error of a shutdown that says that the stream needs none.
/// macOS gives `NotConnected` to a shutdown of a stream whose peer ended
/// its side. Such a stream needs no shut: its read gives the end, and its
/// peer reads no more. The bridge's end of its writes and serve's stop ask
/// this, so neither takes such a shutdown for a failure.
pub(crate) fn shut_already(error: &io::Error) -> bool {
  error.kind() == io::ErrorKind::NotConnected
}

/// True for macOS's refusal to set the wait of a read on a stream that the
/// peer closed. macOS refuses it with `EINVAL` once the stream can neither
/// read nor write, as after the peer's close, also with bytes of the peer
/// unread. A read of such a stream does not wait: it gives the peer's bytes
/// and then the end. Linux sets the wait, so on each other system an `EINVAL`
/// stays an error. Rust refuses a wait of zero with no code of the system, so
/// that refusal is not this one either.
pub(crate) fn wait_refused_on_close(error: &io::Error) -> bool {
  cfg!(target_os = "macos") && Errno::from_io_error(error) == Some(Errno::INVAL)
}

/// Sets the wait of each read of `stream`. With none, a read waits until a
/// byte or the end comes. A refusal that [`wait_refused_on_close`] names is
/// no failure, because a read of such a stream does not wait.
pub(crate) fn set_read_wait(stream: &UnixStream, wait: Option<Duration>) -> io::Result<()> {
  match stream.set_read_timeout(wait) {
    Err(error) if wait_refused_on_close(&error) => Ok(()),
    set => set,
  }
}

/// Why a message did not go on the stream.
#[derive(Debug, thiserror::Error)]
pub enum SendError {
  /// The message does not go on a line.
  #[error(transparent)]
  Encode(#[from] EncodeError),
  /// The stream did not take the line.
  #[error("stream did not take line: {0}")]
  Io(#[from] io::Error),
}

/// Puts the bytes of a line on the stream, and flushes the stream. The bytes
/// end with the line's newline.
pub fn write_line<W: Write>(writer: &mut W, line: &[u8]) -> io::Result<()> {
  writer.write_all(line)?;
  writer.flush()
}

/// Puts a message on the stream as one line, and flushes the stream. A
/// message that does not go on a line puts nothing on the stream.
pub fn write_message<W: Write>(writer: &mut W, message: &Message) -> Result<(), SendError> {
  let line = encode_line(message)?;
  Ok(write_line(writer, &line)?)
}

#[cfg(test)]
mod tests {
  use std::io::{BufReader, Read};

  use serde_json::json;

  use super::*;
  use crate::fatline::testing::{REPLY_WAIT, close_peer};
  use crate::wire::envelope::{Id, Notification, Request};
  use crate::wire::line::MAX_LINE_BYTES;
  use crate::wire::method::Method;

  /// Every read of a stream, to its end.
  fn reads(mut reader: impl BufRead) -> Vec<LineRead> {
    let mut all = Vec::new();
    loop {
      let read = read_line(&mut reader).unwrap();
      let end = read == LineRead::End;
      all.push(read);
      if end {
        return all;
      }
    }
  }

  /// A read in a short form that keeps all of it: a line is the runs of
  /// its bytes, each run a byte and its count. A test of long lines compares
  /// this form, so a failure prints a few runs, and not each byte of a line.
  #[derive(Debug, PartialEq, Eq)]
  enum Short {
    Line(Vec<(char, usize)>),
    TooLong { len: usize },
    End,
  }

  fn short(read: LineRead) -> Short {
    match read {
      LineRead::Line(line) => {
        let mut runs: Vec<(char, usize)> = Vec::new();
        for byte in line.into_iter().map(char::from) {
          match runs.last_mut() {
            Some((last, count)) if *last == byte => *count += 1,
            _ => runs.push((byte, 1)),
          }
        }
        Short::Line(runs)
      }
      LineRead::TooLong { len } => Short::TooLong { len },
      LineRead::End => Short::End,
    }
  }

  /// Every read of a stream, to its end, in the short form.
  fn shorts(reader: impl BufRead) -> Vec<Short> {
    reads(reader).into_iter().map(short).collect()
  }

  #[test]
  fn each_line_comes_without_its_newline_and_then_the_end_whatever_the_buffer() {
    let input = b"one\n\ntwo\nthree";
    let want = [
      LineRead::Line(b"one".to_vec()),
      LineRead::Line(Vec::new()),
      LineRead::Line(b"two".to_vec()),
      LineRead::Line(b"three".to_vec()),
      LineRead::End,
    ];
    for capacity in 1..=input.len() {
      let reader = BufReader::with_capacity(capacity, &input[..]);
      assert_eq!(reads(reader), want, "a buffer of {capacity} bytes");
    }
  }

  #[test]
  fn the_longest_line_is_read_and_a_line_one_byte_longer_is_dropped_to_its_newline() {
    let longest = vec![b'x'; MAX_LINE_BYTES - 1];
    let over = vec![b'y'; MAX_LINE_BYTES];
    let mut input = Vec::new();
    for line in [&longest, &over, &longest] {
      input.extend_from_slice(line);
      input.push(b'\n');
    }
    let want: Vec<Short> = [
      LineRead::Line(longest.clone()),
      LineRead::TooLong {
        len: over.len() + 1,
      },
      LineRead::Line(longest),
      LineRead::End,
    ]
    .into_iter()
    .map(short)
    .collect();
    assert_eq!(shorts(BufReader::new(&input[..])), want);
  }

  #[test]
  fn a_line_over_the_limit_at_the_end_counts_the_newline_that_did_not_come() {
    let over = vec![b'y'; MAX_LINE_BYTES * 2];
    let want = [
      Short::TooLong {
        len: over.len() + 1,
      },
      Short::End,
    ];
    assert_eq!(shorts(BufReader::new(&over[..])), want);
  }

  /// A stream that is interrupted before each byte that it gives.
  struct Interrupted<'a> {
    bytes: &'a [u8],
    interrupt: bool,
  }

  impl Read for Interrupted<'_> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
      self.interrupt = !self.interrupt;
      if self.interrupt {
        return Err(io::ErrorKind::Interrupted.into());
      }
      match (self.bytes.split_first(), out.first_mut()) {
        (Some((first, rest)), Some(slot)) => {
          *slot = *first;
          self.bytes = rest;
          Ok(1)
        }
        _ => Ok(0),
      }
    }
  }

  #[test]
  fn a_read_that_is_interrupted_is_made_again() {
    let stream = Interrupted {
      bytes: b"one\ntwo",
      interrupt: false,
    };
    let want = [
      LineRead::Line(b"one".to_vec()),
      LineRead::Line(b"two".to_vec()),
      LineRead::End,
    ];
    assert_eq!(reads(BufReader::new(stream)), want);
  }

  #[test]
  fn a_message_goes_on_the_stream_as_one_line_and_reads_back() {
    let message = Message::Request(Request::bare(Id::Num(1), Method::Facts));
    let mut stream = Vec::new();
    write_message(&mut stream, &message).unwrap();
    let newlines: Vec<usize> = stream
      .iter()
      .enumerate()
      .filter(|(_, byte)| **byte == b'\n')
      .map(|(at, _)| at)
      .collect();
    assert_eq!(
      newlines,
      vec![stream.len() - 1],
      "a newline is inside the line"
    );
    match read_message(&mut &stream[..]).unwrap() {
      Received::Message(read) => assert_eq!(read, message),
      other => panic!("the line read back as {other:?}"),
    }
  }

  #[test]
  fn a_message_over_the_limit_puts_nothing_on_the_stream() {
    let params = json!({ "pad": "x".repeat(MAX_LINE_BYTES) });
    let message = Message::Notification(Notification::new(Method::Logs, &params).unwrap());
    let mut stream = Vec::new();
    assert!(matches!(
      write_message(&mut stream, &message),
      Err(SendError::Encode(EncodeError::TooLong { .. }))
    ));
    assert!(stream.is_empty(), "a part of the line went on the stream");
  }

  #[test]
  fn a_line_over_the_limit_reads_as_line_too_long() {
    let mut input = vec![b' '; MAX_LINE_BYTES];
    input.push(b'\n');
    match read_message(&mut &input[..]).unwrap() {
      Received::Refused(error) => assert_eq!(error.kind(), crate::wire::ErrorKind::LineTooLong),
      other => panic!("the line read as {other:?}"),
    }
  }

  /// The acceptance test AT-81f8306a.143, for I22ba504: the two kinds of
  /// error of a read whose wait passed are a wait that passed, and each
  /// other kind is not.
  #[test]
  fn a_read_s_wait_passed_on_would_block_and_on_timed_out_alone() {
    use std::io::ErrorKind;
    let passed = [ErrorKind::WouldBlock, ErrorKind::TimedOut];
    let others = [
      ErrorKind::BrokenPipe,
      ErrorKind::ConnectionReset,
      ErrorKind::Interrupted,
      ErrorKind::UnexpectedEof,
      ErrorKind::Other,
    ];
    let kinds: Vec<(ErrorKind, bool)> = passed
      .iter()
      .chain(&others)
      .map(|kind| (*kind, timed_out(&io::Error::from(*kind))))
      .collect();
    let want: Vec<(ErrorKind, bool)> = passed
      .iter()
      .map(|kind| (*kind, true))
      .chain(others.iter().map(|kind| (*kind, false)))
      .collect();
    assert_eq!(kinds, want);
  }

  /// I0732fb2: the two kinds of error that say that the peer closed the
  /// stream are that, and each other kind is not, eg a wait that passed.
  #[test]
  fn a_peer_closed_the_stream_on_broken_pipe_and_on_connection_reset_alone() {
    use std::io::ErrorKind;
    let kinds = [
      (ErrorKind::BrokenPipe, true),
      (ErrorKind::ConnectionReset, true),
      (ErrorKind::ConnectionAborted, false),
      (ErrorKind::NotConnected, false),
      (ErrorKind::UnexpectedEof, false),
      (ErrorKind::Interrupted, false),
      (ErrorKind::WouldBlock, false),
      (ErrorKind::TimedOut, false),
      (ErrorKind::Other, false),
    ];
    for (kind, closed) in kinds {
      assert_eq!(peer_closed(&io::Error::from(kind)), closed, "{kind:?}");
    }
  }

  /// I36eb60d: a shutdown that gives `NotConnected` needs none, and each
  /// other kind of error is a failure of the shutdown.
  #[test]
  fn a_shutdown_needs_none_on_not_connected_alone() {
    use std::io::ErrorKind;
    let kinds = [
      (ErrorKind::NotConnected, true),
      (ErrorKind::BrokenPipe, false),
      (ErrorKind::ConnectionReset, false),
      (ErrorKind::InvalidInput, false),
      (ErrorKind::Other, false),
    ];
    for (kind, needs_none) in kinds {
      assert_eq!(shut_already(&io::Error::from(kind)), needs_none, "{kind:?}");
    }
  }

  /// The end of a stream that gives one error, and then the end.
  struct Fails(Option<io::ErrorKind>);

  impl Read for Fails {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
      self.0.take().map_or(Ok(0), |kind| Err(kind.into()))
    }
  }

  /// I0732fb2: a reset is the end of the stream. The bytes of a line that
  /// came before it are that line, as at each end. Another error stays an
  /// error.
  #[test]
  fn a_reset_is_the_end_of_the_stream_and_another_error_stays_an_error() {
    use std::io::ErrorKind;
    let line = |text: &str| Ok(LineRead::Line(text.as_bytes().to_vec()));
    let streams = [
      (
        "one\n",
        ErrorKind::ConnectionReset,
        [line("one"), Ok(LineRead::End), Ok(LineRead::End)],
      ),
      (
        "one\ntw",
        ErrorKind::ConnectionReset,
        [line("one"), line("tw"), Ok(LineRead::End)],
      ),
      (
        "one\n",
        ErrorKind::Other,
        [line("one"), Err(ErrorKind::Other), Ok(LineRead::End)],
      ),
    ];
    for (text, kind, wants) in streams {
      let mut stream = BufReader::new(text.as_bytes().chain(Fails(Some(kind))));
      for want in wants {
        let read = read_line(&mut stream).map_err(|error| error.kind());
        assert_eq!(read, want, "{text:?}, then {kind:?}");
      }
    }
  }

  /// If53a1f6: on macOS, the system's EINVAL is the refusal of a wait on a
  /// closed stream, and no other code is. On each other system, no code is.
  /// Rust's own refusal of a wait of zero has no code of the system, so it is
  /// not that refusal. The red of this test shows on macOS alone.
  #[test]
  fn a_wait_is_refused_on_a_closed_stream_by_the_system_s_einval_alone() {
    let (stream, _peer) = UnixStream::pair().unwrap();
    let zero = stream.set_read_timeout(Some(Duration::ZERO)).unwrap_err();
    let errors = [
      (io::Error::from(Errno::INVAL), cfg!(target_os = "macos")),
      (zero, false),
      (io::Error::from(io::ErrorKind::InvalidInput), false),
      (io::Error::from(Errno::PIPE), false),
      (io::Error::from(Errno::DOM), false),
    ];
    for (error, refused) in errors {
      assert_eq!(wait_refused_on_close(&error), refused, "{error:?}");
    }
  }

  /// If53a1f6: the wait of a read on a stream whose peer closed, with a line
  /// of the peer unread, is set with no failure, with no bound and with one.
  /// The reads then give that line and the end. macOS refuses such a wait,
  /// and Linux sets it.
  #[test]
  fn a_wait_on_a_stream_whose_peer_closed_is_set_and_its_reads_end() {
    let (stream, mut peer) = UnixStream::pair().unwrap();
    peer.write_all(b"one\n").unwrap();
    close_peer(peer, &stream);
    for wait in [None, Some(REPLY_WAIT)] {
      let set = set_read_wait(&stream, wait);
      assert!(set.is_ok(), "the wait {wait:?} gave {set:?}");
    }
    let want = [LineRead::Line(b"one".to_vec()), LineRead::End];
    assert_eq!(reads(BufReader::new(&stream)), want);
  }
}
