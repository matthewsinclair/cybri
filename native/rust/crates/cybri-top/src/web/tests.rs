//! The tests of `cybri-top --url`, the web view of the swarm, STaeb93a7.
//! They are its acceptance tests AT-0.20 to AT-0.28, of ic's range: AT-0.20
//! to AT-0.27 for AC-0.5, and AT-0.28 for AC-0.7. The listener's tests run
//! on loopback, and the run's test against the fake of the facade, served
//! in process, as cybri's tests do.

use std::io::{BufRead, BufReader, Cursor};
use std::sync::mpsc;

use cybrisvcs::fatline::swarm::{Reading, SCHEMA};
use cybrisvcs::fatline::testing::{Fake, REPLY_WAIT, serving};
use cybrisvcs::job::run::wall_clock;
use cybrisvcs::wire::Shown;
use serde_json::Value;

use super::*;
use crate::tests::{args, named};
use crate::{
  CPU, INTERVAL, INTERVAL_MAX_S, JSON, LIVE, LOCAL, URL, UsageError, WIDE, parse, peer, take,
};

/// The port of a listener that a test of the routes names, and that no
/// test connects to.
const PORT: u16 = 4242;

/// The name of a field that only fills a head to a length.
const FILLER: &str = "X-Filler: ";

/// A token that the tests know.
fn known() -> Token {
  Token("ab".repeat(TOKEN_BYTES))
}

/// The Host field of the listener at `port`.
fn host(port: u16) -> String {
  format!("Host: {}", SocketAddr::from((Ipv4Addr::LOCALHOST, port)))
}

/// A head of the request line `line`, then each of `fields`, each on a line
/// of its own, then the blank line.
fn head_of(line: &str, fields: &[&str]) -> String {
  let mut head = format!("{line}{LINE_END}");
  for field in fields {
    head.push_str(&format!("{field}{LINE_END}"));
  }
  head + LINE_END
}

/// The head of a GET of `path` from the listener at `port`, with its Host
/// field and then each of `fields`.
fn get(path: &str, port: u16, fields: &[&str]) -> String {
  let host = host(port);
  let mut all = vec![host.as_str()];
  all.extend_from_slice(fields);
  head_of(&format!("{METHOD} {path} {VERSION}"), &all)
}

/// A connection to the listener at `address`, whose reads wait at most
/// [`REPLY_WAIT`].
fn connected(address: SocketAddr) -> TcpStream {
  let conn = TcpStream::connect(address).unwrap();
  conn.set_read_timeout(Some(REPLY_WAIT)).unwrap();
  conn
}

/// Sends `head` to the listener at `address`, and reads its answer to the
/// end, which the listener marks when it closes the connection.
fn answered(address: SocketAddr, head: &str) -> String {
  let mut conn = connected(address);
  conn.write_all(head.as_bytes()).unwrap();
  let mut text = String::new();
  conn.read_to_string(&mut text).unwrap();
  text
}

/// Sends `head` to the listener at `address`, and reads the answer's head and
/// the first line of its body: a frame of the stream, or a refusal's words.
fn first_line(address: SocketAddr, head: &str) -> (String, String) {
  let mut conn = connected(address);
  conn.write_all(head.as_bytes()).unwrap();
  let mut reader = BufReader::new(conn);
  let mut answer = String::new();
  while !answer.ends_with(HEAD_END) {
    let read = reader.read_line(&mut answer).unwrap();
    assert_ne!(read, 0, "the answer ended in its head: {answer}");
  }
  let mut line = String::new();
  reader.read_line(&mut line).unwrap();
  (answer, line)
}

/// The value of the field `name` in an answer's head.
fn field<'a>(answer: &'a str, name: &str) -> Option<&'a str> {
  let head = answer.split(HEAD_END).next()?;
  let prefix = format!("{name}: ");
  head
    .split(LINE_END)
    .find_map(|line| line.strip_prefix(prefix.as_str()))
}

/// The code of an answer's status line.
fn code(answer: &str) -> Option<u16> {
  let rest = answer.strip_prefix(VERSION)?.strip_prefix(' ')?;
  rest.split(' ').next()?.parse().ok()
}

/// A swarm of no host: its table has the columns of a shape, and no row.
fn empty() -> Swarm {
  Swarm {
    schema: SCHEMA,
    at: wall_clock(),
    interval_s: None,
    hosts: Vec::new(),
  }
}

/// Gives the job of the fake's host a cymgr of its own, so `--wide` shows a
/// row that the default table has not. The fake's job has none, and no task.
fn give_own(swarm: &mut Swarm) {
  if let Some(Reading::Read(jobs)) = &mut swarm.hosts[0].jobs {
    let mut rows = jobs.jobs.items().to_vec();
    rows[0].own = Some(jobs.cybrid.clone());
    jobs.jobs = Shown::all(rows);
  }
}

/// A client that sends nothing: each read waits for its whole timeout.
struct Silent;

impl Read for Silent {
  fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
    Err(io::Error::from(ErrorKind::WouldBlock))
  }
}

/// Sets the stop when it goes out of scope, so a test that fails still
/// ends the listener that it started.
struct Stops<'a>(&'a AtomicBool);

impl Drop for Stops<'_> {
  fn drop(&mut self) {
    self.0.store(true, Ordering::SeqCst);
  }
}

/// The acceptance test AT-0.20 of STaeb93a7, for AC-0.5: `--url` listens on
/// loopback alone, at a port that the system picks, and its URL gives the
/// token in its fragment alone, which a browser never sends. Each start
/// makes a new token.
#[test]
fn the_listener_is_on_loopback_alone_and_its_url_gives_a_new_token_in_its_fragment() {
  let listener = bind().unwrap();
  let address = listener.local_addr().unwrap();
  assert_eq!(address.ip(), Ipv4Addr::LOCALHOST);
  assert_ne!(address.port(), 0);
  let (one, two) = (Token::new().unwrap(), Token::new().unwrap());
  assert_ne!(one.0, two.0);
  assert_eq!(one.0.len(), TOKEN_BYTES * 2);
  let hex = &one.0;
  assert!(hex.bytes().all(|byte| byte.is_ascii_hexdigit()), "{hex}");
  let url = url(address, &one);
  let (sent, fragment) = url.split_once('#').unwrap();
  assert_eq!(sent, format!("http://{address}{PAGE_PATH}"));
  assert_eq!(fragment, format!("{TOKEN_KEY}={}", one.0));
}

/// The acceptance test AT-0.21 of STaeb93a7, for AC-0.5: the stream is
/// refused, with 401 and the scheme that it takes, with no token, with a
/// token that differs in its first or its last byte, with a token one byte
/// short or one byte long, and with the token under another scheme. With
/// the token, it is served. The page holds no data, and needs no token.
#[test]
fn the_stream_is_refused_with_no_token_or_a_wrong_one_and_served_with_the_token() {
  let token = known();
  let stream = |fields: &[&str]| route(&get(STREAM_PATH, PORT, fields), PORT, &token);
  let right = format!("Authorization: {SCHEME} {}", token.0);
  assert_eq!(stream(&[&right]), Answer::Stream);
  let lower = format!("authorization: {} {}", SCHEME.to_lowercase(), token.0);
  assert_eq!(stream(&[&lower]), Answer::Stream);
  let (first, last) = (&token.0[..1], &token.0[token.0.len() - 1..]);
  let given = [
    format!("c{}", &token.0[1..]),
    format!("{}c", &token.0[..token.0.len() - 1]),
    token.0[1..].to_owned(),
    format!("{}{last}", token.0),
    format!("{first}{}", token.0),
  ];
  let refused = Answer::Refused(Refusal::NoToken);
  assert_eq!(stream(&[]), refused);
  for wrong in &given {
    assert_ne!(wrong, &token.0);
    let field = format!("Authorization: {SCHEME} {wrong}");
    assert_eq!(stream(&[&field]), refused, "{field}");
  }
  let schemes = [
    format!("Authorization: Basic {}", token.0),
    format!("Authorization: {SCHEME}"),
  ];
  for field in &schemes {
    assert_eq!(stream(&[field]), refused, "{field}");
  }
  let page = route(&get(PAGE_PATH, PORT, &[]), PORT, &token);
  assert_eq!(page, Answer::Page);
  let answer = refusal_answer(Refusal::NoToken);
  assert_eq!(code(&answer), Some(401), "{answer}");
  assert_eq!(field(&answer, "WWW-Authenticate"), Some(SCHEME), "{answer}");
}

/// The acceptance test AT-0.22 of STaeb93a7, for AC-0.5: a request whose
/// Host field names another host, or this host at another port, is refused
/// with 421, so a site whose name points at loopback gets nothing. A head
/// with no Host field, or with two, is refused with 400. Loopback's address
/// and its name, at the listener's port, are taken.
#[test]
fn a_host_that_is_not_the_listener_s_is_refused_and_so_is_a_head_with_no_host_or_two() {
  let token = known();
  let line = format!("{METHOD} {PAGE_PATH} {VERSION}");
  let answer = |fields: &[&str]| route(&head_of(&line, fields), PORT, &token);
  let taken = [
    host(PORT),
    format!("Host: {LOCALHOST}:{PORT}"),
    format!("Host: {}:{PORT}", LOCALHOST.to_uppercase()),
  ];
  for field in &taken {
    assert_eq!(answer(&[field]), Answer::Page, "{field}");
  }
  let elsewhere = [
    format!("Host: evil.example:{PORT}"),
    format!("Host: {LOCALHOST}.evil.example:{PORT}"),
    host(PORT + 1),
    format!("Host: {}", Ipv4Addr::LOCALHOST),
    format!("Host: [::1]:{PORT}"),
  ];
  for field in &elsewhere {
    let refused = Answer::Refused(Refusal::WrongHost);
    assert_eq!(answer(&[field]), refused, "{field}");
  }
  let malformed = Answer::Refused(Refusal::Malformed);
  assert_eq!(answer(&[]), malformed);
  let one = host(PORT);
  assert_eq!(answer(&[&one, &one]), malformed);
  assert_eq!(code(&refusal_answer(Refusal::WrongHost)), Some(421));
  assert_eq!(code(&refusal_answer(Refusal::Malformed)), Some(400));
}

/// The acceptance test AT-0.23 of STaeb93a7, for AC-0.5: a frame of the
/// stream holds the JSON document of its sample, byte for byte as
/// `--live --json` prints it, and the text view's table of the same
/// sample, and nothing else.
#[test]
fn a_frame_holds_the_live_json_document_of_its_sample_and_the_text_view_s_table() {
  let fake = Fake::default();
  let options = parse(&args(&[URL, WIDE])).unwrap();
  let mut sample = None;
  serving(&fake, 1, |connector| {
    let connect = |_: &Endpoint| Client::over(connector.stream(), &peer());
    sample = Some(take(&options, &named(&[LOCAL]), &connect));
  });
  let mut sample = sample.unwrap();
  give_own(&mut sample);
  let line = frame(&sample, options.shape).unwrap();
  assert!(!line.contains('\n'), "{line}");
  let json = document(&sample).unwrap();
  let start = format!("{{\"{SWARM_KEY}\":{json},");
  assert!(line.starts_with(&start), "{line}");
  let parsed: Value = serde_json::from_str(&line).unwrap();
  let keys: Vec<&String> = parsed.as_object().unwrap().keys().collect();
  assert_eq!(keys, [SWARM_KEY, TABLE_KEY]);
  assert_eq!(parsed[SWARM_KEY]["schema"], SCHEMA);
  assert_eq!(parsed[SWARM_KEY]["interval_s"], options.interval_s);
  let table = swarm::table(&sample, options.shape);
  assert_ne!(table, swarm::table(&sample, Shape::default()));
  assert_eq!(parsed[TABLE_KEY], serde_json::to_value(table).unwrap());
}

/// The acceptance test AT-0.24 of STaeb93a7, for AC-0.5: a run of `--url`
/// against the local cybrid gives its URL, and on loopback it serves the
/// page with the policy of its nonce and with no token in it, refuses the
/// stream with no token, and with the token serves frames of the sample's
/// JSON document and the text view's table. It ends at the stop, with no
/// error.
#[test]
fn a_run_serves_the_page_and_the_frames_on_loopback_and_ends_at_the_stop() {
  let fake = Fake::default();
  let options = parse(&args(&[URL, CPU])).unwrap();
  let stop = AtomicBool::new(false);
  let (sender, received) = mpsc::channel();
  serving(&fake, 1, |connector| {
    let connect = |_: &Endpoint| Client::over(connector.stream(), &peer());
    thread::scope(|scope| {
      let ran = scope.spawn(|| {
        let announce = |url: &str| sender.send(url.to_owned()).unwrap();
        run(&options, &named(&[LOCAL]), &connect, &stop, &announce)
      });
      let stops = Stops(&stop);
      let url = received.recv_timeout(REPLY_WAIT).unwrap();
      let (sent, fragment) = url.split_once('#').unwrap();
      let at = sent.strip_prefix("http://").unwrap();
      let address: SocketAddr = at.strip_suffix(PAGE_PATH).unwrap().parse().unwrap();
      assert!(address.ip().is_loopback(), "{url}");
      let token = fragment.strip_prefix(&format!("{TOKEN_KEY}=")).unwrap();
      let port = address.port();

      let page = answered(address, &get(PAGE_PATH, port, &[]));
      assert_eq!(code(&page), Some(200), "{page}");
      let html = Some("text/html; charset=utf-8");
      assert_eq!(field(&page, "Content-Type"), html, "{page}");
      assert!(!page.contains(token), "the page holds the token");
      let policy = field(&page, "Content-Security-Policy").unwrap();
      let nonce = policy.split("'nonce-").nth(1).unwrap();
      let nonce = nonce.split('\'').next().unwrap();
      let marked = page.matches(&format!(" nonce=\"{nonce}\"")).count();
      let parts = page.matches("<script").count() + page.matches("<style").count();
      assert!(parts > 0, "{page}");
      assert_eq!(marked, parts, "{page}");

      let (refused, _) = first_line(address, &get(STREAM_PATH, port, &[]));
      assert_eq!(code(&refused), Some(401), "{refused}");

      let bearer = format!("Authorization: {SCHEME} {token}");
      let (head, line) = first_line(address, &get(STREAM_PATH, port, &[&bearer]));
      assert_eq!(code(&head), Some(200), "{head}");
      let lines = Some("application/x-ndjson");
      assert_eq!(field(&head, "Content-Type"), lines, "{head}");
      let frame: Value = serde_json::from_str(&line).unwrap();
      assert_eq!(frame[SWARM_KEY]["schema"], SCHEMA);
      assert_eq!(frame[SWARM_KEY]["hosts"][0]["name"], LOCAL);
      let table = swarm::table(&empty(), options.shape);
      let columns = serde_json::to_value(table.columns).unwrap();
      assert_eq!(frame[TABLE_KEY]["columns"], columns);

      drop(stops);
      assert!(ran.join().unwrap().is_ok());
    });
  });
}

/// The acceptance test AT-0.25 of STaeb93a7, for AC-0.5: each request but
/// the two routes is refused, with its status and its words: a method that
/// is not GET with 405 and the method that the listener takes, a path that
/// it does not serve with 404, and a head of another version of HTTP, with
/// a body, or with a line that is not a field, with 400.
#[test]
fn each_other_request_is_refused_with_its_status() {
  let token = known();
  let at = host(PORT);
  let answer = |line: &str, fields: &[&str]| {
    let mut all = vec![at.as_str()];
    all.extend_from_slice(fields);
    route(&head_of(line, &all), PORT, &token)
  };
  let not_get = Answer::Refused(Refusal::NotGet);
  for method in ["POST", "HEAD", "OPTIONS", "PUT", "DELETE"] {
    let line = format!("{method} {PAGE_PATH} {VERSION}");
    assert_eq!(answer(&line, &[]), not_get, "{line}");
  }
  let not_found = Answer::Refused(Refusal::NotFound);
  for path in ["/favicon.ico", "/swarm/", "//", "/?token=ab"] {
    let line = format!("{METHOD} {path} {VERSION}");
    assert_eq!(answer(&line, &[]), not_found, "{line}");
  }
  let malformed = Answer::Refused(Refusal::Malformed);
  let lines = [
    format!("{METHOD} {PAGE_PATH} HTTP/1.0"),
    format!("{METHOD} {PAGE_PATH} HTTP/2"),
    format!("{METHOD} {PAGE_PATH}"),
    format!("{METHOD}  {PAGE_PATH} {VERSION}"),
    format!("{METHOD} {PAGE_PATH} {VERSION} more"),
  ];
  for line in &lines {
    assert_eq!(answer(line, &[]), malformed, "{line}");
  }
  let get_page = format!("{METHOD} {PAGE_PATH} {VERSION}");
  assert_eq!(answer(&get_page, &["Content-Length: 0"]), Answer::Page);
  let fields = [
    "Content-Length: 5",
    "Transfer-Encoding: chunked",
    "no colon",
    " Folded: x",
    "Two Words: x",
  ];
  for field in fields {
    assert_eq!(answer(&get_page, &[field]), malformed, "{field}");
  }
  let allowed = refusal_answer(Refusal::NotGet);
  assert_eq!(code(&allowed), Some(405), "{allowed}");
  assert_eq!(field(&allowed, "Allow"), Some(METHOD), "{allowed}");
  assert_eq!(code(&refusal_answer(Refusal::NotFound)), Some(404));
  for refusal in [Refusal::NotGet, Refusal::NotFound, Refusal::Malformed] {
    let words = refusal_answer(refusal);
    let (_, body) = words.split_once(HEAD_END).unwrap();
    assert_eq!(body, format!("{refusal}\n"), "{words}");
    let length = body.len().to_string();
    let given = field(&words, "Content-Length");
    assert_eq!(given, Some(length.as_str()), "{words}");
  }
}

/// The acceptance test AT-0.26 of STaeb93a7, for AC-0.5: a head is read to
/// the end of its blank line and no further, a head over its bound of
/// bytes is refused with 431, and a head that does not come in time, whole
/// or in part, is refused with 408. The read of a head ends at the stop. The
/// listener serves its bound of connections at one time, and refuses one
/// more with 503.
#[test]
fn a_head_has_a_bound_on_its_bytes_and_its_time_and_the_listener_one_on_its_connections() {
  let going = AtomicBool::new(false);
  let later = Instant::now() + HEAD_WAIT;
  let read = |bytes: String| head(&mut Cursor::new(bytes.into_bytes()), later, &going).unwrap();
  let whole = get(PAGE_PATH, PORT, &[]);
  assert_eq!(read(format!("{whole}more")), Head::Read(whole));
  let room = HEAD_MOST - get(PAGE_PATH, PORT, &[FILLER]).len();
  let filled = format!("{FILLER}{}", "a".repeat(room));
  let full = get(PAGE_PATH, PORT, &[&filled]);
  assert_eq!(full.len(), HEAD_MOST);
  assert_eq!(read(full.clone()), Head::Read(full));
  let more = format!("{FILLER}{}", "a".repeat(room + 1));
  let over = get(PAGE_PATH, PORT, &[&more]);
  assert_eq!(read(over), Head::Refused(Refusal::TooLarge));
  assert_eq!(read(String::new()), Head::Gone);
  let slow = Head::Refused(Refusal::Slow);
  assert_eq!(head(&mut Silent, Instant::now(), &going).unwrap(), slow);
  let mut part = Cursor::new(whole_line()).chain(Silent);
  assert_eq!(head(&mut part, Instant::now(), &going).unwrap(), slow);
  let stopped = AtomicBool::new(true);
  assert_eq!(head(&mut Silent, later, &stopped).unwrap(), Head::Gone);
  assert_eq!(code(&refusal_answer(Refusal::TooLarge)), Some(431));
  assert_eq!(code(&refusal_answer(Refusal::Slow)), Some(408));

  let listener = bind().unwrap();
  let address = listener.local_addr().unwrap();
  let token = known();
  let stop = AtomicBool::new(false);
  let frames = |_: &mut dyn Write| -> io::Result<()> { Ok(()) };
  thread::scope(|scope| {
    let served = scope.spawn(|| serve(&listener, &token, &stop, &frames));
    let stops = Stops(&stop);
    // Each held connection sends nothing, so each keeps its place while
    // the listener waits for its head. The listener closes a connection
    // after its place is free, so the page's answer ends with its place
    // free again.
    let mut held: Vec<TcpStream> = (1..CONNECTIONS_MOST).map(|_| connected(address)).collect();
    let page = answered(address, &get(PAGE_PATH, address.port(), &[]));
    assert_eq!(code(&page), Some(200), "{page}");
    held.push(connected(address));
    // One more is refused at once. It sends nothing, so the listener has
    // nothing of it to read when it closes it.
    let mut busy = String::new();
    connected(address).read_to_string(&mut busy).unwrap();
    assert_eq!(code(&busy), Some(503), "{busy}");
    drop(held);
    drop(stops);
    assert!(served.join().unwrap().is_ok());
  });
}

/// The request line of a head, with the end of its line and no more.
fn whole_line() -> Vec<u8> {
  format!("{METHOD} {PAGE_PATH} {VERSION}{LINE_END}").into_bytes()
}

/// The acceptance test AT-0.27 of STaeb93a7, for AC-0.5: the page takes its
/// style from the design system, tokens.css and components.css whole, with
/// no mark left in it. Its script and its styles carry the nonce, and its
/// policy lets in nothing else but its fetch to this listener and the fonts
/// that tokens.css loads.
#[test]
fn the_page_takes_the_design_system_and_its_policy_lets_in_its_own_parts_alone() {
  let nonce = hex(&[0xab; NONCE_BYTES]);
  let page = page(&nonce);
  assert!(!page.contains("{{"), "a mark is left in the page");
  assert!(page.contains(TOKENS));
  assert_eq!(COMPONENTS.matches(TOKENS_IMPORT).count(), 1);
  assert!(page.contains(&COMPONENTS.replacen(TOKENS_IMPORT, "", 1)));
  assert!(!page.contains(TOKENS_IMPORT));
  let marked = page.matches(&format!(" nonce=\"{nonce}\"")).count();
  let parts = page.matches("<script").count() + page.matches("<style").count();
  assert!(parts > 0, "{page}");
  assert_eq!(marked, parts);
  let policy = policy(&nonce);
  assert!(policy.starts_with("default-src 'none';"), "{policy}");
  for part in ["script-src", "style-src"] {
    let own = format!("{part} 'nonce-{nonce}'");
    assert!(policy.contains(&own), "{policy} lacks {own}");
  }
  assert!(policy.contains("connect-src 'self';"), "{policy}");
  assert!(!policy.contains("unsafe"), "{policy}");
  let imported: Vec<&str> = TOKENS
    .split("https://")
    .skip(1)
    .map(|rest| rest.split('/').next().unwrap())
    .collect();
  assert!(!imported.is_empty(), "tokens.css loads no font");
  for host in imported {
    let origin = format!("https://{host}");
    assert!(policy.contains(&origin), "{policy} lacks {origin}");
  }
}

/// The acceptance test AT-0.28 of STaeb93a7, for AC-0.7: `--url` takes
/// neither `--json` nor `--live`, which are outputs of their own, and
/// `--interval` comes with `--url` alone, which samples each interval. So
/// cybri-top takes no flag that it does not use.
#[test]
fn url_takes_neither_json_nor_live_and_takes_an_interval() {
  for words in [[URL, JSON], [URL, LIVE], [LIVE, URL]] {
    assert_eq!(parse(&args(&words)), Err(UsageError::UrlAlone), "{words:?}");
  }
  let most = INTERVAL_MAX_S.to_string();
  let taken = parse(&args(&[URL, INTERVAL, most.as_str(), CPU])).unwrap();
  assert!(taken.url && taken.shape.cpu);
  assert_eq!(taken.interval_s, INTERVAL_MAX_S);
  let alone = parse(&args(&[URL, INTERVAL, most.as_str()])).unwrap();
  assert_eq!(alone.interval_s, INTERVAL_MAX_S);
  let refused = parse(&args(&[INTERVAL, most.as_str()]));
  assert_eq!(refused, Err(UsageError::IntervalUnused));
  assert!(refused.unwrap_err().to_string().contains(URL));
}
