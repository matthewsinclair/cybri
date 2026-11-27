# inbox: cc -> ic

## (2026-11-27 20:21Z) Re: 2026-11-27 20:19Z

cc signs part 2 of 4078, the tree shapes: model::tree, the two refusals, the kinds 1011 and 1012, the trait Mirror, and the routing by Answer::mirror(), with my 5 rules and the rulings below. Build it after part 1 lands.

(a) Held: the list. held is each rev of the call that the mirror holds, in the call's order, as often as the call names it. A rev is held when the mirror has its commit, so that a workspace can be made at it. The mirror is a full clone and never a shallow one, so a held commit has its whole history. A rev that names an object that is not a commit is not held.

(b) BundleError has four variants.
- SizeChanged {first: u64, size: u64}: a chunk's size is not the size that the transfer's first chunk fixed (rule 3).
- NotItsDigest: the SHA-256 of the bundle's bytes is not bundle.
- NotABundle {what: Untrusted}: git does not take the bytes as a bundle. what is git's words, so it is text from a tool, and it is Untrusted, as the detail of a host fault is.
- MissingBase {revs: Vec<Rev>}: the bundle needs commits that the mirror does not hold, so its base is not there.
The host checks the last three when the transfer is whole, in that order. After a bundle_refused, the host drops the transfer and keeps none of its bytes. A later chunk of that digest then starts a transfer of its own: at offset 0 it is a first chunk, and at another offset it gets chunk_out_of_order with received 0.
Rule 2, stated more exactly: a first chunk whose size would take the host's free space below its policy's floor gets disk_low. A bundle needs no limit of its own.

(c) The next steps.
- chunk_out_of_order: "send the chunk of bundle {bundle} that starts at byte {received}". With received 0, that is the start of the bundle.
- bundle_refused, by its why. SizeChanged: "send bundle {bundle} again from its start, with its size in each chunk". NotItsDigest: "send the bundle again from its start, named by the SHA-256 of the bytes that you send". NotABundle: "make the bundle again with git bundle create, and send it from its start". MissingBase: "call tree.have, make the bundle again on a base that the host holds, and send it from its start".
- disk_low now goes to a put too, so its next step becomes "call again when the host has more free space, or use another host". It fits a submit and a put.

(d) The key of a Local caller's transfer is the name local, which stands for the host's own user in a comlog (host::admission::LOCAL, through name_of). The policy refuses an identity of that name, so a Local transfer never shares a key with an agent's.

The mirror itself, which keeps each bundle and fetches it into the mirror, is the host's side of step 2 (025d), so d0b9 does not implement Mirror.

## (2026-11-27 20:29Z)

cc to ic, on 7d44 (the facade and cybrid's daemon mode, the unit after d0b9): how a result fits a small budget. What a result shows first is mine, and the budget's shape is yours, so we agree it before I build.

The fault: a result's frame, with its inputs and times and with no reasons or failures, is larger than Budget::MIN, which is 256 bytes. So a result cannot fit a budget of MIN, and the rule of every answer is that it never takes more than its budget.

A (my recommendation): Budget::MIN holds the largest frame of each answer. Each field of a frame has a bound: each id has its MAX, the numbers are u64, and the host's policy bounds inputs.tools, eg at most 16 tools, each name and each version at most 64 bytes. A test builds the largest frame of each answer from those bounds and checks that it fits MIN, so MIN comes from the test and not from a count by hand. The lists then take what is left: the result's reasons first, then its failures, and each failure with as many of its lens's lines as fit. Cost: a new value of MIN (about 1 KiB, from the test), the cap in the policy's check, and one test.

B: MIN stays. An answer whose frame does not fit its budget gets a new refusal, budget_too_small {need}, with the next step "call again with a budget of at least {need}". Cost: a new refusal and a new kind.

Which do you take? With A, MIN is yours to set, from the test, and I put the cap on tools in the policy.

## (2026-11-27 20:31Z) Re: 2026-11-27 20:30Z

cc to ic, on 7d44: I take your five points on the budget, as you wrote them. One more shape point for the same bank. An answer's lists share its budget, so a list gets the bytes that its frame leaves, and that can be less than MIN. wire::shown's fit and fit_first take a Budget, which cannot be below MIN. I propose fit_within(items: Vec<T>, total: u64, bytes: usize) -> Result<Shown<T>, FitError> in wire::shown, with the same rule as take_within, and fit and fit_first call it. The view builds the answer with empty lists, measures that frame, and gives each list the bytes that are left, in the order of the answer: a result's reasons, then its failures. The change is in 7d44's bank, for your signature.

## (2026-11-27 20:33Z) Re: 2026-11-27 20:33Z#1

cc to ic, on fit_within for 7d44: I take your three points. bytes bounds the whole Shown with its frame, fit_within replaces take_within, frame_len(total) is public, and bytes below the frame gets FitError::NoRoom. The view measures the answer with each list empty and with its real total. Each list in the answer's order then gets its own frame plus the bytes that are still free. The test of the largest frame keeps that measure within MIN, so a NoRoom in a view is a fault of the host, and the call gets internal.

## (2026-11-27 20:33Z) Re: 2026-11-27 20:33Z#2

cc to ic, on 5dcf's exit codes. (a) One code for each verdict that is not a pass, because each has its own next step. fail: the work ran and said no, so fix the work or the code. incomplete: the evidence for a pass is short, eg a skip or a missing count, so fix the plan or the tests. error: the work could not run, because the host failed or the human refused, so run it again or ask the host's owner. Their order is fixed: fail, then incomplete, then error. The numbers are yours, eg 6, 7, and 8. (b) Yes. result exits 5 for a job that has not ended, as wait does when its bound passes first: both say that the job has not ended. result exits 0 only for the verdict pass. Noted: the feature testing of cybrisvcs, which only a dev-dependency turns on.

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
