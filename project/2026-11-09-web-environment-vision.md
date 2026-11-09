# The web environment: vision and first positions (2026-11-09)

A discussion between Ben and the main thread on 2026-11-09, recorded so the visual design and later planning have something to work from. **Status: a vision, not a plan. Nothing here is scheduled, and edition 1 stays the active work.** Each position below says whether Ben decided it, leans toward it, or has only heard it proposed. It supersedes the narrower backlog entry "A web-based LoadHigh editor and player" (`backlog.md`), whose premise the gbcli web spike overturned.

## What prompted it

gbcli's web spike (branch `spike/web` of `../gbcli`, `project/2026-11-09-web-spike-findings.md`, read on 2026-11-09) reports that gbcli's whole protocol handler, with SameBoy, builds for `wasm32-wasip1` and runs in a browser byte-identically to native, at about 800 fps in Chromium against 1,175 native, in a module of 1.99 MB gzipped with the CLI linked in; RGBDS's three tools build with Emscripten and add 0.35 MB gzipped. The commands that reproduce those figures are in that doc (▸ Figures, ▸ Size). They were not re-measured here. rgbgfx in wasm, Safari, Firefox and phones are untested there.

That raised the question of which repo owns a web-based development environment.

## The vision (Ben)

- **LoadHigh owns the web environment, and gbcli is a subset of it.** The LoadHigh language is opt-in. The asset editors (image, map, font, music) and the debugger are shared with the gbcli side. An assembly user who wants the features uses LoadHigh's editor; Ben ruled the naming is fine ("they'll understand the division").
- **The combined core is exposed through a JS API**, so others can build their own tools and front ends on it.
- **The core is agent-friendly in the way the CLIs are**, because an agent loop in JS may drive it, for example inside a Claude Artifact.
- **On top of the core: the world's best Game Boy development environment, and not low-code.** The asset editors are best in class as UI. The coding surfaces show what full vertical integration allows: autocomplete, contextual help, tight debugger integration, live patching.
- **100% local.** No server interaction; a static server can host it, ideally as a single HTML page. Ben is tempted by WebComponents throughout.
- **`ldh serve`** (name not settled; `gbcli serve` already means the protocol over stdio) opens the same environment linked to local files, with the front end in lockstep with the filesystem. The ROM runs and is debugged in the browser, not in the CLI process.

## Positions reached

### Ownership and repos

- **Decided (Ben): LoadHigh owns the environment.** This agrees with the code: `ldh` depends on gbcli's protocol crate and gbcli never depends on `ldh` (07 ▸ Rust workspace), so only the top of the stack can see both.
- **Leaning: the two repos stay separate.** What crosses the boundary flows one way, as asks of gbcli: its web readiness (the library entry point, the store trait and the RGBDS runner seam its spike recommends) and the shared editors' operations. The boundary is what keeps gbcli usable alone. Revisit only if those asks become what blocks work.

### The shape (proposed, not ruled)

Three layers and one seam:

1. **Core:** one JS API over wasm, shaped like gbcli's protocol: typed requests and typed results. If each op carries a schema, one source gives the CLI help, the TypeScript types and an agent's tool definitions.
2. **Components:** custom elements (a screen, a tile editor, a code editor), each usable alone on someone else's page.
3. **The environment:** a composition of those components.

The seam is the **workspace store**: browser storage behind the static page, the local folder behind `ldh serve`. Nothing else differs between the two.

**Proposed rule: no editor feature exists only in the UI.** Every editor action is a typed, serializable core op, so an agent can make the same edit and a person can watch it happen. For the shared editors those ops live in gbcli, so its CLI gets them too.

Single-file HTML is treated as a packaging option, not the architecture. A plain static host may not send the headers wasm threads need, so the design must not need threads.

### Assembly

Ben expects pure-assembly users are unlikely to arrive in a web IDE first, and would rather tempt them, or make dipping into asm from a LoadHigh project so pleasant that people do more of it. Proposed, and liked by Ben ("the live machine in the source: I love it"):

- **The assembler as the checker:** rgbasm in wasm on each edit, for true diagnostics and symbols. [I: the RGBDS research reports a tool run takes a few milliseconds in Node; not measured per keystroke or in a browser.]
- **Static facts in the margin:** bytes, cycles and flags per instruction; a running cycle total between labels; register bits on hover.
- **The live machine in the source:** current values on hover, lines run this frame, measured cycles as a heat map (gbcli's `measure`), "who wrote this address" (gbcli's write watch), rewind to that write. Live RAM, VRAM and sprite views; in a LoadHigh project, RAM shown by type (a pool as a table of actors).
- **From LoadHigh:** the `asm fn` with its `model` body (01 ▸ Asm escape hatch) checked live against its assembly, and a view of the assembly any statement compiles to, with cycles.

A pure-asm project gets nearly all of this without extra work.

### A person and a terminal agent sharing a session

Ben: this would be ideal. Positions:

- **Files:** under `ldh serve` the filesystem is the truth and the page is a conduit (Ben).
- **The machine:** it lives in the page. Because wasm and native runs are byte-identical, a session is copied, not shared: the agent asks, the page writes a checkpoint to disk through `serve`, and the agent works on its own copy natively. The reverse also holds: the agent writes a checkpoint and the page offers to load it. **Untested:** whether a SameBoy checkpoint made in 32-bit wasm restores in the 64-bit native build; replaying the recorded inputs is the fallback.
- **The channel between them** is the activity log below, not a general proxy. Proxying is needed only for an agent acting on the person's live machine, and can come later as a few narrow ops.

### The activity log

Ben proposed an append-only log in a shared format, after Jobs. What Jobs does, as read from its help (`job --help`, `job rebuild --help`, `job merge --help`, `job replicas`) and this repo's `.jobs/log/*.jsonl` on 2026-11-09 (its source was not read):

- Each replica appends only to its own file, so two writers never touch one file: no locks, no git conflicts.
- Every line has one envelope: `v, rep, seq, ts, actor, type, task, data`. `rep` is where it was written and `actor` is who did it.
- The log is the record; the database is a cache rebuilt by replaying all files in `(ts, rep, seq)` order, and a reconcile pass writes its repairs as ordinary events.

What carries over (proposed, with Ben's agreement on the points marked):

- **The envelope and one file per writer**, defined once in a small crate both repos depend on; each side's event types are its protocol ops. The page and the CLI are two replicas. This also avoids file locks, which the web spike found unsupported in wasm.
- **First use: coordination and activity** between page and agents ("snapshot please", "checkpoint written here", "opened this file, hit that breakpoint"). These events compact by age.
- **Second use: asset edits**, giving undo, per-edit attribution (person or agent) and op-level merging of concurrent edits on one machine.
- **Decided (Ben): the logs stay out of git, so the file is the record.** The asset file is what git tracks; every op writes the file at once; the log only explains and undoes. Deleting a log loses history and nothing else.
- **Decided (Ben): logs are compacted, bound to the last commit.** The log is the fine-grained history of uncommitted work. Each asset's log names the content hash it started from. When a file matches what is in `HEAD`, it becomes the new baseline and its old entries are dropped, lazily, on the next open; no git hook.
- **Decided (Ben): an outside change does not wipe history.** A file that matches neither its log nor `HEAD` was edited by another tool; the difference is recorded as one more edit, attributed to "outside", and undo can step over it. Ben accepted the cost (a replaced image stores about an image's worth of difference until the next commit): "these are small assets."
- **Decided (Ben): only the file types the environment cares about are tracked**, so a Photoshop file in the repo is never logged. The list of types is not written yet.
- **Not logged:** source text (the code editor and git cover it) and the running machine (one timeline; checkpoints are its currency).

Known costs: undo stops at the last commit; history and per-edit attribution do not travel with a clone; merges across machines fall to git, which favors text-friendly asset formats (`.yaff`, the parked `.pix`).

### The assistant

Ben wants an assistant inside the environment and has not thought it through. Proposed: the tool set is fixed, generated from the op schemas, and the model is a pluggable provider: the host's Claude inside an Artifact; whoever is in the terminal under `ldh serve`; the user's own key, kept in the browser, standalone.

### The code editor

Writing one from scratch is unreasonable (IME, accessibility, touch), so this is likely the one large dependency. Ben needs to see and test options before choosing: a bake-off of the same small LoadHigh editing demo on two or three candidates. Not scheduled.

## What it asks of present work (proposed, not ruled)

07 already rules that core crates do no I/O and that every verb is a typed library function. Five further constraints are cheap now, because `ldh-interp`, `ldh-oracle` and `ldh-assets` are still stubs:

1. **Harness transport:** `ldh-oracle` reaches gbcli through a transport (a subprocess or an in-process handler), not `gbcli serve` hard-wired.
2. **Project as data:** the core takes a set of paths and texts; directory walking stays in `crates/ldh`.
3. **Position queries:** the typed AST keeps types and resolutions for every name. The hoist already asks for this (leaf `Y4AjbJ`'s note); autocomplete needs the same facts.
4. **Interpreter state** can be snapshotted and restored, so rewind and live patching are not precluded.
5. **Wasm hygiene:** no panics on reachable paths (a panic aborts the module and loses what it holds), and new dependencies must build for `wasm32`, as gbcli's web-target ruling already says.

## Open

- Do the five constraints above become rulings?
- The log's format in detail: the envelope crate's home, the tracked file types, where the log files live, and how an "outside" difference is encoded per asset type.
- Whether a wasm checkpoint restores natively (a test in gbcli).
- How rich asm mode is at first, and whether a pure-asm project is a first-release project kind.
- The assistant's shape, and the provider seam.
- The code editor bake-off, and WebComponents with or without a small library.
- The verb's name.
- Visual design, which Ben wants before aligning further.
