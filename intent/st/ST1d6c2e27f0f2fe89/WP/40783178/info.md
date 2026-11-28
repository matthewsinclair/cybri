---
wp_id: WP-4078
title: Fatline: the client's module in cybrisvcs, cybrid bridge as the forced command, and the tree transfer
scope: S
status: Done
---

# WP-4078: Fatline: the client's module in cybrisvcs, cybrid bridge as the forced command, and the tree transfer

## Objective

Fatline's client side and the tree transfer. `cybrisvcs::fatline`'s client reaches a cybrid at its socket or through ssh, says `hello`, and calls one method at a time. `tree.have` and `tree.put` move a git bundle to a host in chunks on the same stream. `cybrid bridge`, the forced command, relays protocol lines to the local socket and runs nothing else.

## Plan

vc gave the go on 2026-11-27, in this order: serve (662b7cae) first, then parts 1 and 2 on main, then part 3 on U3's bank.

- Part 1, on main: the client in `cybrisvcs::fatline`. An endpoint is the local socket, or ssh with no remote command and with `--` before the destination. The client says `hello` first, and then sends one request line and reads its response, through `fatline::lines`. Its errors: the host's refusal with its kind, a stream that closes, an answer for another id, a version that cannot talk, a method that the host's hello did not name, and a line over the limit.
- Part 2, on main: in `model::tree`, `tree.have {repo, revs}` gives `{held}`, and `tree.put {repo, bundle, size, offset, data}` gives `{received, whole}`. `data` is base64, through one serde helper in wire. A chunk is at most 512 KiB, so its line fits. Two new error kinds: `chunk_out_of_order` and `bundle_refused`.
- cc signed the tree shapes with 5 rules. (1) A transfer is keyed by identity, repo, and digest, and another identity's put of the same digest starts a transfer of its own (threat model T10). (2) A grant that does not name the repo gets `not_allowed`, and a bundle larger than the free space gets `disk_low`. (3) The first chunk fixes the size, and a later chunk with another size gets `bundle_refused`. Each chunk has at least 1 byte and ends within the size, or it gets `invalid_params`. (4) A finished transfer keeps its answer, so a repeat of its last chunk still answers `{received: size, whole: true}`. (5) The host can drop a transfer that waits too long, and a later chunk then gets `chunk_out_of_order` with `received` 0. `whole: true` means that the bundle's revs are in the mirror.
- SHA-256 comes from U3's bank in cc's form: `sha2` 0.11 with default features off, `Sha256::of`, and a streaming form. If 4078 needs it first, ic adds it in that form and cc rebases U3.
- Part 3, on U3's bank: `cybrid bridge`, as an arm of cc's dispatch in cybrid's `main.rs`. It names the identity of its forced command in `hello`, and refuses a client's hello that names one. It relays one protocol line each way, refuses a line over the limit or a line that is not a JSON-RPC object, and runs nothing else.

## State

- vc's order of 2026-11-27: part 1 banks alone and first, over the local socket only, against its own criterion AC-40783178.2, because 5dcf and step 1 need it. Then part 2. The ssh endpoint and part 3 go with step 2.
- cc signed the shape for the tree methods on 2026-11-27 at 19:50Z: a second trait, `Mirror`, with `have` and `put`, and one function of `Answer` with a default, `fn mirror(&self) -> Option<&dyn Mirror> { None }`. A host with no mirror answers no tree method, so hello does not name `tree.have` or `tree.put`, and a call to either gets `method_not_found`. So 4078 and d0b9 land in either order.
- Part 1 is on main as 3fce3e8. AT-40783178.2 is green, and AC-40783178.2 is satisfied.
- Part 2: cc signed the tree shapes on 2026-11-27 at 20:21Z, with four rulings. `held` is a list: each rev of the call that the mirror holds, in the call's order. `BundleError` has four variants: `SizeChanged {first, size}`, `NotItsDigest`, `NotABundle {what: Untrusted}`, and `MissingBase {revs}`. Each refusal and each why has its next step, and `disk_low`'s next step becomes "call again when the host has more free space, or use another host". A Local caller's transfer is keyed by the name `local`.
- Part 2's work in progress is 3c36bc8 on `ic/4078-tree`, in worktree ic-4078, on main's 1fba9f4, and it is not yet built. It has `wire::base64` (over the crate base64 0.22, which the lock has), the kinds `chunk_out_of_order` (1011) and `bundle_refused` (1012), `model::tree` (`TreeHave`, `Held`, `TreePut` with its check of one chunk, `ChunkError`, `Receipt`, and `BundleError`), and `non_empty` in `model::calls`. Still to write: the two refusals with cc's next steps, the trait `Mirror`, `Answer::mirror()`, the routing (one `route_on`, with the mirror in `Route::Tree`), the fake as a `Mirror`, and the tests through serve. Ask vc for part 2's criterion. Rebase onto main's tip first: 5dcf's bank changes `fatline/testing.rs`.

## Acceptance

Acceptance Criteria for this work package are RENDERED into `ST1d6c2e2/acceptance.md`, under the `WP-4078` heading. THAT FILE IS A GENERATED VIEW -- a row authored there is discarded by the next sync. The contract is canon in the thread's model, and the verbs write it: `intent ac new` and `intent at new` mint a row, `intent ac edit` and `intent at edit` reword or re-cite one, and `intent ac satisfy|unsatisfy|descope|rescope|withdraw|reinstate` and `intent at green|red|na` move its state. This cover never restates them.

---

_Generated by Intent v3 from the thread canon. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
