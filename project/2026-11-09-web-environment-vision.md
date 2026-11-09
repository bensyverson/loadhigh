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

## The environment's design

Added later the same day, from the second half of the discussion.

### The organizing idea

**Liked (Ben): the game is always running, and everything else is a lens on it.** The Game Boy screen is the center of the product, not a panel opened after a build. Ben: "I love the game-oriented canvas", and "I love the idea of making the running game itself directly editable." He also does not want to overwhelm people.

- Edits land in the running game, on the interpreter first with the ROM rebuilt behind it.
- One timeline under everything: runs are deterministic, so a scrubber can rewind the game and every view follows it.
- The two executors stay mostly hidden; the page says which one is showing and speaks up when they disagree.

### Navigation: zoom, don't switch (proposed)

Ben asked how levels and states are managed, what the navigation philosophy is, and how people see the big picture, noting GB Studio's scene-oriented infinite canvas. Proposed: three zoom levels with a breadcrumb (*Game ▸ Play ▸ Player*).

- **Game:** every scene as a thumbnail, joined by its `goto` arrows, plus the map collection, because levels are often data and not scenes (a 50-level Sokoban is one scene and a table of maps).
- **Scene:** the whole map with its actors; the Game Boy screen is a camera rectangle moving over it while the game runs. It has two faces: **as designed** (the starting arrangement) and **as running** (the live moment).
- **Thing:** one actor, tile or message, with its code, live state and pixels.

Unlike GB Studio's canvas, none of this is drawn by hand: it is derived from the code the checker already understands, so it cannot go stale. While the game runs the view can follow it from scene to scene.

**Bookmarks** answer "different states": a named moment (a checkpoint) to jump back to. Keeping a bookmark valid after the code changes is unsolved, and is the hard technical problem behind the always-running idea.

### Every view is a projection of the files (proposed)

Some projections are editable: the text view rewrites strings in the source, the scene canvas rewrites a placement. The code stays the truth; this is what separates the environment from low-code.

- **A text view** (Ben's idea, after GB Studio's script view, for text-heavy games): every line in the game, drawn in the real font in the real message box, so overflow and line breaks show while typing. LoadHigh's `messages`, `say` and templates are its material.
- **Workspaces by craft:** Code, Art, Map, Sound, Debug. Sound holds two editors, songs and effects, as the language separates `song` from `sfx`. One map editor covers levels and full-screen pictures, since the hardware background is always a tilemap; whether "Map" is the right label is open.
- **Calm by default:** while the game runs, the page shows the game and one lens; pausing makes everything on screen clickable. A workspace appears once the project has that kind of asset.

### Poke and change

**Decided (Ben): "poke vs change" is the concept.** A poke alters the live game, is temporary and is gone on restart. A change is written to files. The difference must be visible at all times.

**Leaning: no global Edit and Run modes.** Ben raised them; the counter-proposal, which he did not object to, is that the kind of edit follows from what is touched. Definitions (tiles, maps, code, text, where an actor starts) live in files, so editing one is a change, shown in the running game at once. State (where an actor is now, the score) lives in the machine, so editing it is a poke; as Ben put it, state can be edited live but not authored. The one ambiguous surface, an actor on the scene canvas, is settled by the Scene level's two faces. Two additions cover what modes are good for: **try it** (a definition edit made temporary on purpose) and **keep** (a poke or trial promoted afterward from the activity log: a trial tile becomes an edit, a state poke becomes a bookmark or a test's setup line). Global modes are the fallback if people cannot tell the two apart.

### The live view and the scene view

**Decided (Ben): the scene view is for authoring; the live view is for finding and touching up.** The live view draws state, which only sometimes traces back to a definition: a tile is shared by many cells, the game may have changed the map since the scene began, and layers overlap. Its three jobs, in order of confidence:

1. **Point and go.** **Decided (Ben):** hovering or clicking an entity highlights it and its definition without navigating; command-click navigates to the code definition; command-click in the code editor behaves the same way.
2. **Touch-ups where the source is certain:** a message's text first, then a tile's pixels (saying how many places use it), then map cells. Where an edit cannot be traced to a definition, the page says so and offers a poke; it does not guess.
3. **Pokes,** always available.

The live view grows no selection tools or palettes of its own. The scene view may show live actors over the authored map.

### Layout, audience and tone

- **Decided (Ben): the file browser lives in a hideable sidebar.** People navigate by scenes and things first; files are one step away, and stay visible to agents and git.
- **Decided (Ben): project state is persisted**, so a returning user lands where they left off. A newcomer will likely open a sample project and should land somewhere rational and not intimidating.
- **Leaning (Ben): the assistant sits in a right-side pane**, so what it is doing can be seen; he notes some tools put it on the left, and that its placement needs more thought.
- **Tone (Ben):** not too technical in feel, and not so bubbly that coders think it is not serious.
- **The debugger is its own effort** (Ben), if it is to match gbcli's debugging. gbcli's capabilities already arrive through its protocol; what is new is the interface and the LoadHigh source-level layer, including what "step" means for a script that waits across frames.
- **Asset editors need mockups** (Ben).

### First mockups

**Decided (Ben): the environment has tabs.** The first sketch had none, reaching each editor by pointing at a thing or opening a file; Ben: "I do think we need the tabs." The sketches use Game, Code, Art, Map, Sound and Debug; the set and the names are not settled, and Debug is not drawn.

- **Game Board.** The scene canvas with the Game Boy screen as a camera rectangle, a lens on the selected actor, the assistant on the right and the timeline below.
- **Code Board.** The editor with live values beside variables, a problem with its fix, a completion list with help, and the selected actor's live state.
- **Art Board.** A pixel editor for one sprite frame, its frames, the four shades and where the sprite is used.
- **Map Board.** The tilemap with a grid, the camera's position as a dashed box, and the tileset.
- **Sound Board.** A song as a left-to-right piano roll for one channel, another channel shown faintly behind it, a drum lane for the noise channel, instruments and the effects list.

**Decided (Ben): the song editor is a left-to-right piano roll,** which he finds more intuitive than a tracker's pattern grid and which GB Studio does well. The first Sound sketch was a pattern grid and was replaced.

Five boards share one shell: the hideable file sidebar, the tabs, and the timeline under everything. The editor tabs keep the running game in view at the top of the right-hand panel and hide the assistant behind a button. The design file is `project/mockups/web-environment.umbra`, made with `woodcase`. No pictures are committed (Ben: the design file is enough); render a board with `woodcase shot project/mockups/web-environment.umbra "<Tab> Board" --out <png>`. They are first sketches for reaction, not agreed designs. The map is blocks standing in for tiles, and the code, file names and file extensions in them are illustrative, not checked against the language.

Questions the sketches raise: whether Map and the Game tab's "as designed" face are one surface or two, since both show the same map; whether the assistant stays open beside the editors; and whether the running game belongs in every tab at this size.

### Keeping state across a code change (proposed)

Ben asked what it would take to reload a rebuilt ROM into the same equivalent state, "almost like Swift's binary ABI compatibility". gbcli today restores a checkpoint into a rebuilt ROM and refuses when symbols moved under the saved program counter or return addresses (gbcli `project/2026-11-06-plan.md` ▸ Sessions and checkpoints, read 2026-11-09; its behavior was not run here). Proposed for LoadHigh, as a direction and not a design:

- **Describe the layout and migrate, rather than freeze it.** Swift needs a stable ABI because the two sides are built apart. Here one compiler builds both the old and the new program, so each build can emit its layout and the tool can carry typed state across by name: an unchanged variable is copied to its new address, a new one takes its initial value, a removed one is dropped, one whose type changed is reset. Freezing the layout would tie the optimizer and bank fitting for nothing.
- **Swap only at a tick boundary,** where no script is mid-statement, which removes the stale program counter problem gbcli guards against.
- **Scripts resume by identity.** A waiting script's resume point needs an identity that survives a rebuild. A script whose body is unchanged resumes where it waited; a changed one restarts, and a scene whose shape changed restarts as a whole.
- **The interpreter first.** Its state is already typed values, so migration there is the simple case; the ROM receives the same typed state through the layout map the oracle needs anyway (06 ▸ Trace).
- **Bookmarks survive by the same route,** if they hold typed state and not raw memory.
- **What no tool can fix:** state that was valid under the old code and makes no sense under the new.

What this would ask of present work is one more constraint, not ruled: state and wait points carry stable identities derived from the source. Not checked against 06's trail design in detail.

### Tablets (proposed)

Ben asked what would change beyond palette placement and control size. More does:

- **No hover and no command key,** so highlight is a tap and "go to the code" needs its own gesture or button.
- **No keyboard by default,** so a tablet is for art, maps, sound and play; code is secondary there.
- **Pencil draws, fingers pan and zoom,** which the art and map editors must be built around from the start.
- **One lens at a time,** with side panes becoming sheets.
- **On-screen buttons** to play the game, which a shared link opened on a phone needs as well.
- **Storage** [I: Safari may clear a site's stored data after a period without visits unless the site is installed to the home screen; recalled, not checked], which weighs on persisting a project there.

Proposed: design for the desktop first under two rules that keep tablets possible: no action is reachable only by hover or only by keyboard, and the art and map editors are designed for touch from the start.

### Export from a browser-only project

Ben asked whether the wasm core can prepare a zip for download in Safari. [I: yes; a page can build the archive in memory and offer it as a download with no server, on Safari and on iOS, and can read one back through a file picker; recalled, not tested here.] Whether the archive is written by the core or by the page, and whether it is compressed, is open; an uncompressed archive needs no new dependency.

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
- What the running game does when the code changes (restart the scene, replay the inputs, or patch in place), and with it how bookmarks survive an edit.
- Whether people navigate by files or by scenes and actors, and whether a file tree is shown at all.
- Who opens the environment first (a newcomer at a link, or Ben under `ldh serve`), and whether tablets are in scope.
- The debugger's model for scripts that wait across frames.
- Where a browser-only project is kept, and how it is exported and shared.
- The order and the bar for the asset editors, and what they import.
- The first release's scope.
