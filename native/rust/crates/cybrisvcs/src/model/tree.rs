//! The tree methods: which revisions of a project a host holds, and a git
//! bundle that a client sends to a host in chunks, on the same connection.
//!
//! A client calls `tree.have` to learn which revisions the host's mirror
//! holds. It then sends a bundle of the commits that the host does not hold
//! with `tree.put`, one chunk at a time, from the bundle's start. Each chunk
//! names the bundle by the SHA-256 of all its bytes, and gives the bundle's
//! size. The host answers each chunk with what it holds of the bundle, and
//! says when it holds the whole bundle and the bundle's revisions are in its
//! mirror.
//!
//! cc owns what each type means, and ic owns its shape on the wire. Each
//! shape refuses a field that it does not know.

use serde::{Deserialize, Deserializer, Serialize};

use crate::model::calls::non_empty;
use crate::model::ids::{RepoName, Rev, Sha256};
use crate::wire::Untrusted;

/// The most bytes in one chunk of a bundle. A `tree.put` line with a chunk
/// of this length, in base64, fits within the line limit.
pub const MAX_CHUNK_BYTES: usize = 512 * 1024;

/// The params of `tree.have`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TreeHave {
  /// The project.
  pub repo: RepoName,
  /// The revisions to ask about: at least one. A call that names none is
  /// refused at its shape.
  #[serde(deserialize_with = "at_least_one")]
  pub revs: Vec<Rev>,
}

/// Reads the revisions of a `tree.have`, and refuses a list with none.
fn at_least_one<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<Rev>, D::Error> {
  non_empty(deserializer, "a tree.have names at least one revision")
}

/// The result of `tree.have`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Held {
  /// Each revision of the call that the mirror holds, in the call's order,
  /// as often as the call names it. The mirror holds a revision when it has
  /// its commit, and so the whole history of that commit.
  pub held: Vec<Rev>,
}

/// The params of `tree.put`: one chunk of a git bundle. The read of a chunk
/// refuses one that breaks a rule of [`TreePut::check`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Chunk")]
pub struct TreePut {
  /// The project.
  pub repo: RepoName,
  /// The bundle's name: the SHA-256 of all its bytes.
  pub bundle: Sha256,
  /// The size of the whole bundle, in bytes. The first chunk of a transfer
  /// fixes it.
  pub size: u64,
  /// Where the chunk starts in the bundle, in bytes from its start.
  pub offset: u64,
  /// The chunk's bytes. On the wire they are one string in base64.
  #[serde(serialize_with = "crate::wire::base64::serialize")]
  pub data: Vec<u8>,
}

impl TreePut {
  /// Checks the chunk by itself: it has at least 1 byte and at most
  /// [`MAX_CHUNK_BYTES`], and it ends within the bundle's size. The host
  /// checks the rest: the order of the chunks, and the size that the first
  /// chunk fixed.
  pub fn check(&self) -> Result<(), ChunkError> {
    let len = self.data.len();
    if len == 0 {
      return Err(ChunkError::Empty);
    }
    if len > MAX_CHUNK_BYTES {
      return Err(ChunkError::TooLong { len });
    }
    let end = u64::try_from(len)
      .ok()
      .and_then(|len| self.offset.checked_add(len));
    match end {
      Some(end) if end <= self.size => Ok(()),
      _ => Err(ChunkError::PastTheEnd {
        offset: self.offset,
        len,
        size: self.size,
      }),
    }
  }
}

/// A chunk as it comes on the wire, before its rules are checked.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Chunk {
  repo: RepoName,
  bundle: Sha256,
  size: u64,
  offset: u64,
  #[serde(deserialize_with = "crate::wire::base64::deserialize")]
  data: Vec<u8>,
}

impl TryFrom<Chunk> for TreePut {
  type Error = ChunkError;

  fn try_from(chunk: Chunk) -> Result<TreePut, ChunkError> {
    let put = TreePut {
      repo: chunk.repo,
      bundle: chunk.bundle,
      size: chunk.size,
      offset: chunk.offset,
      data: chunk.data,
    };
    put.check()?;
    Ok(put)
  }
}

/// Why a chunk is not one that `tree.put` takes. A chunk that breaks one of
/// these rules is refused at its shape, with `invalid_params`, so the host
/// does not see it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ChunkError {
  /// The chunk has no bytes.
  #[error("the chunk has no bytes")]
  Empty,
  /// The chunk has more bytes than a chunk can have.
  #[error("the chunk has {len} bytes, and a chunk has at most {MAX_CHUNK_BYTES}")]
  TooLong {
    /// The chunk's length, in bytes.
    len: usize,
  },
  /// The chunk ends past the bundle's size.
  #[error("the chunk of {len} bytes at {offset} ends past the bundle's size of {size} bytes")]
  PastTheEnd {
    /// Where the chunk starts.
    offset: u64,
    /// The chunk's length, in bytes.
    len: usize,
    /// The bundle's size, in bytes.
    size: u64,
  },
}

/// The result of `tree.put`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
  /// The bytes of the bundle that the host holds, from its start. The next
  /// chunk starts here.
  pub received: u64,
  /// The host holds the whole bundle, and the bundle's revisions are in its
  /// mirror.
  pub whole: bool,
}

/// Why the host does not take a bundle. The host checks the size of each
/// chunk against the size that the transfer's first chunk fixed. When it
/// holds the whole bundle, it checks the other three rules, in their order
/// here. After it refuses a bundle, the host keeps none of its bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "snake_case")]
pub enum BundleError {
  /// A chunk's size is not the size that the transfer's first chunk fixed.
  #[error("the chunk gives a size of {size} bytes, and the first chunk fixed {first}")]
  SizeChanged {
    /// The size that the first chunk fixed, in bytes.
    first: u64,
    /// The size that this chunk gives, in bytes.
    size: u64,
  },
  /// The SHA-256 of the bundle's bytes is not the bundle's name.
  #[error("the SHA-256 of the bundle's bytes is not the bundle's name")]
  NotItsDigest,
  /// git does not take the bytes as a bundle.
  #[error("git does not take the bytes as a bundle")]
  NotABundle {
    /// What git said. It is text from a tool, so it is untrusted.
    what: Untrusted,
  },
  /// The bundle needs commits that the mirror does not hold, so the base of
  /// the bundle is not there.
  #[error("the bundle needs {} commit(s) that the mirror does not hold", .revs.len())]
  MissingBase {
    /// The commits that the bundle needs and the mirror does not hold.
    revs: Vec<Rev>,
  },
}

/// One why of each kind, in the order of [`BundleError`], for tests.
#[cfg(test)]
pub(crate) fn one_of_each_why() -> Vec<BundleError> {
  vec![
    BundleError::SizeChanged { first: 1, size: 2 },
    BundleError::NotItsDigest,
    BundleError::NotABundle {
      what: Untrusted::from_text("not a bundle"),
    },
    BundleError::MissingBase {
      revs: vec![Rev::parse(&"c".repeat(40)).unwrap()],
    },
  ]
}

#[cfg(test)]
mod tests {
  use serde_json::{Value, json};

  use super::*;
  use crate::wire::envelope::{Id, Message, Request};
  use crate::wire::line::encode_line;
  use crate::wire::method::Method;

  fn repo() -> RepoName {
    RepoName::parse("devbin").unwrap()
  }

  fn rev(digit: char) -> Rev {
    Rev::parse(&digit.to_string().repeat(40)).unwrap()
  }

  /// A chunk on the wire, as a client sends it.
  fn chunk(size: u64, offset: u64, data: &[u8]) -> Value {
    serde_json::to_value(TreePut {
      repo: repo(),
      bundle: Sha256::of(b"bundle"),
      size,
      offset,
      data: data.to_vec(),
    })
    .unwrap()
  }

  /// What the read of a chunk on the wire gives.
  fn read(wire: Value) -> Result<TreePut, serde_json::Error> {
    serde_json::from_value(wire)
  }

  #[test]
  fn a_chunk_goes_on_the_wire_with_its_bytes_in_base64_and_reads_back() {
    let wire = chunk(8, 4, b"\xfb\xff\x00\x01");
    assert_eq!(wire["data"], json!("+/8AAQ=="));
    assert_eq!(wire["bundle"], json!(Sha256::of(b"bundle").to_string()));
    let put = read(wire).unwrap();
    assert_eq!(put.data, b"\xfb\xff\x00\x01");
    assert_eq!((put.size, put.offset), (8, 4));
  }

  #[test]
  fn a_chunk_of_the_most_bytes_that_ends_the_bundle_is_taken() {
    let data = vec![0xff; MAX_CHUNK_BYTES];
    let size = u64::try_from(MAX_CHUNK_BYTES).unwrap() * 3;
    let offset = size - u64::try_from(data.len()).unwrap();
    assert!(read(chunk(size, offset, &data)).is_ok());
  }

  #[test]
  fn a_chunk_that_breaks_a_rule_is_refused_at_its_read() {
    let most = u64::try_from(MAX_CHUNK_BYTES).unwrap();
    let cases = [
      (chunk(1, 0, b""), ChunkError::Empty),
      (
        chunk(most * 2, 0, &vec![0; MAX_CHUNK_BYTES + 1]),
        ChunkError::TooLong {
          len: MAX_CHUNK_BYTES + 1,
        },
      ),
      (
        chunk(4, 2, b"abc"),
        ChunkError::PastTheEnd {
          offset: 2,
          len: 3,
          size: 4,
        },
      ),
      (
        chunk(u64::MAX, u64::MAX, b"a"),
        ChunkError::PastTheEnd {
          offset: u64::MAX,
          len: 1,
          size: u64::MAX,
        },
      ),
    ];
    for (wire, want) in cases {
      let error = read(wire).unwrap_err().to_string();
      assert!(error.contains(&want.to_string()), "{error}");
    }
  }

  #[test]
  fn a_chunk_with_a_field_that_its_shape_does_not_know_is_refused() {
    let mut wire = chunk(1, 0, b"a");
    wire["identity"] = json!("someone");
    assert!(read(wire).is_err());
  }

  #[test]
  fn a_chunk_of_the_most_bytes_goes_on_one_line_with_the_longest_fields() {
    let put = TreePut {
      repo: RepoName::parse(&"r".repeat(RepoName::MAX)).unwrap(),
      bundle: Sha256::of(b"bundle"),
      size: u64::MAX,
      offset: u64::MAX - u64::try_from(MAX_CHUNK_BYTES).unwrap(),
      data: vec![0xff; MAX_CHUNK_BYTES],
    };
    let request = Request::new(Id::Num(u64::MAX), Method::TreePut, &put).unwrap();
    assert!(encode_line(&Message::Request(request)).is_ok());
  }

  #[test]
  fn a_tree_have_names_at_least_one_revision() {
    let none = json!({ "repo": "devbin", "revs": [] });
    assert!(serde_json::from_value::<TreeHave>(none).is_err());
    let two = json!({ "repo": "devbin", "revs": [rev('a'), rev('b')] });
    let have: TreeHave = serde_json::from_value(two).unwrap();
    assert_eq!(have.revs, [rev('a'), rev('b')]);
  }

  #[test]
  fn each_why_of_a_refused_bundle_goes_on_the_wire_under_its_name() {
    let whys = one_of_each_why();
    let names = [
      "size_changed",
      "not_its_digest",
      "not_a_bundle",
      "missing_base",
    ];
    assert_eq!(whys.len(), names.len(), "a why has no name to check");
    for (why, name) in whys.into_iter().zip(names) {
      let wire = serde_json::to_value(&why).unwrap();
      let named = match &wire {
        Value::String(text) => text == name,
        Value::Object(fields) => fields.contains_key(name),
        _ => false,
      };
      assert!(named, "{wire} is not named {name}");
      assert_eq!(serde_json::from_value::<BundleError>(wire).unwrap(), why);
    }
  }
}
