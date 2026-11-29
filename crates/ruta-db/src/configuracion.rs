//! Repositorio de configuración global (pares clave/valor).

use crate::error::ErrorDb;
use crate::valor::texto;
use rusqlite::{params, Connection};
use rust_decimal::Decimal;
use ruta_core::Configuracion;

/// Claves usadas en la tabla `configuracion`.
pub mod claves {
    pub const MONEDA: &str = "moneda";
    pub const PRECIO_COMBUSTIBLE_L: &str = "precio_combustible_l";
    pub const PORCENTAJE_GANANCIA: &str = "porcentaje_ganancia";
    pub const RECARGO_NOCTURNO_PCT: &str = "recargo_nocturno_pct";
}

fn a_decimal(clave: &str, valor: &str) -> Result<Decimal, ErrorDb> {
    valor.parse().map_err(|_| ErrorDb::Decimal {
        // El nombre de la columna en la BD es `valor`; se informa la clave para
        // que el mensaje sea útil.
        columna: "configuracion.valor",
        valor: format!("{clave}={valor}"),
    })
}

/// Lee la configuración. Las claves ausentes toman el valor por defecto
/// (`Configuracion::default()`). Las claves desconocidas se ignoran.
pub fn obtener(con: &Connection) -> Result<Configuracion, ErrorDb> {
    let mut config = Configuracion::default();
    let mut stmt = con.prepare("SELECT clave, valor FROM configuracion")?;
    let filas = stmt.query_map([], |fila| {
        Ok((fila.get::<_, String>(0)?, fila.get::<_, String>(1)?))
    })?;

    for fila in filas {
        let (clave, valor) = fila?;
        match clave.as_str() {
            claves::MONEDA => config.moneda = valor,
            claves::PRECIO_COMBUSTIBLE_L => {
                config.precio_combustible_l = a_decimal(&clave, &valor)?
            }
            claves::PORCENTAJE_GANANCIA => config.porcentaje_ganancia = a_decimal(&clave, &valor)?,
            claves::RECARGO_NOCTURNO_PCT => {
                config.recargo_nocturno_pct = a_decimal(&clave, &valor)?
            }
            // Clave de una versión futura: no rompe la lectura.
            _ => {}
        }
    }

    Ok(config)
}

/// Guarda toda la configuración (upsert por clave) en una transacción.
pub fn guardar(con: &mut Connection, config: &Configuracion) -> Result<(), ErrorDb> {
    ErrorDb::validar(config.validar())?;

    let dispositivo = crate::sync::dispositivo_id(con)?;
    let tx = con.transaction()?;
    {
        let mut stmt = tx.prepare(
            "INSERT INTO configuracion (clave, valor, updated_at, updated_by)
             VALUES (?1, ?2, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), ?3)
             ON CONFLICT (clave) DO UPDATE SET
                 valor = excluded.valor,
                 updated_at = excluded.updated_at,
                 updated_by = excluded.updated_by",
        )?;
        let pares = [
            (claves::MONEDA, config.moneda.trim().to_string()),
            (
                claves::PRECIO_COMBUSTIBLE_L,
                texto(config.precio_combustible_l),
            ),
            (
                claves::PORCENTAJE_GANANCIA,
                texto(config.porcentaje_ganancia),
            ),
            (
                claves::RECARGO_NOCTURNO_PCT,
                texto(config.recargo_nocturno_pct),
            ),
        ];
        for (clave, valor) in pares {
            stmt.execute(params![clave, valor, dispositivo])?;
        }
    }
    tx.commit()?;

    Ok(())
}
