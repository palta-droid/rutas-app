//! Comandos de guardado y consulta del historial de viajes.
//!
//! El backend **recalcula** el desglose a partir de la entrada: el frontend no
//! puede enviar montos ya calculados. Así el snapshot guardado siempre
//! corresponde a las fórmulas de `ruta-core`.

use crate::commands::error::a_errores;
use ruta_core::{EntradaCalculo, ErrorValidacion, Viaje};
use ruta_db::{viajes, Db, FiltroViajes};
use serde::Deserialize;
use tauri::State;

/// Lo que envía el formulario al pulsar "Guardar viaje".
#[derive(Debug, Deserialize)]
pub struct BorradorViaje {
    pub fecha: String,
    #[serde(default)]
    pub origen: String,
    #[serde(default)]
    pub destino: String,
    #[serde(default)]
    pub notas: String,
    #[serde(default)]
    pub vehiculo_id: Option<i64>,
    pub entrada: EntradaCalculo,
}

/// Valida la entrada, calcula y arma el snapshot. Separado del comando para
/// poder razonarlo (y testearlo) sin estado de Tauri.
pub fn preparar_viaje(borrador: BorradorViaje) -> Result<Viaje, Vec<ErrorValidacion>> {
    let desglose = borrador.entrada.calcular()?;

    let mut viaje = Viaje::desde_calculo(
        &borrador.entrada,
        &desglose,
        borrador.fecha,
        borrador.origen,
        borrador.destino,
    );
    viaje.notas = borrador.notas;
    viaje.vehiculo_id = borrador.vehiculo_id;

    Ok(viaje)
}

/// Guarda un viaje en el historial y devuelve su id.
#[tauri::command]
pub fn guardar_viaje(
    db: State<'_, Db>,
    borrador: BorradorViaje,
) -> Result<i64, Vec<ErrorValidacion>> {
    let viaje = preparar_viaje(borrador)?;
    let mut con = db.con();
    viajes::guardar(&mut con, &viaje).map_err(a_errores)
}

/// Lista viajes según los filtros del historial.
#[tauri::command]
pub fn listar_viajes(
    db: State<'_, Db>,
    filtro: FiltroViajes,
) -> Result<Vec<Viaje>, Vec<ErrorValidacion>> {
    let con = db.con();
    viajes::listar(&con, &filtro).map_err(a_errores)
}

/// Cuenta los viajes que cumplen el filtro (para la paginación).
#[tauri::command]
pub fn contar_viajes(db: State<'_, Db>, filtro: FiltroViajes) -> Result<i64, Vec<ErrorValidacion>> {
    let con = db.con();
    viajes::contar(&con, &filtro).map_err(a_errores)
}

/// Borra un viaje y sus costos adicionales.
#[tauri::command]
pub fn eliminar_viaje(db: State<'_, Db>, id: i64) -> Result<bool, Vec<ErrorValidacion>> {
    let con = db.con();
    viajes::eliminar(&con, id).map_err(a_errores)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal::Decimal;
    use std::str::FromStr;

    fn d(valor: &str) -> Decimal {
        Decimal::from_str(valor).unwrap()
    }

    fn entrada() -> EntradaCalculo {
        EntradaCalculo {
            distancia_km: d("120"),
            precio_combustible_l: d("1200"),
            rendimiento_km_l: d("12"),
            horas_conduccion: d("2.5"),
            tarifa_hora: d("8000"),
            porcentaje_ganancia: d("15"),
            recargo_nocturno_pct: d("20"),
            es_nocturno: true,
            costos_adicionales: vec![ruta_core::CostoAdicional::nuevo("Peaje", d("2000"))],
        }
    }

    fn borrador() -> BorradorViaje {
        BorradorViaje {
            fecha: "2026-11-29".into(),
            origen: "Santiago".into(),
            destino: "Valparaíso".into(),
            notas: "Carga liviana".into(),
            vehiculo_id: Some(7),
            entrada: entrada(),
        }
    }

    #[test]
    fn el_snapshot_se_recalcula_en_el_backend() {
        let viaje = preparar_viaje(borrador()).unwrap();

        assert_eq!(viaje.precio_final, d("46920"));
        assert_eq!(viaje.costo_total, d("34000"));
        assert_eq!(viaje.ganancia, d("5100"));
        assert_eq!(viaje.litros, d("10"));
        assert_eq!(viaje.notas, "Carga liviana");
        assert_eq!(viaje.vehiculo_id, Some(7));
        assert_eq!(viaje.costos_adicionales.len(), 1);
        assert!(viaje.created_at.is_empty(), "created_at lo pone SQLite");
    }

    #[test]
    fn rechaza_la_entrada_invalida_antes_de_armar_el_viaje() {
        let mut malo = borrador();
        malo.entrada.rendimiento_km_l = Decimal::ZERO;

        let errores = preparar_viaje(malo).unwrap_err();

        assert_eq!(errores.len(), 1);
        assert_eq!(errores[0].campo, "rendimiento_km_l");
    }

    #[test]
    fn rechaza_fecha_o_trayecto_invalidos_al_validar_el_viaje() {
        let mut malo = borrador();
        malo.fecha = "29-11-2026".into();
        malo.origen = String::new();
        malo.destino = String::new();

        let viaje = preparar_viaje(malo).unwrap();
        let errores = viaje.validar();
        let campos: Vec<&str> = errores.iter().map(|e| e.campo.as_str()).collect();

        assert!(campos.contains(&"fecha"));
        assert!(campos.contains(&"origen"));
    }
}
