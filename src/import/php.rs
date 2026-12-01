//! PHP's conversions and JSON encoding, so the imports write the datasets the PHP app wrote.

use indexmap::IndexMap;
use serde::ser::{SerializeMap, SerializeSeq};
use serde::{Serialize, Serializer};

/// PHP's `(int)` cast of a DB2 cell: a leading number, or 0.
pub fn int(value: &str) -> i64 {
    let value = value.trim_start();

    if let Ok(number) = value.parse::<i64>() {
        return number;
    }

    if let Ok(number) = value.parse::<f64>() {
        #[allow(clippy::cast_possible_truncation)]
        return number as i64;
    }

    let digits = value
        .char_indices()
        .take_while(|(index, char)| char.is_ascii_digit() || (*index == 0 && matches!(char, '-' | '+')))
        .map(|(index, char)| index + char.len_utf8())
        .last()
        .unwrap_or(0);

    value[..digits].parse().unwrap_or(0)
}

/// PHP's `(float)` cast of a DB2 or game table cell.
pub fn float(value: &str) -> f64 {
    value.trim().parse().unwrap_or(0.0)
}

/// `json_encode($value, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE)`.
pub fn pretty_json(value: &impl Serialize) -> serde_json::Result<String> {
    let mut output = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(b"    ");
    value.serialize(&mut serde_json::Serializer::with_formatter(&mut output, formatter))?;

    // PHP escapes the line terminators JavaScript once rejected in strings, which serde_json doesn't.
    Ok(String::from_utf8(output)
        .expect("serde_json writes UTF-8")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029"))
}

/// An empty PHP array encodes as a JSON list, whether it would otherwise be an object or not.
pub fn map_or_empty_list<S, K, V>(map: &IndexMap<K, V>, serializer: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
    K: Serialize,
    V: Serialize,
{
    if map.is_empty() {
        return serializer.serialize_seq(Some(0))?.end();
    }

    let mut entries = serializer.serialize_map(Some(map.len()))?;

    for (key, value) in map {
        entries.serialize_entry(key, value)?;
    }

    entries.end()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn int_reads_the_leading_number() {
        assert_eq!(int("12"), 12);
        assert_eq!(int("-1"), -1);
        assert_eq!(int(""), 0);
        assert_eq!(int("1.9"), 1);
        assert_eq!(int("4294967295"), 4_294_967_295);
        assert_eq!(int("12abc"), 12);
    }

    #[test]
    fn json_matches_php_pretty_print() {
        let mut map = IndexMap::new();
        map.insert(12, vec!["a/b", "é\u{2028}"]);

        #[derive(Serialize)]
        struct Value {
            #[serde(serialize_with = "map_or_empty_list")]
            empty: IndexMap<String, i64>,
            map: IndexMap<i64, Vec<&'static str>>,
            object: serde_json::Map<String, serde_json::Value>,
        }

        let json = pretty_json(&Value {
            empty: IndexMap::new(),
            map,
            object: serde_json::Map::new(),
        })
        .unwrap();

        assert_eq!(
            json,
            "{\n    \"empty\": [],\n    \"map\": {\n        \"12\": [\n            \"a/b\",\n            \"é\\u2028\"\n        ]\n    },\n    \"object\": {}\n}"
        );
    }
}
