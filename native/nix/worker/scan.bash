#!/usr/bin/env bash
# scan.bash: the scan of a worker's image (ST9bc6d82/2bc7, AC-2bc7c49e.2).
# The image's build runs it over each path of the image's closure, and stops
# when it finds a private key, a token, a password hash, or a machine
# identity. tests/worker.bats runs it with one plant of each kind.
#
# usage: scan.bash <list of paths>
#
# The list holds one path in each line, eg the store-paths file of Nix's
# closureInfo. The scan reads each regular file under each path, and follows
# no link. It prints one line for each finding, with its kind and its file,
# and never the text that it found. It exits 0 with no finding, 1 with one
# or more, and 2 when it cannot scan, eg on an empty list, a path that is not
# there, or a file that it cannot read. So an empty scan never passes.
#
# The kinds:
# - private key: a PEM block of a private key, its BEGIN line and then a
#   line of base64. ssh and ssl programs hold the BEGIN line as a string, with
#   no base64 after it, and that is no finding.
# - token: the forms of GitHub, GitLab, Anthropic, AWS, and Slack tokens.
# - password hash: a crypt(3) hash of the forms $1$, $5$, $6$, $2a$, $2b$,
#   $2y$, $y$, $gy$, and $7$, with its salt and its hash.
# - machine identity: a file named machine-id that holds 32 hex digits, or an
#   ssh host key, ssh_host_<type>_key. sshd makes its host keys, and systemd
#   the machine's id, at the first boot, never in the image.
#
# It needs perl on PATH. worker.nix gives the image's own.
set -euo pipefail

[ "$#" -eq 1 ] || {
  printf 'usage: scan.bash <list of paths>\n' >&2
  exit 2
}

exec perl -e '
use strict;
use warnings;
use File::Find ();

my ($list) = @ARGV;
open(my $fh, "<", $list) or do { print STDERR "scan: cannot read $list: $!\n"; exit 2 };
my @roots = grep { length } map { chomp; $_ } <$fh>;
close $fh;
if (!@roots) { print STDERR "scan: $list names no path\n"; exit 2 }

my $b64 = qr{[A-Za-z0-9+/=]{20,}};
# The dashes are built here, so that this file holds no BEGIN line of a key,
# which push-scanned refuses in the tree.
my $dash = "-" x 5;
my @content = (
  ["private key", qr{${dash}BEGIN [A-Z0-9 ]*PRIVATE KEY$dash\r?\n(?:[A-Za-z-]+: [^\n]*\r?\n)*\r?\n?$b64}],
  ["token", qr{\b(?:gh[pousr]_[A-Za-z0-9]{36}|github_pat_[A-Za-z0-9_]{60,}|glpat-[A-Za-z0-9_-]{20,}|sk-ant-[A-Za-z0-9_-]{20,}|AKIA[0-9A-Z]{16}|xox[abprs]-[A-Za-z0-9-]{10,})}],
  ["password hash", qr{\$(?:1|5|6|2[aby]|y|gy|7)\$(?:rounds=[0-9]+\$)?[./A-Za-z0-9]{1,64}\$[./A-Za-z0-9]{22,}}],
);

my ($files, $findings, $faults) = (0, 0, 0);
sub finding { my ($kind, $path) = @_; print "finding: $kind: $path\n"; $findings++ }

sub one {
  my $path = $File::Find::name;
  return if -l $path || !-f _;
  $files++;
  my $base = (split m{/}, $path)[-1];
  if ($base =~ /\Assh_host_[a-z0-9]+_key\z/) { finding("machine identity", $path) }
  open(my $in, "<:raw", $path) or do { print STDERR "scan: cannot read $path: $!\n"; $faults++; return };
  local $/;
  my $text = <$in>;
  close $in;
  $text = "" unless defined $text;
  if ($base eq "machine-id" && $text =~ /\A[0-9a-f]{32}\n?\z/) { finding("machine identity", $path) }
  for my $rule (@content) {
    if ($text =~ $rule->[1]) { finding($rule->[0], $path); last }
  }
}

for my $root (@roots) {
  if (!-e $root && !-l $root) { print STDERR "scan: $root is not there\n"; $faults++; next }
  File::Find::find({wanted => \&one, no_chdir => 1, follow => 0}, $root);
}
print "scan: $files file(s) under ", scalar(@roots), " path(s), $findings finding(s)\n";
exit 2 if $faults;
exit 2 if $files == 0;
exit($findings ? 1 : 0);
' "$1"
