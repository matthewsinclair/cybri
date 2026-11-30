#!/usr/bin/env zsh
# Write tokens.css from tokens.json, or check it.
#
# tokens.json is the one source of the design system's values. This script
# writes every line of tokens.css from it with jq. Do not edit tokens.css by
# hand: change tokens.json, and run the script again.
#
# With --check, the script writes nothing. It exits 0 when tokens.css is what
# tokens.json gives, and 1, with the difference on stderr, when it is not.
# The tests run the check (tests/design.bats). A bad argument exits 2. When
# jq cannot read tokens.json, or a value in it is not of its kind, the script
# stops with jq's own status and message, and writes nothing.
#
# It needs jq on PATH, and stops with the shell's error when it has none.
# Run it from any directory:
#
#   zsh design/system/tokens.zsh [--check]

emulate -L zsh
setopt err_exit no_unset pipe_fail warn_create_global

case $#:${1-} in
  (0:) typeset -r check=0 ;;
  (1:--check) typeset -r check=1 ;;
  (*)
    print -u2 -r -- 'usage: zsh design/system/tokens.zsh [--check]'
    exit 2
    ;;
esac

typeset -r self=${0:A}
typeset -r here=${self:h}
typeset -r root=${here:h:h} json=$here/tokens.json css=$here/tokens.css

# The jq program. It writes tokens.css one line at a time. A key that starts
# with $ holds a note, not a token, so the program skips it.
typeset -r program=$(cat <<'JQ'
# colour: the hex of a colour token, in lower case. A token is a hex, or an
# object that holds the hex in value.
def colour:
  (if type == "object" then .value else . end) as $hex
  | if ($hex | type) == "string" and ($hex | test("^#[0-9A-Fa-f]{6}$"))
    then $hex | ascii_downcase
    else error("tokens.json: not a hex colour: \($hex | tojson)")
    end;

# use: the use of a token, or null. tokens.css gives it as a comment.
def use: if type == "object" then .use else null end;

# px: a length in px.
def px:
  if type == "number" then "\(.)px"
  else error("tokens.json: not a number: \(tojson)")
  end;

# fonts: a font stack. CSS takes either quote, and tokens.css uses double
# quotes.
def fonts:
  if type == "string" then gsub("'"; "\"")
  else error("tokens.json: not a font stack: \(tojson)")
  end;

# font(families): a style of text as a value of the property font: its
# weight, its size and its line in px, and its family, which is one of
# $families.
def font($families):
  if (.size | type) == "number" and (.line | type) == "number"
    and (.weight | type) == "number"
    and (.family as $family | any($families[]; . == $family))
  then "\(.weight) \(.size)px/\(.line)px var(--\(.family))"
  else error("tokens.json: not a style of text: \(tojson)")
  end;

# version: the design system's version, as a CSS string.
def version:
  if type == "string" and test("^[0-9]+[.][0-9]+[.][0-9]+$")
  then "\"\(.)\""
  else error("tokens.json: not a version: \(tojson)")
  end;

# tokens: the entries of a group, without its notes.
def tokens: to_entries[] | select(.key | startswith("$") | not);

# names: the keys of a group's tokens, in order.
def names: [tokens | .key] | sort;

# same_names: the two themes name the same roles and the same statuses, so
# the light theme sets each property that the dark theme sets.
def same_names:
  if (.color.theme.dark | names) != (.color.theme.light | names)
  then error("tokens.json: the dark and light themes name different roles")
  elif (.color.status.dark | names) != (.color.status.light | names)
  then error("tokens.json: the dark and light themes name different statuses")
  else .
  end;

# font_import: the rule that loads the fonts from Google Fonts. It names
# each family by the first name of its stack, with each weight that a style
# of the type scale gives it.
def font_import:
  .type as $type
  | [$type.family | tokens
      | .key as $key
      | (.value | split(",")[0] | gsub("[\"']"; "") | gsub(" "; "+")) as $name
      | ([$type.scale | tokens | .value | select(.family == $key) | .weight]
          | unique | map(tostring) | join(";")) as $weights
      | select($weights != "")
      | "family=\($name):wght@\($weights)"]
  | sort
  | "@import url(\"https://fonts.googleapis.com/css2?\(join("&"))&display=swap\");";

# prop(name; value; use): one custom property, and its use as a comment. The
# name is a CSS name, and the use cannot end the comment.
def prop($name; $value; $use):
  if ($name | test("^[a-z0-9-]+$") | not)
  then error("tokens.json: not a name of a token: \($name | tojson)")
  elif $use != null and (($use | type) != "string" or ($use | contains("*/")))
  then error("tokens.json: not a use of a token: \($use | tojson)")
  else "  --\($name): \($value);" + (if $use == null then "" else " /* \($use) */" end)
  end;

# theme(name): the roles of a theme, then the status colours on it.
def theme($name):
  (.color.theme[$name] | tokens | prop(.key; .value | colour; .value | use)),
  "",
  (.color.status[$name] | tokens
    | prop(.key; .value | colour; null),
      prop("\(.key)-ground"; .value.ground | colour; null));

same_names
| (
"/*",
"  Cybri design system \(.version). tokens.zsh writes this file from tokens.json.",
"  Do not edit it by hand: change tokens.json, and run tokens.zsh again.",
"  Dark first: :root holds the dark theme, and data-theme=\"light\" on an",
"  element changes it and everything in it to the light theme.",
"*/",
font_import,
"",
":root {",
"  color-scheme: dark;",
"",
(.color.brand | tokens | prop(.key; .value | colour; .value | use)),
"",
theme("dark"),
"",
(.type.family | tokens | prop(.key; .value | fonts; null)),
"",
([.type.family | tokens | .key] as $families
  | .type.scale | tokens | prop("t-\(.key)"; .value | font($families); null)),
"",
(.space | tokens | prop("s\(.key)"; .value | px; null)),
(.radius | tokens | prop("r-\(.key)"; .value | px; null)),
prop("touch"; .size.touch | px; null),
(.size.page | tokens | prop("page-\(.key)"; .value | px; null)),
"",
prop("version"; .version | version; null),
"}",
"",
"[data-theme=\"light\"] {",
"  color-scheme: light;",
"",
theme("light"),
"}"
)
JQ
)

# jq gives the whole text or stops the script, so an error in tokens.json
# leaves tokens.css as it was. A write ends the file with a newline, and the
# check compares the file with that same text.
text=$(jq --raw-output "$program" "$json")
if (( check )); then
  if print -r -- "$text" | cmp -s - "$css"; then
    exit 0
  fi
  print -u2 -r -- "${css#$root/} is not what ${json#$root/} gives. Run zsh ${self#$root/} to write it. The difference:"
  # diff exits 1 on the difference that it shows, and 2 when it cannot read
  # tokens.css. The check exits 1 either way, and diff's own message says
  # which.
  print -r -- "$text" | diff -u -- "$css" - >&2 || true
  exit 1
fi
print -r -- "$text" > "$css"
print -r -- "${css#$root/}"
