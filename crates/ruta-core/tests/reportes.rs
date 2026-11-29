//! Tests de los resúmenes usados en reportes y exportaciones.

use rust_decimal::Decimal;
use ruta_core::{por_mes, resumir, Viaje};
use std::str::FromStr;

fn d(valor: &str) -> Decimal {
    Decimal::from_str(valor).unwrap()
}

fn viaje(fecha: &str, km: &str, costo: &str, ganancia: &str, facturado: &str) -> Viaje {
    Viaje {
        fecha: fecha.into(),
        costo_total: d(costo),
        ganancia: d(ganancia),
        precio_final: d(facturado),
        distancia_km: d(km),
        litros: d("8"),
        recargo_nocturno: d("0"),
        ..Default::default()
    }
}

#[test]
fn sin_viajes_todo_es_cero_y_los_derivados_son_none() {
    let total = resumir(std::iter::empty());

    assert_eq!(total.viajes, 0);
    assert_eq!(total.facturado, Decimal::ZERO);
    assert_eq!(total.costo_por_km, None);
    assert_eq!(total.precio_por_km, None);
    assert_eq!(total.promedio_por_viaje, None);
    assert!(por_mes(&[]).is_empty());
}

#[test]
fn suma_costos_y_calcula_derivados() {
    let viajes = vec![
        viaje("2026-11-01", "100", "30000", "4500", "34500"),
        viaje("2026-11-02", "200", "60000", "9000", "69000"),
    ];

    let total = resumir(&viajes);

    assert_eq!(total.viajes, 2);
    assert_eq!(total.distancia_km, d("300"));
    assert_eq!(total.litros, d("16"));
    assert_eq!(total.costo_total, d("90000"));
    assert_eq!(total.ganancia, d("13500"));
    assert_eq!(total.facturado, d("103500"));
    assert_eq!(total.costo_por_km, Some(d("300")));
    assert_eq!(total.precio_por_km, Some(d("345")));
    assert_eq!(total.promedio_por_viaje, Some(d("51750")));
}

#[test]
fn agrupa_por_mes_ordenado() {
    let viajes = vec![
        viaje("2026-03-10", "100", "10000", "1500", "11500"),
        viaje("2026-01-05", "50", "5000", "750", "5750"),
        viaje("2026-01-20", "150", "15000", "2250", "17250"),
    ];

    let meses = por_mes(&viajes);

    assert_eq!(meses.len(), 2);
    assert_eq!(meses[0].periodo, "2026-01");
    assert_eq!(meses[0].totales.viajes, 2);
    assert_eq!(meses[0].totales.distancia_km, d("200"));
    assert_eq!(meses[0].totales.facturado, d("23000"));
    assert_eq!(meses[0].totales.precio_por_km, Some(d("115")));

    assert_eq!(meses[1].periodo, "2026-03");
    assert_eq!(meses[1].totales.viajes, 1);
    assert_eq!(meses[1].totales.promedio_por_viaje, Some(d("11500")));
}

#[test]
fn una_fecha_invalida_no_rompe_el_reporte() {
    let mut rota = viaje("2026-01-01", "10", "1000", "150", "1150");
    rota.fecha = "sin-fecha".into();

    let meses = por_mes(&[rota]);

    assert_eq!(meses.len(), 1);
    assert_eq!(meses[0].periodo, "desconocido");
}

#[test]
fn totales_sobreviven_el_roundtrip_json() {
    let total = resumir(&[viaje("2026-11-01", "100", "30000", "4500", "34500")]);
    let json = serde_json::to_string(&total).unwrap();
    let vuelta: ruta_core::Totales = serde_json::from_str(&json).unwrap();
    assert_eq!(total, vuelta);
}

#[test]
fn el_mes_aplana_los_totales_en_json() {
    let meses = por_mes(&[viaje("2026-11-01", "100", "30000", "4500", "34500")]);
    let json = serde_json::to_value(&meses[0]).unwrap();

    // `periodo` y los campos de `Totales` conviven en el mismo objeto.
    assert_eq!(json["periodo"], "2026-11");
    assert_eq!(json["viajes"], 1);
    assert!(
        json.get("totales").is_none(),
        "no debe haber un objeto anidado"
    );
}
