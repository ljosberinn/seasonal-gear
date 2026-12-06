// Rows carry their display data and simc line in `data-collect` (src/http/handlers/gear.rs), which
// is stored as is, so the dialog can list items from other pages without asking the server.

const positions = { finger: ['finger1', 'finger2'], trinket: ['trinket1', 'trinket2'] };

/** Raidbots Top Gear lines: a slot's first items are equipped, the rest go in the bags. */
export function simcLines(entries) {
    const taken = new Map();

    return entries
        .map(({ collect: { slot, simc } }) => {
            const slots = positions[slot] ?? [slot];
            const index = taken.get(slot) ?? 0;
            taken.set(slot, index + 1);

            return index < slots.length ? `${slots[index]}=${simc}` : `# ${slots[0]}=${simc}`;
        })
        .join('\n');
}

function isEntry(entry) {
    const collect = entry?.collect;

    return ['key', 'slot', 'simc'].every((field) => typeof collect?.[field] === 'string');
}

/** Blocked storage or a value written by an older version leaves an empty collection. */
export function readEntries(storage, key) {
    try {
        const entries = JSON.parse(storage?.getItem(key) ?? '[]');

        return Array.isArray(entries) ? entries.filter(isEntry) : [];
    } catch {
        return [];
    }
}

function writeEntries(storage, key, entries) {
    try {
        storage?.setItem(key, JSON.stringify(entries));
    } catch {
        // the collection lasts for this page only
    }
}

function localStorageOrNone() {
    try {
        return window.localStorage;
    } catch {
        return undefined;
    }
}

// Mirrors components/gear.html's item_link and item_stats and the gear table's source cell, with
// the class strings written out for Tailwind.
const qualityClasses = {
    4: 'text-purple-700 dark:text-purple-400',
    3: 'text-blue-700 dark:text-blue-400',
    2: 'text-green-700 dark:text-green-400',
};
const stats = {
    crit: { label: 'Crit', text: 'text-red-600 dark:text-red-400' },
    haste: { label: 'Haste', text: 'text-amber-700 dark:text-amber-400' },
    mastery: { label: 'Mastery', text: 'text-purple-600 dark:text-purple-400' },
    vers: { label: 'Vers', text: 'text-green-700 dark:text-green-400' },
};
const linkRowSpans = ['row-span-1', 'row-span-2', 'row-span-3'];
const muted = 'text-gray-500 dark:text-gray-400';

function element(tag, className, text) {
    const node = document.createElement(tag);

    if (className) {
        node.className = className;
    }

    if (text !== undefined) {
        node.textContent = text;
    }

    return node;
}

function achievementIcon(icon) {
    const image = element('img', 'size-5 shrink-0 rounded-sm size-[1em]');
    image.src = `https://wow.zamimg.com/images/wow/icons/medium/${icon}.jpg`;
    image.alt = '';
    image.width = 20;
    image.height = 20;

    return image;
}

function itemLink(row) {
    const wrapper = element('div', 'grid w-fit grid-cols-[auto_1fr] gap-x-2');
    const spans = (row.item_set ? 1 : 0) + (row.embellished ? 1 : 0);
    const link = element(
        'a',
        `group col-span-full row-start-1 grid grid-cols-subgrid grid-rows-subgrid items-center [&_.iconmedium]:row-span-full ${linkRowSpans[spans]}`,
    );
    link.href = row.href;
    link.target = '_blank';
    link.rel = 'noopener';

    if (row.wowhead) {
        link.dataset.wowhead = row.wowhead;
    }

    const quality = qualityClasses[row.quality];
    link.append(element('span', `col-start-2 justify-self-start font-medium group-hover:underline${quality ? ` ${quality}` : ''}`, row.name));

    if (row.embellished) {
        link.append(element('span', `col-start-2 text-xs ${muted}${row.item_set ? ' row-start-3' : ''}`, 'Embellished'));
    }

    wrapper.append(link);

    if (row.item_set) {
        const set = element(
            'a',
            'col-start-2 row-start-2 justify-self-start text-xs text-gray-500 hover:text-primary-700 hover:underline dark:text-gray-400 dark:hover:text-primary-400',
            row.item_set.name,
        );
        set.href = row.item_set.href;
        set.title = 'Show only this set';
        wrapper.append(set);
    }

    return wrapper;
}

function itemStats(row) {
    const cell = document.createDocumentFragment();
    const line = element('div', 'flex flex-wrap gap-x-3');

    if (row.choice) {
        line.append(element('span', muted, row.choice));
    } else if (row.secondaries?.length) {
        const ranked = element('span', 'whitespace-nowrap');

        for (const { stat, relation } of row.secondaries) {
            if (relation) {
                ranked.append(element('span', muted, relation), ' ');
            }

            ranked.append(element('span', stats[stat]?.text ?? '', stats[stat]?.label ?? stat), ' ');
        }

        line.append(ranked);
    }

    cell.append(line);

    if (row.bonus_stats) {
        cell.append(element('div', 'text-xs text-gray-600 dark:text-gray-300', row.bonus_stats));
    }

    if (row.extras) {
        cell.append(element('div', `text-xs ${muted}`, row.extras));
    }

    return cell;
}

function sources(row) {
    return (row.sources ?? []).map((source) => {
        const wrapper = element('div', 'sm:whitespace-nowrap');
        const label = element('div', 'flex items-center gap-1.5');

        if (source.icon) {
            label.append(achievementIcon(source.icon));
        }

        label.append(source.label);
        wrapper.append(label);

        if (source.instance) {
            wrapper.append(element('div', `text-xs ${muted}`, source.instance));
        }

        return wrapper;
    });
}

function dialogRow(entry) {
    const row = element('tr', 'focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-accent');
    row.tabIndex = 0;
    row.dataset.collect = '';

    const slot = element('td', 'px-3 py-2 whitespace-nowrap', entry.slot);

    if (entry.type) {
        slot.append(' ', element('span', muted, `| ${entry.type}`));
    }

    const source = element('td', 'space-y-1 px-3 py-2');
    source.append(...sources(entry));

    row.append(
        element('td', 'px-3 py-2'),
        slot,
        element('td', 'px-3 py-2'),
        source,
    );
    row.cells[0].append(itemLink(entry));
    row.cells[2].append(itemStats(entry));

    return row;
}

function refreshWowheadLinks() {
    // the tooltip script loads async and may not be there yet, in which case it scans the page itself
    if (window.WH?.Tooltips?.refreshLinks) {
        window.WH.Tooltips.refreshLinks();
    } else {
        window.$WowheadPower?.refreshLinks?.();
    }
}

export function initCollection() {
    const opener = document.querySelector('[data-collection-open]');
    const dialog = document.querySelector('[data-collection]');

    if (!opener || !dialog) {
        return;
    }

    const storage = localStorageOrNone();
    const storageKey = `collection:${opener.dataset.collectionVersion}`;
    const count = opener.querySelector('[data-collection-count]');
    const simc = dialog.querySelector('[data-collection-simc]');
    const empty = dialog.querySelector('[data-collection-empty]');
    const list = dialog.querySelector('[data-collection-list]');
    const tbody = dialog.querySelector('[data-collection-rows]');
    const rowData = new WeakMap();
    const pageRows = [];
    let entries = readEntries(storage, storageKey);

    for (const row of document.querySelectorAll('tr[data-collect]')) {
        try {
            const data = JSON.parse(row.dataset.collect);

            if (isEntry(data)) {
                rowData.set(row, data);
                pageRows.push(row);
            }
        } catch {
            // a row without usable data just can't be collected
        }
    }

    function renderDialog() {
        simc.value = simcLines(entries);
        empty.hidden = entries.length > 0;
        list.hidden = entries.length === 0;
        tbody.replaceChildren(
            ...entries.map((entry) => {
                const row = dialogRow(entry);
                rowData.set(row, entry);

                return row;
            }),
        );
        refreshWowheadLinks();
    }

    function render() {
        const keys = new Set(entries.map((entry) => entry.collect.key));

        for (const row of pageRows) {
            const collected = keys.has(rowData.get(row).collect.key);
            row.toggleAttribute('data-collected', collected);
            row.setAttribute('aria-selected', String(collected));
        }

        count.textContent = String(entries.length);

        if (dialog.open) {
            renderDialog();
        }
    }

    function toggle(row) {
        const data = rowData.get(row);
        const index = entries.findIndex((entry) => entry.collect.key === data.collect.key);
        const removedFromDialog = tbody.contains(row) ? [...tbody.rows].indexOf(row) : -1;

        entries = index === -1 ? [...entries, data] : entries.filter((_, position) => position !== index);
        writeEntries(storage, storageKey, entries);
        render();

        // keyboard users keep their place in the list instead of falling back to the page
        if (removedFromDialog !== -1) {
            (tbody.rows[Math.min(removedFromDialog, tbody.rows.length - 1)] ?? simc).focus();
        }
    }

    document.addEventListener('dblclick', (event) => {
        const row = event.target.closest('tr[data-collect]');

        // the first click already opened the link
        if (row && rowData.has(row) && !event.target.closest('a')) {
            window.getSelection()?.removeAllRanges();
            toggle(row);
        }
    });

    document.addEventListener('keydown', (event) => {
        if (event.key === 'Enter' && event.target.matches?.('tr[data-collect]') && rowData.has(event.target)) {
            event.preventDefault();
            toggle(event.target);
        }
    });

    window.addEventListener('storage', (event) => {
        if (event.key === storageKey || event.key === null) {
            entries = readEntries(storage, storageKey);
            render();
        }
    });

    opener.addEventListener('click', () => {
        renderDialog();
        dialog.showModal();
    });

    dialog.querySelector('[data-collection-close]').addEventListener('click', () => dialog.close());

    // the panel fills the dialog, so only the backdrop is the dialog itself
    dialog.addEventListener('click', (event) => {
        if (event.target === dialog) {
            dialog.close();
        }
    });

    dialog.querySelector('[data-collection-clear]').addEventListener('click', () => {
        // the collection has no undo and outlives the session
        if (entries.length > 0 && window.confirm('Remove every item from the collection?')) {
            entries = [];
            writeEntries(storage, storageKey, entries);
            render();
        }
    });

    for (const type of ['focus', 'click']) {
        simc.addEventListener(type, () => simc.select());
    }

    render();
}
