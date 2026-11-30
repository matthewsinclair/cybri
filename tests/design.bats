#!/usr/bin/env bats
#
# design.bats -- the one home of each value of the design system, and of
# each copy of the brand's masters (ST1d6c2e2/81f8).
#
# tokens.json is the one source of the values of design/system. tokens.zsh
# writes tokens.css from it, and its --check fails when tokens.css is not
# what tokens.json gives. components.css and preview.html take each value
# from tokens.css, and write none by hand.
#
# AT-81f8306a.283, for I7fc8c44: tokens.css is what tokens.zsh writes from
# tokens.json. AT-81f8306a.284, for I7fc8c44: the check fails, shows the
# difference, and writes nothing, when tokens.css is not what tokens.json
# gives. AT-81f8306a.285, for I7fc8c44: components.css and preview.html
# write no part of a style of text, no hex colour or colour function, no
# URL, no import but tokens.css, and not the version by hand. A named
# colour, eg white, is outside this check.
#
# design/brand/export.zsh makes each copy of the brand's two masters, and
# its --check fails when a copy is not what its master gives.
# AT-81f8306a.289, for If396de7: each SVG file that it makes holds what its
# master gives, the construction drawing and the mark of preview.html too.
# AT-81f8306a.290, for If396de7: a changed master, the mark or the wordmark,
# fails the check, which names each copy that the change leaves old, and
# writes nothing. The test finds the copies of a master in the tree, as each
# file that holds the master's first path data, and not from a list.
# AT-81f8306a.291, for If396de7: the check stops with status 3, names
# preview.html, and writes nothing, when the page does not hold one begin
# marker comment and, after it, one end marker comment round its mark.
# AT-81f8306a.292, for If396de7: the check names a copy that is not there,
# and writes nothing. AT-81f8306a.293, for If396de7: the check stops with
# status 3, names the copy, and writes nothing, when cmp cannot read a copy.
# AT-81f8306a.294, for If396de7: the check stops with status 3, names the
# master mark, and writes nothing, when the master mark is on a box that the
# guides of the construction are not drawn on.
#
# Each check of the pages first shows that its pattern finds its form where
# that form is, so a check that reads nothing cannot pass. The tests read
# the checkout, and write only in their own BATS_TEST_TMPDIR, so the suite
# runs in the parallel lane. They need zsh and jq.

bats_require_minimum_version 1.5.0

setup() {
  ROOT="$(cd "$BATS_TEST_DIRNAME/.." && pwd)"
  SYSTEM="$ROOT/design/system"
  PAGES=("$SYSTEM/components.css" "$SYSTEM/preview.html")
}

# found <pattern> [<grep flag>...]: each part of the pages that the pattern
# matches, with its file and its line. No match gives nothing. A page that
# grep cannot read fails the caller, because grep then exits 2.
found() {
  local pattern="$1"
  shift
  grep -n -o "$@" -e "$pattern" -- "${PAGES[@]}" || [ $? -eq 1 ]
}

# unlike <pattern> <text>: each line of the text that the extended pattern does
# not match. Each line matched gives nothing.
unlike() {
  printf '%s\n' "$2" | grep -v -E -e "$1" || [ $? -eq 1 ]
}

# copy_tree <root>: a copy of design/ under <root>. It holds each file that
# export.zsh reads or checks, and each other file that could hold a copy of a
# master.
copy_tree() {
  mkdir -p "$1"
  cp -R "$ROOT/design" "$1/"
}

# copies <root> <master>: each file under <root>/design that holds the first
# path data of the master, but the master itself, by its name from <root>,
# one to a line and sorted. It fails when the master has no path data, or
# when grep finds no file or cannot read the tree.
copies() {
  local root="$1" master="$2" key=' d="' quote='"' text data files file
  text="$(cat "$master")"
  case "$text" in
    *"$key"*) ;;
    *) return 1 ;;
  esac
  data="${text#*"$key"}"
  data="${data%%"$quote"*}"
  [ -n "$data" ] || return 1
  files="$(grep -r -l -F -e "$data" -- "$root/design")" || return 1
  while IFS= read -r file; do
    if [ "$file" != "$master" ]; then
      printf '%s\n' "${file#"$root/"}"
    fi
  done <<<"$files" | LC_ALL=C sort
}

# named <output>: each name that the check's message gives, one to a line and
# sorted. It fails when the output is not that message alone.
named() {
  local head='export: each of these files is not what its master gives: '
  local tail='. Run zsh design/brand/export.zsh to write them.'
  local nl=$'\n' names
  case "$1" in
    "$head"*"$tail") ;;
    *) return 1 ;;
  esac
  names="${1#"$head"}"
  names="${names%"$tail"}"
  case "$names" in
    *"$nl"*) return 1 ;;
  esac
  printf '%s\n' "${names//, /$nl}" | LC_ALL=C sort
}

@test "tokens.css is what tokens.zsh writes from tokens.json (AT-81f8306a.283)" {
  run zsh "$SYSTEM/tokens.zsh" --check
  [ "$status" -eq 0 ]
  [ -z "$output" ]
}

@test "tokens.zsh --check fails, shows the difference, and writes nothing, when tokens.css is not what tokens.json gives (AT-81f8306a.284)" {
  local copy="$BATS_TEST_TMPDIR/system" changed
  mkdir -p "$copy"
  cp "$SYSTEM/tokens.zsh" "$SYSTEM/tokens.css" "$copy/"
  jq '.space["1"] += 1' "$SYSTEM/tokens.json" >"$copy/tokens.json"
  changed="$(jq -r '"+  --s1: \(.space["1"])px;"' "$copy/tokens.json")"
  run zsh "$copy/tokens.zsh" --check
  [ "$status" -eq 1 ]
  [[ "$output" == *"is not what"* ]] || false
  [[ "$output" == *"$changed"* ]] || false
  cmp -s "$SYSTEM/tokens.css" "$copy/tokens.css"
}

@test "components.css and preview.html take each style of text, colour, and the version from tokens.css (AT-81f8306a.285)" {
  local page fonts imports hand version parts colour
  # Each page is there, and takes a value from tokens.css.
  for page in "${PAGES[@]}"; do
    [ -s "$page" ]
    grep -q -F 'var(--' "$page"
  done
  # Each font is a style of text from tokens.css, one declaration at a time.
  fonts="$(found 'font[[:space:]]*:[^;]*' -E)"
  [ -n "$fonts" ]
  hand="$(unlike ':font[[:space:]]*:[[:space:]]*var\(--t-[a-z-]+\)[[:space:]]*$' "$fonts")"
  echo "a font by hand: $hand"
  [ -z "$hand" ]
  # No other declaration sets a part of a style of text.
  parts='(font-size|font-family|font-weight|line-height)[[:space:]]*:'
  grep -q -E -e "$parts" <<<'  font-weight: 600;'
  hand="$(found "$parts" -E)"
  echo "a part of a style of text by hand: $hand"
  [ -z "$hand" ]
  # No colour by hand: no hex of 3, 4, 6, or 8 digits, and no colour function.
  colour='#([0-9A-Fa-f]{3,4}|[0-9A-Fa-f]{6}|[0-9A-Fa-f]{8})([^0-9A-Za-z_-]|$)|(rgba?|hsla?|hwb|lab|lch|oklab|oklch|color-mix|color)\('
  grep -q -i -E -e "$colour" "$SYSTEM/tokens.css"
  hand="$(found "$colour" -i -E)"
  echo "a colour by hand: $hand"
  [ -z "$hand" ]
  # tokens.css loads the fonts. The pages load nothing from a URL, and
  # import only tokens.css.
  grep -q -i -E -e 'https?://' "$SYSTEM/tokens.css"
  hand="$(found 'https?://' -i -E)"
  echo "a URL in a page: $hand"
  [ -z "$hand" ]
  imports="$(found '@import[^;]*' -E)"
  [ -n "$imports" ]
  hand="$(unlike ':@import url\("\./tokens\.css"\)$' "$imports")"
  echo "an import that is not tokens.css: $hand"
  [ -z "$hand" ]
  # The version comes from tokens.css's --version.
  version="$(jq -e -r '.version | strings' "$SYSTEM/tokens.json")"
  grep -q -F -e "$version" "$SYSTEM/tokens.css"
  hand="$(found "$version" -F)"
  echo "the version by hand: $hand"
  [ -z "$hand" ]
}

@test "each SVG file that export.zsh makes from a master holds what the master gives (AT-81f8306a.289)" {
  run zsh "$ROOT/design/brand/export.zsh" --check
  [ "$status" -eq 0 ]
  [ -z "$output" ]
}

@test "export.zsh --check fails, names each copy that a changed master leaves old, and writes nothing (AT-81f8306a.290)" {
  local name copy master text expected from=' d="M' to=' d="M1 1M'
  for name in mark wordmark; do
    copy="$BATS_TEST_TMPDIR/$name/root"
    copy_tree "$copy"
    master="$copy/design/brand/svg/$name/$name-colour.svg"
    expected="$(copies "$copy" "$master")"
    echo "the copies of the $name master: $expected"
    [ -n "$expected" ]
    # The master's path starts with a move, so one more move before it
    # changes the master and each copy of it, whatever its shape.
    text="$(cat "$master")"
    [[ "$text" == *"$from"* ]] || false
    printf '%s\n' "${text/"$from"/$to}" >"$master"
    cp -R "$copy/design" "$BATS_TEST_TMPDIR/$name/before"
    run zsh "$copy/design/brand/export.zsh" --check
    echo "the check: $output"
    [ "$status" -eq 1 ]
    [ "$(named "$output")" = "$expected" ]
    diff -r -q "$copy/design" "$BATS_TEST_TMPDIR/$name/before"
  done
}

@test "export.zsh --check stops with status 3, names preview.html, and writes nothing, when the page does not hold one begin marker and one end marker after it (AT-81f8306a.291)" {
  local copy="$BATS_TEST_TMPDIR/root" nl=$'\n' markers begin end page text bad
  copy_tree "$copy"
  page="$copy/design/system/preview.html"
  # The two marker comments are those of export.zsh, the begin marker first,
  # and the page holds them round its mark.
  markers="$(grep -o -E -e '<!--[^>]*-->' -- "$copy/design/brand/export.zsh")"
  echo "the markers: $markers"
  begin="${markers%%"$nl"*}"
  end="${markers#*"$nl"}"
  [ -n "$begin" ]
  [ "$end" != "$markers" ]
  [[ "$end" != *"$nl"* ]] || false
  text="$(cat "$page")"
  [[ "$text" == *"$begin"*"$end"* ]] || false
  # Two pairs, an end before the begin, no end, a second end, no marker, and
  # a second begin.
  for bad in "$text$text" "$end$text" "${text/"$end"/}" "$text$end" "" "$begin$text"; do
    printf '%s\n' "$bad" >"$page"
    rm -rf "${BATS_TEST_TMPDIR:?}/before"
    cp -R "$copy/design" "$BATS_TEST_TMPDIR/before"
    run zsh "$copy/design/brand/export.zsh" --check
    echo "the check: $output"
    [ "$status" -eq 3 ]
    [[ "$output" == "export: design/system/preview.html "* ]] || false
    [[ "$output" != *"$nl"* ]] || false
    diff -r -q "$copy/design" "$BATS_TEST_TMPDIR/before"
  done
}

@test "export.zsh --check names a copy that is not there, and writes nothing (AT-81f8306a.292)" {
  local copy="$BATS_TEST_TMPDIR/root" gone
  copy_tree "$copy"
  gone="$(copies "$copy" "$copy/design/brand/svg/mark/mark-colour.svg" | head -n 1)"
  echo "the copy that is not there: $gone"
  [ -n "$gone" ]
  rm -- "$copy/$gone"
  cp -R "$copy/design" "$BATS_TEST_TMPDIR/before"
  run zsh "$copy/design/brand/export.zsh" --check
  echo "the check: $output"
  [ "$status" -eq 1 ]
  [ "$(named "$output")" = "$gone" ]
  diff -r -q "$copy/design" "$BATS_TEST_TMPDIR/before"
}

@test "export.zsh --check stops with status 3, names the copy, and writes nothing, when cmp cannot read a copy (AT-81f8306a.293)" {
  local copy="$BATS_TEST_TMPDIR/root" nl=$'\n' blocked
  copy_tree "$copy"
  blocked="$(copies "$copy" "$copy/design/brand/svg/mark/mark-colour.svg" | head -n 1)"
  echo "the copy that cmp cannot read: $blocked"
  [ -n "$blocked" ]
  # cmp cannot read a directory, for root too.
  rm -- "$copy/$blocked"
  mkdir -- "$copy/$blocked"
  cp -R "$copy/design" "$BATS_TEST_TMPDIR/before"
  run zsh "$copy/design/brand/export.zsh" --check
  echo "the check: $output"
  [ "$status" -eq 3 ]
  # cmp writes a line of its own too, so the test finds the script's line.
  case "$nl$output" in
    *"${nl}export: cmp cannot read $blocked: status "*) ;;
    *) false ;;
  esac
  diff -r -q "$copy/design" "$BATS_TEST_TMPDIR/before"
}

@test "export.zsh --check stops with status 3, names the master mark, and writes nothing, when the master mark is on a box that the guides of the construction are not drawn on (AT-81f8306a.294)" {
  local copy="$BATS_TEST_TMPDIR/root" nl=$'\n' master key=' viewBox="' quote='"' text box other
  copy_tree "$copy"
  master="$copy/design/brand/svg/mark/mark-colour.svg"
  text="$(cat "$master")"
  [[ "$text" == *"$key"* ]] || false
  box="${text#*"$key"}"
  box="${box%%"$quote"*}"
  # The box is one unit higher.
  other="${box% *} $((${box##* } + 1))"
  echo "the box: $box; the other box: $other"
  printf '%s\n' "${text/"$key$box$quote"/$key$other$quote}" >"$master"
  grep -q -F -e "$key$other$quote" "$master"
  cp -R "$copy/design" "$BATS_TEST_TMPDIR/before"
  run zsh "$copy/design/brand/export.zsh" --check
  echo "the check: $output"
  [ "$status" -eq 3 ]
  [[ "$output" == "export: "*"${master#"$copy/"}"* ]] || false
  [[ "$output" != *"$nl"* ]] || false
  diff -r -q "$copy/design" "$BATS_TEST_TMPDIR/before"
}
