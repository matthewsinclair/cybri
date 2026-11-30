//! Where cybrid listens. cybrid and fatline both take the socket's path from
//! the one function here, so they always agree. Each binary that reads its
//! own environment for the path calls fatline's `socket_path_from_env`,
//! because wire does no I/O.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// The variable of the environment that names the state home, which
/// [`socket_path`] reads first.
pub const STATE_HOME_VAR: &str = "XDG_STATE_HOME";
/// The variable of the environment that names the home directory, which
/// [`socket_path`] reads when the state home gives no absolute path.
pub const HOME_VAR: &str = "HOME";

/// The directory, under the state home, that holds the socket.
pub const SOCKET_DIR: &str = "cybri";
/// The socket's file name.
pub const SOCKET_FILE: &str = "cybrid.sock";
/// The socket's mode: read and write for its owner, and nothing for others.
pub const SOCKET_MODE: u32 = 0o600;
/// The mode of the directory that holds the socket.
pub const SOCKET_DIR_MODE: u32 = 0o700;
/// The most bytes in a socket path, not counting the closing NUL: 107 on
/// Linux, and 103 on macOS and the BSDs.
pub const SOCKET_PATH_MAX: usize = if cfg!(target_os = "linux") { 107 } else { 103 };

/// Why there is no socket path.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SocketPathError {
  /// `XDG_STATE_HOME` gives no absolute path, and `HOME` is not set or is
  /// empty.
  #[error("HOME is not set, and XDG_STATE_HOME gives no absolute path")]
  NoHome,
  /// `HOME` is a relative path.
  #[error("HOME is a relative path")]
  RelativeHome,
  /// The path is too long for a socket.
  #[error("the socket path is {len} bytes, and a socket path can have at most {SOCKET_PATH_MAX}")]
  TooLong {
    /// The length of the path, in bytes.
    len: usize,
  },
}

/// The path of cybrid's socket, from the values of `XDG_STATE_HOME` and
/// `HOME`.
///
/// cybrid and fatline both get the path from this one function, so they
/// always agree. The path is `$XDG_STATE_HOME/cybri/cybrid.sock` when
/// `XDG_STATE_HOME` is an absolute path. When `XDG_STATE_HOME` is not set, is
/// empty, or is relative, the path is `$HOME/.local/state/cybri/cybrid.sock`,
/// as the XDG base directory rules say. cybrid makes the directory with mode
/// [`SOCKET_DIR_MODE`] and the socket with mode [`SOCKET_MODE`].
///
/// The path does not use `XDG_RUNTIME_DIR`. That directory can go when the
/// last login session ends, and cybrid must keep running with no session.
pub fn socket_path(
  xdg_state_home: Option<&OsStr>,
  home: Option<&OsStr>,
) -> Result<PathBuf, SocketPathError> {
  let base = match xdg_state_home.map(Path::new) {
    Some(state) if state.is_absolute() => state.to_path_buf(),
    _ => {
      let home = home
        .filter(|h| !h.is_empty())
        .map(Path::new)
        .ok_or(SocketPathError::NoHome)?;
      if !home.is_absolute() {
        return Err(SocketPathError::RelativeHome);
      }
      home.join(".local").join("state")
    }
  };
  let path = base.join(SOCKET_DIR).join(SOCKET_FILE);
  let len = path.as_os_str().len();
  if len > SOCKET_PATH_MAX {
    Err(SocketPathError::TooLong { len })
  } else {
    Ok(path)
  }
}

#[cfg(test)]
mod tests {
  use std::assert_matches;

  use super::*;

  fn os(s: &str) -> Option<&OsStr> {
    Some(OsStr::new(s))
  }

  #[test]
  fn an_absolute_xdg_state_home_is_used() {
    assert_eq!(
      socket_path(os("/x/state"), os("/home/u")),
      Ok(PathBuf::from("/x/state/cybri/cybrid.sock"))
    );
  }

  #[test]
  fn an_xdg_state_home_that_is_not_set_empty_or_relative_is_not_used() {
    for xdg in [None, os(""), os("rel/state")] {
      assert_eq!(
        socket_path(xdg, os("/home/u")),
        Ok(PathBuf::from("/home/u/.local/state/cybri/cybrid.sock")),
        "{xdg:?}"
      );
    }
  }

  #[test]
  fn no_home_or_a_relative_home_is_refused() {
    assert_eq!(socket_path(None, None), Err(SocketPathError::NoHome));
    assert_eq!(socket_path(None, os("")), Err(SocketPathError::NoHome));
    assert_eq!(
      socket_path(None, os("home/u")),
      Err(SocketPathError::RelativeHome)
    );
  }

  #[test]
  fn a_path_too_long_for_a_socket_is_refused() {
    let home = format!("/{}", "h".repeat(SOCKET_PATH_MAX));
    assert_matches!(
      socket_path(None, os(&home)),
      Err(SocketPathError::TooLong { len }) if len > SOCKET_PATH_MAX
    );
  }
}
