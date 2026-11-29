//! Puente mínimo con el selector de carpetas de Android (SAF).
//!
//! En escritorio no hace nada: la carpeta se elige con el diálogo nativo y se
//! guarda como ruta. En Android el diálogo no permite elegir carpetas, así que
//! el plugin Kotlin `SafPlugin` abre `ACTION_OPEN_DOCUMENT_TREE`, persiste el
//! permiso y expone listar/leer/escribir sobre esa carpeta.
//!
//! El transporte vive en `sincronizacion.rs`; aquí solo está el acceso al
//! almacenamiento del sistema.

#[cfg(target_os = "android")]
use serde::{Deserialize, Serialize};
#[cfg(target_os = "android")]
use std::marker::PhantomData;
use tauri::{
    plugin::{Builder, TauriPlugin},
    Runtime,
};

#[cfg(target_os = "android")]
use tauri::plugin::PluginHandle;
#[cfg(target_os = "android")]
use tauri::Manager;

/// Estado de la carpeta elegida con SAF.
#[cfg(target_os = "android")]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EstadoSaf {
    pub configurada: bool,
    #[serde(default)]
    pub uri: String,
    #[serde(default)]
    pub nombre: String,
}

/// Handle al plugin Kotlin.
#[cfg(target_os = "android")]
pub struct Saf<R: Runtime> {
    handle: PluginHandle<R>,
}

#[cfg(target_os = "android")]
impl<R: Runtime> Clone for Saf<R> {
    fn clone(&self) -> Self {
        Self {
            handle: self.handle.clone(),
        }
    }
}

#[cfg(target_os = "android")]
impl<R: Runtime> Saf<R> {
    /// `true` si el usuario ya eligió una carpeta en Android.
    pub fn estado(&self) -> Result<EstadoSaf, String> {
        self.handle
            .run_mobile_plugin("estado", serde_json::json!({}))
            .map_err(|e| e.to_string())
    }

    /// Abre el selector de carpetas. Bloquea hasta que el usuario responde.
    pub fn elegir(&self) -> Result<EstadoSaf, String> {
        self.handle
            .run_mobile_plugin("elegirCarpeta", serde_json::json!({}))
            .map_err(|e| e.to_string())
    }

    pub fn listar(&self) -> Result<Vec<String>, String> {
        #[derive(Deserialize)]
        struct Respuesta {
            #[serde(default)]
            archivos: Vec<String>,
        }

        let respuesta: Respuesta = self
            .handle
            .run_mobile_plugin("listar", serde_json::json!({}))
            .map_err(|e| e.to_string())?;
        Ok(respuesta.archivos)
    }

    pub fn leer(&self, nombre: &str) -> Result<String, String> {
        #[derive(Deserialize)]
        struct Respuesta {
            #[serde(default)]
            contenido: String,
        }

        let respuesta: Respuesta = self
            .handle
            .run_mobile_plugin("leer", serde_json::json!({ "nombre": nombre }))
            .map_err(|e| e.to_string())?;
        Ok(respuesta.contenido)
    }

    pub fn escribir(&self, nombre: &str, contenido: &str) -> Result<(), String> {
        let _: serde_json::Value = self
            .handle
            .run_mobile_plugin(
                "escribir",
                serde_json::json!({ "nombre": nombre, "contenido": contenido }),
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn quitar(&self) -> Result<(), String> {
        let _: serde_json::Value = self
            .handle
            .run_mobile_plugin("quitar", serde_json::json!({}))
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

/// Inicializa el plugin. En escritorio es un no-op.
#[must_use]
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("saf")
        .setup(|app, api| {
            #[cfg(target_os = "android")]
            {
                let handle = api.register_android_plugin("cl.apprutas.desktop", "SafPlugin")?;
                app.manage(Saf { handle });
            }
            #[cfg(not(target_os = "android"))]
            {
                let _ = (app, api);
            }
            Ok(())
        })
        .build()
}
