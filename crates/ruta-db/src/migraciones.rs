//! Migraciones versionadas del esquema.
//!
//! Se usa `PRAGMA user_version` como registro de la versión aplicada. Cada
//! entrada del arreglo se aplica una sola vez, dentro de una transacción, en
//! orden ascendente. Para agregar un cambio: sube un archivo SQL nuevo a
//! `migrations/` y añade su entrada al final de [`MIGRACIONES`].

use crate::error::ErrorDb;
use rusqlite::Connection;

/// Lista ordenada de `(versión, SQL)`. Nunca editar una migración ya publicada.
pub(crate) const MIGRACIONES: &[(i64, &str)] = &[
    (1, include_str!("../migrations/0001_inicial.sql")),
    (2, include_str!("../migrations/0002_sincronizacion.sql")),
];

/// Última versión que entiende esta compilación.
pub(crate) fn version_objetivo() -> i64 {
    MIGRACIONES.last().map(|(v, _)| *v).unwrap_or(0)
}

/// Lleva el esquema de la base hasta [`version_objetivo`].
pub(crate) fn aplicar(con: &mut Connection) -> Result<(), ErrorDb> {
    let actual: i64 = con.query_row("PRAGMA user_version", [], |fila| fila.get(0))?;
    let objetivo = version_objetivo();

    if actual > objetivo {
        return Err(ErrorDb::EsquemaFuturo {
            encontrada: actual,
            soportada: objetivo,
        });
    }

    for (version, sql) in MIGRACIONES {
        if *version <= actual {
            continue;
        }
        let tx = con.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", version)?;
        tx.commit()?;
    }

    Ok(())
}
