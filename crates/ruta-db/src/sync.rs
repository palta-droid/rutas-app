//! Exportación y aplicación de snapshots para sincronizar dispositivos.
//!
//! El transporte (carpeta compartida, HTTP) no vive aquí: este módulo solo sabe
//! leer el estado completo de la base, fusionarlo y volver a escribirlo. Las
//! reglas de fusión están en `ruta-sync`.
//!
//! La aplicación es defensiva: antes de pisar una fila compara su versión con la
//! del snapshot, así importar un archivo viejo (o el mismo dos veces) no
//! retrocede datos.

use crate::error::ErrorDb;
use crate::valor::{booleano, decimal, texto};
use crate::viajes::{adicionales_de, insertar_adicionales};
use rusqlite::{params, Connection, OptionalExtension, Row};
pub use ruta_sync::Snapshot;
use ruta_sync::{gana, gana_o_igual, ConfigSync, Entidad, Tombstone, VehiculoSync, ViajeSync};
use serde::Serialize;
use uuid::Uuid;

/// Clave de `sync_estado` con el id estable de esta instalación.
pub const CLAVE_DEVICE_ID: &str = "device_id";
/// Clave de `sync_estado` con el nombre legible del dispositivo.
pub const CLAVE_DEVICE_NAME: &str = "device_name";

/// Resultado de aplicar un snapshot.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ResumenSync {
    pub viajes: usize,
    pub vehiculos: usize,
    pub configuracion: usize,
    pub borrados: usize,
    /// Filas del snapshot que se descartaron por ser más viejas.
    pub omitidos: usize,
}

fn ahora(con: &Connection) -> Result<String, ErrorDb> {
    Ok(
        con.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ', 'now')", [], |fila| {
            fila.get(0)
        })?,
    )
}

fn leer_estado_interno(con: &Connection, clave: &str) -> Result<Option<String>, ErrorDb> {
    Ok(con
        .query_row(
            "SELECT valor FROM sync_estado WHERE clave = ?1",
            params![clave],
            |fila| fila.get(0),
        )
        .optional()?)
}

/// Lee un valor de `sync_estado` (por ejemplo, la carpeta elegida).
pub fn leer_estado(con: &Connection, clave: &str) -> Result<Option<String>, ErrorDb> {
    leer_estado_interno(con, clave)
}

fn guardar_estado_interno(con: &Connection, clave: &str, valor: &str) -> Result<(), ErrorDb> {
    con.execute(
        "INSERT INTO sync_estado (clave, valor) VALUES (?1, ?2)
         ON CONFLICT (clave) DO UPDATE SET valor = excluded.valor",
        params![clave, valor],
    )?;
    Ok(())
}

/// Guarda un valor en `sync_estado`.
pub fn guardar_estado(con: &Connection, clave: &str, valor: &str) -> Result<(), ErrorDb> {
    guardar_estado_interno(con, clave, valor)
}

/// Borra un valor de `sync_estado` (si no existe, no hace nada).
pub fn borrar_estado(con: &Connection, clave: &str) -> Result<(), ErrorDb> {
    con.execute("DELETE FROM sync_estado WHERE clave = ?1", params![clave])?;
    Ok(())
}

/// Devuelve el id estable de esta instalación, creándolo la primera vez.
pub fn dispositivo_id(con: &Connection) -> Result<String, ErrorDb> {
    if let Some(id) = leer_estado(con, CLAVE_DEVICE_ID)? {
        return Ok(id);
    }

    let nuevo = Uuid::new_v4().to_string();
    con.execute(
        "INSERT OR IGNORE INTO sync_estado (clave, valor) VALUES (?1, ?2)",
        params![CLAVE_DEVICE_ID, nuevo],
    )?;

    leer_estado(con, CLAVE_DEVICE_ID)?.ok_or(ErrorDb::Sqlite(rusqlite::Error::QueryReturnedNoRows))
}

/// Nombre legible del dispositivo, o vacío si todavía no se configuró.
pub fn dispositivo_nombre(con: &Connection) -> Result<String, ErrorDb> {
    Ok(leer_estado(con, CLAVE_DEVICE_NAME)?.unwrap_or_default())
}

/// Cambia el nombre con que este dispositivo aparece en el sync.
pub fn definir_dispositivo_nombre(con: &Connection, nombre: &str) -> Result<(), ErrorDb> {
    guardar_estado(con, CLAVE_DEVICE_NAME, nombre.trim())
}

/// Registra un borrado para que se propague a los demás dispositivos.
pub(crate) fn registrar_tombstone(
    con: &Connection,
    entidad: Entidad,
    uuid: &str,
    dispositivo: &str,
) -> Result<(), ErrorDb> {
    con.execute(
        "INSERT INTO sync_tombstones (entidad, uuid, deleted_at, updated_by)
         VALUES (?1, ?2, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), ?3)
         ON CONFLICT (entidad, uuid) DO UPDATE SET
             deleted_at = excluded.deleted_at,
             updated_by = excluded.updated_by
         WHERE (excluded.deleted_at, excluded.updated_by)
               >= (sync_tombstones.deleted_at, sync_tombstones.updated_by)",
        params![entidad.como_str(), uuid, dispositivo],
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Exportación
// ---------------------------------------------------------------------------

/// Lee el estado completo de la base como un snapshot listo para fusionar.
pub fn exportar(con: &Connection) -> Result<Snapshot, ErrorDb> {
    let mut snap = Snapshot::nuevo(dispositivo_id(con)?, dispositivo_nombre(con)?);
    snap.generated_at = ahora(con)?;
    snap.vehiculos = exportar_vehiculos(con)?;
    snap.viajes = exportar_viajes(con)?;
    snap.configuracion = exportar_configuracion(con)?;
    snap.tombstones = exportar_tombstones(con)?;
    Ok(snap)
}

fn exportar_vehiculos(con: &Connection) -> Result<Vec<VehiculoSync>, ErrorDb> {
    let mut stmt = con.prepare(
        "SELECT uuid, updated_at, updated_by, nombre, rendimiento_km_l,
                tarifa_hora, porcentaje_ganancia, recargo_nocturno_pct, activo,
                creado_en
           FROM vehiculos
          ORDER BY id",
    )?;
    let mut filas = stmt.query([])?;

    let mut vehiculos = Vec::new();
    while let Some(fila) = filas.next()? {
        vehiculos.push(VehiculoSync {
            uuid: fila.get("uuid")?,
            updated_at: fila.get("updated_at")?,
            updated_by: fila.get("updated_by")?,
            nombre: fila.get("nombre")?,
            rendimiento_km_l: decimal(fila, "rendimiento_km_l")?,
            tarifa_hora: decimal(fila, "tarifa_hora")?,
            porcentaje_ganancia: decimal(fila, "porcentaje_ganancia")?,
            recargo_nocturno_pct: decimal(fila, "recargo_nocturno_pct")?,
            activo: booleano(fila, "activo")?,
            creado_en: fila.get("creado_en")?,
        });
    }

    Ok(vehiculos)
}

fn viaje_desde_fila(fila: &Row<'_>) -> Result<ViajeSync, ErrorDb> {
    Ok(ViajeSync {
        uuid: fila.get("uuid")?,
        updated_at: fila.get("updated_at")?,
        updated_by: fila.get("updated_by")?,
        vehiculo_uuid: fila.get("vehiculo_uuid")?,
        fecha: fila.get("fecha")?,
        origen: fila.get("origen")?,
        destino: fila.get("destino")?,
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
        costos_adicionales: Vec::new(),
        notas: fila.get("notas")?,
        created_at: fila.get("created_at")?,
    })
}

fn exportar_viajes(con: &Connection) -> Result<Vec<ViajeSync>, ErrorDb> {
    let mut stmt = con.prepare(
        "SELECT id, uuid, updated_at, updated_by, vehiculo_uuid, fecha, origen,
                destino, distancia_km, precio_combustible_l, rendimiento_km_l,
                horas_conduccion, tarifa_hora, porcentaje_ganancia,
                recargo_nocturno_pct, es_nocturno, litros, costo_combustible,
                costo_conduccion, costos_adicionales_total, costo_total,
                ganancia, recargo_nocturno, precio_final, notas, created_at
           FROM viajes
          ORDER BY id",
    )?;
    let mut filas = stmt.query([])?;

    // Los adicionales se leen después de cerrar el cursor (una consulta por
    // viaje sobre la misma conexión).
    let mut parciales = Vec::new();
    while let Some(fila) = filas.next()? {
        let id: i64 = fila.get("id")?;
        parciales.push((id, viaje_desde_fila(fila)?));
    }
    drop(filas);
    drop(stmt);

    let mut viajes = Vec::with_capacity(parciales.len());
    for (id, mut viaje) in parciales {
        viaje.costos_adicionales = adicionales_de(con, id)?;
        viajes.push(viaje);
    }

    Ok(viajes)
}

fn exportar_configuracion(con: &Connection) -> Result<Vec<ConfigSync>, ErrorDb> {
    let mut stmt = con
        .prepare("SELECT clave, valor, updated_at, updated_by FROM configuracion ORDER BY clave")?;
    let mut filas = stmt.query([])?;

    let mut configuracion = Vec::new();
    while let Some(fila) = filas.next()? {
        configuracion.push(ConfigSync {
            clave: fila.get("clave")?,
            valor: fila.get("valor")?,
            updated_at: fila.get("updated_at")?,
            updated_by: fila.get("updated_by")?,
        });
    }

    Ok(configuracion)
}

fn exportar_tombstones(con: &Connection) -> Result<Vec<Tombstone>, ErrorDb> {
    let mut stmt =
        con.prepare("SELECT entidad, uuid, deleted_at, updated_by FROM sync_tombstones")?;
    let mut filas = stmt.query([])?;

    let mut tombstones = Vec::new();
    while let Some(fila) = filas.next()? {
        let entidad: String = fila.get("entidad")?;
        let Some(entidad) = Entidad::desde_str(&entidad) else {
            continue;
        };
        tombstones.push(Tombstone {
            entidad,
            uuid: fila.get("uuid")?,
            deleted_at: fila.get("deleted_at")?,
            updated_by: fila.get("updated_by")?,
        });
    }

    Ok(tombstones)
}

// ---------------------------------------------------------------------------
// Aplicación
// ---------------------------------------------------------------------------

fn tabla(entidad: Entidad) -> &'static str {
    match entidad {
        Entidad::Viaje => "viajes",
        Entidad::Vehiculo => "vehiculos",
    }
}

/// Versión (`updated_at`, `updated_by`) de una fila local, si existe.
fn version_local(
    con: &Connection,
    entidad: Entidad,
    uuid: &str,
) -> Result<Option<(String, String)>, ErrorDb> {
    let sql = format!(
        "SELECT updated_at, updated_by FROM {} WHERE uuid = ?1",
        tabla(entidad)
    );
    Ok(con
        .query_row(&sql, params![uuid], |fila| Ok((fila.get(0)?, fila.get(1)?)))
        .optional()?)
}

/// Versión de un tombstone local, si existe.
fn version_tombstone(
    con: &Connection,
    entidad: Entidad,
    uuid: &str,
) -> Result<Option<(String, String)>, ErrorDb> {
    Ok(con
        .query_row(
            "SELECT deleted_at, updated_by FROM sync_tombstones
              WHERE entidad = ?1 AND uuid = ?2",
            params![entidad.como_str(), uuid],
            |fila| Ok((fila.get(0)?, fila.get(1)?)),
        )
        .optional()?)
}

/// Aplica un snapshot ya fusionado. Devuelve cuántas filas cambiaron.
pub fn aplicar(con: &mut Connection, snap: &Snapshot) -> Result<ResumenSync, ErrorDb> {
    let tx = con.transaction()?;
    let mut resumen = ResumenSync::default();

    for tombstone in &snap.tombstones {
        let gana_al_registro = match version_local(&tx, tombstone.entidad, &tombstone.uuid)? {
            Some((updated_at, updated_by)) => gana_o_igual(
                &tombstone.deleted_at,
                &tombstone.updated_by,
                &updated_at,
                &updated_by,
            ),
            None => true,
        };
        let gana_al_tombstone = match version_tombstone(&tx, tombstone.entidad, &tombstone.uuid)? {
            Some((deleted_at, updated_by)) => gana_o_igual(
                &tombstone.deleted_at,
                &tombstone.updated_by,
                &deleted_at,
                &updated_by,
            ),
            None => true,
        };

        if !gana_al_registro || !gana_al_tombstone {
            resumen.omitidos += 1;
            continue;
        }

        let sql = format!("DELETE FROM {} WHERE uuid = ?1", tabla(tombstone.entidad));
        if tx.execute(&sql, params![tombstone.uuid])? > 0 {
            resumen.borrados += 1;
        }
        tx.execute(
            "INSERT OR REPLACE INTO sync_tombstones (entidad, uuid, deleted_at, updated_by)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                tombstone.entidad.como_str(),
                tombstone.uuid,
                tombstone.deleted_at,
                tombstone.updated_by
            ],
        )?;
    }

    for vehiculo in &snap.vehiculos {
        if !puede_aplicar(
            &tx,
            Entidad::Vehiculo,
            &vehiculo.uuid,
            &vehiculo.updated_at,
            &vehiculo.updated_by,
        )? {
            resumen.omitidos += 1;
            continue;
        }

        let creado_en = if vehiculo.creado_en.is_empty() {
            ahora(&tx)?
        } else {
            vehiculo.creado_en.clone()
        };

        let existente: Option<i64> = tx
            .query_row(
                "SELECT id FROM vehiculos WHERE uuid = ?1",
                params![vehiculo.uuid],
                |fila| fila.get(0),
            )
            .optional()?;

        match existente {
            Some(id) => {
                tx.execute(
                    "UPDATE vehiculos SET
                         updated_at = ?1, updated_by = ?2, nombre = ?3,
                         rendimiento_km_l = ?4, tarifa_hora = ?5,
                         porcentaje_ganancia = ?6, recargo_nocturno_pct = ?7,
                         activo = ?8
                       WHERE id = ?9",
                    params![
                        vehiculo.updated_at,
                        vehiculo.updated_by,
                        vehiculo.nombre.trim(),
                        texto(vehiculo.rendimiento_km_l),
                        texto(vehiculo.tarifa_hora),
                        texto(vehiculo.porcentaje_ganancia),
                        texto(vehiculo.recargo_nocturno_pct),
                        vehiculo.activo as i64,
                        id,
                    ],
                )?;
            }
            None => {
                tx.execute(
                    "INSERT INTO vehiculos
                         (uuid, updated_at, updated_by, nombre, rendimiento_km_l,
                          tarifa_hora, porcentaje_ganancia, recargo_nocturno_pct,
                          activo, creado_en)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                    params![
                        vehiculo.uuid,
                        vehiculo.updated_at,
                        vehiculo.updated_by,
                        vehiculo.nombre.trim(),
                        texto(vehiculo.rendimiento_km_l),
                        texto(vehiculo.tarifa_hora),
                        texto(vehiculo.porcentaje_ganancia),
                        texto(vehiculo.recargo_nocturno_pct),
                        vehiculo.activo as i64,
                        creado_en,
                    ],
                )?;
            }
        }

        resumen.vehiculos += 1;
    }

    for viaje in &snap.viajes {
        let vehiculo_id: Option<i64> = match viaje.vehiculo_uuid.as_deref() {
            Some(uuid) if !uuid.is_empty() => tx
                .query_row(
                    "SELECT id FROM vehiculos WHERE uuid = ?1",
                    params![uuid],
                    |fila| fila.get(0),
                )
                .optional()?,
            _ => None,
        };

        if !puede_aplicar_viaje(
            &tx,
            &viaje.uuid,
            &viaje.updated_at,
            &viaje.updated_by,
            vehiculo_id,
        )? {
            resumen.omitidos += 1;
            continue;
        }

        let creado_en = if viaje.created_at.is_empty() {
            ahora(&tx)?
        } else {
            viaje.created_at.clone()
        };

        let existente: Option<i64> = tx
            .query_row(
                "SELECT id FROM viajes WHERE uuid = ?1",
                params![viaje.uuid],
                |fila| fila.get(0),
            )
            .optional()?;

        let id = match existente {
            Some(id) => {
                tx.execute(
                    "UPDATE viajes SET
                         updated_at = ?1, updated_by = ?2, vehiculo_uuid = ?3,
                         vehiculo_id = ?4, fecha = ?5, origen = ?6, destino = ?7,
                         distancia_km = ?8, precio_combustible_l = ?9,
                         rendimiento_km_l = ?10, horas_conduccion = ?11,
                         tarifa_hora = ?12, porcentaje_ganancia = ?13,
                         recargo_nocturno_pct = ?14, es_nocturno = ?15,
                         litros = ?16, costo_combustible = ?17,
                         costo_conduccion = ?18, costos_adicionales_total = ?19,
                         costo_total = ?20, ganancia = ?21,
                         recargo_nocturno = ?22, precio_final = ?23, notas = ?24
                       WHERE id = ?25",
                    params![
                        viaje.updated_at,
                        viaje.updated_by,
                        viaje.vehiculo_uuid,
                        vehiculo_id,
                        viaje.fecha,
                        viaje.origen.trim(),
                        viaje.destino.trim(),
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
                        id,
                    ],
                )?;
                tx.execute(
                    "DELETE FROM viajes_costos_adicionales WHERE viaje_id = ?1",
                    params![id],
                )?;
                id
            }
            None => {
                tx.execute(
                    "INSERT INTO viajes
                         (uuid, updated_at, updated_by, vehiculo_uuid, vehiculo_id,
                          fecha, origen, destino, distancia_km,
                          precio_combustible_l, rendimiento_km_l, horas_conduccion,
                          tarifa_hora, porcentaje_ganancia, recargo_nocturno_pct,
                          es_nocturno, litros, costo_combustible, costo_conduccion,
                          costos_adicionales_total, costo_total, ganancia,
                          recargo_nocturno, precio_final, notas, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12,
                             ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22,
                             ?23, ?24, ?25, ?26)",
                    params![
                        viaje.uuid,
                        viaje.updated_at,
                        viaje.updated_by,
                        viaje.vehiculo_uuid,
                        vehiculo_id,
                        viaje.fecha,
                        viaje.origen.trim(),
                        viaje.destino.trim(),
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
                        creado_en,
                    ],
                )?;
                tx.last_insert_rowid()
            }
        };

        insertar_adicionales(&tx, id, &viaje.costos_adicionales)?;
        resumen.viajes += 1;
    }

    for config in &snap.configuracion {
        let local: Option<(String, String)> = tx
            .query_row(
                "SELECT updated_at, updated_by FROM configuracion WHERE clave = ?1",
                params![config.clave],
                |fila| Ok((fila.get(0)?, fila.get(1)?)),
            )
            .optional()?;

        if let Some((updated_at, updated_by)) = local {
            if gana_o_igual(
                &updated_at,
                &updated_by,
                &config.updated_at,
                &config.updated_by,
            ) {
                resumen.omitidos += 1;
                continue;
            }
        }

        tx.execute(
            "INSERT INTO configuracion (clave, valor, updated_at, updated_by)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (clave) DO UPDATE SET
                 valor = excluded.valor,
                 updated_at = excluded.updated_at,
                 updated_by = excluded.updated_by",
            params![
                config.clave,
                config.valor,
                config.updated_at,
                config.updated_by
            ],
        )?;
        resumen.configuracion += 1;
    }

    tx.commit()?;
    Ok(resumen)
}

/// Comprueba que la versión entrante no sea más vieja que la local ni que un
/// tombstone local.
fn puede_aplicar(
    con: &Connection,
    entidad: Entidad,
    uuid: &str,
    updated_at: &str,
    updated_by: &str,
) -> Result<bool, ErrorDb> {
    if let Some((ts, por)) = version_local(con, entidad, uuid)? {
        if gana_o_igual(&ts, &por, updated_at, updated_by) {
            return Ok(false);
        }
    }
    if let Some((ts, por)) = version_tombstone(con, entidad, uuid)? {
        if gana_o_igual(&ts, &por, updated_at, updated_by) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Un viaje se vuelve a aplicar si su versión es más nueva **o** si cambió la
/// referencia al vehículo local (por ejemplo, el vehículo llegó después).
fn puede_aplicar_viaje(
    con: &Connection,
    uuid: &str,
    updated_at: &str,
    updated_by: &str,
    vehiculo_id: Option<i64>,
) -> Result<bool, ErrorDb> {
    if let Some((ts, por)) = version_tombstone(con, Entidad::Viaje, uuid)? {
        if gana_o_igual(&ts, &por, updated_at, updated_by) {
            return Ok(false);
        }
    }

    let local: Option<(String, String, Option<i64>)> = con
        .query_row(
            "SELECT updated_at, updated_by, vehiculo_id FROM viajes WHERE uuid = ?1",
            params![uuid],
            |fila| Ok((fila.get(0)?, fila.get(1)?, fila.get(2)?)),
        )
        .optional()?;

    let Some((ts, por, local_vehiculo)) = local else {
        return Ok(true);
    };

    if gana(&ts, &por, updated_at, updated_by) {
        return Ok(false);
    }

    let misma_version = ts == updated_at && por == updated_by;
    Ok(!(misma_version && local_vehiculo == vehiculo_id))
}
