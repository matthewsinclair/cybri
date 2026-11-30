#!/usr/bin/env zsh
# Write tokens.css from tokens.json.
#
# tokens.json is the one source of the design system's values. This script
# writes every line of tokens.css from it with jq. Do not edit tokens.css by
# hand: change tokens.json, and run the script again.
#
# It needs jq on PATH, and stops with the shell's error when it has none.
# Run it from any directory:
#
#   zsh design/system/tokens.zsh

emulate -L zsh
setopt err_exit no_unset pipe_fail warn_create_global

typeset -r here=${0:A:h}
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

# tokens: the entries of a group, without its notes.
def tokens: to_entries[] | select(.key | startswith("$") | not);

# prop(name; value; use): one custom property, and its use as a comment.
def prop($name; $value; $use):
  "  --\($name): \($value);" + (if $use == null then "" else " /* \($use) */" end);

# theme(name): the roles of a theme, then the status colours on it.
def theme($name):
  (.color.theme[$name] | tokens | prop(.key; .value | colour; .value | use)),
  "",
  (.color.status[$name] | tokens
    | prop(.key; .value | colour; null),
      prop("\(.key)-ground"; .value.ground | colour; null));

"/*",
"  Cybri design system \(.version). tokens.zsh writes this file from tokens.json.",
"  Do not edit it by hand: change tokens.json, and run tokens.zsh again.",
"  Dark first: :root holds the dark theme, and data-theme=\"light\" on an",
"  element changes it and everything in it to the light theme.",
"*/",
":root {",
"  color-scheme: dark;",
"",
(.color.brand | tokens | prop(.key; .value | colour; .value | use)),
"",
theme("dark"),
"",
(.type.family | tokens | prop(.key; .value | fonts; null)),
"",
(.space | tokens | prop("s\(.key)"; .value | px; null)),
(.radius | tokens | prop("r-\(.key)"; .value | px; null)),
prop("touch"; .size.touch | px; null),
"}",
"",
"[data-theme=\"light\"] {",
"  color-scheme: light;",
"",
theme("light"),
"}"
JQ
)

# The script writes tokens.css only when jq gives the whole file, so an error
# in tokens.json leaves the old file as it was.
text=$(jq --raw-output $program $json)
print -r -- $text > $css
print -r -- ${css#$root/}
