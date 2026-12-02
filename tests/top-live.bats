#!/usr/bin/env bats
#
# top-live.bats -- cybri-top --live gives the terminal back as it found it
# (STaeb93a7, AC-0.13), on a real pty. cybri-top runs under script(1): BSD
# script on macOS, util-linux script on Linux. A small sh in the pty sets
# the pty's size, saves its termios with stty -g, runs cybri-top --live,
# keeps its exit code, and saves the termios again. The keys go to script's
# stdin from a fifo through cat, after the typescript shows the screen's way
# in.
#
# On the way in, --live enables raw mode, enters the alternate screen
# (CSI ?1049h), and each frame hides the cursor (CSI ?25l). On each way out
# it leaves raw mode, leaves the alternate screen (CSI ?1049l), and shows the
# cursor (CSI ?25h). So each test checks the exit code, the termios before
# and after, and that the last ?1049l comes after the last ?1049h and the
# last ?25h after the last ?25l.
#
# In STaeb93a7, AT-0.100 to AT-0.104 cover AC-0.13:
# - AT-0.100: q;
# - AT-0.101: Ctrl-C, which raw mode gives as a key;
# - AT-0.102: SIGTERM from outside;
# - AT-0.103: SIGINT from outside;
# - AT-0.104: --live with no terminal on stdout is refused before it starts.
#
# The test needs no cybrid: XDG_STATE_HOME names an empty dir, so the local
# host's row says that it is unreachable. It runs the checkout's release
# build of cybri-top, which bin/devbin build makes, and fails if it is not
# there or is older than a source file that it is built from.

bats_require_minimum_version 1.5.0

# The longest wait, in seconds, for the screen's way in, and for the end of
# the run after its key or its signal.
WAIT_S=15

setup_file() {
  local root src n=0
  root="$(cd "$BATS_TEST_DIRNAME/.." && pwd)"
  export TOP="$root/native/rust/target/release/cybri-top"
  [ -x "$TOP" ] && [ -f "$TOP.d" ] || {
    printf 'no release build of cybri-top at %s, or no dep-info file beside it: run bin/devbin build\n' "$TOP" >&2
    return 1
  }
  # cargo's dep-info file names each source file of the build. cargo builds
  # again when one of them is newer than the build. A file outside the list,
  # eg Cargo.lock that git wrote again with the same text, can be newer than
  # a build that is current, so the check reads the list alone. The .d file
  # writes a space in a path as "\ ", and the loop splits the list on spaces,
  # so a path with a space would misread. The checkout's paths have none.
  for src in $(sed 's/^[^:]*://' "$TOP.d"); do
    n=$((n + 1))
    [ ! "$src" -nt "$TOP" ] || {
      printf '%s is newer than the build of cybri-top: run bin/devbin build\n' "$src" >&2
      return 1
    }
  done
  [ "$n" -gt 0 ] || {
    printf 'the dep-info file %s names no source file\n' "$TOP.d" >&2
    return 1
  }
  command -v script >/dev/null || {
    printf 'the test needs script(1)\n' >&2
    return 1
  }
}

setup() {
  T="$BATS_TEST_TMPDIR"
  # A socket's path has a short limit, and cybri-top refuses a state dir
  # whose socket path is too long. So its state is in a short directory of
  # its own.
  SHORT="$(mktemp -d /tmp/cybri-top.XXXXXX)"
  cat >"$T/run.sh" <<RUN
#!/bin/sh
echo \$\$ >"$T/sh.pid"
stty rows 24 cols 80
stty -g >"$T/before"
TERM=xterm-256color XDG_STATE_HOME="$SHORT" "$TOP" --live --interval 1
echo \$? >"$T/rc.next"
stty -g >"$T/after"
mv "$T/rc.next" "$T/rc"
RUN
  mkfifo "$T/keys"
}

teardown() {
  exec 7>&-
  if [ -n "${SCRIPT_PID:-}" ]; then
    kill "$SCRIPT_PID" 2>/dev/null || true # it has ended already when the test passed
  fi
  [ -z "${SHORT:-}" ] || rm -rf -- "$SHORT"
}

# until_true <what> <command>...: runs the command until it passes, for
# WAIT_S at most, or fails with <what>.
until_true() {
  local what="$1" deadline=$((SECONDS + WAIT_S))
  shift
  until "$@"; do
    [ "$SECONDS" -lt "$deadline" ] || {
      printf 'no %s within %s s\n' "$what" "$WAIT_S" >&2
      return 1
    }
    sleep 0.1
  done
}

# seen <bytes>: the typescript holds the bytes.
seen() {
  [ -f "$T/typescript" ] && grep -qaF -- "$1" "$T/typescript"
}

# live: starts the sh of setup in a pty of script's own, with the keys from
# the fifo on script's stdin, and waits until cybri-top has entered the
# alternate screen. When it does not, it prints script's stderr, and it skips
# the test when script got no pty.
live() {
  # macOS script stops at once when its stdin is a fifo ("tcgetattr/ioctl:
  # Operation not supported on socket"), so cat gives it the fifo through a
  # pipe. bats writes its TAP lines to fd 3: a test that closes fd 3 loses
  # its own result, and a child that holds it makes bats wait. So the fifo is
  # on fd 7, and cat and script get no fd 3. Linux script gives its -c string
  # to a shell, which splits it again, so the path is in single quotes there.
  case "$(uname -s)" in
    Darwin) cat "$T/keys" 3>&- | script -q -F "$T/typescript" sh "$T/run.sh" >/dev/null 2>"$T/script.err" 3>&- & ;;
    *) cat "$T/keys" 3>&- | script -q -f -e -c "sh '$T/run.sh'" "$T/typescript" >/dev/null 2>"$T/script.err" 3>&- & ;;
  esac
  SCRIPT_PID=$!
  exec 7>"$T/keys"
  until_true "way in to the alternate screen" seen $'\e[?1049h' || {
    if grep -q 'openpty' "$T/script.err"; then
      skip "script got no pty here: $(cat "$T/script.err")"
    fi
    printf "script's stderr: %s\n" "$(cat "$T/script.err")" >&2
    return 1
  }
}

# top_pid: the pid of cybri-top, the child of the sh in the pty.
top_pid() {
  pgrep -P "$(cat "$T/sh.pid")"
}

# restored <exit>: the run ended with the exit code, the termios is as it
# was before it, and the typescript ends the alternate screen and shows the
# cursor after its last way in.
restored() {
  until_true "end of the run" test -f "$T/rc"
  exec 7>&-
  wait "$SCRIPT_PID" || true # script's own exit is not what the test checks
  SCRIPT_PID=
  [ "$(cat "$T/rc")" = "$1" ] || {
    printf 'cybri-top --live exited %s, not %s\n' "$(cat "$T/rc")" "$1" >&2
    return 1
  }
  cmp -s "$T/before" "$T/after" || {
    printf 'the termios differs after the run:\n  before %s\n  after  %s\n' "$(cat "$T/before")" "$(cat "$T/after")" >&2
    return 1
  }
  perl -0777 -ne '
    my ($in, $out) = (rindex($_, "\e[?1049h"), rindex($_, "\e[?1049l"));
    my ($hide, $show) = (rindex($_, "\e[?25l"), rindex($_, "\e[?25h"));
    exit(($in >= 0 && $out > $in && $hide >= 0 && $show > $hide) ? 0 : 1);
  ' "$T/typescript" || {
    printf 'the typescript does not leave the alternate screen and show the cursor after its way in\n' >&2
    return 1
  }
}

@test "q ends --live with exit 0, and the terminal is as it was (AT-0.100, STaeb93a7)" {
  live
  printf 'q' >&7
  restored 0
}

@test "Ctrl-C ends --live with exit 0, and the terminal is as it was (AT-0.101, STaeb93a7)" {
  live
  printf '\003' >&7
  restored 0
}

@test "SIGTERM ends --live with exit 0, and the terminal is as it was (AT-0.102, STaeb93a7)" {
  local pid
  live
  pid="$(top_pid)"
  [ -n "$pid" ]
  kill -TERM "$pid"
  restored 0
}

@test "SIGINT from outside ends --live with exit 0, and the terminal is as it was (AT-0.103, STaeb93a7)" {
  local pid
  live
  pid="$(top_pid)"
  [ -n "$pid" ]
  kill -INT "$pid"
  restored 0
}

@test "--live with no terminal on stdout is refused before it starts (AT-0.104, STaeb93a7)" {
  run --separate-stderr env XDG_STATE_HOME="$SHORT" "$TOP" --live
  [ "$status" -eq 2 ]
  [ -z "$output" ]
  [[ "$stderr" == *"--live needs a terminal"* ]]
}
