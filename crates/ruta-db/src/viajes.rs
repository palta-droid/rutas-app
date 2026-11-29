//! Repositorio de viajes: guarda el snapshot completo y permite consultarlo.
//!
//! `guardar` escribe el viaje y sus costos adicionales en una sola transacción:
//! o se guarda todo, o no se guarda nada.

use crate::error::ErrorDb;
use crate::valor::{booleano, decimal, texto};
use rusqlite::types::Value;
use rusqlite::{params, params_from_iter, Connection, OptionalExtension, Row};
use ruta_core::{CostoAdicional, Viaje};
use ruta_sync::Entidad;
use serde::{Deserialize, Serialize};

const CAMPOS: &str = "id, fecha, origen, destino, vehiculo_id, distancia_km, \
    precio_combustible_l, rendimiento_km_l, horas_conduccion, tarifa_hora, \
    porcentaje_ganancia, recargo_nocturno_pct, es_nocturno, litros, \
    costo_combustible, costo_conduccion, costos_adicionales_total, costo_total, \
    ganancia, recargo_nocturno, precio_final, notas, created_at";

/// Filtros del historial. Todos son opcionales y se combinan con AND.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FiltroViajes {
    /// Fecha mínima inclusive, `YYYY-MM-DD`.
    pub desde: Option<String>,
    /// Fecha máxima inclusive, `YYYY-MM-DD`.
    pub hasta: Option<String>,
    /// Busca este texto en origen o destino (sin distinguir mayúsculas).
    pub texto: Option<String>,
    /// Máximo de filas. `None` = todas.
    pub limite: Option<u32>,
    /// Filas a saltar (paginación).
    pub desplazamiento: Option<u32>,
}

impl FiltroViajes {
    /// Arma la cláusula WHERE y sus parámetros. Devuelve `("", [])` sin filtros.
    fn condiciones(&self) -> (String, Vec<Value>) {
        let mut partes: Vec<&str> = Vec::new();
        let mut valores: Vec<Value> = Vec::new();

        if let Some(desde) = self.desde.as_ref().filter(|s| !s.is_empty()) {
            partes.push("fecha >= ?");
            valores.push(Value::Text(desde.clone()));
        }
        if let Some(hasta) = self.hasta.as_ref().filter(|s| !s.is_empty()) {
            partes.push("fecha <= ?");
            valores.push(Value::Text(hasta.clone()));
        }
        if let Some(texto_filtro) = self.texto.as_ref().filter(|s| !s.trim().is_empty()) {
            partes.push("(origen LIKE ? COLLATE NOCASE OR destino LIKE ? COLLATE NOCASE)");
            let patron = format!("%{}%", texto_filtro.trim());
            valores.push(Value::Text(patron.clone()));
            valores.push(Value::Text(patron));
        }

        let sql = if partes.is_empty() {
            String::new()
        } else {
            format!(" WHERE {}", partes.join(" AND "))
        };
        (sql, valores)
    }
}

fn desde_fila(fila: &Row<'_>) -> Result<Viaje, ErrorDb> {
    Ok(Viaje {
        id: Some(fila.get("id")?),
        fecha: fila.get("fecha")?,
        origen: fila.get("origen")?,
        destino: fila.get("destino")?,
        vehiculo_id: fila.get("vehiculo_id")?,
        distancia_km: decimal(fila, "distancia_km")?,
        precio_combustible_l: decimal(fila, "precio_combustible_l")?,
        rendimiento_km_l: decimal(fila, "rendimiento_km_l")?,
        horas_conduccion: decimal(fila, "horas_conduccion")?,
        tarifa_hora: decimal(fila, "tarifa_hora")?,
        porcentaje_ganancia: decimal(fila, "porcentaje_ganancia")?,
        recargo_nocturno_pct: decimal(fila, "recargo_nocturno_pct")?,
        es_nocturno: booleano(fila, "es_nocturno")?,
        litros: decimal(fila, "litros")?,
        costo_combustible: decimal(fila, "costo_combustible")?,
        costo_conduccion: decimal(fila, "costo_conduccion")?,
        costos_adicionales_total: decimal(fila, "costos_adicionales_total")?,
        costo_total: decimal(fila, "costo_total")?,
        ganancia: decimal(fila, "ganancia")?,
        recargo_nocturno: decimal(fila, "recargo_nocturno")?,
        precio_final: decimal(fila, "precio_final")?,
        notas: fila.get("notas")?,
        created_at: fila.get("created_at")?,
        // Se cargan en una segunda consulta para no duplicar filas.
        costos_adicionales: Vec::new(),
    })
}

pub(crate) fn adicionales_de(
    con: &Connection,
    viaje_id: i64,
) -> Result<Vec<CostoAdicional>, ErrorDb> {
    let mut stmt = con.prepare(
        "SELECT concepto, monto FROM viajes_costos_adicionales
          WHERE viaje_id = ?1 ORDER BY id",
    )?;
    let filas = stmt.query_map(params![viaje_id], |fila| {
        Ok((
            fila.get::<_, String>("concepto")?,
            fila.get::<_, String>("monto")?,
        ))
    })?;

    let mut adicionales = Vec::new();
    for fila in filas {
        let (concepto, monto) = fila?;
        let monto = monto.parse().map_err(|_| ErrorDb::Decimal {
            columna: "viajes_costos_adicionales.monto",
            valor: monto.clone(),
        })?;
        adicionales.push(CostoAdicional { concepto, monto });
    }
    Ok(adicionales)
}

pub(crate) fn insertar_adicionales(
    con: &Connection,
    viaje_id: i64,
    adicionales: &[CostoAdicional],
) -> Result<(), ErrorDb> {
    let mut stmt = con.prepare(
        "INSERT INTO viajes_costos_adicionales (viaje_id, concepto, monto)
         VALUES (?1, ?2, ?3)",
    )?;
    for adicional in adicionales {
        stmt.execute(params![
            viaje_id,
            adicional.concepto.trim(),
            texto(adicional.monto)
        ])?;
    }
    Ok(())
}

/// Guarda un viaje con sus costos adicionales y devuelve el id asignado.
///
/// `created_at` lo pone la base de datos; el valor que traiga `viaje.created_at`
/// se ignora al insertar.
pub fn guardar(con: &mut Connection, viaje: &Viaje) -> Result<i64, ErrorDb> {
    ErrorDb::validar(viaje.validar())?;

    let dispositivo = crate::sync::dispositivo_id(con)?;
    let uuid = uuid::Uuid::new_v4().to_string();
    let vehiculo_uuid: Option<String> = match viaje.vehiculo_id {
        Some(id) => con
            .query_row(
                "SELECT uuid FROM vehiculos WHERE id = ?1",
                params![id],
                |fila| fila.get(0),
            )
            .optional()?,
        None => None,
    };

    let tx = con.transaction()?;
    tx.execute(
        "INSERT INTO viajes (
             fecha, origen, destino, vehiculo_id,
             distancia_km, precio_combustible_l, rendimiento_km_l,
             horas_conduccion, tarifa_hora, porcentaje_ganancia,
             recargo_nocturno_pct, es_nocturno,
             litros, costo_combustible, costo_conduccion,
             costos_adicionales_total, costo_total, ganancia,
             recargo_nocturno, precio_final, notas,
             uuid, updated_at, updated_by, vehiculo_uuid
         ) VALUES (
             ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12,
             ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21,
             ?22, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), ?23, ?24
         )",
        params![
            viaje.fecha,
            viaje.origen.trim(),
            viaje.destino.trim(),
            viaje.vehiculo_id,
            texto(viaje.distancia_km),
            texto(viaje.precio_combustible_l),
            texto(viaje.rendimiento_km_l),
            texto(viaje.horas_conduccion),
            texto(viaje.tarifa_hora),
            texto(viaje.porcentaje_ganancia),
            texto(viaje.recargo_nocturno_pct),
            viaje.es_nocturno as i64,
            texto(viaje.litros),
            texto(viaje.costo_combustible),
            texto(viaje.costo_conduccion),
            texto(viaje.costos_adicionales_total),
            texto(viaje.costo_total),
            texto(viaje.ganancia),
            texto(viaje.recargo_nocturno),
            texto(viaje.precio_final),
            viaje.notas.trim(),
            uuid,
            dispositivo,
            vehiculo_uuid,
        ],
    )?;

    let id = tx.last_insert_rowid();
    insertar_adicionales(&tx, id, &viaje.costos_adicionales)?;
    tx.commit()?;

    Ok(id)
}

/// Busca un viaje completo (incluye sus costos adicionales).
pub fn obtener(con: &Connection, id: i64) -> Result<Option<Viaje>, ErrorDb> {
    let sql = format!("SELECT {CAMPOS} FROM viajes WHERE id = ?1");
    let mut stmt = con.prepare(&sql)?;
    let mut filas = stmt.query(params![id])?;

    let Some(fila) = filas.next()? else {
        return Ok(None);
    };
    let mut viaje = desde_fila(fila)?;
    drop(filas);
    drop(stmt);

    viaje.costos_adicionales = adicionales_de(con, id)?;
    Ok(Some(viaje))
}

/// Lista viajes según el filtro, del más reciente al más antiguo.
pub fn listar(con: &Connection, filtro: &FiltroViajes) -> Result<Vec<Viaje>, ErrorDb> {
    let (where_sql, mut valores) = filtro.condiciones();
    let mut sql = format!("SELECT {CAMPOS} FROM viajes{where_sql} ORDER BY fecha DESC, id DESC");

    if let Some(limite) = filtro.limite {
        sql.push_str(" LIMIT ?");
        valores.push(Value::Integer(limite as i64));
        if let Some(desplazamiento) = filtro.desplazamiento {
            sql.push_str(" OFFSET ?");
            valores.push(Value::Integer(desplazamiento as i64));
        }
    } else if let Some(desplazamiento) = filtro.desplazamiento.filter(|d| *d > 0) {
        // SQLite exige LIMIT antes de OFFSET; -1 significa "sin límite".
        sql.push_str(" LIMIT -1 OFFSET ?");
        valores.push(Value::Integer(desplazamiento as i64));
    }

    let mut stmt = con.prepare(&sql)?;
    let mut filas = stmt.query(params_from_iter(valores))?;

    let mut viajes = Vec::new();
    while let Some(fila) = filas.next()? {
        let viaje = desde_fila(fila)?;
        viajes.push(viaje);
    }
    drop(filas);
    drop(stmt);

    // Los adicionales se cargan después de cerrar el cursor para no anidar
    // consultas sobre la misma conexión.
    for viaje in &mut viajes {
        if let Some(id) = viaje.id {
            viaje.costos_adicionales = adicionales_de(con, id)?;
        }
    }
    Ok(viajes)
}

/// Cuenta los viajes que cumplen el filtro (ignora `limite` y `desplazamiento`).
pub fn contar(con: &Connection, filtro: &FiltroViajes) -> Result<i64, ErrorDb> {
    let (where_sql, valores) = filtro.condiciones();
    let sql = format!("SELECT COUNT(*) FROM viajes{where_sql}");
    Ok(con.query_row(&sql, params_from_iter(valores), |fila| fila.get(0))?)
}

/// Borra un viaje y sus costos adicionales.
///
/// Deja un tombstone para que el borrado se propague en el próximo sync.
pub fn eliminar(con: &Connection, id: i64) -> Result<bool, ErrorDb> {
    let uuid: Option<String> = con
        .query_row(
            "SELECT uuid FROM viajes WHERE id = ?1",
            params![id],
            |fila| fila.get(0),
        )
        .optional()?;
    let Some(uuid) = uuid else {
        return Ok(false);
    };

    let dispositivo = crate::sync::dispositivo_id(con)?;
    let tx = con.unchecked_transaction()?;
    let filas = tx.execute("DELETE FROM viajes WHERE id = ?1", params![id])?;
    if filas == 0 {
        return Ok(false);
    }
    crate::sync::registrar_tombstone(&tx, Entidad::Viaje, &uuid, &dispositivo)?;
    tx.commit()?;

    Ok(true)
}
