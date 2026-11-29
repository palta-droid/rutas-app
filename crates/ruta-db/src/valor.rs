//! Conversión entre `Decimal` y las columnas TEXT de SQLite.

use crate::error::ErrorDb;
use rusqlite::Row;
use rust_decimal::Decimal;
use std::str::FromStr;

/// Lee una columna TEXT y la interpreta como decimal, sin pérdida.
pub(crate) fn decimal(fila: &Row<'_>, columna: &'static str) -> Result<Decimal, ErrorDb> {
    let valor: String = fila.get(columna)?;
    Decimal::from_str(&valor).map_err(|_| ErrorDb::Decimal { columna, valor })
}

/// Serializa un decimal para guardarlo en una columna TEXT.
pub(crate) fn texto(valor: Decimal) -> String {
    valor.to_string()
}

/// Convierte el `0/1` de SQLite a `bool`.
pub(crate) fn booleano(fila: &Row<'_>, columna: &'static str) -> Result<bool, ErrorDb> {
    let valor: i64 = fila.get(columna)?;
    Ok(valor != 0)
}
