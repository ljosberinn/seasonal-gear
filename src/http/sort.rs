use std::collections::BTreeMap;

use serde::Serialize;

use super::query::Query;
use crate::gear::{Column, Sort};

#[derive(Serialize)]
pub struct SortHeader {
    /// The page sorted the way a click on the header changes it to.
    href: String,
    /// The header's `aria-sort`.
    direction: Option<&'static str>,
}

pub fn parse<C: Column>(query: &Query) -> Option<Sort<C>> {
    query.value("sort").and_then(Sort::parse)
}

/// Each column's header by its key. A new order starts over on the first page.
pub fn headers<C: Column>(sort: Option<Sort<C>>, query: &Query, path: &str) -> BTreeMap<&'static str, SortHeader> {
    let query = query.without(&["sort", "page"]);

    C::ALL
        .iter()
        .map(|&column| {
            let href = match Sort::after(sort, column) {
                Some(next) => query.clone().push("sort", next.value()).url(path),
                None => query.url(path),
            };
            let direction = sort
                .filter(|sort| sort.column == column)
                .map(|sort| if sort.descending { "descending" } else { "ascending" });

            (column.key(), SortHeader { href, direction })
        })
        .collect()
}
