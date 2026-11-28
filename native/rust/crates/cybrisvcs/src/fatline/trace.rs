//! The trace of a client's session with a host: each line that the client
//! sends, after [`SENT`], and each line that it reads, after [`READ`], with
//! the bytes as they went on the stream, in the order that they passed.
//! cybri's `--trace <file>` writes one, so that a reader sees each line of a
//! job on the wire, the hello of each session first.
//!
//! The trace is a copy of the stream's bytes, so it holds each line whole,
//! one that the client cannot read too. A trace that cannot be written fails
//! the stream, and the call ends with that failure: the host may have the
//! line that went out before it.

use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex};

/// The mark before each line that the client sends.
pub const SENT: &[u8] = b"> ";

/// The mark before each line that the client reads.
pub const READ: &[u8] = b"< ";

/// Where a trace goes. Its clones write to the same place, so the lines of
/// both directions go there in the order that they passed.
#[derive(Clone)]
pub struct Trace(Arc<Mutex<Box<dyn Write + Send>>>);

impl Trace {
  /// A trace that goes to `sink`, eg a file that cybri opened to append.
  pub fn to(sink: impl Write + Send + 'static) -> Trace {
    Trace(Arc::new(Mutex::new(Box::new(sink))))
  }

  /// Writes `bytes`, with `mark` before each line that starts in them, and
  /// flushes. `at_start` says whether the next byte starts a line, and this
  /// keeps it so.
  fn copy(&self, mark: &[u8], bytes: &[u8], at_start: &mut bool) -> io::Result<()> {
    let mut sink = self
      .0
      .lock()
      .map_err(|_| io::Error::other("the trace failed on another thread"))?;
    for piece in bytes.split_inclusive(|byte| *byte == b'\n') {
      if *at_start {
        sink.write_all(mark)?;
      }
      sink.write_all(piece)?;
      *at_start = piece.ends_with(b"\n");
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
  at_start: bool,
}

impl Tee {
  /// One direction of `stream`, whose lines go to `trace` after `mark`.
  pub(crate) fn new(stream: UnixStream, trace: Option<Trace>, mark: &'static [u8]) -> Tee {
    Tee {
      stream,
      trace,
      mark,
      at_start: true,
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
        .copy(self.mark, bytes, &mut self.at_start)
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
