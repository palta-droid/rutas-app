//! Tests de las fórmulas de costo (Fase 2 del plan).
//!
//! Se escriben como tests de integración para usar el crate igual que lo usará
//! el backend Tauri.

use rust_decimal::Decimal;
use ruta_core::{calcular, CostoAdicional, EntradaCalculo};
use std::str::FromStr;

fn d(s: &str) -> Decimal {
    Decimal::from_str(s).unwrap()
}

/// Caso base usado en varios tests:
/// 120 km / 12 km/L = 10 L × $1.200 = $12.000 de combustible
/// 2,5 h × $8.000 = $20.000 de conducción
/// + $2.000 de peaje = $34.000 de costo
/// + 15 % = $39.100 al cliente, + 20 % nocturno = $46.920 final
fn entrada_base() -> EntradaCalculo {
    EntradaCalculo {
        distancia_km: d("120"),
        precio_combustible_l: d("1200"),
        rendimiento_km_l: d("12"),
        horas_conduccion: d("2.5"),
        tarifa_hora: d("8000"),
        porcentaje_ganancia: d("15"),
        recargo_nocturno_pct: d("20"),
        es_nocturno: true,
        costos_adicionales: vec![CostoAdicional::nuevo("Peaje", d("2000"))],
    }
}

#[test]
fn calcula_el_caso_base_completo() {
    let desglose = calcular(&entrada_base()).expect("entrada válida");

    assert_eq!(desglose.litros, d("10"));
    assert_eq!(desglose.costo_combustible, d("12000"));
    assert_eq!(desglose.costo_conduccion, d("20000"));
    assert_eq!(desglose.costos_adicionales_total, d("2000"));
    assert_eq!(desglose.costo_total, d("34000"));
    assert_eq!(desglose.ganancia, d("5100"));
    assert_eq!(desglose.precio_cliente, d("39100"));
    assert_eq!(desglose.recargo_nocturno, d("7820"));
    assert_eq!(desglose.precio_final, d("46920"));
    assert_eq!(desglose.costo_por_km, Some(d("283")));
    assert_eq!(desglose.precio_final_por_km, Some(d("391")));
}

#[test]
fn sin_recargo_nocturno_el_precio_final_es_el_del_cliente() {
    let mut entrada = entrada_base();
    entrada.es_nocturno = false;

    let desglose = entrada.calcular().unwrap();

    assert_eq!(desglose.recargo_nocturno, Decimal::ZERO);
    assert_eq!(desglose.precio_final, d("39100"));
    // El porcentaje configurado se conserva en el snapshot aunque no aplique.
    assert_eq!(desglose.recargo_nocturno_pct, d("20"));
}

#[test]
fn ganancia_cero_deja_precio_igual_al_costo() {
    let mut entrada = entrada_base();
    entrada.porcentaje_ganancia = Decimal::ZERO;
    entrada.es_nocturno = false;

    let desglose = entrada.calcular().unwrap();

    assert_eq!(desglose.ganancia, Decimal::ZERO);
    assert_eq!(desglose.precio_cliente, d("34000"));
    assert_eq!(desglose.precio_final, d("34000"));
}

#[test]
fn distancia_cero_no_divide_por_cero() {
    let mut entrada = entrada_base();
    entrada.distancia_km = Decimal::ZERO;

    let desglose = entrada.calcular().unwrap();

    assert_eq!(desglose.litros, Decimal::ZERO);
    assert_eq!(desglose.costo_combustible, Decimal::ZERO);
    assert_eq!(desglose.costo_por_km, None);
    assert_eq!(desglose.precio_final_por_km, None);
    // Los costos fijos (conducción y peajes) siguen existiendo.
    assert_eq!(desglose.costo_total, d("22000"));
}

#[test]
fn sin_costos_adicionales_la_suma_es_cero() {
    let mut entrada = entrada_base();
    entrada.costos_adicionales.clear();

    let desglose = entrada.calcular().unwrap();

    assert_eq!(desglose.costos_adicionales_total, Decimal::ZERO);
    assert_eq!(desglose.costo_total, d("32000"));
}

#[test]
fn redondea_cada_linea_al_peso_y_el_desglose_cuadra() {
    // 100 / 13 = 7.6923 L (4 decimales) × 1250 = 9615.375 → 9615
    // 1.333 h × 7500 = 9997.5 → 9998
    // adicionales 1000.5 + 2000.4 = 3000.9 → 3001
    let entrada = EntradaCalculo {
        distancia_km: d("100"),
        precio_combustible_l: d("1250"),
        rendimiento_km_l: d("13"),
        horas_conduccion: d("1.333"),
        tarifa_hora: d("7500"),
        porcentaje_ganancia: d("7.5"),
        recargo_nocturno_pct: d("0"),
        es_nocturno: false,
        costos_adicionales: vec![
            CostoAdicional::nuevo("Uno", d("1000.5")),
            CostoAdicional::nuevo("Dos", d("2000.4")),
        ],
    };

    let desglose = entrada.calcular().unwrap();

    assert_eq!(desglose.litros, d("7.6923"));
    assert_eq!(desglose.costo_combustible, d("9615")); // 7.6923 × 1250 = 9615.375 → 9615
    assert_eq!(desglose.costo_conduccion, d("9998"));
    assert_eq!(desglose.costos_adicionales_total, d("3001"));
    assert_eq!(
        desglose.costo_total,
        desglose.costo_combustible + desglose.costo_conduccion + desglose.costos_adicionales_total
    );
    // La ganancia se calcula sobre el costo ya redondeado.
    assert_eq!(
        desglose.ganancia,
        ruta_core::redondear_peso(desglose.costo_total * d("7.5") / d("100"))
    );
    assert_eq!(
        desglose.precio_final,
        desglose.costo_total + desglose.ganancia + desglose.recargo_nocturno
    );
}

#[test]
fn valida_todos_los_campos_y_no_solo_el_primero() {
    let entrada = EntradaCalculo {
        distancia_km: d("-1"),
        precio_combustible_l: d("-1"),
        rendimiento_km_l: Decimal::ZERO,
        horas_conduccion: d("-2"),
        tarifa_hora: d("-3"),
        porcentaje_ganancia: d("-4"),
        recargo_nocturno_pct: d("-5"),
        es_nocturno: false,
        costos_adicionales: vec![CostoAdicional::nuevo("  ", d("-10"))],
    };

    let errores = entrada.calcular().unwrap_err();
    let campos: Vec<&str> = errores.iter().map(|e| e.campo.as_str()).collect();

    assert!(campos.contains(&"distancia_km"));
    assert!(campos.contains(&"precio_combustible_l"));
    assert!(campos.contains(&"rendimiento_km_l"));
    assert!(campos.contains(&"horas_conduccion"));
    assert!(campos.contains(&"tarifa_hora"));
    assert!(campos.contains(&"porcentaje_ganancia"));
    assert!(campos.contains(&"recargo_nocturno_pct"));
    assert!(campos.contains(&"costos_adicionales[0].concepto"));
    assert!(campos.contains(&"costos_adicionales[0].monto"));
    assert_eq!(errores.len(), 9);
}

#[test]
fn rendimiento_cero_es_invalido_aunque_el_resto_este_bien() {
    let mut entrada = entrada_base();
    entrada.rendimiento_km_l = Decimal::ZERO;

    let errores = entrada.calcular().unwrap_err();

    assert_eq!(errores.len(), 1);
    assert_eq!(errores[0].campo, "rendimiento_km_l");
}

#[test]
fn el_calculo_es_determinista() {
    let a = calcular(&entrada_base()).unwrap();
    let b = calcular(&entrada_base()).unwrap();
    assert_eq!(a, b);
}

#[test]
fn sobrevive_un_roundtrip_json() {
    let desglose = calcular(&entrada_base()).unwrap();
    let json = serde_json::to_string(&desglose).unwrap();
    let vuelta: ruta_core::DesgloseCosto = serde_json::from_str(&json).unwrap();
    assert_eq!(desglose, vuelta);
}

#[test]
fn el_snapshot_del_viaje_conserva_los_valores_usados() {
    let entrada = entrada_base();
    let desglose = entrada.calcular().unwrap();
    let viaje = ruta_core::Viaje::desde_calculo(
        &entrada,
        &desglose,
        "2026-11-29",
        "Santiago",
        "Valparaíso",
    );

    assert_eq!(viaje.distancia_km, d("120"));
    assert_eq!(viaje.precio_combustible_l, d("1200"));
    assert_eq!(viaje.rendimiento_km_l, d("12"));
    assert_eq!(viaje.precio_final, d("46920"));
    assert_eq!(viaje.costos_adicionales.len(), 1);

    // Si mañana cambia el precio del combustible, el viaje guardado no cambia.
    let mut otra_entrada = entrada;
    otra_entrada.precio_combustible_l = d("1500");
    let otro = otra_entrada.calcular().unwrap();
    assert_ne!(otro.precio_final, viaje.precio_final);
    assert_eq!(viaje.precio_final, d("46920"));
}
