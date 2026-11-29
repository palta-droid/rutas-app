//! Cálculo del costo de una ruta.
//!
//! Fórmulas (ver `PLAN.md`):
//!
//! ```text
//! litros             = distancia_km / rendimiento_km_l
//! costo_combustible  = litros × precio_litro
//! costo_conduccion   = horas × tarifa_hora
//! costo_total        = costo_combustible + costo_conduccion + adicionales
//! ganancia           = costo_total × %ganancia
//! precio_cliente     = costo_total + ganancia
//! recargo_nocturno   = precio_cliente × %recargo   (solo si es_nocturno)
//! precio_final       = precio_cliente + recargo_nocturno
//! ```

use crate::dinero::{porcentaje_de, redondear_peso};
use crate::error::ErrorValidacion;
use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Deserialize, Serialize};

/// Decimales con que se muestra el rendimiento en litros consumidos.
const DECIMALES_LITROS: u32 = 4;

/// Un gasto extra del viaje (peaje, estacionamiento, viático, etc.).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CostoAdicional {
    pub concepto: String,
    pub monto: Decimal,
}

impl CostoAdicional {
    pub fn nuevo(concepto: impl Into<String>, monto: Decimal) -> Self {
        Self {
            concepto: concepto.into(),
            monto,
        }
    }
}

/// Todas las variables que entran al cálculo. Es también lo que se guarda
/// congelado dentro de cada viaje (snapshot).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntradaCalculo {
    /// Distancia recorrida en kilómetros.
    pub distancia_km: Decimal,
    /// Precio del combustible por litro, en CLP.
    pub precio_combustible_l: Decimal,
    /// Rendimiento del vehículo en km/L. Debe ser mayor que 0.
    pub rendimiento_km_l: Decimal,
    /// Horas de conducción (las ingresa el usuario).
    pub horas_conduccion: Decimal,
    /// Tarifa de conducción por hora, en CLP.
    pub tarifa_hora: Decimal,
    /// Ganancia deseada, en porcentaje sobre el costo total (`15` = 15 %).
    pub porcentaje_ganancia: Decimal,
    /// Recargo nocturno, en porcentaje sobre el precio al cliente.
    pub recargo_nocturno_pct: Decimal,
    /// Si el viaje se cobra como nocturno. Si es `false` el recargo no aplica.
    pub es_nocturno: bool,
    /// Costos extra del viaje.
    pub costos_adicionales: Vec<CostoAdicional>,
}

/// Resultado del cálculo, con todas las líneas del desglose.
///
/// Todos los montos son CLP enteros (redondeados al peso). Los totales son la
/// suma de líneas ya redondeadas, por lo que el desglose siempre cuadra.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesgloseCosto {
    /// Litros consumidos, informativos (4 decimales).
    pub litros: Decimal,
    pub costo_combustible: Decimal,
    pub costo_conduccion: Decimal,
    /// Suma de los costos adicionales.
    pub costos_adicionales_total: Decimal,
    /// Combustible + conducción + adicionales.
    pub costo_total: Decimal,
    /// Porcentaje de ganancia aplicado (se repite para el snapshot).
    pub porcentaje_ganancia: Decimal,
    /// Monto de la ganancia.
    pub ganancia: Decimal,
    /// Costo total + ganancia. Base para el recargo nocturno.
    pub precio_cliente: Decimal,
    /// Si se aplicó recargo nocturno.
    pub es_nocturno: bool,
    /// Porcentaje de recargo nocturno aplicado.
    pub recargo_nocturno_pct: Decimal,
    /// Monto del recargo nocturno (`0` si no es nocturno).
    pub recargo_nocturno: Decimal,
    /// Lo que paga el cliente. Sin IVA (ver decisiones en `PLAN.md`).
    pub precio_final: Decimal,
    /// Costo por kilómetro; `None` si la distancia es 0.
    pub costo_por_km: Option<Decimal>,
    /// Precio final por kilómetro; `None` si la distancia es 0.
    pub precio_final_por_km: Option<Decimal>,
}

impl EntradaCalculo {
    /// Valida los campos y devuelve **todos** los errores encontrados.
    pub fn validar(&self) -> Vec<ErrorValidacion> {
        let mut errores = Vec::new();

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

    /// Calcula el desglose completo, validando primero.
    pub fn calcular(&self) -> Result<DesgloseCosto, Vec<ErrorValidacion>> {
        let errores = self.validar();
        if !errores.is_empty() {
            return Err(errores);
        }
        Ok(self.calcular_sin_validar())
    }

    /// Igual que [`EntradaCalculo::calcular`] pero asume datos válidos.
    ///
    /// Útil para recalcular un viaje ya guardado (snapshot) sin volver a
    /// validar, y para los tests de fórmulas.
    pub fn calcular_sin_validar(&self) -> DesgloseCosto {
        let litros = (self.distancia_km / self.rendimiento_km_l)
            .round_dp_with_strategy(DECIMALES_LITROS, RoundingStrategy::MidpointAwayFromZero);

        let costo_combustible = redondear_peso(litros * self.precio_combustible_l);
        let costo_conduccion = redondear_peso(self.horas_conduccion * self.tarifa_hora);

        let adicionales: Decimal = self
            .costos_adicionales
            .iter()
            .map(|c| redondear_peso(c.monto))
            .sum();
        let costos_adicionales_total = redondear_peso(adicionales);

        let costo_total = costo_combustible + costo_conduccion + costos_adicionales_total;

        let ganancia = redondear_peso(porcentaje_de(costo_total, self.porcentaje_ganancia));
        let precio_cliente = costo_total + ganancia;

        let recargo_nocturno = if self.es_nocturno {
            redondear_peso(porcentaje_de(precio_cliente, self.recargo_nocturno_pct))
        } else {
            Decimal::ZERO
        };
        let precio_final = precio_cliente + recargo_nocturno;

        let (costo_por_km, precio_final_por_km) = if self.distancia_km > Decimal::ZERO {
            (
                Some(redondear_peso(costo_total / self.distancia_km)),
                Some(redondear_peso(precio_final / self.distancia_km)),
            )
        } else {
            (None, None)
        };

        DesgloseCosto {
            litros,
            costo_combustible,
            costo_conduccion,
            costos_adicionales_total,
            costo_total,
            porcentaje_ganancia: self.porcentaje_ganancia,
            ganancia,
            precio_cliente,
            es_nocturno: self.es_nocturno,
            recargo_nocturno_pct: self.recargo_nocturno_pct,
            recargo_nocturno,
            precio_final,
            costo_por_km,
            precio_final_por_km,
        }
    }
}

/// Atajo funcional para calcular desde una referencia.
pub fn calcular(entrada: &EntradaCalculo) -> Result<DesgloseCosto, Vec<ErrorValidacion>> {
    entrada.calcular()
}
