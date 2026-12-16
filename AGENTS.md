## Git

Do not git commit or push unless I said so. Before a commit, tidy the
CHANGELOG as [CHANGELOG](#changelog) says.

## Rule 0

**Change behaviour, or remove functionality, when doing so makes the system
simpler or more correct.** Preserving existing behaviour is not the goal. When
the code as it stands and the code as it should be disagree, write the second
and delete the first.

Rule 0 outranks any reason to keep something as it is: precedent, callers, an
existing test. It does not suspend the other rules in this file.

- **Fix an inconsistency instead of preserving it.** If twenty chains do one
  thing and three do another, pick the right one for all of them. Do not write
  a test that pins the split in place.
- **Delete a feature that is not worth its complexity**, and say so.
- **Collapse two models of one thing**, even when both have callers.
- **Change a stored shape, an id format or a schema outright.** Spectra is
  prelaunch with no existing users: change storage formats, schemas, keychain
  keys and serialized structures directly, without migration or
  backward-compatibility shims.

What it does not license:

- **Guessing about funds, keys or addresses.** Refuse early, validate before
  storing and derive rather than trust caller input.
- **Dropping scope quietly.** Removing a feature is a decision stated in the
  change, not an omission to notice later.
- **Widening a change unasked.** Fix what the task touches. Report an oddity
  elsewhere instead of folding it in.

If you find yourself writing "preserved exactly" or a test that asserts
today's oddity, stop and fix the oddity instead.

## Repositories

Spectra is three repositories. This one holds the Rust core, the CLI and the
crypto icon library. The apps live in their own repositories and link core as
a package built here:

| Repository | Holds |
|---|---|
| `spectra` (this one) | `core/`, `cli/`, `tools/`, `tests/`, `icons/`, `strings/` |
| `spectra-apple` | The iOS and macOS app |
| `spectra-android` | The Android app |

`make apple` writes the package spectra-apple links to `target/core-apple/`,
and `make android` the one spectra-android links to
`target/core-android/`; a developer copies each into its repository, and
a change here reaches an app only through a rebuilt, copied package. Check an
FFI change against both apps before it lands: copy each package into its app
and run that app's checks, with this checkout as spectra-apple's `SPECTRA`.

A change here is finished only when the apps match it. In the same task, check
spectra-apple and spectra-android for anything that depends on what changed (an
FFI export, a registry or catalog fact the apps render, an icon, a string
table, a shared doc, Makefile or script convention) and update them too; bindings are rebuilt, never
hand-edited. Report which app repositories changed and which checks ran there.
The three checkouts sit side by side in one parent directory.

## Docs

Read the one that covers what you are changing:

| Doc | Covers |
|---|---|
| [ARCHITECTURE.md](docs/ARCHITECTURE.md) | Ownership and boundary rules, module layout |
| [CHAIN-SUPPORT.md](docs/CHAIN-SUPPORT.md) | What each network supports and refuses |
| [FFI-BOUNDARY.md](docs/FFI-BOUNDARY.md) | What core exports to the apps, and how |
| [OPEN-ITEMS.md](docs/OPEN-ITEMS.md) | Remaining work |
| [CHANGELOG.md](docs/CHANGELOG.md) | What each commit changed, and why |
| [tests/README.md](tests/README.md) | Where tests live, acceptance suites, SDK vector generators |
| [scripts/README.md](scripts/README.md) | Source-scan, icon and data tools |
| [audits/](audits/README.md) | What was checked against official sources and live networks, and when |

A doc describes the code; it is not a decision of mine. Most were written by an
AI, so a rule or layout a doc states is no reason on its own to keep the code
as it is: weigh a change on its merits, as Rule 0 says, and update the doc to
match. (2026-11-24: a layout review kept several oddities only because
`ARCHITECTURE.md` prescribed them.)

Keep them true:

- A change that alters what a doc says updates that doc in the same change: a
  capability or refusal in `CHAIN-SUPPORT.md`, a suite in `tests/README.md`, a
  script in `scripts/README.md`.
- A doc states what is true now, and names a file or symbol only while it
  exists. History belongs in `CHANGELOG.md` and git.
- `OPEN-ITEMS.md` holds remaining work only. Delete an item when it is done.
- `audits/` holds the newest checks in eight folders, one per aspect: tokens,
  icons, networks, endpoints, explorers, faucets, staking and security. Each
  folder's `README.md` is a table with one row per item, its source and the
  date it was last checked; its other files hold the data behind the rows.
  File names carry no dates: each row and entry says when it was checked. A
  new check updates the row and adds its findings to that folder's files,
  newest first, without dropping what earlier checks found. (2026-12-01:
  dated records scattered under `docs/audits/` made "where does this come
  from, and when was it checked" a search across several records; they were
  merged into these folders with nothing lost.)
- A security review of the code is recorded in `audits/security/` in the
  same task: what each area was read against, what was found correct, and
  one row per finding with where it stands. A finding is fixed, or names the
  `OPEN-ITEMS.md` item that covers it, or says why it is not a defect; none
  is left in the conversation alone. When a fix lands or an item is deleted,
  the finding's row changes with it. (2026-12-12: a pre-release audit's
  findings were kept only in the conversation, about a hundred were neither
  fixed nor in `OPEN-ITEMS.md`, and two fixes had gaps nobody had written
  down, until every report was compared with the code again.)

## CHANGELOG

[CHANGELOG.md](docs/CHANGELOG.md) records what each commit changed and why,
newest first. Record a change under `## Uncommitted` as it is made. A section
written before the split covers only this repository's part of that commit;
spectra-apple and spectra-android keep their own.

**Tidy it before a commit.** When I am about to commit, or ask for the
CHANGELOG to be tidied, check `## Uncommitted` against the actual change
(`git diff`). Every sub-item matches one change in the diff: delete one that
does not, which is usually an unchanged part, the whole picture after the
change, or process. Add what the diff has and the entries lack. Numbers match
the code, and no claim goes beyond what was done. Then rename the heading to
the commit's title, such as `## Beta Commit 252`.

A commit spans the three repositories under one title, so tidying covers all
three: spectra-apple's and spectra-android's `## Uncommitted`, each checked
against its own `git diff` and written by its own `AGENTS.md`, in the same
pass as this one's (both apps' sections once went into Beta Commit 257
untidied).

How to write it:

- **Voice.** An objective record. Do not address the reader, and write no
  asides. A decision for me goes in the conversation or in `OPEN-ITEMS.md`.
- **The result, not the process.** Write what the changed part is now, with
  the before or the reason in one parenthesised sentence when it helps. No
  process ("first … then", "found … so", "tried …", debugging), and no whole
  picture after the change: the docs hold that, so point there in a few words.
- **One sub-item per change.** Each change is a bullet whose bold headline
  states the result, with where in parentheses (files, exports, commands).
  Under it, one sub-item per change, in one or two sentences. A change is one
  thing `git diff` shows: a behaviour, a number or default, an export or file
  that moved, whether stored data still loads. Many changes, many sub-items; a
  change with only one such thing is the headline alone, with no sub-items.
- **No padding.** Leave out unchanged parts, unless a reader would think they
  changed; per-item visual or algorithm detail, which the docs and code
  comments hold; lists of functions and call sites; mechanical edits such as
  an added field or a rename; anything that repeats the headline. A refactor
  that keeps behaviour is one line naming what moved where; how that was shown
  goes under `Measured:`.
- **Names as they were.** A section names files and symbols as they were at
  that commit, even after they move or go.
- **Measurements.** The record goes in the matching folder of `audits/`; the
  CHANGELOG gives the conclusion and links it.
- **Each section ends with these, in order, when they apply:**
  - `Measured:` one line per run: date, conditions, result, key numbers only,
    before → after.
    Give the date only, not a time of day, and name the machine generically
    ("development machine", "CI runner"): no model, memory, OS or tool point release, screen, path,
    network, location, account name or real balance.
  - `Tests: N new`: one line per area, "area N: what it guards against". Not
    what each test checks. An existing test that was only updated is left out
    unless what it guards changed.
  - `Docs:` which doc, and which sections.
  - `Total:` always, last: N .rs files changed (M new), +X −Y lines; data and
    config files by name, or none; dependencies unchanged, or what was added
    or removed; `cargo test` passing before → after. "No code changed" when
    the change is docs alone.

## Architecture

- Core owns domain state and decisions; the front ends — the CLI here and the
  apps — render and forward. New domain logic belongs in `core/`, and its
  rules are tested there with `cargo test`, without a platform.
- Per-chain facts belong on `registry::Chain`, not in caller-owned lists.
- Every request to a chain service, broadcasts included, lives in
  `core/src/api/`, one module per `EndpointApi` (`<api>.rs`, or `<api>/mod.rs`
  for one in parts), named after its `as_str()` with underscores for hyphens. `send`, `staking` and `service` call `api`,
  never the reverse. `send/` builds and signs per chain and never implements a
  client.
- Core must own the state it decides about: do not add an export that takes
  data an app read from core only to return a decision about it.
- An app may hold view state, not authoritative domain state. If losing data
  on restart would be a bug, core owns it.
- Prefer deleting unnecessary app code over moving it into core.

## Funds and keys

- A registry capability is a promise. Add one only when core owns the complete
  operation and the CLI can prove it; until then the operation is refused.
- A protocol, derivation, signing or key change needs reference data from an
  independent SDK (`tests/vectors/`) rather than core's own output, CLI
  acceptance, its refusal paths, every verification target here and
  spectra-apple's checks against the change.
- No test broadcasts to a real chain, and a live endpoint probe stays
  read-only.
- A secret operation goes through `SecretStore`, so the CLI can exercise it.

## Verification

Match verification to the scope and risk of the change, and report which checks
actually ran.

| Change | Run |
|---|---|
| Docs | Only what the edit can affect |
| Crypto icons | `make check-icons` |
| A localized code change | The target that covers it |
| Core behaviour or persistence, with no funds, keys or FFI change | `make lint test`, plus `make test-cli` when a CLI flow is affected |
| Broad refactors, funds or keys, and FFI changes | All four targets, spectra-apple's checks against a package and `SPECTRA` from this checkout (on the one simulator spectra-apple's `AGENTS.md` names), and spectra-android's against a package from this checkout, unless I say otherwise |

The four targets are `make lint`, `test`, `test-cli` and `check-icons`:
formatting, clippy at `-D warnings` and the source scans, then `cargo test`,
`python3 -B tests/acceptance` and the icon-normalization check, which needs
`svgo`. No target runs them all: each is run by name. The Makefile holds the
exact commands. Run `cargo test <filter>` for one rule; `-p` selects other
features and rebuilds dependencies; `make fmt` applies the formatting.

No test is expected to fail. Treat a failure as real even when it looks
unrelated to the change, and report it; do not write it off as flaky or
pre-existing without evidence.

CLI acceptance drives the real binary in a throwaway directory without network.
A rule is tested in core; add an acceptance check only for what the binary alone
shows: state across processes, files on disk, exit codes, confirmation gates,
and send or staking flows against loopback nodes.

## Platform constraints

- Check APIs, syntax and generated bindings against **UniFFI 0.31.2** before
  changing an export. See [FFI-BOUNDARY.md](docs/FFI-BOUNDARY.md).
- An app never hand-edits its generated bindings. Change the Rust API here and
  rebuild the app.
- Core's `reqwest` must use `rustls-tls-webpki-roots`. Native roots are empty on
  iOS and cause HTTPS `UnknownIssuer` failures.

## Icons

The apps draw from two 64×64 SVG libraries. `icons/crypto/` holds each coin's
and token's mark on a disc, named by the artwork name `tokens.toml` gives the
token. `icons/chain/` holds each chain's mark on a rounded square, named by the
chain's id, never its coin's name: the apps draw it for a chain and for a
wallet, so a chain is not drawn like its native coin. A testnet draws its
mainnet's unless its `chains.toml` row names its own (`artwork_name`, testnets
only). `cargo test every_named_mark_ships_a_file` checks that every artwork
name core gives a token or a chain has its file. Each app exports both
libraries into its own assets by file name: spectra-apple to the `crypto`
asset group without a namespace and the `chain` group with one
(`chain/<name>`).

After adding or editing an icon, normalize it. This needs `svgo`
(`brew install svgo`):

```sh
scripts/normalize-icons.sh
```

- In `icons/crypto/`, an icon whose rim shows one colour or gradient all
  round starts with a full disc in it, `<circle cx="32" cy="32" r="32"
  fill="…"/>` (after any `<defs>`).
- In `icons/chain/`, an icon whose edge shows one colour all round starts
  with the tile: copy the first path of any file there. It is SwiftUI's
  continuous rounded square with a corner of 0.225 of the side, the app
  icon's corner. A mark that filled the disc runs on to the tile's edge
  rather than sitting on the tile as a disc: Monero's separator, Sei's waves
  and Sonic's rays do.
- Size and place a mark as its issuer does. A coin icon follows the
  issuer's round token icon. A chain icon follows the project's own square
  icon: a brand-kit app icon or avatar, or the official GitHub avatar.
  Where the issuer has neither, the mark's size and place in our container
  are decided per icon by eye.
  - Never size marks to an equal area, ink or "visual weight". Each logo's
    proportions are its design: Aptos's full circle of stripes is meant to
    fill its disc.
  - Know an icon's anatomy before changing it: which layers are the logo and
    which the container. A container colour can be part of the logo, as
    Bitcoin Gold's gold is its outer ring, and is not resized apart from it.
  - `audits/icons/icons.json` records each icon's official artwork, its
    anatomy and its proportions.
- Judge icons as the apps show them: the whole library together at 40
  points on light and dark backgrounds, not one icon at a time on a neutral
  stage. Every change to an icon is drawn as a candidate and shown to me
  beside the current icon and the official artwork, and lands only once I
  approve it. The apps draw a 0.5-point hairline inside every badge, in the
  text colour at 8%, so an icon whose disc or tile is white or near-black
  needs no stroke or colour change of its own to show its edge.

  (2026-12-01: placement and size rules computed from geometry moved Tron's
  and RLUSD's marks off their designed centres and shrank logos by area, and
  I rejected them. Once the library was checked against the issuers' own
  artwork, 109 icons changed with approval.)
- Draw each stretch of the edge once, by the shape whose colour shows there.
  Two shapes that share an edge anti-alias it twice, so whatever lies under
  the top one shows through it: a light ring on a dark background, a dark one
  on a light background. Where the edge shows more than one colour (a mark
  that runs out over it, bands along it), the shape at the bottom stops 1.5
  inside the edge (r 30.5, or the tile scaled by 30.5/32) and reaches it only
  where its own colour shows; each shape on top runs exactly along the edge
  with arcs, and the background around a mark is its own outline rather than
  a disc under the mark. Sei, Wormhole, Gnosis, GHO, Merlin, Sonic,
  Decentraland, Astar and Monero are drawn so, and `usd1` forms its disc
  from its rings. A layer of the disc's own colour on top stops short of the
  rim too (eCash's at r 31). (2026-11-28: eleven icons drew a disc of
  another colour under the artwork at their rim, and Sei and Wormhole showed
  a light ring in VS Code.)
- Give a stroked closed path with no corners `stroke-linejoin="round"`. Skia,
  which draws spectra-android's icons through AndroidSVG and VS Code's
  previews, reads path data in single precision, so a path of relative
  commands closes a few millionths short of its start, and a mitre join draws
  a spike there. (2026-11-28: Cosmos's orbits had spikes in VS Code and none
  in CoreSVG.)
- Formatting is owned by `scripts/svgo.config.mjs`; use
  `scripts/normalize-icons.sh --check` to detect drift. Non-square artwork needs
  manual layout; `userSpaceOnUse` gradients may retain transforms.
- Draw nothing with `mix-blend-mode`, a filter or a `transform` on `<mask>`:
  CoreSVG, which renders spectra-apple's asset catalog, ignores all three, so
  the icon looks right in a browser and wrong in the app. Compare a new icon
  with the official artwork in CoreSVG (`NSImage`) and in Chromium, whose
  Skia also draws spectra-android's, not in one renderer alone.
  (2026-11-27: Astar's official symbol and the old `crv.svg` both drew
  differently on iOS.)

`icons/appicon/` holds the app icon's 1024-point sources, which the
normalizer leaves alone. Both apps export them: spectra-apple renders each as
a PNG in `AppIcon.appiconset`, and spectra-android writes its launcher icon's
layers from `SpectraLogo-Light.svg` and `SpectraLogo-Tinted.svg`. Keep each a
1024-unit square whose first path is the full tile, followed by filled paths
only: spectra-android's export refuses any other shape. After editing one,
run both apps' icon exports with this checkout as `SPECTRA`, and change each
app's `SpectraMark`, which draws the same bars in code, with it.

## Strings

`strings/` holds the string tables both apps read:
`RuntimeStrings.<locale>.json` for `en`, `zh-Hans` and `zh-Hant`, and
`RuntimeStrings.manifest.json`, which names them. A key is the English
sentence a screen shows or a dotted name (`settings.aboutTitle`), and a value
uses Apple's format specifiers (`%@`, `%1$@`, `%lld`), which spectra-android
reads as Java's. Each app syncs a copy it never edits: spectra-apple into
`resources/strings/` with `scripts/export-swift-strings.sh`, spectra-android
into `app/src/main/assets/strings/` with `make strings`; both take this
checkout as `SPECTRA`.

- A sentence spectra-apple shows, and a sentence of core's that a front end
  translates, goes here, in all three tables. spectra-apple's
  `unused-strings.py` holds the tables to that: it fails on a key it cannot
  trace to its Swift or to core, and on a core sentence they lack.
- A sentence only spectra-android shows goes in its own
  `AndroidStrings.<locale>.json`, not here. One that spectra-apple stops
  showing while spectra-android still shows it moves there.
- After editing a table, sync both apps and run their string scans:
  spectra-apple's `make lint` and spectra-android's
  `scripts/missing-strings.py`.
