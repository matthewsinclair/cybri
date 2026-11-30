use ::base64::Engine;
use ::base64::engine::general_purpose::STANDARD;

use super::*;

/// A public key line of the type `kind`, whose blob holds the type and then a
/// field of zeros of each length in `fields`. It is made here, so the tree
/// holds no key's text.
pub(crate) fn key_line(kind: &str, fields: &[usize]) -> String {
  let mut blob = Vec::new();
  let zeros = fields.iter().map(|&length| vec![0; length]);
  for field in std::iter::once(kind.as_bytes().to_vec()).chain(zeros) {
    blob.extend(u32::try_from(field.len()).unwrap().to_be_bytes());
    blob.extend(field);
  }
  format!("{kind} {}", STANDARD.encode(blob))
}

// AT-81f8306a.109: the approver's key is the line of a public key file: a
// type that the host takes, the base64 of a public key of that type, and
// nothing more but a comment, which the host drops (.31). This release takes
// ssh-ed25519 alone, so each other type of OpenSSH's keys is refused, the
// touch keys too (hv's decisions 95 and 103, I5179890).
#[test]
fn the_approver_key_is_a_public_key_line_of_a_type_that_the_host_takes() {
  for kind in KEY_TYPES {
    let line = key_line(kind, &[32]);
    let key = ApproverKey::parse(&format!("{line} hv's laptop")).unwrap();
    assert_eq!(key, ApproverKey::parse(&line).unwrap());
    assert_eq!(key.0, line);
  }
  for kind in [
    "ssh-rsa",
    "ecdsa-sha2-nistp256",
    "sk-ssh-ed25519@openssh.com",
    "sk-ecdsa-sha2-nistp256@openssh.com",
  ] {
    let refused = key_line(kind, &[32]);
    assert_eq!(ApproverKey::parse(&refused), Err(KeyError::Type), "{kind}");
  }
  let line = key_line("ssh-ed25519", &[32]);
  let (kind, base64) = line.split_once(' ').unwrap();
  let truncated = STANDARD.decode(base64).unwrap();
  let truncated = STANDARD.encode(&truncated[..truncated.len() - 1]);
  let other_type = key_line("ssh-rsa", &[3, 256]);
  let (_, other_base64) = other_type.split_once(' ').unwrap();
  for (text, why) in [
    (format!("{line}\n"), KeyError::NotOneLine),
    (kind.to_owned(), KeyError::Words),
    (String::new(), KeyError::Words),
    (key_line("ssh-dss", &[20]), KeyError::Type),
    (format!("{kind}  {base64}"), KeyError::Blob),
    (format!("{kind} not*base64"), KeyError::Blob),
    (format!("{kind} {truncated}"), KeyError::Blob),
    (format!("{kind} {other_base64}"), KeyError::Blob),
    (key_line("ssh-ed25519", &[]), KeyError::Blob),
  ] {
    assert_eq!(ApproverKey::parse(&text), Err(why), "{text:?}");
  }
}
