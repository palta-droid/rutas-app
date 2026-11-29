//! Validaciones de los modelos que se persisten (vehículos, viajes, config).

use rust_decimal::Decimal;
use ruta_core::{fecha_valida, Configuracion, Vehiculo, Viaje};
use std::str::FromStr;

fn d(s: &str) -> Decimal {
    Decimal::from_str(s).unwrap()
}

fn vehiculo_valido() -> Vehiculo {
    Vehiculo {
        id: None,
        nombre: "Furgón".into(),
        rendimiento_km_l: d("12"),
        tarifa_hora: d("8000"),
        porcentaje_ganancia: d("15"),
        recargo_nocturno_pct: d("20"),
        activo: true,
    }
}

fn viaje_valido() -> Viaje {
    Viaje {
        fecha: "2026-11-29".into(),
        origen: "Santiago".into(),
        destino: "Valparaíso".into(),
        distancia_km: d("120"),
        precio_combustible_l: d("1200"),
        rendimiento_km_l: d("12"),
        tarifa_hora: d("8000"),
        porcentaje_ganancia: d("15"),
        horas_conduccion: d("2.5"),
        recargo_nocturno_pct: d("20"),
        precio_final: d("46920"),
        ..Default::default()
    }
}

#[test]
fn vehiculo_valido_no_da_errores() {
    assert!(vehiculo_valido().validar().is_empty());
}

#[test]
fn vehiculo_sin_nombre_o_sin_rendimiento_es_invalido() {
    let mut v = vehiculo_valido();
    v.nombre = "   ".into();
    v.rendimiento_km_l = Decimal::ZERO;

    let campos: Vec<String> = v.validar().into_iter().map(|e| e.campo).collect();

    assert!(campos.contains(&"nombre".to_string()));
    assert!(campos.contains(&"rendimiento_km_l".to_string()));
}

#[test]
fn viaje_valido_no_da_errores() {
    assert!(viaje_valido().validar().is_empty());
}

#[test]
fn viaje_requiere_fecha_iso_y_al_menos_un_tramo() {
    let mut v = viaje_valido();
    v.fecha = "29-11-2026".into();
    v.origen = " ".into();
    v.destino = "".into();

    let campos: Vec<String> = v.validar().into_iter().map(|e| e.campo).collect();

    assert!(campos.contains(&"fecha".to_string()));
    assert!(campos.contains(&"origen".to_string()));
}

#[test]
fn viaje_rechaza_rendimiento_cero_y_adicionales_invalidos() {
    let mut v = viaje_valido();
    v.rendimiento_km_l = Decimal::ZERO;
    v.costos_adicionales = vec![ruta_core::CostoAdicional::nuevo("", d("-1"))];

    let campos: Vec<String> = v.validar().into_iter().map(|e| e.campo).collect();

    assert!(campos.contains(&"rendimiento_km_l".to_string()));
    assert!(campos.contains(&"costos_adicionales[0].concepto".to_string()));
    assert!(campos.contains(&"costos_adicionales[0].monto".to_string()));
}

#[test]
fn fechas_bien_y_mal_formadas() {
    assert!(fecha_valida("2026-11-29"));
    assert!(fecha_valida("2024-02-31")); // el día exacto lo valida la BD/UI
    assert!(!fecha_valida("2026-13-01"));
    assert!(!fecha_valida("2026-11-32"));
    assert!(!fecha_valida("2026-1-1"));
    assert!(!fecha_valida("29/11/2026"));
    assert!(!fecha_valida(""));
}

#[test]
fn configuracion_valida_solo_acepta_valores_razonables() {
    assert!(Configuracion::default().validar().is_empty());

    let mala = Configuracion {
        moneda: "".into(),
        precio_combustible_l: d("-1"),
        porcentaje_ganancia: d("-1"),
        recargo_nocturno_pct: d("-1"),
    };

    assert_eq!(mala.validar().len(), 4);
}
