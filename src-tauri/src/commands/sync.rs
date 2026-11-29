//! Comandos de sincronización: estado, carpeta compartida y sync manual.
//!
//! La carpeta puede ser una ruta normal (escritorio, idealmente la que mueve
//! Syncthing) o una carpeta elegida con SAF en Android. El motor de fusión vive
//! en `ruta-db` y `ruta-sync`; el transporte, en `sincronizacion.rs`.

use crate::commands::error::a_errores;
use crate::sincronizacion::{
    self, ResumenSincronizacion, CLAVE_CARPETA, CLAVE_NUBE_TOKEN, CLAVE_NUBE_URL,
};
use crate::supabase;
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
    /// `nube`, `carpeta`, `saf` o `ninguno`.
    pub modo: String,
    /// URL de la nube o ruta de la carpeta.
    pub destino: String,
    pub nube_url: String,
    pub supabase_url: String,
    pub supabase_anon: String,
    pub supabase_email: String,
    pub device_id: String,
    pub device_name: String,
    pub viajes: i64,
    pub vehiculos: i64,
    pub tombstones: i64,
    pub ultimo_sync: Option<String>,
    pub plataforma: String,
}

fn estado_actual(app: &AppHandle, db: &Db) -> Result<EstadoSincronizacion, Vec<ErrorValidacion>> {
    let (configurada, destino, modo) = sincronizacion::estado_destino(app, db);

    let (device_id, device_name, nube_url) = {
        let con = db.con();
        (
            sync::dispositivo_id(&con).map_err(a_errores)?,
            sync::dispositivo_nombre(&con).map_err(a_errores)?,
            sync::leer_estado(&con, CLAVE_NUBE_URL)
                .map_err(a_errores)?
                .unwrap_or_default(),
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
        modo,
        destino,
        nube_url,
        supabase_url: supabase::url_guardada(db),
        supabase_anon: supabase::anon_guardada(db),
        supabase_email: supabase::email_guardado(db),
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

fn validar_url(url: &str) -> Result<&str, Vec<ErrorValidacion>> {
    let url = url.trim().trim_end_matches('/');
    let es_local = url.starts_with("http://localhost")
        || url.starts_with("http://127.0.0.1")
        || url.starts_with("http://10.0.2.2");
    if !url.starts_with("https://") && !es_local {
        return Err(general(
            "La URL debe empezar con https:// (o http://localhost para desarrollo).",
        ));
    }
    Ok(url)
}

fn definir_nube_bloqueante(
    app: &AppHandle,
    url: &str,
    token: &str,
) -> Result<EstadoSincronizacion, Vec<ErrorValidacion>> {
    let url = validar_url(url)?;
    let token = token.trim();

    if token.is_empty() {
        return Err(general("Falta el token de sincronización."));
    }

    let db = app.state::<Db>();
    supabase::desconectar(&db).map_err(error_desde)?;
    {
        let con = db.con();
        sync::guardar_estado(&con, CLAVE_NUBE_URL, url).map_err(a_errores)?;
        sync::guardar_estado(&con, CLAVE_NUBE_TOKEN, token).map_err(a_errores)?;
    }

    let _ = sincronizacion::sincronizar_si_configurada(app, &db, true).map_err(error_desde)?;
    estado_actual(app, &db)
}

/// Conecta con un Cloudflare Worker y sincroniza por primera vez.
#[tauri::command]
pub async fn definir_nube_sync(
    app: AppHandle,
    url: String,
    token: String,
) -> Result<EstadoSincronizacion, Vec<ErrorValidacion>> {
    tauri::async_runtime::spawn_blocking(move || definir_nube_bloqueante(&app, &url, &token))
        .await
        .map_err(tarea_fallida)?
}

fn quitar_nube_bloqueante(app: &AppHandle) -> Result<EstadoSincronizacion, Vec<ErrorValidacion>> {
    let db = app.state::<Db>();
    {
        let con = db.con();
        sync::borrar_estado(&con, CLAVE_NUBE_URL).map_err(a_errores)?;
        sync::borrar_estado(&con, CLAVE_NUBE_TOKEN).map_err(a_errores)?;
    }
    estado_actual(app, &db)
}

/// Desconecta la nube. No borra los snapshots del servidor.
#[tauri::command]
pub async fn quitar_nube_sync(
    app: AppHandle,
) -> Result<EstadoSincronizacion, Vec<ErrorValidacion>> {
    tauri::async_runtime::spawn_blocking(move || quitar_nube_bloqueante(&app))
        .await
        .map_err(tarea_fallida)?
}

fn limpiar_cloudflare(db: &Db) -> Result<(), Vec<ErrorValidacion>> {
    let con = db.con();
    sync::borrar_estado(&con, CLAVE_NUBE_URL).map_err(a_errores)?;
    sync::borrar_estado(&con, CLAVE_NUBE_TOKEN).map_err(a_errores)
}

fn supabase_login_bloqueante(
    app: &AppHandle,
    url: &str,
    anon: &str,
    email: &str,
    password: &str,
) -> Result<EstadoSincronizacion, Vec<ErrorValidacion>> {
    let url = validar_url(url)?;
    let anon = anon.trim();
    let email = email.trim();

    if anon.is_empty() || email.is_empty() || password.is_empty() {
        return Err(general(
            "Completa la URL, la publishable key (o anon legacy), el email y la contraseña.",
        ));
    }

    let sesion = supabase::iniciar_sesion(url, anon, email, password).map_err(error_desde)?;

    let db = app.state::<Db>();
    supabase::conectar(&db, &sesion).map_err(error_desde)?;
    limpiar_cloudflare(&db)?;

    let _ = sincronizacion::sincronizar_si_configurada(app, &db, true).map_err(error_desde)?;
    estado_actual(app, &db)
}

/// Inicia sesión en Supabase y sincroniza.
#[tauri::command]
pub async fn supabase_login(
    app: AppHandle,
    url: String,
    anon: String,
    email: String,
    password: String,
) -> Result<EstadoSincronizacion, Vec<ErrorValidacion>> {
    tauri::async_runtime::spawn_blocking(move || {
        supabase_login_bloqueante(&app, &url, &anon, &email, &password)
    })
    .await
    .map_err(tarea_fallida)?
}

fn supabase_registrar_bloqueante(
    app: &AppHandle,
    url: &str,
    anon: &str,
    email: &str,
    password: &str,
) -> Result<EstadoSincronizacion, Vec<ErrorValidacion>> {
    let url = validar_url(url)?;
    let anon = anon.trim();
    let email = email.trim();

    if anon.is_empty() || email.is_empty() || password.is_empty() {
        return Err(general(
            "Completa la URL, la publishable key (o anon legacy), el email y la contraseña.",
        ));
    }

    let resultado = supabase::registrar(url, anon, email, password).map_err(error_desde)?;

    let db = app.state::<Db>();
    {
        let con = db.con();
        sync::guardar_estado(&con, supabase::CLAVE_URL, url).map_err(a_errores)?;
        sync::guardar_estado(&con, supabase::CLAVE_ANON, anon).map_err(a_errores)?;
    }

    match resultado {
        Some(sesion) => {
            supabase::conectar(&db, &sesion).map_err(error_desde)?;
            limpiar_cloudflare(&db)?;
            let _ =
                sincronizacion::sincronizar_si_configurada(app, &db, true).map_err(error_desde)?;
            estado_actual(app, &db)
        }
        None => Err(general(
            "Cuenta creada. Revisa tu email para confirmarla y después inicia sesión.",
        )),
    }
}

/// Crea una cuenta de Supabase (o avisa si hace falta confirmar el email).
#[tauri::command]
pub async fn supabase_registrar(
    app: AppHandle,
    url: String,
    anon: String,
    email: String,
    password: String,
) -> Result<EstadoSincronizacion, Vec<ErrorValidacion>> {
    tauri::async_runtime::spawn_blocking(move || {
        supabase_registrar_bloqueante(&app, &url, &anon, &email, &password)
    })
    .await
    .map_err(tarea_fallida)?
}

fn supabase_logout_bloqueante(
    app: &AppHandle,
) -> Result<EstadoSincronizacion, Vec<ErrorValidacion>> {
    let db = app.state::<Db>();
    supabase::desconectar(&db).map_err(error_desde)?;
    estado_actual(app, &db)
}

/// Cierra la sesión local de Supabase.
#[tauri::command]
pub async fn supabase_logout(app: AppHandle) -> Result<EstadoSincronizacion, Vec<ErrorValidacion>> {
    tauri::async_runtime::spawn_blocking(move || supabase_logout_bloqueante(&app))
        .await
        .map_err(tarea_fallida)?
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
        supabase::desconectar(db).map_err(error_desde)?;
        limpiar_cloudflare(db)?;
        let _ = sincronizacion::sincronizar_si_configurada(app, db, true).map_err(error_desde)?;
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
fn definir_carpeta_bloqueante(
    app: &AppHandle,
    ruta: &str,
) -> Result<EstadoSincronizacion, Vec<ErrorValidacion>> {
    #[cfg(desktop)]
    {
        let db = app.state::<Db>();
        let ruta = PathBuf::from(ruta.trim());
        guardar_carpeta(&db, &ruta)?;
        let _ = sincronizacion::sincronizar_si_configurada(app, &db, true).map_err(error_desde)?;
        return estado_actual(app, &db);
    }

    #[cfg(not(desktop))]
    {
        let _ = (app, ruta);
        Err(general(
            "En móvil elige la carpeta con el selector del sistema.",
        ))
    }
}

#[tauri::command]
pub async fn definir_carpeta_sync(
    app: AppHandle,
    ruta: String,
) -> Result<EstadoSincronizacion, Vec<ErrorValidacion>> {
    tauri::async_runtime::spawn_blocking(move || definir_carpeta_bloqueante(&app, &ruta))
        .await
        .map_err(tarea_fallida)?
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
    sync::guardar_estado(&con, CLAVE_CARPETA, &ruta.to_string_lossy()).map_err(a_errores)?;
    drop(con);

    supabase::desconectar(db).map_err(error_desde)?;
    limpiar_cloudflare(db)?;
    Ok(())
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
        sincronizacion::sincronizar_si_configurada(&app, &db, true)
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
    let texto = String::from_utf8(bytes)
        .map_err(|e| general(format!("«{ruta}» no es un archivo de texto válido: {e}")))?;
    aplicar_respaldo(&db, &texto)
}

/// Importa un respaldo ya leído (el frontend usa el selector de archivos).
#[tauri::command]
pub fn importar_sync_texto(
    db: State<'_, Db>,
    contenido: String,
) -> Result<ResumenSync, Vec<ErrorValidacion>> {
    aplicar_respaldo(&db, &contenido)
}

fn aplicar_respaldo(db: &Db, texto: &str) -> Result<ResumenSync, Vec<ErrorValidacion>> {
    let remoto: Snapshot = serde_json::from_str(texto)
        .map_err(|e| general(format!("el respaldo no es un snapshot válido: {e}")))?;

    if remoto.version > ruta_db::VERSION {
        return Err(general(format!(
            "el respaldo usa el formato v{}, más nuevo que el soportado (v{}). Actualiza la app.",
            remoto.version,
            ruta_db::VERSION
        )));
    }

    let mut con = db.con();
    let mut fusionado = sync::exportar(&con).map_err(a_errores)?;
    fusionado.fusionar(&remoto);
    sync::aplicar(&mut con, &fusionado).map_err(a_errores)
}
