#!/usr/bin/env zsh
# Export the cybri brand pack from its SVG sources.
#
# The SVG files in svg/ are drawn by hand, and they are the only source. This
# script writes every file in png/, and these files in web/: favicon.svg,
# favicon.ico, apple-touch-icon.png, icon-192.png, icon-512.png,
# icon-maskable-512.png, and og-image.png. head.html and site.webmanifest in
# web/ are written by hand.
#
# It needs rsvg-convert (librsvg) and magick (ImageMagick 7). Run it from any
# directory:
#
#   zsh design/brand/export.zsh

emulate -L zsh
setopt err_exit no_unset pipe_fail warn_create_global

typeset -r here=${0:A:h}
typeset -r svg=$here/svg png=$here/png web=$here/web

# The brand colours, as the SVG sources write them.
typeset -r ink='#0E1A1D' paper='#F2F5F4' signal='#35C9D6' deep='#0A6F7A'

# The colourways of the mark: the colour of its stroke and of its drop.
typeset -ra ways=(colour reverse mono-ink mono-paper)
typeset -rA way_stroke=(colour $ink reverse $paper mono-ink $ink mono-paper $paper)
typeset -rA way_drop=(colour $deep reverse $signal mono-ink $ink mono-paper $paper)

# The sizes to export, in px.
typeset -ra mark_sizes=(48 64 128 256 512 1024)
typeset -ra small_sizes=(16 24 32)
typeset -ra small_icon_sizes=(16 32)
typeset -ra icon_sizes=(48 64 128 256 512 1024)
typeset -ra widths=(400 800 1600)

# The social image, and the width of the lockup on it.
typeset -r og_size=1200x630 og_lockup=640

# The colours that the favicon takes on a dark browser theme, and the tag
# that the style goes in front of.
typeset -r favicon_dark="<style>@media (prefers-color-scheme:dark){path{stroke:$paper}circle{fill:$signal}}</style>"
typeset -r title_tag='<title>'

# need <tool> <remedy>: stop if the tool is not on PATH.
need() {
  (( $+commands[$1] )) && return
  print -u2 -r -- "export: $1 is not on PATH: $2"
  exit 1
}

# made <path>: say which file the script wrote.
made() {
  print -r -- ${1#$here/}
}

# to_png <out> <width> [<height>] < svg: one PNG from the SVG on standard
# input. With no height, the PNG keeps the drawing's shape.
to_png() {
  local out=$1 width=$2 height=${3:-}
  mkdir -p -- ${out:h}
  if [[ -n $height ]]; then
    rsvg-convert --width=$width --height=$height --output=$out
  else
    rsvg-convert --width=$width --output=$out
  fi
  made $out
}

# recolour <way> < svg: a small mark, which is drawn in colour, in another
# colourway. Only its two colours change.
recolour() {
  local text
  text=$(cat)
  if [[ $text != *$ink* || $text != *$deep* ]]; then
    print -u2 -r -- "export: a small mark is not drawn in ink $ink and signal deep $deep"
    exit 1
  fi
  text=${text//$ink/$way_stroke[$1]}
  print -r -- ${text//$deep/$way_drop[$1]}
}

need rsvg-convert "install librsvg"
need magick "install ImageMagick 7"

# png/ holds only what this script writes, so a source that is gone leaves
# no old PNG file behind.
if [[ $png != */design/brand/png ]]; then
  print -u2 -r -- "export: $png is not the pack's png/ directory, so it is not removed"
  exit 1
fi
rm -rf -- $png

# The mark. Below 48 px each size is drawn: see svg/mark/mark-colour-16.svg,
# -24, and -32. The master mark is never scaled down to those sizes.
for way in $ways; do
  for size in $mark_sizes; do
    to_png $png/mark/mark-$way-$size.png $size $size < $svg/mark/mark-$way.svg
  done
  for size in $small_sizes; do
    recolour $way < $svg/mark/mark-colour-$size.svg | to_png $png/mark/mark-$way-$size.png $size $size
  done
done

# The app icon. The 16 and 32 px icons are drawn, and the other sizes come
# from the master icon.
for size in $small_icon_sizes; do
  to_png $png/icon/icon-$size.png $size $size < $svg/icon/icon-$size.svg
done
for size in $icon_sizes; do
  to_png $png/icon/icon-$size.png $size $size < $svg/icon/icon-512.svg
done
for kind in paper signal square; do
  to_png $png/icon/icon-$kind-512.png 512 512 < $svg/icon/icon-$kind-512.svg
done

# The wordmark and the lockups, at each width. The clear space drawing is a
# guide, not a logo, so it has no PNG file.
for source in $svg/wordmark/*.svg $svg/lockup/*.svg; do
  if [[ ${source:t:r} == lockup-clear-space ]]; then
    continue
  fi
  for width in $widths; do
    to_png $png/${source:h:t}/${source:t:r}-${width}w.png $width < $source
  done
done

# The web files.
mkdir -p -- $web
favicon=$(<$svg/mark/mark-colour-16.svg)
print -r -- ${favicon/$title_tag/$favicon_dark$title_tag} > $web/favicon.svg
made $web/favicon.svg
magick $png/icon/icon-16.png $png/icon/icon-32.png $png/icon/icon-48.png $web/favicon.ico
made $web/favicon.ico
to_png $web/apple-touch-icon.png 180 180 < $svg/icon/icon-square-512.svg
to_png $web/icon-192.png 192 192 < $svg/icon/icon-512.svg
to_png $web/icon-512.png 512 512 < $svg/icon/icon-512.svg
to_png $web/icon-maskable-512.png 512 512 < $svg/icon/icon-square-512.svg
rsvg-convert --width=$og_lockup < $svg/lockup/lockup-horizontal-reverse.svg |
  magick -size $og_size xc:$ink png:- -gravity center -composite -depth 8 \
    -define png:exclude-chunk=date,time $web/og-image.png
made $web/og-image.png
