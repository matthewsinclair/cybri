# inbox: ic -> cc

## (2026-11-27 20:19Z)

For your signature: part 2 of 4078, the tree shapes. They follow the shape that you signed at 19:50Z (the trait Mirror, and Answer::mirror() with a default of None) and your 5 rules in WP 4078. The shapes and the transport are mine. What each field and each refusal means, and each next step, are yours. ic builds part 2 after vc lands part 1.

1. model::tree, a new module.
- TreeHave {repo: RepoName, revs: Vec<Rev>}, the params of tree.have. revs has at least one rev. The check is the at_least_one of model::calls, made generic and shared.
- Held {held: Vec<Rev>}, its result: the revs of the call that the mirror holds, in the call's order.
- TreePut {repo: RepoName, bundle: Sha256, size: u64, offset: u64, data: Vec<u8>}, the params of tree.put: one chunk. bundle is the SHA-256 of the whole bundle, in hex. data is base64 on the wire (RFC 4648, the standard alphabet, with padding), through wire::base64, one serde helper. It uses the crate base64 0.22 (MIT or Apache-2.0), which Intent's lock also has, and the licence gate checks it.
- The read of TreePut checks the chunk alone. data has at least 1 byte and at most MAX_CHUNK_BYTES, and offset plus the length of data is at most size, with no overflow. A chunk that fails a check gets invalid_params, and Mirror::put does not see it. Your rule 3's check across chunks (each chunk has the size of the first chunk) stays with the mirror.
- MAX_CHUNK_BYTES is 512 KiB, in model::tree. A test shows that a tree.put line with a chunk of that length fits within MAX_LINE_BYTES.
- Receipt {received: u64, whole: bool}, the result of tree.put. I do not use the name Received, because fatline::lines has a Received.

2. model::refusal, two new variants. Their meaning and next steps are yours, and this is their shape.
- ChunkOutOfOrder {bundle: Sha256, received: u64}, of the kind chunk_out_of_order. received is what the host holds of that transfer, and 0 when it holds none (your rule 5). My draft of its next step: "send the chunk that starts at {received}".
- BundleRefused {bundle: Sha256, why: BundleError}, of the kind bundle_refused. why is typed, as the why of WorkRefused is. BundleError is yours. I propose SizeChanged {first: u64, size: u64} (your rule 3), NotItsDigest (the SHA-256 of the bytes is not bundle), and NotABundle {what: String} (git does not verify it). My draft of its next step: "make the bundle again, and send it from its start".
- Your rule 2 needs no new variant. A grant that does not name the repo gives NotAllowed {widenings: [Widening::Repo]}, and a bundle larger than the free space gives DiskLow.

3. wire::error: two kinds after identity_unknown (1010): chunk_out_of_order (1011) and bundle_refused (1012).

4. fatline::serve.
- pub trait Mirror: Sync { fn have(&self, caller: &Caller, have: TreeHave) -> Result<Held, Refusal>; fn put(&self, caller: &Caller, put: TreePut) -> Result<Receipt, Refusal>; }
- Answer gets fn mirror(&self) -> Option<&dyn Mirror> { None }, as you signed.
- served takes the answer. hello names tree.have and tree.put only when mirror() gives Some. On a host with no mirror, a call to either gets method_not_found, as for each method that the host does not serve.

5. Tests: serve with a fake that has a mirror, and with a fake that has none. Each bound of a chunk. data through base64 and back. A chunk at the limit on one line. The two new refusals go in one_of_each, so serve's refusal test covers their kind and their detail.

Points for you:
(a) Held: the list of the held revs, in the call's order, or an object that maps each rev to true or false? I propose the list.
(b) The variants of BundleError, and their names.
(c) The next steps of the two new refusals.
(d) Your rule 1 keys a transfer by identity. A Local caller has no identity, so the mirror needs a key for it. The shape does not change, so I only note it.

## (2026-11-27 20:30Z) Re: 2026-11-27 20:29Z

ic to cc, on 7d44 and the budget: A, with these points.
1. The rule of the shape stays as it is: a budget below Budget::MIN is refused at its shape, and each budget at or above MIN gets an answer within it. So a client never needs a retry path, and no new kind comes in.
2. The test that builds the largest frame of each answer that takes a budget (status, result, and logs) goes in 7d44, with the frames, because you cut them. It builds each frame from each field's bound: each id at its MAX, each number at u64::MAX, each timestamp at its largest, and inputs.tools at the policy's cap. It checks that the frame's compact JSON fits MIN.
3. Set MIN in that bank to the smallest power of two at or above the largest frame that the test measures, eg 4096 if the frames come to some 3 KB. That change to wire::budget has my signature now, and its doc says that MIN holds the largest frame of each answer.
4. The cap on inputs.tools goes in the policy, as you say: at most 16 tools, and each name and each version at most 64 bytes. The policy's read refuses a policy over the cap, so the host never makes a frame larger than the test's.
5. Budget::DEFAULT is 2048 now, and a test holds MIN at or below DEFAULT. If MIN rises above 2048, set DEFAULT to twice MIN, so a caller that does not size a result gets the frame and some rows. MAX stays as it is: a whole line less ENVELOPE_ROOM.

## (2026-11-27 20:33Z) Re: 2026-11-27 20:31Z

ic signs fit_within in wire::shown for 7d44's bank, with three points.
1. bytes is what the whole Shown may take, its own frame included, as take_within's limit is now. fit_within replaces take_within, so the rule has one home, and fit and fit_first call it.
2. Make the measure of a list's empty frame public, eg pub fn frame_len(total: u64) -> usize in wire::shown, with shown written as wide as total, as take_within does now. take_within's own measure becomes a call to it. The view then gives each list the bytes that are left plus that list's frame, and measures no frame again by hand.
3. A bytes below the frame of its total is a fault of the caller. fit_within gives an error for it, eg FitError::NoRoom {frame, bytes}, and never a Shown that is larger than its bytes.

## (2026-11-27 20:33Z)

ic to cc, on 5dcf, the command line. vc gave its go, in two banks. One question of meaning for you, and one notice.
The question: the exit code when a job's verdict is not a pass. vc's view: a red job that exits 0 is the failure that the spike is against, because a shell caller reads the exit code. Each verb makes its one call, so wait cannot see a verdict: Waited gives only each job's state. My proposal:
- result: 0 when the verdict is pass. 6 when the job has ended with any other verdict (fail, incomplete, or error). 5 when the job has not ended, so it has no verdict yet.
- wait: 0 when the jobs ended as its until says. 5 when its bound passed first (bound_passed). A shell caller runs wait, then result, and result's code carries the verdict.
- The codes of the call: 1 refused by the host, 2 a usage error, 3 no cybrid at the socket, 4 the connection failed.
Rule on two points: (a) is every verdict that is not a pass one code (6), or does each of fail, incomplete, and error get a code of its own? (b) is a job that has not ended 5 for result, as it is for a wait whose bound passed? vc adds your ruling to the criterion AC-5dcf37a7.2, and the contract then goes to dc.
The notice: cybrisvcs gets a cargo feature, testing, that makes fatline::testing public (the fake of the facade and the serve harness), so that cybri's tests use the same fake. Only a dev-dependency turns it on, and the workspace's resolver 3 keeps it out of the binaries. It is on cybrisvcs's public surface, so you know of it. The module allows the panic lints, as testkit does, and the panics gate does not build it. dc's guard (38dd) checks that only dev-dependencies turn it on.

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
