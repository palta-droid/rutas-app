//! Repositorio de perfiles de vehículo.

use crate::error::ErrorDb;
use crate::valor::{booleano, decimal, texto};
use rusqlite::{params, Connection, Row};
use ruta_core::Vehiculo;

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

    con.execute(
        "INSERT INTO vehiculos
             (nombre, rendimiento_km_l, tarifa_hora, porcentaje_ganancia,
              recargo_nocturno_pct, activo)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            vehiculo.nombre.trim(),
            texto(vehiculo.rendimiento_km_l),
            texto(vehiculo.tarifa_hora),
            texto(vehiculo.porcentaje_ganancia),
            texto(vehiculo.recargo_nocturno_pct),
            vehiculo.activo as i64,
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

    let filas = con.execute(
        "UPDATE vehiculos
            SET nombre = ?1, rendimiento_km_l = ?2, tarifa_hora = ?3,
                porcentaje_ganancia = ?4, recargo_nocturno_pct = ?5, activo = ?6
          WHERE id = ?7",
        params![
            vehiculo.nombre.trim(),
            texto(vehiculo.rendimiento_km_l),
            texto(vehiculo.tarifa_hora),
            texto(vehiculo.porcentaje_ganancia),
            texto(vehiculo.recargo_nocturno_pct),
            vehiculo.activo as i64,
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
    let filas = con.execute("UPDATE vehiculos SET activo = 0 WHERE id = ?1", params![id])?;
    if filas == 0 {
        return Err(ErrorDb::NoEncontrado {
            entidad: "el vehículo",
            id,
        });
    }
    Ok(())
}

/// Borra un vehículo. Sus viajes quedan con `vehiculo_id = NULL`.
pub fn eliminar(con: &Connection, id: i64) -> Result<bool, ErrorDb> {
    let filas = con.execute("DELETE FROM vehiculos WHERE id = ?1", params![id])?;
    Ok(filas > 0)
}
