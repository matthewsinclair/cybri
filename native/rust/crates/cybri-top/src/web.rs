//! `cybri-top --url`: the view of the swarm in a browser (STaeb93a7,
//! AC-0.5, hv's decision 136). cybri-top serves one static page and one
//! stream, on loopback alone, until SIGINT or SIGTERM ([`run`]).
//!
//! - `GET /` gives the page. It holds no data, so it needs no token.
//! - `GET /swarm` gives the stream: a frame on each line, one each interval
//!   ([`frame`]). It needs the token, in an `Authorization: Bearer` field.
//! - Each other request is refused, with its status and one line of words
//!   ([`Refusal`]).
//!
//! The URL gives the token in its fragment, which a browser never sends. The
//! page takes the token from there, takes it out of the address bar, and
//! sends it in a field of its one fetch. Each start makes a new token from
//! /dev/urandom.
//!
//! The listener is std's, with no new crate. It reads one request on each
//! connection. It answers only a request whose Host field names this
//! listener, so a site whose name points at loopback gets nothing. Each
//! request's head has a bound on its bytes and on its time, and the listener
//! serves a bound of connections at one time. The answer to a head is a pure
//! decision ([`route`]), and [`serve`] does the reads and the writes (PFIC).

use std::fs::File;
use std::hint;
use std::io::{self, ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use cybrisvcs::fatline::client::{Client, ClientError, Endpoint};
use cybrisvcs::fatline::swarm::{self, Shape, Swarm};

use crate::{NAME, Options, document, live};

/// The path of the page.
pub const PAGE_PATH: &str = "/";

/// The path of the stream.
pub const STREAM_PATH: &str = "/swarm";

/// The key of the token in the URL's fragment.
pub const TOKEN_KEY: &str = "token";

/// The key of a frame's JSON document of its sample.
pub const SWARM_KEY: &str = "swarm";

/// The key of a frame's table of its sample.
pub const TABLE_KEY: &str = "table";

/// The one method that the listener takes.
pub const METHOD: &str = "GET";

/// The one version of HTTP that the listener takes and gives.
const VERSION: &str = "HTTP/1.1";

/// The name of loopback that a Host field can give in the place of its
/// address.
const LOCALHOST: &str = "localhost";

/// The scheme of the Authorization field that the stream takes.
const SCHEME: &str = "Bearer";

/// The bytes of a token.
const TOKEN_BYTES: usize = 32;

/// The bytes of the nonce that lets the page's own script and styles run.
const NONCE_BYTES: usize = 16;

/// The file that gives random bytes.
const RANDOM: &str = "/dev/urandom";

/// The most bytes of a request's head.
pub const HEAD_MOST: usize = 8192;

/// The most time that a request's head can take to come.
pub const HEAD_WAIT: Duration = Duration::from_secs(5);

/// The end of each line of a head.
const LINE_END: &str = "\r\n";

/// The end of a request's head: the end of its last line, and then a blank
/// line, so [`LINE_END`] twice.
const HEAD_END: &str = "\r\n\r\n";

/// How long a write of an answer waits for its reader.
const WRITE_WAIT: Duration = Duration::from_secs(10);

/// The most connections that the listener serves at one time.
pub const CONNECTIONS_MOST: usize = 8;

/// The name of each thread that serves a connection.
const THREAD: &str = "web";

/// The status of an answer that the listener gives.
const OK: (u16, &str) = (200, "OK");

/// The kinds of error that say that the client went away.
const LEFT: [ErrorKind; 4] = [
  ErrorKind::BrokenPipe,
  ErrorKind::ConnectionReset,
  ErrorKind::ConnectionAborted,
  ErrorKind::UnexpectedEof,
];

/// The kinds of error that say that a read or a write waited for its whole
/// timeout.
const TIMED_OUT: [ErrorKind; 2] = [ErrorKind::WouldBlock, ErrorKind::TimedOut];

/// The kinds of error of an accept that lose one connection, after which
/// the listener goes on.
const NOT_ACCEPTED: [ErrorKind; 2] = [ErrorKind::Interrupted, ErrorKind::ConnectionAborted];

/// The page, with its marks.
const PAGE: &str = include_str!("web/page.html");

/// The design system's tokens. The page takes each of its values from them.
const TOKENS: &str = include_str!("../../../../../design/system/tokens.css");

/// The design system's components.
const COMPONENTS: &str = include_str!("../../../../../design/system/components.css");

/// The line of components.css that loads tokens.css. The page holds
/// tokens.css itself, so the page takes this line out.
const TOKENS_IMPORT: &str = "@import url(\"./tokens.css\");";

/// The origin of the fonts' style sheet, which tokens.css imports.
const FONT_STYLES: &str = "https://fonts.googleapis.com";

/// The origin of the font files, which the fonts' style sheet names.
const FONT_FILES: &str = "https://fonts.gstatic.com";

/// The fields of each answer: no cache keeps it, no browser reads it as
/// another type, and its connection closes after it.
const EACH: [(&str, &str); 3] = [
  ("Cache-Control", "no-store"),
  ("X-Content-Type-Options", "nosniff"),
  ("Connection", "close"),
];

/// The token that a request for the stream must give.
pub struct Token(String);

impl Token {
  /// A new token: random bytes from /dev/urandom, as hex.
  pub fn new() -> io::Result<Self> {
    Ok(Self(hex(&random(TOKEN_BYTES)?)))
  }

  /// Whether `given` is the token. The time of the check depends on the two
  /// lengths alone, and never on where the two differ.
  pub fn admits(&self, given: &str) -> bool {
    same(self.0.as_bytes(), given.as_bytes())
  }
}

/// `count` bytes from /dev/urandom.
fn random(count: usize) -> io::Result<Vec<u8>> {
  let mut bytes = vec![0; count];
  File::open(RANDOM)
    .and_then(|mut file| file.read_exact(&mut bytes))
    .map_err(|error| io::Error::new(error.kind(), format!("cannot read {RANDOM}: {error}")))?;
  Ok(bytes)
}

/// Bytes as hex, two lowercase digits for each byte.
fn hex(bytes: &[u8]) -> String {
  let mut text = String::with_capacity(bytes.len() * 2);
  for byte in bytes {
    text.push_str(&format!("{byte:02x}"));
  }
  text
}

/// Whether two byte strings are the same, in a time that depends on their
/// lengths alone: each byte of both is read, wherever they differ.
fn same(ours: &[u8], given: &[u8]) -> bool {
  if ours.len() != given.len() {
    return false;
  }
  let differ = ours
    .iter()
    .zip(given)
    .fold(0, |differ, (one, two)| differ | (one ^ two));
  hint::black_box(differ) == 0
}

/// A listener on loopback alone, at a port that the system picks.
pub fn bind() -> io::Result<TcpListener> {
  TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
}

/// The page's URL at `address`, with the token in its fragment alone.
pub fn url(address: SocketAddr, token: &Token) -> String {
  format!("http://{address}{PAGE_PATH}#{TOKEN_KEY}={}", token.0)
}

/// One line of the stream, with no end of line: the JSON document of the
/// sample under [`SWARM_KEY`], byte for byte as `--live --json` prints it,
/// and the text view's table of the same sample under [`TABLE_KEY`]. So the
/// page draws the terminal's table, and renders nothing of its own.
pub fn frame(swarm: &Swarm, shape: Shape) -> serde_json::Result<String> {
  let sample = document(swarm)?;
  let table = serde_json::to_string(&swarm::table(swarm, shape))?;
  Ok(format!("{{\"{SWARM_KEY}\":{sample},\"{TABLE_KEY}\":{table}}}"))
}

/// What a request gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
  /// The page.
  Page,
  /// The stream.
  Stream,
  /// A refusal.
  Refused(Refusal),
}

/// Why a request is refused. Each refusal has its HTTP status
/// ([`Refusal::status`]), and its words are the body of its answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
  /// A head that is not a request of HTTP/1.1 with one Host field, at most
  /// one Authorization field, and no body: 400.
  #[error("{NAME} takes a {METHOD} of {VERSION} with one Host field and no body")]
  Malformed,
  /// The stream with no token, or with a wrong one: 401.
  #[error("the stream needs the token in the URL that {NAME} printed")]
  NoToken,
  /// A path that the listener does not serve: 404.
  #[error("{NAME} serves {PAGE_PATH} and {STREAM_PATH} alone")]
  NotFound,
  /// A method that is not GET: 405.
  #[error("{NAME} takes {METHOD} alone")]
  NotGet,
  /// A head that did not come in time: 408.
  #[error("the head of the request did not come in time")]
  Slow,
  /// A Host field that does not name this listener: 421.
  #[error("{NAME} answers a request for its own address alone")]
  WrongHost,
  /// A head of more bytes than its bound: 431.
  #[error("the head of the request is over {HEAD_MOST} bytes")]
  TooLarge,
  /// A connection over the bound of connections: 503.
  #[error("{NAME} serves {CONNECTIONS_MOST} connections at one time, at most")]
  Busy,
}

impl Refusal {
  /// The HTTP status of the refusal: its code and its reason.
  pub fn status(self) -> (u16, &'static str) {
    match self {
      Self::Malformed => (400, "Bad Request"),
      Self::NoToken => (401, "Unauthorized"),
      Self::NotFound => (404, "Not Found"),
      Self::NotGet => (405, "Method Not Allowed"),
      Self::Slow => (408, "Request Timeout"),
      Self::WrongHost => (421, "Misdirected Request"),
      Self::TooLarge => (431, "Request Header Fields Too Large"),
      Self::Busy => (503, "Service Unavailable"),
    }
  }

  /// The field that the refusal adds, if it adds one: the scheme that the
  /// stream takes, or the method that the listener takes.
  fn field(self) -> Option<(&'static str, &'static str)> {
    match self {
      Self::NoToken => Some(("WWW-Authenticate", SCHEME)),
      Self::NotGet => Some(("Allow", METHOD)),
      _ => None,
    }
  }
}

/// The parts of a request's head that the routes read.
struct Request<'a> {
  /// The method.
  method: &'a str,
  /// The path.
  path: &'a str,
  /// The Host field.
  host: &'a str,
  /// The Authorization field, if it came.
  authorization: Option<&'a str>,
}

/// Reads a request's head: its request line, then one field on each line,
/// then a blank line. Each line ends with CR LF.
fn request(head: &str) -> Result<Request<'_>, Refusal> {
  let fields = head.strip_suffix(HEAD_END).ok_or(Refusal::Malformed)?;
  let mut lines = fields.split(LINE_END);
  let first: Vec<&str> = lines.next().unwrap_or_default().split(' ').collect();
  let &[method, path, version] = first.as_slice() else {
    return Err(Refusal::Malformed);
  };
  if version != VERSION {
    return Err(Refusal::Malformed);
  }
  let (mut host, mut authorization) = (None, None);
  for line in lines {
    let (name, value) = line.split_once(':').ok_or(Refusal::Malformed)?;
    if name.is_empty() || name.contains(|c: char| c.is_ascii_whitespace()) {
      return Err(Refusal::Malformed);
    }
    let value = value.trim_ascii();
    let named = |field: &str| name.eq_ignore_ascii_case(field);
    if named("host") {
      once(&mut host, value)?;
    } else if named("authorization") {
      once(&mut authorization, value)?;
    } else if named("transfer-encoding") || (named("content-length") && value != "0") {
      return Err(Refusal::Malformed);
    }
  }
  let host = host.ok_or(Refusal::Malformed)?;
  Ok(Request {
    method,
    path,
    host,
    authorization,
  })
}

/// Puts a field's value in its slot, and refuses a field that came before.
fn once<'a>(slot: &mut Option<&'a str>, value: &'a str) -> Result<(), Refusal> {
  match slot.replace(value) {
    None => Ok(()),
    Some(_) => Err(Refusal::Malformed),
  }
}

/// The token of an Authorization field of the stream's scheme.
fn bearer(field: &str) -> Option<&str> {
  let (scheme, token) = field.split_once(' ')?;
  scheme.eq_ignore_ascii_case(SCHEME).then_some(token)
}

/// Whether a Host field names this listener: loopback's address or its
/// name, with the listener's port.
fn ours(host: &str, port: u16) -> bool {
  let Some((name, given)) = host.rsplit_once(':') else {
    return false;
  };
  let named = name == Ipv4Addr::LOCALHOST.to_string() || name.eq_ignore_ascii_case(LOCALHOST);
  named && given == port.to_string()
}

/// What a request gets from a listener at `port` with `token`, from its head
/// alone. It reads nothing and writes nothing.
pub fn route(head: &str, port: u16, token: &Token) -> Answer {
  let request = match request(head) {
    Ok(request) => request,
    Err(refusal) => return Answer::Refused(refusal),
  };
  if !ours(request.host, port) {
    return Answer::Refused(Refusal::WrongHost);
  }
  if request.method != METHOD {
    return Answer::Refused(Refusal::NotGet);
  }
  match request.path {
    PAGE_PATH => Answer::Page,
    STREAM_PATH => match request.authorization.and_then(bearer) {
      Some(given) if token.admits(given) => Answer::Stream,
      _ => Answer::Refused(Refusal::NoToken),
    },
    _ => Answer::Refused(Refusal::NotFound),
  }
}

/// What the read of a request's head gave.
#[derive(Debug, PartialEq, Eq)]
enum Head {
  /// The head, to the end of its blank line.
  Read(String),
  /// A head that is refused before it is read whole.
  Refused(Refusal),
  /// The client went away, or the stop began, before the head came.
  Gone,
}

/// Reads a request's head from `conn`: its bytes to the end of its blank
/// line, at most `HEAD_MOST` of them, before `until`. A read waits at most
/// the connection's read timeout, and then the time and the stop are looked
/// at again, so a client that sends nothing cannot hold the read.
fn head(conn: &mut dyn Read, until: Instant, stop: &AtomicBool) -> io::Result<Head> {
  let mut bytes = Vec::new();
  let mut chunk = [0; 1024];
  loop {
    let room = chunk.len().min(HEAD_MOST - bytes.len());
    match conn.read(&mut chunk[..room]) {
      Ok(0) => return Ok(Head::Gone),
      Ok(read) => {
        let from = bytes.len().saturating_sub(HEAD_END.len() - 1);
        bytes.extend_from_slice(&chunk[..read]);
        if let Some(end) = ended(&bytes[from..]) {
          bytes.truncate(from + end);
          let text = String::from_utf8(bytes);
          return Ok(text.map_or(Head::Refused(Refusal::Malformed), Head::Read));
        }
        if bytes.len() >= HEAD_MOST {
          return Ok(Head::Refused(Refusal::TooLarge));
        }
      }
      Err(error) if again(&error) => {}
      Err(error) if LEFT.contains(&error.kind()) => return Ok(Head::Gone),
      Err(error) => return Err(error),
    }
    if stop.load(Ordering::SeqCst) {
      return Ok(Head::Gone);
    }
    if Instant::now() >= until {
      return Ok(Head::Refused(Refusal::Slow));
    }
  }
}

/// The length of the head in `bytes`, to the end of its blank line, if the
/// blank line is there.
fn ended(bytes: &[u8]) -> Option<usize> {
  let end = HEAD_END.as_bytes();
  let at = bytes.windows(end.len()).position(|four| four == end)?;
  Some(at + end.len())
}

/// Whether a read can go on after its error: it waited for its whole
/// timeout, or a signal cut it short.
fn again(error: &io::Error) -> bool {
  TIMED_OUT.contains(&error.kind()) || error.kind() == ErrorKind::Interrupted
}

/// An answer's head: its status line, its fields and the fields of each
/// answer, then the blank line.
fn response(status: (u16, &str), fields: &[(&str, &str)]) -> String {
  let (code, reason) = status;
  let mut head = format!("{VERSION} {code} {reason}{LINE_END}");
  for (name, value) in fields.iter().chain(&EACH) {
    head.push_str(&format!("{name}: {value}{LINE_END}"));
  }
  head + LINE_END
}

/// The answer of the page: its head and the page.
fn page_answer(page: &str, policy: &str) -> String {
  let length = page.len().to_string();
  let fields = [
    ("Content-Type", "text/html; charset=utf-8"),
    ("Content-Length", length.as_str()),
    ("Content-Security-Policy", policy),
    ("Referrer-Policy", "no-referrer"),
  ];
  response(OK, &fields) + page
}

/// The head of the stream's answer. Its body is the frames, until the
/// connection closes.
fn stream_answer() -> String {
  response(OK, &[("Content-Type", "application/x-ndjson")])
}

/// The answer of a refusal: its status, its field if it has one, and its
/// words as the body.
fn refusal_answer(refusal: Refusal) -> String {
  let words = format!("{refusal}\n");
  let length = words.len().to_string();
  let mut fields = vec![
    ("Content-Type", "text/plain; charset=utf-8"),
    ("Content-Length", length.as_str()),
  ];
  fields.extend(refusal.field());
  response(refusal.status(), &fields) + &words
}

/// The page, with `nonce` on its script and its styles, the design
/// system's tokens and components in its first style, and the names that
/// it shares with this module.
fn page(nonce: &str) -> String {
  let style = format!("{TOKENS}\n{}", COMPONENTS.replacen(TOKENS_IMPORT, "", 1));
  let marks = [
    ("{{name}}", NAME),
    ("{{nonce}}", nonce),
    ("{{stream}}", STREAM_PATH),
    ("{{key}}", TOKEN_KEY),
    ("{{swarm}}", SWARM_KEY),
    ("{{table}}", TABLE_KEY),
    ("{{style}}", style.as_str()),
  ];
  let mut text = PAGE.to_owned();
  for (mark, value) in marks {
    text = text.replace(mark, value);
  }
  text
}

/// The page's content security policy: the page's own script and styles by
/// `nonce`, the fonts that tokens.css loads, and fetches to this listener
/// alone. Nothing else loads, and no site can put the page in a frame.
fn policy(nonce: &str) -> String {
  format!(
    "default-src 'none'; script-src 'nonce-{nonce}'; style-src 'nonce-{nonce}' {FONT_STYLES}; font-src {FONT_FILES}; img-src data:; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
  )
}

/// What each connection of one listener shares.
struct Site<'a> {
  /// The listener's port, which a Host field must name.
  port: u16,
  /// The token of the stream.
  token: &'a Token,
  /// The page, with its nonce.
  page: String,
  /// The page's content security policy, with the same nonce.
  policy: String,
  /// The stop of the run.
  stop: &'a AtomicBool,
  /// Writes the frames of one stream.
  frames: &'a (dyn Fn(&mut dyn Write) -> io::Result<()> + Sync),
}

/// Answers one connection: reads its head, then writes the page, the
/// stream, or a refusal.
fn answer(conn: &mut TcpStream, site: &Site<'_>) -> io::Result<()> {
  // An accepted connection can take the listener's non-blocking mode.
  conn.set_nonblocking(false)?;
  conn.set_read_timeout(Some(live::POLL_STEP))?;
  conn.set_write_timeout(Some(WRITE_WAIT))?;
  let until = Instant::now() + HEAD_WAIT;
  let answered = match head(conn, until, site.stop)? {
    Head::Read(text) => route(&text, site.port, site.token),
    Head::Refused(refusal) => Answer::Refused(refusal),
    Head::Gone => return Ok(()),
  };
  match answered {
    Answer::Page => conn.write_all(page_answer(&site.page, &site.policy).as_bytes()),
    Answer::Stream => {
      conn.write_all(stream_answer().as_bytes())?;
      (site.frames)(conn)
    }
    Answer::Refused(refusal) => conn.write_all(refusal_answer(refusal).as_bytes()),
  }
}

/// Refuses a connection over the bound of connections, and reads nothing
/// from it.
fn refuse_busy(conn: &mut TcpStream) -> io::Result<()> {
  conn.set_nonblocking(false)?;
  conn.set_write_timeout(Some(live::POLL_STEP))?;
  conn.write_all(refusal_answer(Refusal::Busy).as_bytes())
}

/// Writes a connection's failure on stderr, as one line. A client that went
/// away, or that read nothing for a write's whole timeout, is no failure of
/// cybri-top: its page says that the stream ended.
fn reported(answered: io::Result<()>) {
  let Err(error) = answered else {
    return;
  };
  if !LEFT.contains(&error.kind()) && !TIMED_OUT.contains(&error.kind()) {
    eprintln!("{NAME}: a connection of the web view failed: {error}");
  }
}

/// Serves the page and the stream on `listener`, each connection on a
/// thread of its own, until `stop`, and returns when each connection has
/// ended. `frames` writes the frames of one stream, until the stop or until
/// its reader goes. A connection that fails gives one line on stderr, and
/// the listener goes on. An error of the listener ends it, with the error.
pub fn serve(
  listener: &TcpListener,
  token: &Token,
  stop: &AtomicBool,
  frames: &(dyn Fn(&mut dyn Write) -> io::Result<()> + Sync),
) -> io::Result<()> {
  let nonce = hex(&random(NONCE_BYTES)?);
  let site = Site {
    port: listener.local_addr()?.port(),
    token,
    page: page(&nonce),
    policy: policy(&nonce),
    stop,
    frames,
  };
  listener.set_nonblocking(true)?;
  let open = AtomicUsize::new(0);
  thread::scope(|scope| {
    while !stop.load(Ordering::SeqCst) {
      let mut conn = match listener.accept() {
        Ok((conn, _)) => conn,
        Err(error) if error.kind() == ErrorKind::WouldBlock => {
          thread::sleep(live::POLL_STEP);
          continue;
        }
        Err(error) if NOT_ACCEPTED.contains(&error.kind()) => continue,
        Err(error) => return Err(error),
      };
      if open.fetch_add(1, Ordering::SeqCst) >= CONNECTIONS_MOST {
        open.fetch_sub(1, Ordering::SeqCst);
        reported(refuse_busy(&mut conn));
        continue;
      }
      let (site, open) = (&site, &open);
      let spawned = thread::Builder::new()
        .name(THREAD.to_owned())
        .spawn_scoped(scope, move || {
          let answered = answer(&mut conn, site);
          open.fetch_sub(1, Ordering::SeqCst);
          reported(answered);
        });
      if let Err(error) = spawned {
        open.fetch_sub(1, Ordering::SeqCst);
        eprintln!("{NAME}: cannot start a thread for a connection of the web view: {error}");
      }
    }
    Ok(())
  })
}

/// Runs the web view until `stop`: makes a token, binds a listener on
/// loopback, gives `announce` the page's URL, and serves ([`serve`]). Each
/// stream is the loop of `--live --json` ([`live::lines`]), with the frame
/// of each sample in the place of its document.
pub fn run(
  options: &Options,
  hosts: &[(String, Endpoint)],
  connect: &(dyn Fn(&Endpoint) -> Result<Client, ClientError> + Sync),
  stop: &AtomicBool,
  announce: &dyn Fn(&str),
) -> io::Result<()> {
  let token = Token::new()?;
  let listener = bind()?;
  announce(&url(listener.local_addr()?, &token));
  let frames = |out: &mut dyn Write| {
    let wait = |interval: Duration| live::waited(stop, interval);
    let line = |swarm: &Swarm| frame(swarm, options.shape);
    live::lines(options, hosts, connect, out, &wait, &line)
  };
  serve(&listener, &token, stop, &frames)
}

#[cfg(test)]
mod tests;
