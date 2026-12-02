/// A query string's parameters in their order, read as PHP reads them: `name[]` and `name[0]` add
/// to the list `name`, and a later `name` replaces an earlier one.
#[derive(Clone, Debug, Default)]
pub struct Query(Vec<(String, String)>);

impl Query {
    pub fn parse(query: Option<&str>) -> Self {
        Self(
            query
                .map(|query| form_urlencoded::parse(query.as_bytes()).into_owned().collect())
                .unwrap_or_default(),
        )
    }

    /// The last nonempty value of `name`.
    pub fn value(&self, name: &str) -> Option<&str> {
        self.0
            .iter()
            .rev()
            .find(|(key, value)| key == name && !value.is_empty())
            .map(|(_, value)| value.as_str())
    }

    /// The nonempty values of the list `name`, or `None` when the query doesn't have it.
    pub fn list(&self, name: &str) -> Option<Vec<&str>> {
        let values: Vec<&str> = self
            .0
            .iter()
            .filter(|(key, _)| is_list_entry(key, name))
            .map(|(_, value)| value.as_str())
            .collect();

        (!values.is_empty()).then(|| values.into_iter().filter(|value| !value.is_empty()).collect())
    }

    /// Without the parameters or lists named `names`.
    #[must_use]
    pub fn without(&self, names: &[&str]) -> Self {
        Self(
            self.0
                .iter()
                .filter(|(key, _)| !names.iter().any(|name| key == name || is_list_entry(key, name)))
                .cloned()
                .collect(),
        )
    }

    /// Without the parameters that have no value, which Laravel reads as null and leaves out of the
    /// links it builds from a query.
    #[must_use]
    pub fn without_empty(&self) -> Self {
        Self(self.0.iter().filter(|(_, value)| !value.is_empty()).cloned().collect())
    }

    /// With `name` set to `value`, in its place if the query has it, like PHP's `array_merge`.
    #[must_use]
    pub fn with(mut self, name: &str, value: impl ToString) -> Self {
        let value = value.to_string();

        match self.0.iter().position(|(key, _)| key == name) {
            Some(index) => {
                self.0[index].1 = value;
                let mut seen = 0;
                self.0.retain(|(key, _)| {
                    seen += usize::from(key == name);
                    key != name || seen == 1
                });
                self
            }
            None => self.push(name, value),
        }
    }

    #[must_use]
    pub fn push(mut self, name: &str, value: impl ToString) -> Self {
        self.0.push((name.to_owned(), value.to_string()));
        self
    }

    #[must_use]
    pub fn push_list(mut self, name: &str, values: impl IntoIterator<Item = impl ToString>) -> Self {
        let entry = format!("{name}[]");
        self.0
            .extend(values.into_iter().map(|value| (entry.clone(), value.to_string())));
        self
    }

    /// Followed by `rest`'s parameters, like PHP's `[...] + $query`.
    #[must_use]
    pub fn and(mut self, rest: Self) -> Self {
        self.0.extend(rest.0);
        self
    }

    /// `path` with the query, if any.
    pub fn url(&self, path: &str) -> String {
        let url = laravel::url::to(path);

        if self.0.is_empty() {
            return url;
        }

        let query = form_urlencoded::Serializer::new(String::new())
            .extend_pairs(&self.0)
            .finish();

        format!("{url}?{query}")
    }
}

fn is_list_entry(key: &str, name: &str) -> bool {
    key.strip_prefix(name)
        .and_then(|rest| rest.strip_prefix('['))
        .is_some_and(|index| {
            index
                .strip_suffix(']')
                .is_some_and(|index| index.bytes().all(|byte| byte.is_ascii_digit()))
        })
}

#[cfg(test)]
mod tests {
    use super::Query;

    #[test]
    fn lists_read_brackets_with_or_without_an_index() {
        let query = Query::parse(Some("stats%5B%5D=crit&stats[1]=haste&stats=vers&statsx[]=mastery"));

        assert_eq!(query.list("stats"), Some(vec!["crit", "haste"]));
        assert_eq!(query.value("stats"), Some("vers"));
        assert_eq!(query.list("sources"), None);
    }

    #[test]
    fn empty_entries_still_name_the_list() {
        assert_eq!(Query::parse(Some("sources[]=")).list("sources"), Some(vec![]));
    }

    #[test]
    fn added_parameters_lead() {
        let rest = Query::parse(Some("slot=head&stats[]=crit&set=1")).without(&["set", "stats"]);
        let query = Query::default()
            .push_list("sources", ["raid", "tier"])
            .push("encounter", 2)
            .and(rest);

        assert_eq!(
            query.0,
            [
                ("sources[]".to_owned(), "raid".to_owned()),
                ("sources[]".to_owned(), "tier".to_owned()),
                ("encounter".to_owned(), "2".to_owned()),
                ("slot".to_owned(), "head".to_owned()),
            ]
        );
    }

    #[test]
    fn set_parameters_keep_their_place() {
        let query = Query::parse(Some("class=mage&slot=&page=2&class=rogue"))
            .without_empty()
            .with("class", "warrior")
            .with("page", 3)
            .with("bonus", "any");

        assert_eq!(
            query.0,
            [
                ("class".to_owned(), "warrior".to_owned()),
                ("page".to_owned(), "3".to_owned()),
                ("bonus".to_owned(), "any".to_owned()),
            ]
        );
    }
}
