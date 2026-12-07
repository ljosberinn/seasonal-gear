# Collection, Above-Cap Filter, Header Width Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Let players collect item rows into a per-version shortlist with Raidbots-ready simc lines,
filter items above their track's 6/6 cap, and align header/footer widths with the pages.

**Architecture:** The import marks above-cap ranks in the dataset; the read side filters on that
flag. Every item row carries its data (display fields plus key, simc slot and simc line) as one
JSON attribute; `resources/js/collection.js` stores those objects in `localStorage`, tints rows,
and draws the modal from them.

**Tech Stack:** Rust (`laravel-rust` 0.1, MiniJinja), Tailwind CSS v4, vanilla ES modules (Vite).

**Spec:** `docs/superpowers/specs/2026-12-07-collection-design.md`

## Global Constraints

- Verify with `cargo fmt`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, `npm run build`.
- Don't hand-edit `resources/data/`; regenerate it with `gear:import`. Fixtures in `tests/fixtures/` are hand-edited.
- Tailwind class names must be written out in full (handlers and JS included).
- Comments explain why only.
- Commits: no Claude attribution lines.
- Collection storage key: `collection:<version>` (`retail`, `ptr`). Forever has no collection.
- Simc line: `<position>=` + `,id=<id>[,bonus_id=<a/b>][,ilevel=<n>][,crafting_quality=5]`.
- Collected-row tint: `bg-teal-500/10 dark:bg-teal-950/60`, overriding zebra striping.
- Filter query parameter: `above_cap=1`; chip label "Above Cap".

## Review Focus

- Two rings, three rings, two trinkets, two chests: first two rings/trinkets are `finger1`/`finger2`/`trinket1`/`trinket2`, extras become `# finger1=` / `# trinket1=` / `# chest=` lines, in collection order (Task 6 node check).
- Hero and Myth versions of one item collected together are two entries; crafted Hero and Myth versions (same bonus list 13751) are two entries too (Task 4 key assertions).
- `localStorage` unavailable (private mode, blocked storage) or holding malformed JSON: the page still works and the collection starts empty (Task 6 node check).
- Item names or set names with `'` (e.g. "Vile Alchemist's Band") inside the single-quoted `data-collect` attribute (Task 4 assertion).
- Double-click on the item link or set link doesn't toggle; double-click elsewhere in the row does (Task 6 browser check).

---

### Task 1: Import marks above-cap ranks

**Files:**
- Modify: `src/import/gear/mod.rs` (`Rank` at ~88, `Track` at ~208, `ordered_tracks` at ~1316, every `Rank { .. }` literal)

**Interfaces:**
- Produces: `Rank.above_cap: bool`, serialized as `aboveCap`, omitted when false
  (`#[serde(skip_serializing_if = "std::ops::Not::not")]`).
- Produces: `Track::is_above_cap(&self, rank: Rank) -> bool`: `rank.item_level > self.top.item_level`
  and `rank.bonus_list` isn't `self.ascendant`'s bonus list.

- [ ] **Step 1: Write the failing test** in `mod tests` of `src/import/gear/mod.rs`

```rust
#[test]
fn ranks_past_the_tracks_top_are_above_the_cap_unless_ascendant() {
    let rank = |bonus_list, item_level| Rank { bonus_list, item_level, above_cap: false };
    let track = Track {
        key: "myth".into(),
        name: "Myth".into(),
        top: rank(12854, 334),
        above_cap: rank(13848, 344),
        ascendant: Some(rank(12856, 341)),
    };

    assert!(track.is_above_cap(rank(13848, 344)));
    assert!(!track.is_above_cap(rank(12856, 341)));
    assert!(!track.is_above_cap(rank(12854, 334)));
    assert!(!track.is_above_cap(rank(13751, 331)));
}
```

- [ ] **Step 2: Run it and see it fail to compile**

Run: `cargo test --locked --lib ranks_past_the_tracks_top`
Expected: FAIL, no field `above_cap` / no method `is_above_cap`.

- [ ] **Step 3: Implement**

Add the field (every existing `Rank` literal gets `above_cap: false`) and the method. Set the flag
in `ordered_tracks`, which already walks `self.tracks` in season order:
`rank.above_cap = track.is_above_cap(rank)` for each item rank it keeps.

- [ ] **Step 4: Run the import tests**

Run: `cargo test --locked --lib import::gear` and `cargo test --locked --test gear_import`
Expected: PASS.

- [ ] **Step 5: Commit** — `git commit -m "Mark upgrade ranks above their track's cap in the dataset"`

---

### Task 2: Above Cap filter

**Files:**
- Modify: `src/gear/catalog.rs` (`Rank`, `Item`, `counts`, `matches`, `Counts`)
- Modify: `src/gear/filter.rs` (`GearFilter`)
- Modify: `src/gear/preview.rs` (`Preview::gear`)
- Modify: `src/http/handlers/gear.rs` (`filter`, `Page`, `has_filters`, set link `without` list)
- Modify: `resources/views/gear/index.html` (Upgrade Track and Item Set group)
- Modify: `tests/fixtures/gear.json`, `tests/fixtures/ptr.json`
- Test: `tests/gear.rs`

**Interfaces:**
- Consumes: dataset field `aboveCap` from Task 1.
- Produces: `catalog::Rank.above_cap: bool` (`#[serde(default)]`), `Item::is_above_cap(&self) -> bool`
  (any track rank flagged), `GearFilter.above_cap: bool`, `Counts.above_cap: u32`,
  `Page.above_cap: Card` (reuse `Card`; `href` unused, so build it from the current query).

- [ ] **Step 1: Edit fixtures**: add `"aboveCap": true` to item 268265's `myth` rank (13848/344) in
  both fixtures, and to 288780's `myth` rank (13955/389) in `ptr.json`.

- [ ] **Step 2: Write the failing tests** in `tests/gear.rs`

```rust
#[laravel::test]
async fn filters_items_above_their_tracks_cap(app: Application) {
    app.get(retail("", &[("above_cap", "1")]))
        .await
        .assert_ok()
        .assert_see("Aqirbane Reliquary")
        .assert_dont_see("Vile Alchemist&#039;s Band")
        .assert_see_html(r#"name="above_cap" value="1" class="sr-only" checked"#)
        .assert_see("1 item above the upgrade cap available in Test Season");
}

#[laravel::test]
async fn above_cap_chip_counts_against_the_other_filters(app: Application) {
    // the count span follows the label inside the chip, as `filter.chip` renders it
    let chip = |count: &str| format!(r#"Above Cap<span class="font-normal tabular-nums dark:text-gray-400 text-gray-500">{count}</span>"#);
    app.get(retail("", &[("slot", "neck")])).await.assert_ok().assert_see_html(&chip("1"));
    app.get(retail("", &[("slot", "head")])).await.assert_ok().assert_see_html(&chip("0"));
}

#[laravel::test(app = with_ptr)]
async fn fixed_above_cap_ranks_count_as_above_the_cap(app: Application) {
    app.get("/ptr?sources=fabled&above_cap=1").await.assert_ok().assert_see("Protocloak of Thulian Order");
}
```

Also extend `ignores_unknown_filter_values` with `("above_cap", "yes")` showing the unfiltered list,
and `preview_describes_the_selection` only if the sentence order needs pinning beyond the test above.

- [ ] **Step 3: Run and see them fail**

Run: `cargo test --locked --test gear above_cap`
Expected: FAIL.

- [ ] **Step 4: Implement**

- `GearFilter.above_cap` from `query.value("above_cap") == Some("1")`.
- `matches` requires `item.is_above_cap()` when set. In `counts`, add `matches_above_cap` to every
  existing group condition and count `above_cap` when slot, stats, source and item set match and
  the item is above cap.
- `has_filters` includes it; the set link's `query.without` list adds `"above_cap"`.
- Preview: `"{count} {slot}{items}{item_set}{above_cap} available …"` with
  `above_cap = " above the upgrade cap"` when set.
- View: after the Item Set select, `filter.divider()` then
  `filter.chip(active=above_cap.active, count=above_cap.count)` wrapping
  `<input type="checkbox" name="above_cap" value="1" class="sr-only">` (checked when active) and
  the label "Above Cap". The form auto-submits on change.

- [ ] **Step 5: Run the gear tests**

Run: `cargo test --locked --test gear` and `cargo test --locked --lib`
Expected: PASS.

- [ ] **Step 6: Commit** — `git commit -m "Filter items above their upgrade track's cap"`

---

### Task 3: Regenerate the datasets

**Files:**
- Modify: `resources/data/gear.json`, `resources/data/ptr.json` (generated)

- [ ] **Step 1: Compare output before and after Task 1**

In a scratch `git worktree` of `main`:
`cargo run -- gear:import --keep --force --output=<scratch>/before.json` (note the printed exports
path), then on the branch:
`target/debug/seasonal-gear.exe gear:import --from=<exports> --output=<scratch>/after.json`.
Expected: the only difference is added `"aboveCap": true` on ranks at 344 (Retail); none on 341.

- [ ] **Step 2: Write both datasets**

Run: `target/debug/seasonal-gear.exe gear:import --force --no-interaction` and
`target/debug/seasonal-gear.exe gear:import --ptr --force --no-interaction`.
Expected: `git diff --stat resources/data` shows only `gear.json` and `ptr.json`; PTR's 389 ranks
(282541 among them) carry `aboveCap`. If the refresh workflow pushed a newer build meanwhile, rebase
and rerun.

- [ ] **Step 3: Commit** — `git commit -m "Regenerate datasets with above-cap ranks"`

---

### Task 4: Rows carry collection data

**Files:**
- Modify: `src/gear/slot.rs` (`Slot::simc_key`)
- Modify: `src/gear/catalog.rs` (`Item::bonus_lists`, reuse in `wowhead_params`)
- Modify: `src/http/handlers/gear.rs` (`Row`, `row`)
- Modify: `resources/views/gear/index.html`, `resources/views/statistics/instance.html` (item `<tr>`s)
- Test: `tests/gear.rs`, `tests/statistics.rs`

**Interfaces:**
- Produces: `Slot::simc_key(self) -> &'static str`: `head`, `neck`, `shoulder`, `back`, `chest`,
  `wrist`, `hands`, `waist`, `legs`, `feet`, `finger`, `trinket`, `main_hand` (OneHand, TwoHand,
  MainHand, Ranged), `off_hand`.
- Produces: `Item::bonus_lists(&self, rank: Option<Rank>) -> Vec<u32>` (default lists + rank's, deduped).
- Produces: `Row.collect: Collect { key: String, slot: &'static str, simc: String }`, serialized
  inside the row, so the attribute JSON is the whole `Row` with a nested `"collect"` object.
- Produces: item rows render `data-collect='{{ row|tojson }}'` (single quotes: `tojson` escapes `'`
  but not `"`) plus `tabindex="0"`.

- [ ] **Step 1: Write the failing tests** in `tests/gear.rs`

```rust
#[laravel::test]
async fn rows_carry_their_simc_line(app: Application) {
    app.get("/retail")
        .await
        .assert_ok()
        .assert_see_html(r#""collect":{"key":"268265:344","slot":"neck","simc":",id=268265,bonus_id=13987/13848,ilevel=344"}"#)
        .assert_see_html(r#""slot":"finger","simc":",id=268249,bonus_id=12854,ilevel=334""#)
        .assert_see_html(r#"data-collect='{"#)
        // the apostrophe in "Vile Alchemist's Band" can't end the attribute
        .assert_see_html(r#"Vile Alchemist's Band"#);

    app.get(retail("", &with(&ALL_SOURCES, &[("track", "hero")])))
        .await
        .assert_ok()
        .assert_see_html(r#""key":"268265:321""#)
        .assert_see_html(r#""slot":"main_hand","simc":",id=900002,bonus_id=12846,ilevel=321""#)
        .assert_see_html(r#""slot":"off_hand""#);
}

#[laravel::test]
async fn crafted_rows_carry_their_crafting_quality_and_track_specific_key(app: Application) {
    app.get(retail("", &[("sources", "crafted")]))
        .await
        .assert_ok()
        .assert_see_html(r#""key":"239652:331","slot":"head","simc":",id=239652,bonus_id=12497/13751,ilevel=331,crafting_quality=5""#);

    app.get(retail("", &[("sources", "crafted"), ("track", "hero")]))
        .await
        .assert_ok()
        .assert_see_html(r#""key":"239652:318""#);
}
```

In `tests/statistics.rs`, a test that `/retail/statistics/instances/1320` contains
`data-collect='{` and `"simc":",id=`.

- [ ] **Step 2: Run and see them fail**

Run: `cargo test --locked --test gear rows_carry crafted_rows` and `cargo test --locked --test statistics`
Expected: FAIL.

- [ ] **Step 3: Implement**

`key` = `"{id}:{rank item level or 0}"`; `simc` omits `bonus_id` when the list is empty and
`ilevel` without a rank; `crafting_quality=5` when any source is `SourceType::Crafted` (the same
check `choice` uses). Both templates' item `<tr>` get the attribute and `tabindex="0"`; the gear
row also gets `data-collected:bg-teal-500/10! dark:data-collected:bg-teal-950/60!` so the tint
beats the tbody's `*:even:` striping, the statistics row the same classes.

- [ ] **Step 4: Run all tests**

Run: `cargo test --locked`
Expected: PASS.

- [ ] **Step 5: Commit** — `git commit -m "Give item rows their collection data and simc line"`

---

### Task 5: Header button, dialog, header and footer width

**Files:**
- Modify: `resources/views/components/site-header.html` (Main nav, container classes)
- Modify: `resources/views/components/site-footer.html` (container classes)
- Create: `resources/views/components/collection.html` (the `<dialog>`; included by the layout)
- Modify: `resources/views/components/layout.html` (include it when `game_version` is defined)
- Test: `tests/layout.rs`

**Interfaces:**
- Produces (for Task 6), all inside the dialog unless noted:
  - header button `[data-collection-open]` with `data-collection-version="<version>"`, `aria-haspopup="dialog"`, `aria-controls="collection"`, and a count `[data-collection-count]`;
  - `<dialog id="collection" data-collection aria-labelledby="collection-title">`;
  - `<textarea readonly data-collection-simc>`, `<tbody data-collection-rows>`, `[data-collection-empty]` (empty-state text "Double-click an item to collect it."), `button[data-collection-clear]` "Clear", `button[data-collection-close]` with `aria-label="Close"`.

- [ ] **Step 1: Write the failing test** in `tests/layout.rs`

```rust
#[laravel::test]
async fn game_version_pages_offer_the_collection(app: Application) {
    app.get("/retail")
        .await
        .assert_ok()
        .assert_see_html(r#"data-collection-version="retail""#)
        .assert_see_html(r#"<dialog id="collection""#);

    app.get("/forever")
        .await
        .assert_ok()
        .assert_dont_see_html("data-collection-version")
        .assert_dont_see_html(r#"<dialog id="collection""#);
}
```

- [ ] **Step 2: Run and see it fail**

Run: `cargo test --locked --test layout game_version_pages_offer_the_collection`
Expected: FAIL.

- [ ] **Step 3: Implement**

- Header and footer containers: replace `max-w-4xl … xl:max-w-7xl` and `px-4` with
  `max-w-7xl px-4 sm:px-6`.
- The button sits in the Main nav after Statistics, styled like that link, labelled
  "Collection" plus the count (`0` server-side; JS fills it).
- The dialog: textarea `font-mono text-xs`, a few rows tall, full width; below it the gear table's
  `<table>`/`<thead>` (Item, Slot, Stats, Source) with the gear page's classes and an empty
  `<tbody data-collection-rows>` carrying the same zebra classes; `backdrop:bg-black/50`; panel
  colors from the existing flyout panels (`border-gray-200 bg-white dark:border-gray-800 dark:bg-gray-950`).

- [ ] **Step 4: Run all tests**

Run: `cargo test --locked`
Expected: PASS.

- [ ] **Step 5: Commit** — `git commit -m "Add the collection dialog and match header and footer to the page width"`

---

### Task 6: `collection.js`

**Files:**
- Create: `resources/js/collection.js`
- Modify: `resources/js/app.js` (call `initCollection()`)
- Modify: `resources/views/components/gear.html` (a comment pointing at the JS renderer)

**Interfaces:**
- Consumes: Task 4's `data-collect` JSON (`{…Row, collect: {key, slot, simc}}`), Task 5's hooks.
- Produces: `export function simcLines(entries: Array<{collect: {slot, simc}}>): string` and
  `export function initCollection(): void`.

- [ ] **Step 1: Implement `simcLines`**

Positions per slot: `finger` → `finger1`, `finger2`; `trinket` → `trinket1`, `trinket2`; every
other slot one position named after the slot. In collection order, each entry takes its slot's next
free position; once they're used up it's a bag line `# <first position>=<simc>`. Lines joined by `\n`.

- [ ] **Step 2: Check it with node** (no JS test runner; script stays in the scratchpad)

Script imports `simcLines` and asserts: three rings → `finger1=`, `finger2=`, `# finger1=`; two
chests → `chest=`, `# chest=`; two one-hand weapons → `main_hand=`, `# main_hand=`.
Run: `node <scratch>/simc-check.mjs` Expected: no assertion error.

- [ ] **Step 3: Implement `initCollection`**

- No-op without `[data-collection-open]`. Version from its `data-collection-version`.
- Storage: read/write `collection:<version>` as a JSON array inside try/catch; non-array or
  unparsable → `[]`; write failures keep the in-memory list.
- Toggle: `dblclick` on `tr[data-collect]` (page rows and dialog rows) unless `event.target.closest('a')`;
  Enter keydown on a focused row does the same. Toggling adds/removes by `collect.key`, then
  `getSelection()?.removeAllRanges()`.
- Sync: after every change and on `storage` events for the key: set `data-collected` and
  `aria-selected` on page rows by key, update the count, the textarea (`simcLines`), the dialog rows
  and the empty state.
- Dialog rows: built with `document.createElement`, `textContent` and attributes only, mirroring
  `item_link` / `item_stats` and the gear table's source cell from `components/gear.html` and
  `gear/index.html` (quality and stat color maps copied as full class strings). Each dialog row
  carries its own `data-collect` so dblclick removes it. After rendering, call
  `window.WH?.Tooltips?.refreshLinks?.() ?? window.$WowheadPower?.refreshLinks?.()`.
- Textarea: `focus` and `click` → `select()`.
- Dialog: open button → `showModal()`; close button and backdrop click (`event.target === dialog`) → `close()`; Clear empties the list.

- [ ] **Step 4: Build**

Run: `npm run build` Expected: succeeds.

- [ ] **Step 5: Browser check (ask the user, or with their go-ahead use the preview tools)**

`npm run dev` + `target/debug/seasonal-gear.exe serve`: collect a ring three times over filters,
reload, see tint and textarea; double-click a link (no toggle); remove from the dialog; Retail and
PTR keep separate lists; icons and tooltips appear in the dialog; dark mode tint visible on even rows.

- [ ] **Step 6: Commit** — `git commit -m "Collect items into a per-version list with simc lines"`

---

### Task 7: Verify and open the PR

- [ ] Run the four verify commands from Global Constraints; all clean.
- [ ] Push `feature/collection`, open a PR with a minimal description and a pre-merge checklist
  (browser checks from Task 6 Step 5, PTR item 282541 under Above Cap). Link it to the user.
