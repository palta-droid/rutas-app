//! Comando de humo para comprobar el puente frontend ↔ backend.

use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Salud {
    pub ok: bool,
    pub version: &'static str,
    pub mensaje: String,
}

/// Devuelve información básica del backend. La UI lo llama al arrancar para
/// verificar que el IPC de Tauri está vivo.
#[tauri::command]
pub fn ping() -> Salud {
    Salud {
        ok: true,
        version: env!("CARGO_PKG_VERSION"),
        mensaje: "Backend Rust conectado".to_string(),
    }
}
