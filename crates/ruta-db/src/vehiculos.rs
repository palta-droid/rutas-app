//! Repositorio de perfiles de vehículo.

use crate::error::ErrorDb;
use crate::valor::{booleano, decimal, texto};
use rusqlite::{params, Connection, OptionalExtension, Row};
use ruta_core::Vehiculo;
use ruta_sync::Entidad;

const CAMPOS: &str = "id, nombre, rendimiento_km_l, tarifa_hora, porcentaje_ganancia, \
                      recargo_nocturno_pct, activo";

fn desde_fila(fila: &Row<'_>) -> Result<Vehiculo, ErrorDb> {
    Ok(Vehiculo {
        id: Some(fila.get("id")?),
        nombre: fila.get("nombre")?,
        rendimiento_km_l: decimal(fila, "rendimiento_km_l")?,
        tarifa_hora: decimal(fila, "tarifa_hora")?,
        porcentaje_ganancia: decimal(fila, "porcentaje_ganancia")?,
        recargo_nocturno_pct: decimal(fila, "recargo_nocturno_pct")?,
        activo: booleano(fila, "activo")?,
    })
}

/// Inserta un vehículo y devuelve su id.
pub fn crear(con: &Connection, vehiculo: &Vehiculo) -> Result<i64, ErrorDb> {
    ErrorDb::validar(vehiculo.validar())?;

    let dispositivo = crate::sync::dispositivo_id(con)?;
    let uuid = uuid::Uuid::new_v4().to_string();

    con.execute(
        "INSERT INTO vehiculos
             (nombre, rendimiento_km_l, tarifa_hora, porcentaje_ganancia,
              recargo_nocturno_pct, activo, uuid, updated_at, updated_by)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7,
                 strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), ?8)",
        params![
            vehiculo.nombre.trim(),
            texto(vehiculo.rendimiento_km_l),
            texto(vehiculo.tarifa_hora),
            texto(vehiculo.porcentaje_ganancia),
            texto(vehiculo.recargo_nocturno_pct),
            vehiculo.activo as i64,
            uuid,
            dispositivo,
        ],
    )?;

    Ok(con.last_insert_rowid())
}

/// Actualiza todos los campos del vehículo. Requiere que tenga `id`.
pub fn actualizar(con: &Connection, vehiculo: &Vehiculo) -> Result<(), ErrorDb> {
    let Some(id) = vehiculo.id else {
        return Err(ErrorDb::IdRequerido {
            entidad: "el vehículo",
        });
    };
    ErrorDb::validar(vehiculo.validar())?;

    let dispositivo = crate::sync::dispositivo_id(con)?;
    let filas = con.execute(
        "UPDATE vehiculos
            SET nombre = ?1, rendimiento_km_l = ?2, tarifa_hora = ?3,
                porcentaje_ganancia = ?4, recargo_nocturno_pct = ?5, activo = ?6,
                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), updated_by = ?7
          WHERE id = ?8",
        params![
            vehiculo.nombre.trim(),
            texto(vehiculo.rendimiento_km_l),
            texto(vehiculo.tarifa_hora),
            texto(vehiculo.porcentaje_ganancia),
            texto(vehiculo.recargo_nocturno_pct),
            vehiculo.activo as i64,
            dispositivo,
            id,
        ],
    )?;

    if filas == 0 {
        return Err(ErrorDb::NoEncontrado {
            entidad: "el vehículo",
            id,
        });
    }
    Ok(())
}

/// Busca un vehículo por id.
pub fn obtener(con: &Connection, id: i64) -> Result<Option<Vehiculo>, ErrorDb> {
    let sql = format!("SELECT {CAMPOS} FROM vehiculos WHERE id = ?1");
    let mut stmt = con.prepare(&sql)?;
    let mut filas = stmt.query(params![id])?;
    match filas.next()? {
        Some(fila) => Ok(Some(desde_fila(fila)?)),
        None => Ok(None),
    }
}

/// Lista vehículos ordenados por nombre. Con `solo_activos` filtra los inactivos.
pub fn listar(con: &Connection, solo_activos: bool) -> Result<Vec<Vehiculo>, ErrorDb> {
    let mut sql = format!("SELECT {CAMPOS} FROM vehiculos");
    if solo_activos {
        sql.push_str(" WHERE activo = 1");
    }
    sql.push_str(" ORDER BY nombre COLLATE NOCASE, id");

    let mut stmt = con.prepare(&sql)?;
    let mut filas = stmt.query([])?;
    let mut vehiculos = Vec::new();
    while let Some(fila) = filas.next()? {
        vehiculos.push(desde_fila(fila)?);
    }
    Ok(vehiculos)
}

/// Marca un vehículo como inactivo sin borrarlo (los viajes lo referencian).
pub fn desactivar(con: &Connection, id: i64) -> Result<(), ErrorDb> {
    let dispositivo = crate::sync::dispositivo_id(con)?;
    let filas = con.execute(
        "UPDATE vehiculos
            SET activo = 0,
                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
                updated_by = ?1
          WHERE id = ?2",
        params![dispositivo, id],
    )?;
    if filas == 0 {
        return Err(ErrorDb::NoEncontrado {
            entidad: "el vehículo",
            id,
        });
    }
    Ok(())
}

/// Borra un vehículo. Sus viajes quedan con `vehiculo_id = NULL`.
///
/// Deja un tombstone para que el borrado se propague en el próximo sync.
pub fn eliminar(con: &Connection, id: i64) -> Result<bool, ErrorDb> {
    let uuid: Option<String> = con
        .query_row(
            "SELECT uuid FROM vehiculos WHERE id = ?1",
            params![id],
            |fila| fila.get(0),
        )
        .optional()?;
    let Some(uuid) = uuid else {
        return Ok(false);
    };

    let dispositivo = crate::sync::dispositivo_id(con)?;
    let tx = con.unchecked_transaction()?;
    let filas = tx.execute("DELETE FROM vehiculos WHERE id = ?1", params![id])?;
    if filas == 0 {
        return Ok(false);
    }
    crate::sync::registrar_tombstone(&tx, Entidad::Vehiculo, &uuid, &dispositivo)?;
    tx.commit()?;

    Ok(true)
}
