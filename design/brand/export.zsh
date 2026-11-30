#!/usr/bin/env zsh
# Export the cybri brand pack from its SVG sources, or check it.
#
# The SVG files that are drawn by hand are the only source. The master mark,
# svg/mark/mark-colour.svg, and the master wordmark,
# svg/wordmark/wordmark-colour.svg, are the only files that hold the shapes of
# the mark and of the wordmark. The drawn small marks, the drawn small icons,
# and the story drawing of the machine are also drawn by hand.
#
# This script writes these SVG files from the two masters:
#
#   - the other colourways of the mark and of the wordmark
#   - every file in svg/lockup/
#   - the 512 px icons in svg/icon/
#   - the construction drawing, svg/story/mark-construction.svg: the mark of
#     the master on the drawing's own grid, guides, and points
#   - cybri-logo.svg and cybri-mark.svg in design/images/
#   - the mark of design/system/preview.html, between its two marker
#     comments, in the colours of the page's theme
#
# The box, the title, and the ground of each of these files, and the place of
# a master in it, are in this script.
#
# Then it writes favicon.svg in web/, every file in png/, and these files in
# web/: favicon.ico, apple-touch-icon.png, icon-192.png, icon-512.png,
# icon-maskable-512.png, and og-image.png. head.html and site.webmanifest in
# web/ are written by hand.
#
# With --check, the script writes nothing. It makes the text of each SVG file
# above, and of favicon.svg, and of the mark of preview.html. It exits 0 when
# each file holds that text, and 1, with the name of each file that does not,
# when one does not. A file that is not there does not hold its text. It
# makes no PNG file, because the bytes of a PNG file depend on the
# rasterizer. The tests run the check (tests/design.bats).
#
# A bad argument exits 2. Each other stop of the script exits 3, with its
# reason: a source that the script cannot read, or that is not as the script
# expects, a copy that cmp cannot read, a tool that is not on PATH or that
# fails, a file that it cannot write, or a png/ that is not the pack's. The
# script reads each source, and checks each guard, before it writes a file.
#
# It needs rsvg-convert (librsvg) and magick (ImageMagick 7) to write, and
# neither to check. Run it from any directory:
#
#   zsh design/brand/export.zsh [--check]

emulate -L zsh
setopt err_exit no_unset pipe_fail warn_create_global

case $#:${1-} in
  (0:) typeset -r check=0 ;;
  (1:--check) typeset -r check=1 ;;
  (*)
    print -u2 -r -- 'usage: zsh design/brand/export.zsh [--check]'
    exit 2
    ;;
esac

typeset -r self=${0:A}
typeset -r here=${self:h}
typeset -r root=${here:h:h} svg=$here/svg png=$here/png web=$here/web images=${here:h}/images
typeset -r preview=${here:h}/system/preview.html

# The two masters. Each one is drawn in the colour colourway.
typeset -r master_mark=$svg/mark/mark-colour.svg
typeset -r master_wordmark=$svg/wordmark/wordmark-colour.svg

# The brand colours, as the SVG sources write them.
typeset -r ink='#0E1A1D' paper='#F2F5F4' signal='#35C9D6' deep='#0A6F7A'

# The colour of the line of a guide, on an ink ground.
typeset -r guide_line='#3D5257'

# The colourways of the mark: the colour of its stroke and of its drop. The
# wordmark has the same colourways, and the dot of its i is its drop.
typeset -ra ways=(colour reverse mono-ink mono-paper)
typeset -rA way_stroke=(colour $ink reverse $paper mono-ink $ink mono-paper $paper)
typeset -rA way_drop=(colour $deep reverse $signal mono-ink $ink mono-paper $paper)

# The forms of the lockup: the box of each form, the place of the mark in it,
# and its colourways. The wordmark keeps the place that it has in its master.
typeset -ra forms=(horizontal stacked)
typeset -rA form_box=(horizontal '-144 8 352 102' stacked '-12 -99 224 211')
typeset -rA form_place=(
  horizontal 'translate(-152.8 -14.2) scale(1.08)'
  stacked 'translate(24.5 -126.25) scale(1.25)'
)
typeset -rA form_ways=(horizontal 'colour mono-ink reverse' stacked 'colour reverse')

# The clear space drawing: the reverse horizontal lockup on an ink ground,
# which fills the drawing's box. Its guide shows the clear space, half the
# x-height on every side.
typeset -r clear_box='-170 -22 408 162'
typeset -ra clear_frame=(${=clear_box})
typeset -r clear_title='Clear space round the horizontal lockup: half the x-height on every side'
typeset -ra clear_guide=(
  "<rect x=\"$clear_frame[1]\" y=\"$clear_frame[2]\" width=\"$clear_frame[3]\" height=\"$clear_frame[4]\" fill=\"$ink\"/>"
  "<rect x=\"-155.5\" y=\"-8.5\" width=\"379\" height=\"135\" fill=\"none\" stroke=\"$guide_line\" stroke-width=\"1.5\" stroke-dasharray=\"6 5\"/>"
  "<rect x=\"-155.5\" y=\"-8.5\" width=\"20\" height=\"20\" fill=\"$signal\" fill-opacity=\"0.3\"/>"
  "<rect x=\"203.5\" y=\"106.5\" width=\"20\" height=\"20\" fill=\"$signal\" fill-opacity=\"0.3\"/>"
)

# The construction drawing: the mark of the master, in paper on an ink
# ground, with its centre line and its drop in signal, on a grid of 6 units.
# Its guides and its points are its own, as the Geometry table of the README
# is: when they and the master differ, the master wins. They are drawn on the
# construction's box, which its ground and its grid fill from 0 0, where the
# box starts. So a master on another box stops the script.
typeset -r construction_title='Construction of the cybri mark on a grid of 6 units'
typeset -r construction_box='0 0 120 120'
typeset -r construction_grid=6 construction_grid_line='#1E2E32'
typeset -r construction_guides="<g fill=\"none\" stroke=\"$guide_line\" stroke-width=\"0.75\" stroke-dasharray=\"2 2\"><path d=\"M22 34L58 70M98 34L62 70\"/><circle cx=\"60\" cy=\"82\" r=\"15\"/></g>"
typeset -r construction_points="<g fill=\"$signal\"><circle cx=\"22\" cy=\"34\" r=\"1.5\"/><circle cx=\"98\" cy=\"34\" r=\"1.5\"/><circle cx=\"46\" cy=\"58\" r=\"1.5\"/><circle cx=\"74\" cy=\"58\" r=\"1.5\"/></g>"

# The mark of design/system/preview.html: the master at the preview's size,
# in the colours of the page's theme, between two marker comments.
typeset -r preview_begin='<!-- export.zsh writes this mark from the master mark -->'
typeset -r preview_end='<!-- the end of the mark that export.zsh writes -->'
typeset -r preview_size=56

# The 512 px icons: the master mark on a ground that fills the icon's box from
# 0 0, where the box starts. The ground has round corners, except on the
# square icon. The square icon keeps the mark inside the central 80%, for a
# platform that cuts its own shape.
typeset -r icon_box='0 0 120 120' icon_size=512x512 icon_corner=27
typeset -r round_place='translate(8.4 8.83) scale(0.86)'
typeset -r square_place='translate(18 18.35) scale(0.7)'

# The files in design/images follow the browser's theme: the colour forms on
# a light page, and the reverse forms on a dark page. Their colours are also
# attributes, so a viewer that reads no CSS shows the colour forms.
# cybri-logo.svg has the box of the master wordmark. cybri-mark.svg has a box
# that is cut close to the mark.
typeset -r theme_style="<style>.s{stroke:$ink}.d{fill:$deep}@media (prefers-color-scheme:dark){.s{stroke:$paper}.d{fill:$signal}}</style>"
typeset -r logo_size=432x204 close_mark_box='12 24 96 71' close_mark_size=192x142

# The sizes to export, in px.
typeset -ra mark_sizes=(48 64 128 256 512 1024)
typeset -ra small_sizes=(16 24 32)
typeset -ra small_icon_sizes=(16 32)
typeset -ra icon_sizes=(48 64 128 256 512 1024)
typeset -ra widths=(400 800 1600)

# The social image, and the width of the lockup on it.
typeset -r og_size=1200x630 og_lockup=640

# The source of the favicon, the drawn 16 px mark; the colours that the
# favicon takes on a dark browser theme; and the tag that the style goes in
# front of.
typeset -r favicon_source=$svg/mark/mark-colour-16.svg
typeset -r favicon_dark="<style>@media (prefers-color-scheme:dark){path{stroke:$paper}circle{fill:$signal}}</style>"
typeset -r title_tag='<title>'

# stop <reason>: stop the script with its reason, and with status 3, which
# the check never gives for a copy that differs.
stop() {
  print -u2 -r -- "export: $1"
  exit 3
}

# need <tool> <remedy>: stop if the tool is not on PATH.
need() {
  (( $+commands[$1] )) && return
  stop "$1 is not on PATH: $2"
}

# made <path>: say which file the script wrote.
made() {
  print -r -- "${1#$root/}"
}

# text_of <file>: the text of a source file. Stop if the script cannot read
# it.
text_of() {
  local text
  if [[ -f $1 && -r $1 ]] && text=$(<$1); then
    print -r -- "$text"
  else
    stop "cannot read ${1#$root/}"
  fi
}

# The files that the check found to differ from what the masters give.
typeset -a stale=()

# The name and the text of each file that the script makes from a master, in
# the order that it makes them. The script writes or checks the files only
# when each text is complete, so a stop leaves each file as it was.
typeset -a outs=() texts=()

# keep <out> <text>: keep the text of one file, to write or to check later.
keep() {
  outs+=("$1")
  texts+=("$2")
}

# put <out> <text>: write the text to the file, with a newline at its end.
# With --check, compare them, write nothing, and note a file that differs or
# is not there. A file that cmp cannot read stops the check.
put() {
  local -i differ=0
  if (( check )); then
    if [[ ! -e $1 ]]; then
      stale+=("${1#$root/}")
      return 0
    fi
    print -r -- "$2" | cmp -s - "$1" || differ=$?
    case $differ in
      (0) ;;
      (1) stale+=("${1#$root/}") ;;
      (*) stop "cmp cannot read ${1#$root/}: status $differ" ;;
    esac
    return 0
  fi
  mkdir -p -- "${1:h}" || stop "cannot make the directory of ${1#$root/}"
  print -r -- "$2" > "$1" || stop "cannot write ${1#$root/}"
  made "$1"
}

# to_png <out> <width> [<height>] < svg: one PNG from the SVG on standard
# input. With no height, the PNG keeps the drawing's shape.
to_png() {
  local out=$1 width=$2 height=${3:-}
  mkdir -p -- "${out:h}" || stop "cannot make the directory of ${out#$root/}"
  if [[ -n $height ]]; then
    rsvg-convert --width="$width" --height="$height" --output="$out" ||
      stop "rsvg-convert cannot write ${out#$root/}"
  else
    rsvg-convert --width="$width" --output="$out" ||
      stop "rsvg-convert cannot write ${out#$root/}"
  fi
  made "$out"
}

# recolour <stroke> <drop> < svg: a drawing in colour, with its stroke in
# <stroke> and its drop in <drop>. Only its two colours change.
recolour() {
  local text
  text=$(cat)
  if [[ $text != *$ink* || $text != *$deep* ]]; then
    stop "a drawing in colour is not drawn in ink $ink and signal deep $deep"
  fi
  text=${text//$ink/$1}
  text=${text//$deep/$2}
  print -r -- "$text"
}

# drawing <svg>: the drawing of a master, between its title and its end tag.
drawing() {
  local text
  text=$(text_of "$1")
  if [[ $text != '<svg '*'</title>'*'</svg>' ]]; then
    stop "${1#$root/} is not one svg element with a title"
  fi
  text=${text#*'</title>'}
  text=${text%'</svg>'}
  print -r -- "$text"
}

# box_of <svg>: the viewBox of an SVG file.
box_of() {
  local text
  text=$(text_of "$1")
  if [[ $text != *' viewBox="'* ]]; then
    stop "${1#$root/} has no viewBox"
  fi
  text=${text#*' viewBox="'}
  text=${text%%'"'*}
  print -r -- "$text"
}

# lockup <form> <stroke> <drop> <dot>: the drawing of a lockup. The mark has
# its stroke in <stroke> and its drop in <drop>, at the place of its form. The
# wordmark has its strokes in <stroke> and the dot of its i in <dot>.
lockup() {
  local mark wordmark
  mark=$(recolour "$2" "$3" <<< "$mark_drawing")
  wordmark=$(recolour "$2" "$4" <<< "$wordmark_drawing")
  print -r -- "<g transform=\"$form_place[$1]\">$mark</g>$wordmark"
}

# icon <ground> <corner> <place> <stroke> <drop>: the drawing of a 512 px
# icon, whose ground fills the icon's box. <corner> is the radius of the
# ground's corners, or empty for square corners.
icon() {
  local -a frame=(${=icon_box})
  local corner= mark
  if [[ -n $2 ]]; then
    corner=" rx=\"$2\""
  fi
  mark=$(recolour "$4" "$5" <<< "$mark_drawing")
  print -r -- "<rect width=\"$frame[3]\" height=\"$frame[4]\"$corner fill=\"$1\"/><g transform=\"$3\">$mark</g>"
}

# themed <drawing>: a drawing in colour, for the theme style. The element that
# draws the strokes takes class s, and the element that draws the drop takes
# class d.
themed() {
  local part text=
  for part in ${(s:<:)1}; do
    if [[ $part == *" stroke=\"$ink\""* ]]; then
      part=${part/ / class=\"s\" }
    elif [[ $part == *" fill=\"$deep\""* ]]; then
      part=${part/ / class=\"d\" }
    fi
    text+="<$part"
  done
  if [[ $text != *' class="s" '* || $text != *' class="d" '* ]]; then
    stop "a drawing in colour has no stroke in ink $ink or no drop in signal deep $deep"
  fi
  print -r -- "$text"
}

# paged <drawing>: a drawing in colour, in the colours of the page's theme:
# its strokes in the theme's text, and its drop in the theme's accent.
paged() {
  local text=$1
  if [[ $text != *" stroke=\"$ink\""* || $text != *" fill=\"$deep\""* ]]; then
    stop "a drawing in colour has no stroke in ink $ink or no drop in signal deep $deep"
  fi
  text=${text//" stroke=\"$ink\""/' style="stroke: var(--text)"'}
  text=${text//" fill=\"$deep\""/' style="fill: var(--accent)"'}
  print -r -- "$text"
}

# construction: the drawing of the construction of the mark, on the
# construction's box. Its thick stroke, its centre line, and its drop come
# from the master, which is one path and then one circle.
construction() {
  local -a parts=(${(s:<:)mark_drawing}) frame=(${=construction_box})
  local stroke_path circle d across= down= line
  if (( $#parts != 2 )) || [[ $parts[1] != 'path '*'/>' || $parts[2] != 'circle '*'/>' ]]; then
    stop "${master_mark#$root/} is not one path and then one circle"
  fi
  stroke_path="<$parts[1]" circle="<$parts[2]"
  d=${${stroke_path#*' d="'}%%'"'*}
  for (( line = construction_grid; line < frame[3]; line += construction_grid )); do
    across+="M$line 0V$frame[4]"
  done
  for (( line = construction_grid; line < frame[4]; line += construction_grid )); do
    down+="M0 ${line}H$frame[3]"
  done
  print -r -- "<rect width=\"$frame[3]\" height=\"$frame[4]\" fill=\"$ink\"/><g stroke=\"$construction_grid_line\" stroke-width=\"0.5\"><path d=\"$across\"/><path d=\"$down\"/></g>$construction_guides${${stroke_path//$ink/$paper}%'/>'} stroke-opacity=\"0.92\"/><path d=\"$d\" fill=\"none\" stroke=\"$signal\" stroke-width=\"0.75\"/>${circle//$deep/$signal}$construction_points"
}

# svg_file <out> <box> <size> <title> <drawing>: keep the text of one SVG
# file. <size> is <width>x<height> in px, or empty to leave the size to the
# box.
svg_file() {
  local out=$1 box=$2 size=$3 title=$4 drawing=$5 open
  open="<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"$box\""
  if [[ -n $size ]]; then
    open+=" width=\"${size%x*}\" height=\"${size#*x}\""
  fi
  keep "$out" "$open role=\"img\"><title>$title</title>$drawing</svg>"
}

# Each source is read, and each guard holds, before the script writes a file,
# so that a stop writes nothing.

# The drawn sources of the PNG files: the small marks, in each colourway, and
# the small icons. The check needs neither tool and none of these sources,
# because it makes no PNG file.
typeset -A small_mark=() small_icon=()
if (( ! check )); then
  need rsvg-convert "install librsvg"
  need magick "install ImageMagick 7"
  for size in $small_sizes; do
    art=$(text_of "$svg/mark/mark-colour-$size.svg")
    for way in $ways; do
      small_mark[$way-$size]=$(recolour "$way_stroke[$way]" "$way_drop[$way]" <<< "$art")
    done
  done
  for size in $small_icon_sizes; do
    small_icon[$size]=$(text_of "$svg/icon/icon-$size.svg")
  done
fi

# The drawings of the two masters. Each SVG file below that holds the mark or
# the wordmark takes its drawing from here.
mark_drawing=$(drawing "$master_mark")
wordmark_drawing=$(drawing "$master_wordmark")

# The guides of the construction are drawn on its box, so a master mark on
# another box stops the script.
mark_box=$(box_of "$master_mark")
if [[ $mark_box != "$construction_box" ]]; then
  stop "the guides of the construction are drawn on the box $construction_box, and ${master_mark#$root/} has the box $mark_box"
fi

# preview.html holds one begin marker, and one end marker after it, so the
# page has one place for the mark, and no old copy of it. The rest of the
# page is its own.
page=$(text_of "$preview")
rest=${page#*"$preview_begin"}
if [[ $page != *"$preview_begin"* || ${page%%"$preview_begin"*} == *"$preview_end"* ||
  $rest == *"$preview_begin"* || $rest != *"$preview_end"* ||
  ${rest#*"$preview_end"} == *"$preview_end"* ]]; then
  stop "${preview#$root/} does not hold one begin marker comment and, after it, one end marker comment round its mark"
fi

# The favicon is the drawn 16 px mark, with the colours of a dark browser
# theme in front of its title.
favicon=$(text_of "$favicon_source")
if [[ $favicon != *"$title_tag"* ]]; then
  stop "${favicon_source#$root/} has no $title_tag"
fi

# The other colourways of the master mark and of the master wordmark.
for master in "$master_mark" "$master_wordmark"; do
  for way in ${ways:#colour}; do
    art=$(recolour "$way_stroke[$way]" "$way_drop[$way]" < "$master")
    keep "${master%-colour.svg}-$way.svg" "$art"
  done
done

# The lockups. Lockup A puts cyan in one place, the mark's drop, so the dot
# of the i takes the colour of the strokes. Lockup B, alt-b, keeps the cyan
# dot on the i. It stays for reference only.
for form in $forms; do
  for way in ${=form_ways[$form]}; do
    art=$(lockup "$form" "$way_stroke[$way]" "$way_drop[$way]" "$way_stroke[$way]")
    svg_file "$svg/lockup/lockup-$form-$way.svg" "$form_box[$form]" '' cybri "$art"
  done
done
art=$(lockup horizontal "$way_stroke[reverse]" "$way_drop[reverse]" "$way_drop[reverse]")
svg_file "$svg/lockup/lockup-horizontal-reverse-alt-b.svg" "$form_box[horizontal]" '' cybri "$art"
art=$(lockup horizontal "$way_stroke[reverse]" "$way_drop[reverse]" "$way_stroke[reverse]")
svg_file "$svg/lockup/lockup-clear-space.svg" "$clear_box" '' "$clear_title" "${(j::)clear_guide}$art"

# The 512 px icons. The 16 and 32 px icons are drawn.
art=$(icon "$ink" "$icon_corner" "$round_place" "$paper" "$signal")
svg_file "$svg/icon/icon-512.svg" "$icon_box" "$icon_size" 'cybri app icon' "$art"
art=$(icon "$paper" "$icon_corner" "$round_place" "$ink" "$deep")
svg_file "$svg/icon/icon-paper-512.svg" "$icon_box" "$icon_size" 'cybri app icon, paper' "$art"
art=$(icon "$deep" "$icon_corner" "$round_place" "$paper" "$ink")
svg_file "$svg/icon/icon-signal-512.svg" "$icon_box" "$icon_size" 'cybri app icon, signal' "$art"
art=$(icon "$ink" '' "$square_place" "$paper" "$signal")
svg_file "$svg/icon/icon-square-512.svg" "$icon_box" "$icon_size" 'cybri app icon, square, for maskable use' "$art"

# The files in design/images.
box=$(box_of "$master_wordmark")
art=$(themed "$wordmark_drawing")
svg_file "$images/cybri-logo.svg" "$box" "$logo_size" cybri "$theme_style$art"
art=$(themed "$mark_drawing")
svg_file "$images/cybri-mark.svg" "$close_mark_box" "$close_mark_size" 'cybri mark' "$theme_style$art"

# The construction drawing, on the box of the master.
art=$(construction)
svg_file "$svg/story/mark-construction.svg" "$mark_box" '' "$construction_title" "$art"

# The mark of preview.html, between its two marker comments.
art=$(paged "$mark_drawing")
keep "$preview" "${page%%"$preview_begin"*}$preview_begin<svg width=\"$preview_size\" height=\"$preview_size\" viewBox=\"$mark_box\" role=\"img\" aria-label=\"cybri mark\">$art</svg>$preview_end${page#*"$preview_end"}"

# The favicon.
keep "$web/favicon.svg" "${favicon/$title_tag/$favicon_dark$title_tag}"

# Each text is complete, so the script writes or checks each file.
for (( i = 1; i <= $#outs; i++ )); do
  put "$outs[i]" "$texts[i]"
done

# The check ends here, because it makes no PNG file.
if (( check )); then
  if (( $#stale )); then
    print -u2 -r -- "export: each of these files is not what its master gives: ${(j:, :)stale}. Run zsh ${self#$root/} to write them."
    exit 1
  fi
  exit 0
fi

# png/ holds only what this script writes, so a source that is gone leaves
# no old PNG file behind.
if [[ $png != */design/brand/png ]]; then
  stop "$png is not the pack's png/ directory, so it is not removed"
fi
rm -rf -- "$png" || stop "cannot remove ${png#$root/}"

# The mark. Below 48 px each size is drawn: see svg/mark/mark-colour-16.svg,
# -24, and -32. The master mark is never scaled down to those sizes.
for way in $ways; do
  for size in $mark_sizes; do
    to_png "$png/mark/mark-$way-$size.png" "$size" "$size" < "$svg/mark/mark-$way.svg"
  done
  for size in $small_sizes; do
    print -r -- "$small_mark[$way-$size]" | to_png "$png/mark/mark-$way-$size.png" "$size" "$size"
  done
done

# The app icon. The 16 and 32 px icons are drawn, and the other sizes come
# from the master icon.
for size in $small_icon_sizes; do
  print -r -- "$small_icon[$size]" | to_png "$png/icon/icon-$size.png" "$size" "$size"
done
for size in $icon_sizes; do
  to_png "$png/icon/icon-$size.png" "$size" "$size" < "$svg/icon/icon-512.svg"
done
for kind in paper signal square; do
  to_png "$png/icon/icon-$kind-512.png" 512 512 < "$svg/icon/icon-$kind-512.svg"
done

# The wordmark and the lockups, at each width. The clear space drawing is a
# guide, not a logo, so it has no PNG file.
for source in $svg/wordmark/*.svg $svg/lockup/*.svg; do
  if [[ ${source:t:r} == lockup-clear-space ]]; then
    continue
  fi
  for width in $widths; do
    to_png "$png/${source:h:t}/${source:t:r}-${width}w.png" "$width" < "$source"
  done
done

# The web files.
mkdir -p -- "$web" || stop "cannot make ${web#$root/}"
magick "$png/icon/icon-16.png" "$png/icon/icon-32.png" "$png/icon/icon-48.png" "$web/favicon.ico" ||
  stop "magick cannot write ${web#$root/}/favicon.ico"
made "$web/favicon.ico"
to_png "$web/apple-touch-icon.png" 180 180 < "$svg/icon/icon-square-512.svg"
to_png "$web/icon-192.png" 192 192 < "$svg/icon/icon-512.svg"
to_png "$web/icon-512.png" 512 512 < "$svg/icon/icon-512.svg"
to_png "$web/icon-maskable-512.png" 512 512 < "$svg/icon/icon-square-512.svg"
rsvg-convert --width="$og_lockup" < "$svg/lockup/lockup-horizontal-reverse.svg" |
  magick -size "$og_size" "xc:$ink" png:- -gravity center -composite -depth 8 \
    -define png:exclude-chunk=date,time "$web/og-image.png" ||
  stop "rsvg-convert or magick cannot write ${web#$root/}/og-image.png"
made "$web/og-image.png"
