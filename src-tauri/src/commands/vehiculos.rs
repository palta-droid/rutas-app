//! Comandos de perfiles de vehículo.

use crate::commands::error::a_errores;
use ruta_core::{ErrorValidacion, Vehiculo};
use ruta_db::{vehiculos, Db};
use tauri::State;

/// Lista vehículos. Con `solo_activos` deja fuera los dados de baja.
#[tauri::command]
pub fn listar_vehiculos(
    db: State<'_, Db>,
    solo_activos: bool,
) -> Result<Vec<Vehiculo>, Vec<ErrorValidacion>> {
    let con = db.con();
    vehiculos::listar(&con, solo_activos).map_err(a_errores)
}

/// Crea o actualiza según venga o no el `id`. Devuelve el id guardado.
#[tauri::command]
pub fn guardar_vehiculo(
    db: State<'_, Db>,
    vehiculo: Vehiculo,
) -> Result<i64, Vec<ErrorValidacion>> {
    let con = db.con();
    match vehiculo.id {
        Some(id) => {
            vehiculos::actualizar(&con, &vehiculo).map_err(a_errores)?;
            Ok(id)
        }
        None => vehiculos::crear(&con, &vehiculo).map_err(a_errores),
    }
}

/// Baja lógica: el vehículo deja de ofrecerse pero sus viajes lo recuerdan.
#[tauri::command]
pub fn desactivar_vehiculo(db: State<'_, Db>, id: i64) -> Result<(), Vec<ErrorValidacion>> {
    let con = db.con();
    vehiculos::desactivar(&con, id).map_err(a_errores)
}

/// Borra el vehículo. Los viajes quedan con `vehiculo_id` en NULL.
#[tauri::command]
pub fn eliminar_vehiculo(db: State<'_, Db>, id: i64) -> Result<bool, Vec<ErrorValidacion>> {
    let con = db.con();
    vehiculos::eliminar(&con, id).map_err(a_errores)
}
