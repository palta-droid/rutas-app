//! Comandos de estado del sistema (versión, base de datos).

use ruta_db::{vehiculos, viajes, Db, FiltroViajes};
use serde::Serialize;
use tauri::State;

#[derive(Debug, Serialize)]
pub struct EstadoBd {
    /// Versión del esquema aplicada en la base.
    pub version_esquema: i64,
    /// Ruta del archivo; vacío si la base es en memoria.
    pub ruta: String,
    pub viajes: i64,
    pub vehiculos_activos: i64,
}

/// Plataforma de compilación: `linux`, `windows`, `macos`, `android` o `ios`.
///
/// La UI la usa para decidir entre el diálogo de guardar (escritorio) y la hoja
/// de compartir (móvil).
#[tauri::command]
pub fn plataforma() -> &'static str {
    std::env::consts::OS
}

/// Informa el estado de la base de datos. La UI lo usa para confirmar que la
/// persistencia quedó lista al arrancar.
#[tauri::command]
pub fn estado_bd(db: State<'_, Db>) -> Result<EstadoBd, String> {
    // Se pide la versión antes de tomar el guard de la conexión: `version_esquema`
    // también bloquea el mutex y tomarlo dos veces en el mismo hilo sería un
    // interbloqueo.
    let version_esquema = db.version_esquema().map_err(|e| e.to_string())?;

    let con = db.con();
    let viajes = viajes::contar(&con, &FiltroViajes::default()).map_err(|e| e.to_string())?;
    let vehiculos_activos = vehiculos::listar(&con, true)
        .map_err(|e| e.to_string())?
        .len() as i64;

    Ok(EstadoBd {
        version_esquema,
        ruta: db
            .ruta()
            .map(|r| r.to_string_lossy().into_owned())
            .unwrap_or_default(),
        viajes,
        vehiculos_activos,
    })
}
