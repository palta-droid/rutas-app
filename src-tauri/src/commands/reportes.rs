//! Comandos de reportes y exportación.
//!
//! En escritorio el frontend elige la ruta con el diálogo nativo. En móvil no
//! existe ese diálogo: si `ruta` viene vacía, el archivo se escribe en la caché
//! de la app y se devuelve la ruta para abrir la hoja de compartir del sistema.

use crate::commands::error::a_errores;
use crate::export;
use ruta_core::{por_mes, resumir, ErrorValidacion, ResumenMes, Totales, Viaje};
use ruta_db::{viajes, Db, FiltroViajes};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager, State};

/// Resumen de un período con desglose mensual.
#[derive(Debug, Serialize)]
pub struct Reporte {
    pub desde: Option<String>,
    pub hasta: Option<String>,
    pub total: Totales,
    pub meses: Vec<ResumenMes>,
}

/// Resultado de una exportación.
#[derive(Debug, Serialize)]
pub struct Exportado {
    /// Ruta absoluta del archivo generado.
    pub ruta: String,
    /// Viajes incluidos.
    pub viajes: usize,
}

fn general(mensaje: impl Into<String>) -> Vec<ErrorValidacion> {
    vec![ErrorValidacion::nuevo("general", mensaje)]
}

fn listar_rango(
    db: &Db,
    desde: &Option<String>,
    hasta: &Option<String>,
) -> Result<Vec<Viaje>, Vec<ErrorValidacion>> {
    let filtro = FiltroViajes {
        desde: desde.clone(),
        hasta: hasta.clone(),
        ..Default::default()
    };
    let con = db.con();
    viajes::listar(&con, &filtro).map_err(a_errores)
}

/// Calcula los totales del período y el desglose por mes.
#[tauri::command]
pub fn reporte(
    db: State<'_, Db>,
    desde: Option<String>,
    hasta: Option<String>,
) -> Result<Reporte, Vec<ErrorValidacion>> {
    let viajes = listar_rango(&db, &desde, &hasta)?;

    Ok(Reporte {
        total: resumir(&viajes),
        meses: por_mes(&viajes),
        desde,
        hasta,
    })
}

/// Exporta a CSV los viajes que cumplen el filtro.
///
/// Si `ruta` es `None` se usa la caché de la app y el nombre sugerido (móvil).
#[tauri::command]
pub fn exportar_csv(
    app: AppHandle,
    db: State<'_, Db>,
    filtro: FiltroViajes,
    ruta: Option<String>,
    nombre: Option<String>,
) -> Result<Exportado, Vec<ErrorValidacion>> {
    let viajes = {
        let con = db.con();
        viajes::listar(&con, &filtro).map_err(a_errores)?
    };

    if viajes.is_empty() {
        return Err(general(
            "No hay viajes para exportar con los filtros seleccionados.",
        ));
    }

    let bytes = export::csv::historial(&viajes)
        .map_err(|e| general(format!("no se pudo generar el CSV: {e}")))?;
    let camino = destino(&app, ruta, nombre, "csv")?;
    escribir(&camino, &bytes)?;

    Ok(Exportado {
        ruta: camino.to_string_lossy().into_owned(),
        viajes: viajes.len(),
    })
}

/// Exporta el reporte del período a PDF.
///
/// Si `ruta` es `None` se usa la caché de la app y el nombre sugerido (móvil).
#[tauri::command]
pub fn exportar_pdf(
    app: AppHandle,
    db: State<'_, Db>,
    desde: Option<String>,
    hasta: Option<String>,
    ruta: Option<String>,
    nombre: Option<String>,
) -> Result<Exportado, Vec<ErrorValidacion>> {
    let viajes = listar_rango(&db, &desde, &hasta)?;
    let total = resumir(&viajes);

    if total.viajes == 0 {
        return Err(general("No hay viajes en el período seleccionado."));
    }

    let meses = por_mes(&viajes);
    let datos = export::pdf::DatosReporte {
        desde: desde.as_deref(),
        hasta: hasta.as_deref(),
        total: &total,
        meses: &meses,
    };
    let bytes = export::pdf::reporte(&datos);

    let camino = destino(&app, ruta, nombre, "pdf")?;
    escribir(&camino, &bytes)?;

    Ok(Exportado {
        ruta: camino.to_string_lossy().into_owned(),
        viajes: total.viajes,
    })
}

/// Decide dónde escribir: la ruta elegida (escritorio) o la caché (móvil).
fn destino(
    app: &AppHandle,
    ruta: Option<String>,
    nombre: Option<String>,
    extension: &str,
) -> Result<PathBuf, Vec<ErrorValidacion>> {
    if let Some(ruta) = ruta.filter(|r| !r.trim().is_empty()) {
        return Ok(PathBuf::from(ruta));
    }

    let carpeta = app
        .path()
        .app_cache_dir()
        .map_err(|e| general(format!("no se pudo resolver la carpeta de caché: {e}")))?;
    fs::create_dir_all(&carpeta)
        .map_err(|e| general(format!("no se pudo crear la carpeta de caché: {e}")))?;

    Ok(carpeta.join(nombre_seguro(nombre.as_deref(), extension)))
}

/// Limpia un nombre sugerido para que sea un archivo seguro dentro de la caché.
fn nombre_seguro(nombre: Option<&str>, extension: &str) -> String {
    let base = nombre.unwrap_or("");
    // Quita cualquier componente de ruta que venga del frontend.
    let base = base.rsplit(['/', '\\']).next().unwrap_or(base);

    let limpio: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '-'
            }
        })
        .collect();
    let limpio = limpio.trim_matches(|c| matches!(c, '-' | '.')).to_string();

    let limpio = if limpio.is_empty() {
        format!("exportacion-{}", marca_tiempo())
    } else {
        limpio
    };

    let sufijo = format!(".{}", extension.to_ascii_lowercase());
    if limpio.to_ascii_lowercase().ends_with(&sufijo) {
        limpio
    } else {
        format!("{limpio}{sufijo}")
    }
}

fn marca_tiempo() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duracion| duracion.as_secs())
        .unwrap_or(0)
}

fn escribir(camino: &Path, bytes: &[u8]) -> Result<(), Vec<ErrorValidacion>> {
    if let Some(carpeta) = camino.parent().filter(|c| !c.as_os_str().is_empty()) {
        fs::create_dir_all(carpeta)
            .map_err(|e| general(format!("no se pudo crear la carpeta: {e}")))?;
    }
    fs::write(camino, bytes)
        .map_err(|e| general(format!("no se pudo escribir «{}»: {e}", camino.display())))
}

#[cfg(test)]
mod tests {
    use super::nombre_seguro;

    #[test]
    fn conserva_nombres_validos() {
        assert_eq!(
            nombre_seguro(Some("reporte-2026-11.pdf"), "pdf"),
            "reporte-2026-11.pdf"
        );
        assert_eq!(
            nombre_seguro(Some("historial-2026-11-29"), "csv"),
            "historial-2026-11-29.csv"
        );
    }

    #[test]
    fn evita_escapes_y_caracteres_raros() {
        assert_eq!(nombre_seguro(Some("../../etc/passwd"), "csv"), "passwd.csv");
        assert_eq!(nombre_seguro(Some("historial 2026/11"), "csv"), "11.csv");
        assert_eq!(
            nombre_seguro(Some("reporte: final"), "pdf"),
            "reporte--final.pdf"
        );
    }

    #[test]
    fn agrega_extension_y_fallback() {
        assert_eq!(
            nombre_seguro(Some("sin-extension"), "csv"),
            "sin-extension.csv"
        );
        assert!(nombre_seguro(None, "pdf").starts_with("exportacion-"));
        assert!(nombre_seguro(None, "pdf").ends_with(".pdf"));
        assert!(nombre_seguro(Some("///"), "csv").ends_with(".csv"));
    }
}
