//! Tipos de dominio persistidos.
//!
//! Son datos planos (sin lógica de base de datos) para que `ruta-core` siga
//! siendo puro. Las fechas viajan como texto ISO (`YYYY-MM-DD` y RFC 3339) para
//! no arrastrar una dependencia de fechas al núcleo.

use crate::calculo::{CostoAdicional, DesgloseCosto, EntradaCalculo};
use crate::error::ErrorValidacion;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

/// Comprueba el formato `YYYY-MM-DD` y rangos básicos de mes y día.
///
/// No intenta validar días por mes (28/29/30/31) ni años bisiestos: para eso
/// haría falta una librería de fechas. Aquí solo se evita guardar basura.
pub fn fecha_valida(fecha: &str) -> bool {
    let partes: Vec<&str> = fecha.split('-').collect();
    if partes.len() != 3 || partes[0].len() != 4 || partes[1].len() != 2 || partes[2].len() != 2 {
        return false;
    }
    let Ok(_anio) = partes[0].parse::<u32>() else {
        return false;
    };
    let (Ok(mes), Ok(dia)) = (partes[1].parse::<u32>(), partes[2].parse::<u32>()) else {
        return false;
    };
    (1..=12).contains(&mes) && (1..=31).contains(&dia)
}

/// Perfil de vehículo con valores por defecto para el formulario.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Vehiculo {
    pub id: Option<i64>,
    pub nombre: String,
    /// Rendimiento en km/L.
    pub rendimiento_km_l: Decimal,
    /// Tarifa de conducción por hora, en CLP.
    pub tarifa_hora: Decimal,
    /// Ganancia por defecto, en porcentaje.
    pub porcentaje_ganancia: Decimal,
    /// Recargo nocturno por defecto, en porcentaje.
    pub recargo_nocturno_pct: Decimal,
    pub activo: bool,
}

impl Vehiculo {
    /// Valida los datos del perfil antes de guardarlo.
    pub fn validar(&self) -> Vec<ErrorValidacion> {
        let mut errores = Vec::new();

        if self.nombre.trim().is_empty() {
            errores.push(ErrorValidacion::nuevo(
                "nombre",
                "El nombre del vehículo no puede estar vacío.",
            ));
        }
        if self.rendimiento_km_l <= Decimal::ZERO {
            errores.push(ErrorValidacion::nuevo(
                "rendimiento_km_l",
                "El rendimiento debe ser mayor que 0 km/L.",
            ));
        }
        if self.tarifa_hora < Decimal::ZERO {
            errores.push(ErrorValidacion::nuevo(
                "tarifa_hora",
                "La tarifa por hora no puede ser negativa.",
            ));
        }
        if self.porcentaje_ganancia < Decimal::ZERO {
            errores.push(ErrorValidacion::nuevo(
                "porcentaje_ganancia",
                "El porcentaje de ganancia no puede ser negativo.",
            ));
        }
        if self.recargo_nocturno_pct < Decimal::ZERO {
            errores.push(ErrorValidacion::nuevo(
                "recargo_nocturno_pct",
                "El recargo nocturno no puede ser negativo.",
            ));
        }

        errores
    }
}

/// Configuración global de la app (pares clave/valor en la BD).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Configuracion {
    /// Código ISO de la moneda. Por ahora siempre `CLP`.
    pub moneda: String,
    /// Precio del combustible por litro, en CLP.
    pub precio_combustible_l: Decimal,
    /// Ganancia por defecto, en porcentaje.
    pub porcentaje_ganancia: Decimal,
    /// Recargo nocturno por defecto, en porcentaje.
    pub recargo_nocturno_pct: Decimal,
}

impl Default for Configuracion {
    fn default() -> Self {
        Self {
            moneda: "CLP".to_string(),
            precio_combustible_l: Decimal::ZERO,
            porcentaje_ganancia: Decimal::ZERO,
            recargo_nocturno_pct: Decimal::ZERO,
        }
    }
}

impl Configuracion {
    /// Valida los defaults globales antes de guardarlos.
    pub fn validar(&self) -> Vec<ErrorValidacion> {
        let mut errores = Vec::new();

        if self.moneda.trim().is_empty() {
            errores.push(ErrorValidacion::nuevo(
                "moneda",
                "La moneda no puede estar vacía.",
            ));
        }
        if self.precio_combustible_l < Decimal::ZERO {
            errores.push(ErrorValidacion::nuevo(
                "precio_combustible_l",
                "El precio del combustible no puede ser negativo.",
            ));
        }
        if self.porcentaje_ganancia < Decimal::ZERO {
            errores.push(ErrorValidacion::nuevo(
                "porcentaje_ganancia",
                "El porcentaje de ganancia no puede ser negativo.",
            ));
        }
        if self.recargo_nocturno_pct < Decimal::ZERO {
            errores.push(ErrorValidacion::nuevo(
                "recargo_nocturno_pct",
                "El recargo nocturno no puede ser negativo.",
            ));
        }

        errores
    }
}

/// Un viaje guardado: **snapshot** completo de las variables usadas.
///
/// Cada número aquí es el valor real que se usó al calcular, no una referencia
/// al vehículo o a la configuración. Así el historial no cambia si después se
/// editan los defaults.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Viaje {
    pub id: Option<i64>,
    /// Fecha del viaje, `YYYY-MM-DD`.
    pub fecha: String,
    pub origen: String,
    pub destino: String,
    /// Vehículo usado, solo como referencia informativa.
    pub vehiculo_id: Option<i64>,

    // --- Variables de entrada congeladas ---
    pub distancia_km: Decimal,
    pub precio_combustible_l: Decimal,
    pub rendimiento_km_l: Decimal,
    pub horas_conduccion: Decimal,
    pub tarifa_hora: Decimal,
    pub porcentaje_ganancia: Decimal,
    pub recargo_nocturno_pct: Decimal,
    pub es_nocturno: bool,

    // --- Resultado congelado ---
    pub litros: Decimal,
    pub costo_combustible: Decimal,
    pub costo_conduccion: Decimal,
    pub costos_adicionales_total: Decimal,
    pub costo_total: Decimal,
    pub ganancia: Decimal,
    pub recargo_nocturno: Decimal,
    pub precio_final: Decimal,

    /// Costos extra detallados (tabla `viajes_costos_adicionales`).
    pub costos_adicionales: Vec<CostoAdicional>,
    pub notas: String,
    /// Marca de creación, RFC 3339 (la asigna la capa de BD).
    pub created_at: String,
}

impl Viaje {
    /// Valida el snapshot antes de persistirlo.
    ///
    /// Se revisan los campos que vienen del usuario (fecha, origen, variables y
    /// adicionales). Los montos calculados se aceptan tal cual: son resultado de
    /// `ruta-core` y se guardan congelados.
    pub fn validar(&self) -> Vec<ErrorValidacion> {
        let mut errores = Vec::new();

        if !fecha_valida(&self.fecha) {
            errores.push(ErrorValidacion::nuevo(
                "fecha",
                "La fecha debe tener el formato YYYY-MM-DD.",
            ));
        }
        if self.origen.trim().is_empty() && self.destino.trim().is_empty() {
            errores.push(ErrorValidacion::nuevo(
                "origen",
                "Indica al menos un origen o un destino.",
            ));
        }
        if self.distancia_km < Decimal::ZERO {
            errores.push(ErrorValidacion::nuevo(
                "distancia_km",
                "La distancia no puede ser negativa.",
            ));
        }
        if self.precio_combustible_l < Decimal::ZERO {
            errores.push(ErrorValidacion::nuevo(
                "precio_combustible_l",
                "El precio del combustible no puede ser negativo.",
            ));
        }
        if self.rendimiento_km_l <= Decimal::ZERO {
            errores.push(ErrorValidacion::nuevo(
                "rendimiento_km_l",
                "El rendimiento debe ser mayor que 0 km/L.",
            ));
        }
        if self.horas_conduccion < Decimal::ZERO {
            errores.push(ErrorValidacion::nuevo(
                "horas_conduccion",
                "Las horas de conducción no pueden ser negativas.",
            ));
        }
        if self.tarifa_hora < Decimal::ZERO {
            errores.push(ErrorValidacion::nuevo(
                "tarifa_hora",
                "La tarifa por hora no puede ser negativa.",
            ));
        }
        if self.porcentaje_ganancia < Decimal::ZERO {
            errores.push(ErrorValidacion::nuevo(
                "porcentaje_ganancia",
                "El porcentaje de ganancia no puede ser negativo.",
            ));
        }
        if self.recargo_nocturno_pct < Decimal::ZERO {
            errores.push(ErrorValidacion::nuevo(
                "recargo_nocturno_pct",
                "El recargo nocturno no puede ser negativo.",
            ));
        }
        for (i, adicional) in self.costos_adicionales.iter().enumerate() {
            if adicional.concepto.trim().is_empty() {
                errores.push(ErrorValidacion::nuevo(
                    format!("costos_adicionales[{i}].concepto"),
                    "El concepto del costo adicional no puede estar vacío.",
                ));
            }
            if adicional.monto < Decimal::ZERO {
                errores.push(ErrorValidacion::nuevo(
                    format!("costos_adicionales[{i}].monto"),
                    "El monto del costo adicional no puede ser negativo.",
                ));
            }
        }

        errores
    }

    /// Construye el snapshot a partir de la entrada y su desglose ya calculado.
    pub fn desde_calculo(
        entrada: &EntradaCalculo,
        desglose: &DesgloseCosto,
        fecha: impl Into<String>,
        origen: impl Into<String>,
        destino: impl Into<String>,
    ) -> Self {
        Self {
            id: None,
            fecha: fecha.into(),
            origen: origen.into(),
            destino: destino.into(),
            vehiculo_id: None,
            distancia_km: entrada.distancia_km,
            precio_combustible_l: entrada.precio_combustible_l,
            rendimiento_km_l: entrada.rendimiento_km_l,
            horas_conduccion: entrada.horas_conduccion,
            tarifa_hora: entrada.tarifa_hora,
            porcentaje_ganancia: entrada.porcentaje_ganancia,
            recargo_nocturno_pct: entrada.recargo_nocturno_pct,
            es_nocturno: entrada.es_nocturno,
            litros: desglose.litros,
            costo_combustible: desglose.costo_combustible,
            costo_conduccion: desglose.costo_conduccion,
            costos_adicionales_total: desglose.costos_adicionales_total,
            costo_total: desglose.costo_total,
            ganancia: desglose.ganancia,
            recargo_nocturno: desglose.recargo_nocturno,
            precio_final: desglose.precio_final,
            costos_adicionales: entrada.costos_adicionales.clone(),
            notas: String::new(),
            created_at: String::new(),
        }
    }
}
