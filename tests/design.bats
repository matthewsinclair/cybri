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
# AT-81f8306a.290, for If396de7: a changed master fails the check, which
# names each copy that the change leaves old, and writes nothing.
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
  [[ "$output" == *"is not what"* ]]
  [[ "$output" == *"$changed"* ]]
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
  local copy="$BATS_TEST_TMPDIR/root" master text
  mkdir -p "$copy/design/brand" "$copy/design/system"
  cp -R "$ROOT/design/brand/export.zsh" "$ROOT/design/brand/svg" "$ROOT/design/brand/web" "$copy/design/brand/"
  cp -R "$ROOT/design/images" "$copy/design/"
  cp "$ROOT/design/system/preview.html" "$copy/design/system/"
  # The master's path starts with a move, so one more move before it
  # changes the master and each copy of it, whatever its shape.
  master="$copy/design/brand/svg/mark/mark-colour.svg"
  text="$(cat "$master")"
  [[ "$text" == *' d="M'* ]]
  printf '%s\n' "${text/' d="M'/' d="M1 1M'}" >"$master"
  cp -R "$copy/design" "$BATS_TEST_TMPDIR/before"
  run zsh "$copy/design/brand/export.zsh" --check
  [ "$status" -eq 1 ]
  [[ "$output" == *"design/brand/svg/story/mark-construction.svg"* ]]
  [[ "$output" == *"design/system/preview.html"* ]]
  diff -r -q "$copy/design" "$BATS_TEST_TMPDIR/before"
}
