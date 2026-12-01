use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use indexmap::IndexMap;

use super::php;

/// Reads DB2 CSV exports and game tables downloaded from wago.tools. Rows are streamed because
/// ItemSparse alone is ~50 MB.
pub struct Db2Directory {
    path: PathBuf,
}

/// A table row, whose cells are read by column name.
#[derive(Clone, Debug)]
pub struct Row {
    table: Arc<Table>,
    record: csv::StringRecord,
}

#[derive(Debug)]
struct Table {
    name: String,
    columns: HashMap<String, usize>,
}

impl Row {
    /// A cell, or an empty string when the row is short of it, as PHP pads short rows.
    ///
    /// # Panics
    ///
    /// Panics when the table has no such column, which means the export's layout changed.
    pub fn get(&self, column: &str) -> &str {
        let Some(index) = self.table.columns.get(column) else {
            panic!("DB2 table {} has no column {column}", self.table.name);
        };

        self.record.get(*index).unwrap_or("")
    }

    pub fn int(&self, column: &str) -> i64 {
        php::int(self.get(column))
    }
}

/// A table's rows by a column's value, in the order their first row came; a later row with the
/// same value replaces the earlier one in its place, as a PHP array does.
pub type Keyed = IndexMap<i64, Row>;

pub type Grouped = IndexMap<i64, Vec<Row>>;

impl Db2Directory {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn table_path(directory: &Path, table: &str) -> PathBuf {
        directory.join(format!("{table}.csv"))
    }

    pub fn game_table_path(directory: &Path, name: &str) -> PathBuf {
        directory.join(format!("gt_{name}.txt"))
    }

    pub fn hotfixes_path(directory: &Path) -> PathBuf {
        directory.join("hotfixes.json")
    }

    /// Table => time of its newest hotfix. Exports made without hotfix times report none.
    pub fn hotfixes(&self) -> laravel::Result<IndexMap<String, String>> {
        let path = Self::hotfixes_path(&self.path);

        if !path.exists() {
            return Ok(IndexMap::new());
        }

        let json: serde_json::Value = serde_json::from_slice(&std::fs::read(path)?)?;

        Ok(json
            .as_object()
            .into_iter()
            .flatten()
            .map(|(table, time)| (table.clone(), time.as_str().unwrap_or_default().to_owned()))
            .collect())
    }

    pub fn rows(&self, table: &str) -> laravel::Result<impl Iterator<Item = laravel::Result<Row>>> {
        let file = Self::table_path(&self.path, table);
        let reader = File::open(&file)
            .map_err(|error| laravel::Error::msg(format!("Missing DB2 export {}: {error}", file.display())))?;
        let mut reader = csv::ReaderBuilder::new()
            .flexible(true)
            .has_headers(true)
            .from_reader(std::io::BufReader::new(reader));
        let columns = reader
            .headers()?
            .iter()
            .enumerate()
            .map(|(index, column)| (column.to_owned(), index))
            .collect();
        let table = Arc::new(Table {
            name: table.to_owned(),
            columns,
        });

        Ok(reader
            .into_records()
            .filter(|record| !matches!(record, Ok(record) if record.len() == 1 && record[0].is_empty()))
            .map(move |record| {
                Ok(Row {
                    table: Arc::clone(&table),
                    record: record?,
                })
            }))
    }

    pub fn keyed(&self, table: &str, key: &str, filter: impl Fn(&Row) -> bool) -> laravel::Result<Keyed> {
        let mut result = IndexMap::new();

        for row in self.rows(table)? {
            let row = row?;

            if filter(&row) {
                result.insert(row.int(key), row);
            }
        }

        Ok(result)
    }

    pub fn grouped(&self, table: &str, key: &str, filter: impl Fn(&Row) -> bool) -> laravel::Result<Grouped> {
        let mut result: Grouped = IndexMap::new();

        for row in self.rows(table)? {
            let row = row?;

            if filter(&row) {
                result.entry(row.int(key)).or_default().push(row);
            }
        }

        Ok(result)
    }

    /// Tab-separated game table keyed by its first column (item level).
    pub fn game_table(&self, name: &str) -> laravel::Result<HashMap<i64, HashMap<String, f64>>> {
        let contents = std::fs::read_to_string(Self::game_table_path(&self.path, name))?;
        let mut lines = contents.trim().lines();
        let header: Vec<&str> = lines.next().unwrap_or_default().split('\t').collect();

        Ok(lines
            .map(|line| {
                let values: Vec<f64> = line.split('\t').map(php::float).collect();
                #[allow(clippy::cast_possible_truncation)]
                let level = values.first().copied().unwrap_or_default() as i64;

                (
                    level,
                    header.iter().map(|column| (*column).to_owned()).zip(values).collect(),
                )
            })
            .collect())
    }
}
