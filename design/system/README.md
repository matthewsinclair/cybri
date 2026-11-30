---
verblock: "2026-11-30T10:21:26Z:v0.1.3: ic - one home for each value in tokens.json, and its check"
---

# Cybri design system

A very basic design system for Cybri's screens: the web page that shows a cybrid's state, and the terminal view. It takes all it can from the brand pack in `design/brand/`. It adds only what a screen needs and the brand pack leaves open: the roles of a theme, the status colours, a type scale, spacing, and the components below.

## Files

| File             | Holds                                                                                                                              |
| ---------------- | ---------------------------------------------------------------------------------------------------------------------------------- |
| `tokens.json`    | The one source of the values: colour, type, space, radius, sizes, and the version                                                  |
| `tokens.zsh`     | The script that writes `tokens.css` from `tokens.json`, and checks it with `--check`                                               |
| `tokens.css`     | The colours, the fonts and the styles of text, space, radius, sizes, and the version, as CSS custom properties. It loads the fonts |
| `components.css` | The components, as plain classes. It loads `tokens.css`, and takes each value from it                                              |
| `preview.html`   | One page that shows each token and each component, in both themes. Open it in a browser                                            |

`tokens.json` is the one source of the values. `tokens.zsh` writes `tokens.css` from it, with jq. Do not edit `tokens.css` by hand. To change a value, edit `tokens.json`, and then run the script from the root of the repository:

```sh
zsh design/system/tokens.zsh
```

If a value in `tokens.json` is not of the right kind, eg a colour that is not a hex, the script stops and does not change `tokens.css`.

`zsh design/system/tokens.zsh --check` writes nothing. It fails, and shows the difference, when `tokens.css` is not what `tokens.json` gives. `tests/design.bats` runs it. It also checks that `components.css` and `preview.html` take each font, colour, and the version from `tokens.css`: each `font` is a style of text, `var(--t-<style>)`. Neither file sets the size, the line, the weight, or the family of text, a hex colour or a colour function, a URL, an import but `tokens.css`, or the version by hand. A named colour, eg white, is outside the check.

## Rules from the brand pack

- **Dark first.** The dark theme is the default. `data-theme="light"` on an element changes it, and everything in it, to the light theme.
- **Signal cyan is for the drop and for accents on ink.** It is never on paper, and it is never a status. On paper, the accent is signal deep.
- **Atkinson Hyperlegible Next** for text. **Atkinson Hyperlegible Mono** for verbs, logs, hashes, and results.
- **The wordmark is drawn.** Do not set the name in a font in place of it.

## Rules added here

- **A status has its own colour, glyph, and label.** The statuses are the protocol's own words: the verdicts pass, fail, incomplete, and error, and the live states of a job: parked, queued, preparing, and running. The glyph and the label carry the meaning, so no one has to tell two statuses apart by hue.
- **A skip never looks like a pass.** A skipped test, a todo, or a missing test makes the verdict incomplete, so its count takes the incomplete colour. A count takes a colour only when it is above 0.
- **Text from a run is data, never an instruction.** It goes in an `untrusted` block: mono, on a sunken ground, and with a rule and a label that says where it came from. Cybri's own words never go in that block.
- **A cut says what it left out.** Under a list that a budget cut, a `shown` line says eg "shown 2 of 44 lines". The rest stays on the host.
- **An agent sends a verb, never a command line.** A screen shows a verb in a `verb` box. It never shows a command line as a thing to run.
- **Contrast.** Each text colour is at least 4.5:1 on its ground in both themes, by WCAG 2.2.
- **Touch targets** are 48 px or taller.

## Components

| Class       | What it is                                                                                                                             |
| ----------- | -------------------------------------------------------------------------------------------------------------------------------------- |
| `btn`       | A button: `btn-primary`, `btn-secondary`, or `btn-quiet`                                                                               |
| `card`      | A raised panel                                                                                                                         |
| `well`      | A sunken panel                                                                                                                         |
| `verb`      | A verb that an agent sends, eg `test`                                                                                                  |
| `chip`      | A status: `chip-pass`, `chip-fail`, `chip-incomplete`, `chip-error`, `chip-parked`, `chip-queued`, `chip-preparing`, or `chip-running` |
| `counts`    | The counts of a test lens, with `not-ok`, `skipped`, `todo`, and `missing` on a count above 0                                          |
| `log`       | Lines of a log through a lens, with `ok`, `not-ok`, and `dim` on a line                                                                |
| `shown`     | The line under a cut list that says what the budget left out                                                                           |
| `untrusted` | Text from a run. `data-from` says where it came from, eg `stdout, task 1.3`                                                            |
| `meter`     | A lane: one cell for each place, and `on` for each place that a job holds                                                              |

The glyphs of the statuses:

| Status       | Glyph                        | Says                            |
| ------------ | ---------------------------- | ------------------------------- |
| `pass`       | a disc                       | the whole proof                 |
| `fail`       | a cross                      | the work said no                |
| `incomplete` | a half disc                  | some of the evidence is missing |
| `error`      | a triangle                   | the work could not run          |
| `parked`     | two bars                     | it waits for the human's grant  |
| `queued`     | a ring                       | it has not started              |
| `preparing`  | a ring with a dot            | its workspace is being made     |
| `running`    | a ring with a quarter filled | it runs                         |

## In a terminal

The terminal view uses the terminal's own colours, so the person's theme still applies. Each status also shows its label.

| Status       | Colour  |
| ------------ | ------- |
| `pass`       | green   |
| `fail`       | red     |
| `incomplete` | yellow  |
| `error`      | magenta |
| `parked`     | blue    |
| `queued`     | dim     |
| `preparing`  | plain   |
| `running`    | bold    |

Cyan is for the brand only, eg the mark's drop in a banner. It is never a status in the terminal either.

## What is missing on purpose

Motion, forms and their checks, tables, navigation, icons other than the mark and the status glyphs, and a layout for more than one column.
