//! Comandos de configuración global (defaults de la calculadora).

use crate::commands::error::a_errores;
use ruta_core::{Configuracion, ErrorValidacion};
use ruta_db::{configuracion, Db};
use tauri::State;

/// Lee los defaults. Las claves ausentes toman el valor por defecto.
#[tauri::command]
pub fn obtener_configuracion(db: State<'_, Db>) -> Result<Configuracion, Vec<ErrorValidacion>> {
    let con = db.con();
    configuracion::obtener(&con).map_err(a_errores)
}

/// Guarda los defaults globales.
#[tauri::command]
pub fn guardar_configuracion(
    db: State<'_, Db>,
    config: Configuracion,
) -> Result<(), Vec<ErrorValidacion>> {
    let mut con = db.con();
    configuracion::guardar(&mut con, &config).map_err(a_errores)
}
