---
verblock: "2026-11-30T11:27:49Z:v1.3: ic - a master on another box stops export.zsh's construction"
---

# Cybri brand pack

![cybri](web/og-image.png)

## The idea

Cybri runs work on remote hosts for a coding agent, and sends back a short, honest result. On each host the work goes to cybrid, the cybri daemon.

The mark is a signal from the tower line: a beam and two arms at 45 degrees. Read it as a funnel, and it shows what Cybri does. A run goes in wide, its raw log stays on the host, and one drop comes home.

- **Verbs only.** An agent sends a verb that a person has read once, never a command line. The tower line sent its messages the same way, from a code book.
- **The log stays on the host.** Raw output stays where it ran, whole and sealed. What comes back fits a small budget, and says what it left out.
- **Cyan is the signal.** Cyan marks the drop: the one result that comes home. It never stands for a status.

The line for a site or a social card: "Run it there. Read it here."

### The story: the tower line

In July 1794 France opened its first line of signal towers, from Paris to Lille: fifteen towers over about 200 km. On each tower a beam and two arms made a signal, and the next tower read it through a telescope. Each arm had seven positions, 45 degrees apart.

Each signal was a number in a code book. The operators in the towers between the ends repeated each signal, and checked that the next tower repeated it too. They did not hold the code book, so they could not read what they sent. At its height the network had 556 stations over about 4,800 km.

| The tower line                                     | Cybri                                             |
| -------------------------------------------------- | ------------------------------------------------- |
| A code book of numbered signals                    | Verbs that a person read once                     |
| A tower on each hill                               | cybrid on each host: the Voice                    |
| An operator repeats the signal, and cannot read it | An erg (cywkr) runs its task, and decides nothing |
| Only the end stations hold the code book           | The Core, the model far away, does the inference  |
| The line of towers                                 | Fatline: ssh, with a forced command               |

The role words (the Core, the Voice, templar, erg, fatline, and comlog) come from the Hyperion novels. The brand uses them as words only, and takes no art from the books.

Coda, for the threat model: in 1834 two bond traders in Bordeaux paid an operator at Tours to put deliberate errors into the state's messages. The errors carried the Paris market down the line to an accomplice, and were then taken out. No law covered it, so the court could not convict them. A cybri host keeps its own policy, and reads a run's output as data.

`svg/story/tower-line.svg` draws the machine, and `svg/story/mark-construction.svg` draws the mark on its grid. Each drawing has its own ink ground, so it shows on any page.

### Why 45 degrees

The machine's arms moved in steps of 45 degrees. Every stroke of the mark and the wordmark is at 0, 45, or 90 degrees, so each stroke could be a position of the machine.

## Geometry

The mark, `svg/mark/`, on a 120 by 120 master:

| Part            | Value                                     |
| --------------- | ----------------------------------------- |
| Stroke (w)      | 12, which is 0.1 of the box, round caps   |
| Beam            | 0 degrees, 76 long                        |
| Arms            | 45 degrees in, 24 across, and 24 down     |
| Outlet          | 28 between the arm ends, 16 clear         |
| Drop            | 18 across, which is 1.5 w, in signal cyan |
| Fill of the box | 73% across, centred                       |

The wordmark, `svg/wordmark/`, is drawn, not typeset:

| Part                | Value                              |
| ------------------- | ---------------------------------- |
| x-height            | 40 units                           |
| Stroke              | 9, which is 0.225 of the x-height  |
| Corners             | cut at 45 degrees, 12 units        |
| Ascender, descender | 24 (the b), 22 (the y)             |
| The y               | arms at 45 degrees, a fork 16 down |
| The dot             | 11.2 across: the mark's drop       |

The strokes are monoline, at 0, 45, and 90 degrees only, with one weight and round ends. Each corner is cut at 45 degrees, as an arm of the machine would stand. The y forks at 45 degrees, as the mark's arms do. The wordmark is lower case only.

Below 48 px the mark has drawn forms at 16, 24, and 32 px (`svg/mark/mark-colour-16.svg`, `-24`, and `-32`). In them the strokes are heavier against the box, the outlet is wider, and the drop is larger, so the outlet stays open when the mark is rasterised.

## Colour

| Name        | Hex       | Use                                                                           |
| ----------- | --------- | ----------------------------------------------------------------------------- |
| Ink         | `#0E1A1D` | The ground, text on paper, and the mark on light grounds. 16.2:1 with paper   |
| Signal      | `#35C9D6` | The drop, and accents on ink. 8.8:1 on ink. 1.8:1 on paper, so never on paper |
| Paper       | `#F2F5F4` | Text and strokes on ink, and the light ground                                 |
| Signal deep | `#0A6F7A` | The drop, links, and labels on paper. 5.4:1 on paper, so it is safe for text  |

The contrast ratios are by WCAG 2.2.

Cybri is dark first: the reverse forms, on ink, are the primary forms.

Cyan is the brand's signal, not a status. Pass, fail, and the other statuses have their own colours, glyphs, and labels in the design system, `design/system/`. Cyan never means pass, and a skip never looks like a pass.

Type: Atkinson Hyperlegible Next for text, and Atkinson Hyperlegible Mono for verbs, logs, hashes, and results. Each character differs from the others: 0 from O, and 1 from l and I. That matters when a person checks a hash or a count by eye. Both fonts have an open licence, the SIL OFL.

## Which file to use

| Need                                                   | File                                                                                |
| ------------------------------------------------------ | ----------------------------------------------------------------------------------- |
| The primary logo                                       | `svg/wordmark/wordmark-reverse.svg` on dark grounds, `wordmark-colour.svg` on light |
| A logo that follows the browser's theme                | `design/images/cybri-logo.svg`                                                      |
| The symbol and the name together                       | `svg/lockup/lockup-horizontal-reverse.svg` or `-colour.svg`: lockup A               |
| Square slots: avatars, app stores, and social profiles | `svg/icon/icon-512.svg`                                                             |
| Print, a stamp, or an emboss in one colour             | `*-mono-ink.*` and `*-mono-paper.*`                                                 |
| The mark at 16 to 32 px                                | `png/mark/mark-*-16.png`, `-24`, and `-32`, from the drawn forms                    |
| A website                                              | everything in `web/`                                                                |

Lockup A puts cyan in one place: the mark's drop. The dot of the i goes to paper on ink, and to ink on paper, so two drops never stand side by side. Lockup B, `svg/lockup/lockup-horizontal-reverse-alt-b.svg`, keeps the cyan dot on the i. It stays for reference only.

Use a lockup only where a platform shows the symbol and the name together, eg a repository's social card. Elsewhere, use the wordmark.

The PNG files in `png/` follow the SVG files: the marks and the icons at their pixel sizes, and the wordmarks and the lockups at 400, 800, and 1600 px wide, on transparent grounds.

## Clear space and minimum size

- Clear space: half the wordmark's x-height on every side of the wordmark or a lockup. `svg/lockup/lockup-clear-space.svg` shows it.
- A horizontal lockup: at least 120 px or 30 mm wide.
- The wordmark alone: at least 64 px or 16 mm wide. Below that, use the mark alone.
- The mark: below 48 px, use the drawn 16, 24, or 32 px form nearest to the size. Never scale the master mark down to 16 px.

## Do not

- Close the outlet.
- Colour the drop as a status.
- Move the arms off 45 degrees.
- Rotate or skew the mark.
- Outline the strokes.
- Set the name in a font in place of the wordmark.

## Web

Copy `web/` to the site root, and put the lines of `web/head.html` in `<head>`:

```html
<link rel="icon" href="/favicon.ico" sizes="48x48" />
<link rel="icon" href="/favicon.svg" type="image/svg+xml" />
<link rel="apple-touch-icon" href="/apple-touch-icon.png" />
<link rel="manifest" href="/site.webmanifest" />
<meta name="theme-color" content="#0E1A1D" />
<meta property="og:image" content="/og-image.png" />
```

- `favicon.svg` is the 16 px mark. On a dark browser theme, its stroke changes to paper and its drop to signal. Look at it in a dark browser theme before a launch.
- `favicon.ico` holds the drawn 16 and 32 px icons, and the 48 px icon.
- `apple-touch-icon.png` is square and opaque, because iOS cuts its own corners.
- `icon-maskable-512.png` keeps the mark inside the central 80%, for a platform that cuts its own shape.
- `og-image.png` is lockup A, reverse, on ink, at 1200 by 630 px.

## Making the files

The master mark, `svg/mark/mark-colour.svg`, and the master wordmark, `svg/wordmark/wordmark-colour.svg`, are drawn by hand. They are the only files that hold the shapes of the mark and the wordmark. The drawn small marks, the drawn 16 and 32 px icons, and the story drawing of the machine, `svg/story/tower-line.svg`, are also drawn by hand.

`export.zsh` makes these SVG files from the two masters:

- the other colourways of the mark and the wordmark
- each lockup in `svg/lockup/`
- the 512 px icons in `svg/icon/`
- the construction drawing, `svg/story/mark-construction.svg`: the master mark on the drawing's own grid, guides, and points
- `cybri-logo.svg` and `cybri-mark.svg` in `design/images/`
- the mark of `design/system/preview.html`, between its two marker comments, in the colours of the page's theme

Then it makes every file in `png/`, and every file in `web/` but `head.html` and `site.webmanifest`. It needs `rsvg-convert` (librsvg) and `magick` (ImageMagick 7). It uses no Python. From the root of the repository:

```sh
zsh design/brand/export.zsh
```

`zsh design/brand/export.zsh --check` writes nothing. It fails, and names each file, when a file that the script makes from a master does not hold what the master gives. It makes no PNG file, so it needs neither tool. `tests/design.bats` runs it.

To change a drawing, edit its SVG file and run the script again. The script gives the same bytes on each run, so only a changed drawing changes its files.

- To change the shape of the mark or the wordmark, edit its master. The script then makes each colourway, lockup, and 512 px icon again, the construction drawing, the two files in `design/images/`, and the mark of the preview.
- Do not edit a file that the script makes from a master. The next run writes it again.
- The box, the title, and the ground of each file that the script makes from a master are in `export.zsh`. The place of the master in each file is there too. A new shape can need a new box or a new place.
- The drawn small marks are in colour only. The script makes their other colourways, and changes only their two colours.
- The Geometry table, and the guides and points of the construction drawing, give the measures of the mark for their reader. When they and the master differ, the master wins: change them to follow it. The guides are drawn on the construction's box in `export.zsh`, so a master on another box stops the script until the box and the guides follow it.
