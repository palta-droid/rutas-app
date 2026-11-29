//! Comandos de reportes y exportación.

use crate::commands::error::a_errores;
use crate::export;
use ruta_core::{por_mes, resumir, ErrorValidacion, ResumenMes, Totales, Viaje};
use ruta_db::{viajes, Db, FiltroViajes};
use serde::Serialize;
use std::fs;
use std::path::Path;
use tauri::State;

/// Resumen de un período con desglose mensual.
#[derive(Debug, Serialize)]
pub struct Reporte {
    pub desde: Option<String>,
    pub hasta: Option<String>,
    pub total: Totales,
    pub meses: Vec<ResumenMes>,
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

/// Exporta a CSV los viajes que cumplen el filtro. Devuelve cuántos escribió.
#[tauri::command]
pub fn exportar_csv(
    db: State<'_, Db>,
    filtro: FiltroViajes,
    ruta: String,
) -> Result<usize, Vec<ErrorValidacion>> {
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
    escribir(&ruta, &bytes)?;
    Ok(viajes.len())
}

/// Exporta el reporte del período a PDF. Devuelve cuántos viajes resume.
#[tauri::command]
pub fn exportar_pdf(
    db: State<'_, Db>,
    desde: Option<String>,
    hasta: Option<String>,
    ruta: String,
) -> Result<usize, Vec<ErrorValidacion>> {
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

    escribir(&ruta, &bytes)?;
    Ok(total.viajes)
}

fn escribir(ruta: &str, bytes: &[u8]) -> Result<(), Vec<ErrorValidacion>> {
    let camino = Path::new(ruta);
    if let Some(carpeta) = camino.parent().filter(|c| !c.as_os_str().is_empty()) {
        fs::create_dir_all(carpeta)
            .map_err(|e| general(format!("no se pudo crear la carpeta: {e}")))?;
    }
    fs::write(camino, bytes).map_err(|e| general(format!("no se pudo escribir «{ruta}»: {e}")))
}
