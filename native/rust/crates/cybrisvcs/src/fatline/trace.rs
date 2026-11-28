//! The trace of a client's session with a host: each line that the client
//! sends, after [`SENT`], and each line that it reads, after [`READ`], with
//! the bytes as they went on the stream, in the order that they passed.
//! cybri's `--trace <file>` writes one, so that a reader sees each line of a
//! job on the wire, the hello of each session first.
//!
//! The trace is a copy of the stream's bytes, so it holds each line as it
//! went, one that the client cannot read too, up to [`KEPT_BYTES`] of it. Of
//! a longer line, eg a `tree.put` with a chunk of a bundle in base64, it
//! keeps the first [`KEPT_BYTES`] bytes, and then says how many more bytes
//! the line had, as ` [<n> more bytes]` before its newline. The cut is at a
//! byte, so it can split a character of UTF-8. A trace that cannot be
//! written fails the stream, and the call ends with that failure: the host
//! may have the line that went out before it.

use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex};

/// The mark before each line that the client sends.
pub const SENT: &[u8] = b"> ";

/// The mark before each line that the client reads.
pub const READ: &[u8] = b"< ";

/// The most bytes of one line that the trace keeps, after its mark.
pub const KEPT_BYTES: usize = 65536;

/// Where a trace goes. Its clones write to the same place, so the lines of
/// both directions go there in the order that they passed.
#[derive(Clone)]
pub struct Trace(Arc<Mutex<Box<dyn Write + Send>>>);

impl Trace {
  /// A trace that goes to `sink`, eg a file that cybri opened to append.
  pub fn to(sink: impl Write + Send + 'static) -> Trace {
    Trace(Arc::new(Mutex::new(Box::new(sink))))
  }

  /// Writes `bytes`, with `mark` before each line that starts in them, up
  /// to [`KEPT_BYTES`] of each line, and flushes. At the newline of a longer
  /// line, it says how many more bytes the line had. `seen` is the count of
  /// the bytes of the line that passed before, so 0 says that the next byte
  /// starts a line, and this keeps it so.
  fn copy(&self, mark: &[u8], bytes: &[u8], seen: &mut usize) -> io::Result<()> {
    let mut sink = self
      .0
      .lock()
      .map_err(|_| io::Error::other("the trace failed on another thread"))?;
    for piece in bytes.split_inclusive(|byte| *byte == b'\n') {
      let (body, ends) = match piece.strip_suffix(b"\n") {
        Some(body) => (body, true),
        None => (piece, false),
      };
      if *seen == 0 {
        sink.write_all(mark)?;
      }
      let room = KEPT_BYTES.saturating_sub(*seen);
      sink.write_all(&body[..body.len().min(room)])?;
      *seen += body.len();
      if ends {
        if *seen > KEPT_BYTES {
          write!(sink, " [{} more bytes]", *seen - KEPT_BYTES)?;
        }
        sink.write_all(b"\n")?;
        *seen = 0;
      }
    }
    sink.flush()
  }
}

/// One direction of a client's stream. It reads or writes the stream, and
/// copies each byte that passes to the trace, when there is one.
pub(crate) struct Tee {
  stream: UnixStream,
  trace: Option<Trace>,
  mark: &'static [u8],
  /// The count of the bytes of the line that passed so far: 0 at the start
  /// of a line.
  seen: usize,
}

impl Tee {
  /// One direction of `stream`, whose lines go to `trace` after `mark`.
  pub(crate) fn new(stream: UnixStream, trace: Option<Trace>, mark: &'static [u8]) -> Tee {
    Tee {
      stream,
      trace,
      mark,
      seen: 0,
    }
  }

  /// The stream.
  pub(crate) fn stream(&self) -> &UnixStream {
    &self.stream
  }

  /// Copies the bytes that passed to the trace, when there is one.
  fn copy(&mut self, bytes: &[u8]) -> io::Result<()> {
    match &self.trace {
      Some(trace) => trace
        .copy(self.mark, bytes, &mut self.seen)
        .map_err(|error| io::Error::other(format!("cannot write the trace: {error}"))),
      None => Ok(()),
    }
  }
}

impl Read for Tee {
  fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
    let read = self.stream.read(buf)?;
    self.copy(&buf[..read])?;
    Ok(read)
  }
}

impl Write for Tee {
  fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
    let written = self.stream.write(buf)?;
    self.copy(&buf[..written])?;
    Ok(written)
  }

  fn flush(&mut self) -> io::Result<()> {
    self.stream.flush()
  }
}

#[cfg(test)]
mod tests;
