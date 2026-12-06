# Collection, Above-Cap Filter, Header Width

## Intent

Players shortlist items while browsing and paste the shortlist into Raidbots Top Gear. The site
gets a per-game-version "collection" that rows are double-clicked into and out of, plus a modal
with the shortlist as simc item lines. Two small additions ride along: an "Above Cap" filter for
items that exceed their track's 6/6 item level, and header/footer widths that match the pages.

## Goals

- Double-click an item row (gear page, statistics instance loot) to collect it; again to remove it.
  Collected rows are tinted.
- Persisted in `localStorage` per game version (Retail, PTR), surviving filter changes and sessions.
- Header button next to Statistics, with the count, opens a modal:
  - a read-only textarea that selects everything on focus/click, holding simc lines;
  - the collected rows, rendered like on the site, removable by double-click.
- "Above Cap" filter on the gear page.
- Header and footer containers match the pages' `max-w-7xl px-4 sm:px-6`.

## Non-goals

- Forever: its header has no Statistics link and its items have no upgrade tracks.
- `crafted_stats`, `enchant_id`, `gem_id`, `redirected_base_stats`: unknown to the site.
- A simc character header: the lines are pasted into an existing Top Gear input.
- Syncing across devices.

## Decisions (made with the user)

- **Raidbots Top Gear** is the target, so a slot's first item is an equipped line and repeats are
  `# ` bag lines.
- **Exact version**: a collected entry is the item at the rank the row shows (its track), so Hero
  and Myth versions of one item are separate entries. A row is tinted only when that version is
  collected.
- **Ascendant excluded** from Above Cap: only ranks past 6/6 that drop or are listed that way, not
  the server-side Venomstone upgrade (Retail 341).
- **Approach B**: the browser stores a snapshot of the row; no server round trip for the modal.

## Approaches considered

- A. Server renders the modal rows from stored ids via a new route. Fresh, one template, but a
  request per open. Not picked.
- **B. Browser stores a snapshot (picked).** The server puts the row's data in one JSON
  attribute that JS stores as is; a JS renderer draws the modal rows from it. Considered and
  rejected within B: scraping the cells' HTML, which avoids a second renderer but depends on
  stripping what Wowhead injects. Costs accepted: the item link, stats and sources markup lives
  in the macros and in JS (each points at the other), and snapshots go stale after data
  refreshes.
- C. Every page embeds all items' data. Too heavy; dropped.

## Design

### Row markup (server)

Every collectible `<tr>` carries one `data-collect` attribute holding JSON:

- `key`: `<item id>:<rank item level or 0>`, stable across filters. Not the bonus list: crafted
  items use one reagent list on every track.
- `slot`: simc slot base: `head`, `neck`, `shoulder`, `back`, `chest`, `wrist`, `hands`, `waist`,
  `legs`, `feet`, `finger`, `trinket`, `main_hand` (one-hand, two-hand, main-hand, ranged),
  `off_hand`.
- `simc`: `,id=…[,bonus_id=a/b][,ilevel=N][,crafting_quality=5]`. Bonus ids are the item's
  default bonus lists plus the rank's (same list Wowhead gets), `ilevel` the rank's item level
  (always present when ranked, since crafted bonus lists don't set it), `crafting_quality=5` for
  crafted sources.
- `row`: the display fields `Row` already serializes (href, wowhead, name, quality, embellished,
  item set, slot label, type, choice, ranked secondaries, bonus stats, extras, sources).
  Statistics rows carry their sources too.

Built in `handlers/gear.rs::row`, which both pages use; `Slot` gains `simc_key()`.

### Client (`resources/js/collection.js`)

- Storage key `collection:<version>`; value is an ordered array of the `data-collect` objects.
  All storage access in try/catch; failure means an in-memory collection for the page.
- Version comes from a `data-collection-version` attribute on the header button; absent (Forever,
  home, sitemap) means the feature is off.
- `dblclick` on a `[data-collect]` row toggles it, unless the target is inside a link (the first
  click already opened it). Text selection from the double-click is cleared.
- The modal renderer mirrors `components/gear.html`'s `item_link` and `item_stats` and the gear
  table's source cell, then calls Wowhead's link refresh so icons and tooltips appear. Values go in
  through `textContent`/attributes, never HTML strings.
- Collected rows get `data-collected`; the tint is the accent used by active filter chips
  (`bg-teal-500/10 dark:bg-teal-950/60`), strong enough to win over the zebra striping.
- Keyboard: collectible rows are focusable (`tabindex="0"`), Enter toggles, `aria-selected`
  mirrors the state, so the mouse-only gesture has an equivalent.
- `storage` events re-sync tint and count when another tab changes the collection.

### Simc lines

In collection order, each slot base fills its positions: `finger` → `finger1`, `finger2`;
`trinket` → `trinket1`, `trinket2`; others one position. Items past a slot's positions become
`# <base or base1>=…` bag lines. Line = `<position>=` + `simc`.

### Modal

- Native `<dialog>` (`showModal()`), rendered once in the layout for game-version pages, so Esc,
  focus trap and backdrop come free. Closes on Esc, a close button, or a backdrop click.
- Textarea `readonly`, monospace, selects all on focus and click.
- Below it a table using the gear table's row/cell classes (Item, Slot, Stats, Source), drawn
  from the stored data; double-click / Enter removes. An empty state when nothing is collected, plus a
  "Clear" action.
- Header button: "Collection" with the count, next to Statistics in the Main nav.

### Above Cap

- Import: `Rank` gains `above_cap` (serialized `aboveCap`, omitted when false), set when the rank's
  item level exceeds its track's `top` (highest rank below the cap) and the rank isn't the track's
  Ascendant rank. Covers drops at the above-cap rank and fixed lists like PTR's 13955 (389).
- Read side: `Rank.above_cap` with `#[serde(default)]`, so a deploy before the dataset regenerates
  doesn't break. `GearFilter.above_cap: bool` from `?above_cap=1`; matches items with any above-cap
  rank. Counted against the other groups' filters like the others, feeds `has_filters` and the
  preview text.
- UI: a toggle chip "Above Cap" with its count in the Upgrade Track / Item Set group.
- Datasets: regenerated with `gear:import --force` (Retail and PTR) in the PR, since scheduled
  refreshes skip unchanged builds and wouldn't pick the field up until the next build.

### Header and footer

Both containers become `max-w-7xl px-4 sm:px-6`, matching the pages.

## Tests

- Rust: simc attributes on gear and statistics rows (bonus ids, ilevel, crafting quality, slot
  base); above-cap filter, count and import marking (Ascendant excluded) against fixtures.
- JS: no test runner exists; slot assignment is verified in the browser.

## Left to the builder

Exact copy and icon of the header button, the modal's widths, and how the count badge looks.
