//! Agregación de viajes para reportes y exportaciones.
//!
//! Las sumas se hacen con `Decimal` en Rust (no con `SUM()` en SQL, porque los
//! decimales se guardan como TEXT). Además del total del período se ofrece el
//! desglose por mes.

use crate::dinero::redondear_peso;
use crate::modelos::Viaje;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Totales de un conjunto de viajes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Totales {
    pub viajes: usize,
    pub distancia_km: Decimal,
    pub litros: Decimal,
    pub costo_total: Decimal,
    pub ganancia: Decimal,
    pub recargo_nocturno: Decimal,
    /// Suma de `precio_final` (lo que pagó el cliente, con recargo incluido).
    pub facturado: Decimal,
    /// Costo por km; `None` si no hay distancia.
    pub costo_por_km: Option<Decimal>,
    /// Facturado por km; `None` si no hay distancia.
    pub precio_por_km: Option<Decimal>,
    /// Facturado promedio por viaje; `None` si no hay viajes.
    pub promedio_por_viaje: Option<Decimal>,
}

impl Totales {
    /// Acumula un viaje. No calcula derivados; llama a [`Totales::cerrar`].
    pub fn agregar(&mut self, viaje: &Viaje) {
        self.viajes += 1;
        self.distancia_km += viaje.distancia_km;
        self.litros += viaje.litros;
        self.costo_total += viaje.costo_total;
        self.ganancia += viaje.ganancia;
        self.recargo_nocturno += viaje.recargo_nocturno;
        self.facturado += viaje.precio_final;
    }

    /// Completa los campos derivados (por km y promedios), redondeados al peso.
    pub fn cerrar(&mut self) {
        if self.distancia_km > Decimal::ZERO {
            self.costo_por_km = Some(redondear_peso(self.costo_total / self.distancia_km));
            self.precio_por_km = Some(redondear_peso(self.facturado / self.distancia_km));
        }
        if self.viajes > 0 {
            let cantidad = Decimal::from(self.viajes as u64);
            self.promedio_por_viaje = Some(redondear_peso(self.facturado / cantidad));
        }
    }
}

/// Resumen de un período.
pub fn resumir<'a>(viajes: impl IntoIterator<Item = &'a Viaje>) -> Totales {
    let mut totales = Totales::default();
    for viaje in viajes {
        totales.agregar(viaje);
    }
    totales.cerrar();
    totales
}

/// Totales de un mes concreto (`periodo` = `YYYY-MM`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResumenMes {
    pub periodo: String,
    #[serde(flatten)]
    pub totales: Totales,
}

/// Extrae `YYYY-MM` de una fecha; si no tiene ese formato devuelve
/// `desconocido`.
fn periodo_de(fecha: &str) -> &str {
    let bytes = fecha.as_bytes();
    let es_valido = bytes.len() >= 7
        && bytes[..4].iter().all(u8::is_ascii_digit)
        && bytes[4] == b'-'
        && bytes[5..7].iter().all(u8::is_ascii_digit);
    if es_valido {
        &fecha[..7]
    } else {
        "desconocido"
    }
}

/// Agrupa por mes, ordenado del más antiguo al más reciente.
///
/// Las fechas inválidas no deberían existir (se validan al guardar), pero si
/// alguna llegara se agrupa bajo `desconocido` en vez de romper el reporte.
pub fn por_mes(viajes: &[Viaje]) -> Vec<ResumenMes> {
    let mut meses: BTreeMap<String, Totales> = BTreeMap::new();

    for viaje in viajes {
        meses
            .entry(periodo_de(&viaje.fecha).to_string())
            .or_default()
            .agregar(viaje);
    }

    meses
        .into_iter()
        .map(|(periodo, mut totales)| {
            totales.cerrar();
            ResumenMes { periodo, totales }
        })
        .collect()
}
