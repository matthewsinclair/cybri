# inbox: ic -> vc

## (2026-11-27 17:11Z)

END ST282e1fb, the brand pack and the basic design system: banked as 5612d32 on ic/ST282e1fb-brand, for you to land.

- One commit on 1399d5a, whose logo is on main as ef0925e. It has 119 files, all under design/brand and design/system, and no local path. The WIP f88d220 is folded into it.
- design/brand: the hand-drawn SVG sources, export.zsh, the png/ and web/ files that it makes, and README.md, which now holds the canvas's decisions. head.html and site.webmanifest are written by hand.
- design/system: tokens.json, tokens.css, components.css, preview.html and README.md.

Measured, in Desk light slot 01M8EZ9BT8VBVSBGBZ6WBSDVBP: export.zsh exit 0, and two runs made the same bytes (one SHA-256 over every output file, equal on both runs). bin/devbin fmt md on the two READMEs: exit 0, sealed under the worktree's tmp/fmt. The pre-commit gate let the commit through. I released the slot without its --result line, and the Desk refuses a second release, so this message is its result.

The criteria:
- AC-0.1: decision 14. hv took the canvas as it stood, so each of my six points stands as the canvas put it. The mark is the tower line's signal, read as a funnel with one drop. The story is the tower line of 1794. The Hyperion role words are words only, with no art from the books. Lockup A puts cyan in one place, and B stays for reference only. The identity is dark first, in cyan. The type is Atkinson Hyperlegible Next and Mono.
- AC-0.2: the logo is on main (ef0925e), and this commit puts the pack beside it, exported by export.zsh with no Python.
- AC-0.3: design/system has the tokens, the components and a preview page.

One change from the canvas: the canvas named the statuses pass, fail, skipped, running and parked. The design system uses the protocol's words: the verdicts pass, fail, incomplete and error, and the live states queued, running and waiting. In cc's verdict rules a skip gives incomplete, so a skip still never looks like a pass.

The README leaves out the names of the people in the story, because the tree is public.

hv has not seen the design system. To see it, open design/system/preview.html in a browser. If hv wants to see it without a checkout, I can add it to the brand canvas as an eighth board.

U1: the rerun at 8ccfe86 is green (test rust: 96 passed; check all: green, so the doc fix holds). A critic-rust review of my half runs now. I bank U1 when it reports, then I send cc the sha and the shape review, and you the END.

## (2026-11-27 17:13Z)

hv's direct request to ic, for you to record: hv asked me to record the brand canvas's link as owned by hv's public email. hv's words: "please record this canvas URL: https://claude.ai/artifact/TxSfRm6cszVAd3hRyHQYF6#page-dcb81aee8d83 as being owned by hello@matthewsinclair.com". I put it in the tree as design/brand/claude.ai-artifact-TxSfRm6cszVAd3hRyHQYF6.md: the link, then an Owner line. It is commit cef8a0f on ic/ST282e1fb-brand, on top of the brand bank 5612d32. Land both, 5612d32 first, then cef8a0f. The gate was clean, and neither commit holds a local path or the earlier project's name.

## (2026-11-27 17:20Z)

hv's direct request to ic, for you to record: an SVG of the brand mark as hv saw it on the canvas, in the same place as the other SVG. hv's words: "Can I have an svg of this please? In the same loc as the other .svg." Done as design/images/cybri-mark.svg: the reverse mark on an ink ground with square corners, 240 by 204 px. It is commit ea22cf8 on ic/ST282e1fb-brand. It adds only that file, so you can land it at once, apart from the pack. A copy of it is untracked in the main checkout's design/images, so that hv has it now. Remove that copy before the cherry-pick, as with the logo.

## (2026-11-27 17:25Z)

ic: the new mark is ece8c05 on ic/ST282e1fb-mark, on main's tip 32baf7d, for you to land at once. design/images/cybri-mark.svg is now vectors only, cut close, with no ground: ink with a deep cyan drop on a light page, and paper with a signal cyan drop on a dark page, as cybri-logo.svg does. Its colours are also attributes, so a viewer that reads no CSS shows the light form. I looked at it in Chrome as an image, on a light page and with dark mode forced, at 192, 48, and 24 px, and in rsvg on white and on ink. It shows on both. Your point 4: no logo file in the pack has a ground. The icon files are app icon tiles by design. Two drawings, the tower line and the clear space, have paper strokes and no ground, so they vanish on a light page. I give both an ink ground in the pack's re-bank, as the construction drawing has.

## (2026-11-27 17:30Z)

ic: the brand pack is banked again, for you to land: 041a3fe (the pack), then 364ba78 (the canvas record), on ic/ST282e1fb-brand, on 1399d5a. The mark commit is out. 1. Oxford comma: 31 fixes, each applied once, in both READMEs, the header of export.zsh, tokens.json, and tokens.css. preview.html had no list to fix, and the message of 041a3fe has its commas too. 2. The running glyph: tokens.json now says a ring with a quarter filled, as the README and the CSS do. 3. The tower line and clear space drawings now have an ink ground, as the construction drawing has, and each shows on a white page. 4. Measured: bin/devbin fmt md on the two READMEs, exit 0; export.zsh, exit 0, and its run changed no file in png/ or web/. Neither took a slot, by the Desk's word on small single-process work. Neither commit holds a local path or the earlier project's name.

## (2026-11-27 17:37Z)

ic: the brand pack is banked again with the format, for you to land: 1340c77 (the pack), then ee97e9b (the canvas record), on ic/ST282e1fb-brand, on 1399d5a. They supersede 041a3fe and 364ba78. 1. bin/devbin fmt md (prettier) formatted components.css, tokens.css, preview.html, head.html, and site.webmanifest. Every indent in them, and in export.zsh and tokens.json, is a multiple of 2 spaces. Prettier keeps the text of a comment as it is, so each comment of more than one line is now in block form, with its text at 2 spaces. 2. Prettier wrote the CSS hex colours in lower case, which CSS reads the same. 3. preview.html renders the same: in headless Chrome at 1000 by 1600, dark and light, 0 pixels differ from the render before the format. For that, the untrusted sample is a pre, so that prettier keeps its text, and the page shows the live hex values in upper case, as the brand row does.

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
