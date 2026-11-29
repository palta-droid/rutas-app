//! Backend de escritorio (Tauri 2).
//!
//! Regla de arquitectura: los comandos son delgados. La lógica de negocio vive
//! en `ruta-core` y la persistencia en `ruta-db`; aquí solo se traduce entre el
//! frontend y esos crates.

mod commands;
#[cfg(target_os = "linux")]
mod entorno_grafico;
mod export;
mod saf;
mod sincronizacion;
mod supabase;

use ruta_db::{Db, NOMBRE_ARCHIVO};
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Sin esto, GTK aborta con un panic críptico. Mejor un mensaje accionable.
    #[cfg(target_os = "linux")]
    if let Some(problema) = entorno_grafico::problema() {
        eprintln!("\nNo se puede abrir la ventana de la aplicación.\n\n{problema}\n");
        std::process::exit(1);
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_sharekit::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(saf::init())
        .setup(|app| {
            // La base vive en el directorio de datos de la app:
            // Linux: ~/.local/share/cl.apprutas.desktop/rutas.sqlite3
            let directorio = app.path().app_data_dir()?;
            let ruta = directorio.join(NOMBRE_ARCHIVO);
            let db = Db::abrir(&ruta)
                .map_err(|e| format!("no se pudo abrir {}: {e}", ruta.display()))?;

            // El primer sync lo dispara la UI al montar, fuera del setup: con la
            // nube configurada, hacerlo aquí retrasaría la ventana.
            app.manage(db);
            sincronizacion::iniciar_bucle(app.handle().clone());

            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_title("Rutas App");
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::salud::ping,
            commands::calculo::calcular_ruta,
            commands::sistema::estado_bd,
            commands::sistema::plataforma,
            commands::viajes::guardar_viaje,
            commands::viajes::listar_viajes,
            commands::viajes::contar_viajes,
            commands::viajes::eliminar_viaje,
            commands::vehiculos::listar_vehiculos,
            commands::vehiculos::guardar_vehiculo,
            commands::vehiculos::desactivar_vehiculo,
            commands::vehiculos::eliminar_vehiculo,
            commands::configuracion::obtener_configuracion,
            commands::configuracion::guardar_configuracion,
            commands::reportes::reporte,
            commands::reportes::exportar_csv,
            commands::reportes::exportar_pdf,
            commands::sync::estado_sincronizacion,
            commands::sync::definir_nombre_dispositivo,
            commands::sync::elegir_carpeta_sync,
            commands::sync::definir_carpeta_sync,
            commands::sync::quitar_carpeta_sync,
            commands::sync::definir_nube_sync,
            commands::sync::quitar_nube_sync,
            commands::sync::supabase_login,
            commands::sync::supabase_registrar,
            commands::sync::supabase_logout,
            commands::sync::sincronizar_ahora,
            commands::sync::exportar_sync,
            commands::sync::importar_sync,
            commands::sync::importar_sync_texto,
        ])
        .run(tauri::generate_context!())
        .unwrap_or_else(|error| {
            eprintln!("\nNo se pudo iniciar la aplicación: {error}\n");
            std::process::exit(1);
        });
}
