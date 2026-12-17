//! Generating anonymized dummy rows from a schema.
//!
//! Nothing here reads the real data: values are derived from the column name,
//! its declared type and a seed, so a seeded database never contains anything
//! that came from the original.

use crate::model::{Column, Table};

/// A small deterministic generator, so the same seed always gives the same rows.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        // xorshift64*, good enough for fake data and free of dependencies.
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, bound: u64) -> u64 {
        if bound == 0 {
            0
        } else {
            self.next() % bound
        }
    }
}

/// INSERT statements for `rows` fake rows in `table`.
#[must_use]
pub fn statements(table: &Table, rows: u32, seed: u64) -> Vec<String> {
    let mut rng = Rng(seed | 1);
    let columns = &table.columns;
    let column_list = columns
        .iter()
        .map(|column| format!("\"{}\"", column.name))
        .collect::<Vec<_>>()
        .join(", ");

    (1..=rows)
        .map(|row| {
            let values = columns
                .iter()
                .map(|column| value(column, row, &mut rng))
                .collect::<Vec<_>>()
                .join(", ");
            format!(
                "INSERT INTO \"{}\" ({column_list}) VALUES ({values});",
                table.name
            )
        })
        .collect()
}

fn value(column: &Column, row: u32, rng: &mut Rng) -> String {
    let name = column.name.to_ascii_lowercase();
    let ty = column.ty.to_ascii_lowercase();
    let integer = ty.contains("int");
    let real = ty.contains("real") || ty.contains("numeric") || ty.contains("decimal");

    if name.contains("email") {
        return format!("'user{row}.{}@example.invalid'", rng.below(1000));
    }
    if name.contains("phone") {
        return format!("'+1555{row:07}'");
    }
    if name.contains("name") || name.contains("title") || name.contains("label") {
        return format!("'{}-{row:04}'", word(&name, row, rng));
    }
    if name.contains("date") || name.contains("time") || name.contains("_at") {
        return "'2026-01-01 00:00:00'".to_string();
    }
    if name.contains("url") {
        return format!("'https://example.invalid/{row}'");
    }
    if name.contains("uuid") || ty.contains("uuid") {
        return format!("'00000000-0000-4000-8000-{row:012}'");
    }
    if integer {
        return row.to_string();
    }
    if real {
        return format!("{}.{:02}", rng.below(1000), rng.below(100));
    }
    if ty.contains("bool") {
        return if row.is_multiple_of(2) { "1" } else { "0" }.to_string();
    }
    format!("'text-{row:04}'")
}

fn word(name: &str, row: u32, rng: &mut Rng) -> String {
    let pool = ["alpha", "bravo", "cedar", "delta", "ember", "flint"];
    let offset = usize::try_from(rng.below(pool.len() as u64)).unwrap_or(0);
    let row_index = usize::try_from(row).unwrap_or(0);
    let pick = (offset + row_index + name.len()) % pool.len();
    pool[pick].to_string()
}
