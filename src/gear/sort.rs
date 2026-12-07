use std::cmp::Ordering;

/// A table column that can order the list, named by `key` in the `sort` query parameter.
pub trait Column: Copy + PartialEq + 'static {
    const ALL: &'static [Self];

    fn key(self) -> &'static str;
}

/// The column a table is ordered by ahead of its default order, written `slot`, or `-slot` for
/// descending.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sort<C> {
    pub column: C,
    pub descending: bool,
}

impl<C: Column> Sort<C> {
    pub fn parse(value: &str) -> Option<Self> {
        let (descending, key) = value.strip_prefix('-').map_or((false, value), |key| (true, key));

        C::ALL
            .iter()
            .copied()
            .find(|column| column.key() == key)
            .map(|column| Self { column, descending })
    }

    pub fn value(self) -> String {
        format!("{}{}", if self.descending { "-" } else { "" }, self.column.key())
    }

    /// What clicking `column` changes `current` to: ascending, then descending, then back to the
    /// default order.
    pub fn after(current: Option<Self>, column: C) -> Option<Self> {
        match current {
            Some(current) if current.column == column => (!current.descending).then_some(Self {
                column,
                descending: true,
            }),
            _ => Some(Self {
                column,
                descending: false,
            }),
        }
    }

    pub fn order(self, ascending: Ordering) -> Ordering {
        if self.descending {
            ascending.reverse()
        } else {
            ascending
        }
    }

    /// Blank labels, such as the type of a neck, stay last in either direction.
    pub fn labels(self, a: &str, b: &str) -> Ordering {
        a.is_empty().cmp(&b.is_empty()).then_with(|| self.order(a.cmp(b)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Test {
        Name,
        Type,
    }

    impl Column for Test {
        const ALL: &'static [Self] = &[Self::Name, Self::Type];

        fn key(self) -> &'static str {
            match self {
                Self::Name => "name",
                Self::Type => "type",
            }
        }
    }

    const fn sort(column: Test, descending: bool) -> Sort<Test> {
        Sort { column, descending }
    }

    #[test]
    fn a_leading_dash_sorts_descending() {
        assert_eq!(Sort::parse("type"), Some(sort(Test::Type, false)));
        assert_eq!(Sort::parse("-type"), Some(sort(Test::Type, true)));
        assert_eq!(Sort::<Test>::parse("slot"), None);
        assert_eq!(Sort::<Test>::parse("--type"), None);
        assert_eq!(sort(Test::Type, true).value(), "-type");
    }

    #[test]
    fn a_column_cycles_through_ascending_descending_and_unsorted() {
        assert_eq!(Sort::after(None, Test::Name), Some(sort(Test::Name, false)));
        assert_eq!(
            Sort::after(Some(sort(Test::Name, false)), Test::Name),
            Some(sort(Test::Name, true))
        );
        assert_eq!(Sort::after(Some(sort(Test::Name, true)), Test::Name), None);
        assert_eq!(
            Sort::after(Some(sort(Test::Name, true)), Test::Type),
            Some(sort(Test::Type, false))
        );
    }

    #[test]
    fn blank_labels_stay_last() {
        for descending in [false, true] {
            assert_eq!(sort(Test::Type, descending).labels("", "Mail"), Ordering::Greater);
        }

        assert_eq!(sort(Test::Type, false).labels("Cloth", "Mail"), Ordering::Less);
        assert_eq!(sort(Test::Type, true).labels("Cloth", "Mail"), Ordering::Greater);
    }
}
