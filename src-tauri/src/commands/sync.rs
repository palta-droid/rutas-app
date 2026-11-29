//! Comandos de sincronización: estado, carpeta compartida y sync manual.
//!
//! La carpeta puede ser una ruta normal (escritorio, idealmente la que mueve
//! Syncthing) o una carpeta elegida con SAF en Android. El motor de fusión vive
//! en `ruta-db` y `ruta-sync`; el transporte, en `sincronizacion.rs`.

use crate::commands::error::a_errores;
use crate::sincronizacion::{self, ResumenSincronizacion, CLAVE_CARPETA};
use ruta_core::ErrorValidacion;
use ruta_db::{sync, vehiculos, viajes, Db, FiltroViajes, ResumenSync, Snapshot};
use serde::Serialize;
use std::fs;
use std::path::PathBuf;
use tauri::{AppHandle, Manager, State};

#[cfg(target_os = "android")]
use tauri::Wry;

fn general(mensaje: impl Into<String>) -> Vec<ErrorValidacion> {
    vec![ErrorValidacion::nuevo("general", mensaje)]
}

fn error_desde(mensaje: String) -> Vec<ErrorValidacion> {
    general(mensaje)
}

/// Identidad, volumen de datos y estado del transporte.
#[derive(Debug, Serialize)]
pub struct EstadoSincronizacion {
    pub configurada: bool,
    pub carpeta: String,
    pub device_id: String,
    pub device_name: String,
    pub viajes: i64,
    pub vehiculos: i64,
    pub tombstones: i64,
    pub ultimo_sync: Option<String>,
    pub plataforma: String,
}

fn estado_actual(app: &AppHandle, db: &Db) -> Result<EstadoSincronizacion, Vec<ErrorValidacion>> {
    let (configurada, carpeta) = sincronizacion::estado_carpeta(app, db);

    let (device_id, device_name) = {
        let con = db.con();
        (
            sync::dispositivo_id(&con).map_err(a_errores)?,
            sync::dispositivo_nombre(&con).map_err(a_errores)?,
        )
    };

    let (viajes, vehiculos, tombstones) = {
        let con = db.con();
        let viajes = viajes::contar(&con, &FiltroViajes::default()).map_err(a_errores)?;
        let vehiculos = vehiculos::listar(&con, false).map_err(a_errores)?.len() as i64;
        let tombstones = con
            .query_row("SELECT COUNT(*) FROM sync_tombstones", [], |fila| {
                fila.get(0)
            })
            .map_err(|e| general(format!("no se pudo contar los borrados: {e}")))?;
        (viajes, vehiculos, tombstones)
    };

    Ok(EstadoSincronizacion {
        configurada,
        carpeta,
        device_id,
        device_name,
        viajes,
        vehiculos,
        tombstones,
        ultimo_sync: sincronizacion::ultimo_sync(db),
        plataforma: std::env::consts::OS.to_string(),
    })
}

fn tarea_fallida(error: impl std::fmt::Display) -> Vec<ErrorValidacion> {
    general(format!("la tarea de sincronización falló: {error}"))
}

/// Los comandos que tocan SAF se ejecutan fuera del hilo principal: el plugin
/// móvil responde por ese hilo y bloquearlo produciría un interbloqueo.
#[tauri::command]
pub async fn estado_sincronizacion(
    app: AppHandle,
) -> Result<EstadoSincronizacion, Vec<ErrorValidacion>> {
    tauri::async_runtime::spawn_blocking(move || {
        let db = app.state::<Db>();
        estado_actual(&app, &db)
    })
    .await
    .map_err(tarea_fallida)?
}

#[tauri::command]
pub fn definir_nombre_dispositivo(
    db: State<'_, Db>,
    nombre: String,
) -> Result<(), Vec<ErrorValidacion>> {
    let con = db.con();
    sync::definir_dispositivo_nombre(&con, &nombre).map_err(a_errores)
}

/// Abre el selector de carpeta de Android y sincroniza por primera vez.
///
/// En escritorio la UI usa el diálogo del sistema y luego `definir_carpeta_sync`.
#[allow(clippy::needless_return)] // cada rama `cfg` es la última en su plataforma
fn elegir_carpeta_bloqueante(
    app: &AppHandle,
    db: &Db,
) -> Result<EstadoSincronizacion, Vec<ErrorValidacion>> {
    #[cfg(target_os = "android")]
    {
        let saf = app
            .try_state::<crate::saf::Saf<Wry>>()
            .ok_or_else(|| general("El selector de carpetas no está disponible."))?
            .inner()
            .clone();
        let estado = saf.elegir().map_err(error_desde)?;
        if !estado.configurada {
            return Err(general("Selección de carpeta cancelada."));
        }

        let etiqueta = if estado.nombre.is_empty() {
            estado.uri.clone()
        } else {
            estado.nombre.clone()
        };
        {
            let con = db.con();
            sync::guardar_estado(&con, CLAVE_CARPETA, &etiqueta).map_err(a_errores)?;
        }
        let _ = sincronizacion::sincronizar_si_configurada(app, db).map_err(error_desde)?;
        return estado_actual(app, db);
    }

    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, db);
        Err(general(
            "En escritorio elige la carpeta con el diálogo del sistema.",
        ))
    }
}

#[tauri::command]
pub async fn elegir_carpeta_sync(
    app: AppHandle,
) -> Result<EstadoSincronizacion, Vec<ErrorValidacion>> {
    tauri::async_runtime::spawn_blocking(move || {
        let db = app.state::<Db>();
        elegir_carpeta_bloqueante(&app, &db)
    })
    .await
    .map_err(tarea_fallida)?
}

/// Fija la carpeta sin diálogo (útil para scripts y pruebas en escritorio).
#[allow(clippy::needless_return)] // cada rama `cfg` es la última en su plataforma
#[tauri::command]
pub fn definir_carpeta_sync(
    app: AppHandle,
    db: State<'_, Db>,
    ruta: String,
) -> Result<EstadoSincronizacion, Vec<ErrorValidacion>> {
    #[cfg(desktop)]
    {
        let ruta = PathBuf::from(ruta.trim());
        guardar_carpeta(&db, &ruta)?;
        let _ = sincronizacion::sincronizar_si_configurada(&app, &db).map_err(error_desde)?;
        return estado_actual(&app, &db);
    }

    #[cfg(not(desktop))]
    {
        let _ = (app, db, ruta);
        Err(general(
            "En móvil elige la carpeta con el selector del sistema.",
        ))
    }
}

#[cfg(desktop)]
fn guardar_carpeta(db: &Db, ruta: &std::path::Path) -> Result<(), Vec<ErrorValidacion>> {
    if !ruta.is_dir() {
        return Err(general(format!(
            "«{}» no es una carpeta accesible.",
            ruta.display()
        )));
    }
    let con = db.con();
    sync::guardar_estado(&con, CLAVE_CARPETA, &ruta.to_string_lossy()).map_err(a_errores)
}

fn quitar_carpeta_bloqueante(
    app: &AppHandle,
    db: &Db,
) -> Result<EstadoSincronizacion, Vec<ErrorValidacion>> {
    #[cfg(target_os = "android")]
    {
        if let Some(saf) = app.try_state::<crate::saf::Saf<Wry>>() {
            saf.quitar().map_err(error_desde)?;
        }
    }

    {
        let con = db.con();
        sync::borrar_estado(&con, CLAVE_CARPETA).map_err(a_errores)?;
        sync::borrar_estado(&con, sincronizacion::CLAVE_ULTIMO_SYNC).map_err(a_errores)?;
    }

    estado_actual(app, db)
}

#[tauri::command]
pub async fn quitar_carpeta_sync(
    app: AppHandle,
) -> Result<EstadoSincronizacion, Vec<ErrorValidacion>> {
    tauri::async_runtime::spawn_blocking(move || {
        let db = app.state::<Db>();
        quitar_carpeta_bloqueante(&app, &db)
    })
    .await
    .map_err(tarea_fallida)?
}

/// Fuerza un ciclo de sincronización. La UI lo llama al abrir y al reanudar.
#[tauri::command]
pub async fn sincronizar_ahora(
    app: AppHandle,
) -> Result<ResumenSincronizacion, Vec<ErrorValidacion>> {
    tauri::async_runtime::spawn_blocking(move || {
        let db = app.state::<Db>();
        sincronizacion::sincronizar_si_configurada(&app, &db)
            .map_err(error_desde)?
            .ok_or_else(|| general("Primero elige una carpeta de sincronización."))
    })
    .await
    .map_err(tarea_fallida)?
}

/// Escribe el estado completo como JSON.
///
/// Si `ruta` es `None` se usa la caché de la app (móvil) y el nombre
/// `rutas-<device_id>.json`, que es el que después se copia a la carpeta
/// compartida.
#[tauri::command]
pub fn exportar_sync(
    app: AppHandle,
    db: State<'_, Db>,
    ruta: Option<String>,
) -> Result<ExportadoSync, Vec<ErrorValidacion>> {
    let snapshot = {
        let con = db.con();
        sync::exportar(&con).map_err(a_errores)?
    };

    let bytes = serde_json::to_vec_pretty(&snapshot)
        .map_err(|e| general(format!("no se pudo serializar el snapshot: {e}")))?;

    let camino = match ruta.filter(|r| !r.trim().is_empty()) {
        Some(ruta) => PathBuf::from(ruta),
        None => {
            let carpeta = app
                .path()
                .app_cache_dir()
                .map_err(|e| general(format!("no se pudo resolver la caché: {e}")))?;
            fs::create_dir_all(&carpeta)
                .map_err(|e| general(format!("no se pudo crear la caché: {e}")))?;
            carpeta.join(format!("rutas-{}.json", snapshot.device_id))
        }
    };

    if let Some(carpeta) = camino.parent().filter(|c| !c.as_os_str().is_empty()) {
        fs::create_dir_all(carpeta)
            .map_err(|e| general(format!("no se pudo crear la carpeta: {e}")))?;
    }
    fs::write(&camino, bytes)
        .map_err(|e| general(format!("no se pudo escribir «{}»: {e}", camino.display())))?;

    Ok(ExportadoSync {
        ruta: camino.to_string_lossy().into_owned(),
        viajes: snapshot.viajes.len(),
        vehiculos: snapshot.vehiculos.len(),
    })
}

/// Resultado de exportar un snapshot a un archivo.
#[derive(Debug, Serialize)]
pub struct ExportadoSync {
    pub ruta: String,
    pub viajes: usize,
    pub vehiculos: usize,
}

/// Fusiona un snapshot externo con el estado local y lo aplica.
///
/// Acepta archivos viejos sin problema: las filas más nuevas del dispositivo
/// local ganan y los borrados ya sincronizados no se resucitan.
#[tauri::command]
pub fn importar_sync(db: State<'_, Db>, ruta: String) -> Result<ResumenSync, Vec<ErrorValidacion>> {
    let bytes = fs::read(&ruta).map_err(|e| general(format!("no se pudo leer «{ruta}»: {e}")))?;
    let remoto: Snapshot = serde_json::from_slice(&bytes)
        .map_err(|e| general(format!("«{ruta}» no es un snapshot válido: {e}")))?;

    if remoto.version > ruta_db::VERSION {
        return Err(general(format!(
            "el archivo usa el formato v{}, más nuevo que el soportado (v{}). Actualiza la app.",
            remoto.version,
            ruta_db::VERSION
        )));
    }

    let mut con = db.con();
    let mut fusionado = sync::exportar(&con).map_err(a_errores)?;
    fusionado.fusionar(&remoto);
    sync::aplicar(&mut con, &fusionado).map_err(a_errores)
}
