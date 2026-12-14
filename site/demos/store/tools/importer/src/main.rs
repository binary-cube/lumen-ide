//! Reads a supplier's price list and prints what changed.

use std::collections::HashMap;
use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::Deserialize;

/// A row of the supplier's file.
#[derive(Debug, Clone, Deserialize)]
struct Row {
    sku: String,
    title: String,
    price_cents: u32,
}

/// The products by their code, the last row winning.
fn read(path: &PathBuf) -> Result<HashMap<String, Row>> {
    let mut reader = csv::Reader::from_path(path)
        .with_context(|| format!("can't open {}", path.display()))?;
    reader
        .deserialize()
        .map(|row| {
            let row: Row = row?;
            Ok((row.sku.clone(), row))
        })
        .collect()
}

fn main() -> Result<()> {
    let path = std::env::args().nth(1).map(PathBuf::from).context("which file?")?;
    let products = read(&path)?;
    for row in products.values().filter(|row| row.price_cents > 0) {
        println!("{:<8} {:<30} {:>8.2}", row.sku, row.title, f64::from(row.price_cents) / 100.0);
    }
    Ok(())
}
