//! Utilidades de dinero.
//!
//! Se usa [`rust_decimal::Decimal`] en vez de `f64` para evitar errores de
//! coma flotante en porcentajes y multiplicaciones. La moneda de la app es CLP
//! sin decimales, así que todo monto expuesto se redondea al peso.

use rust_decimal::{Decimal, RoundingStrategy};

/// Cantidad de decimales de la moneda (CLP no usa centavos).
pub const PESO_SIN_DECIMALES: u32 = 0;

/// Redondea un monto al peso entero más cercano.
///
/// La mitad se aleja de cero (`0.5` → `1`, `-0.5` → `-1`), que es el criterio
/// comercial habitual y no depende del redondeo bancario (mitad a par). Es el
/// único punto de redondeo monetario: todas las líneas pasan por aquí una sola
/// vez, y los totales se forman sumando líneas ya redondeadas.
pub fn redondear_peso(valor: Decimal) -> Decimal {
    valor.round_dp_with_strategy(PESO_SIN_DECIMALES, RoundingStrategy::MidpointAwayFromZero)
}

/// Aplica `porcentaje` (ej. `15` = 15 %) sobre `base`, sin redondear.
pub fn porcentaje_de(base: Decimal, porcentaje: Decimal) -> Decimal {
    base * porcentaje / Decimal::ONE_HUNDRED
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal::Decimal;
    use std::str::FromStr;

    fn d(s: &str) -> Decimal {
        Decimal::from_str(s).unwrap()
    }

    #[test]
    fn redondea_mitad_hacia_arriba() {
        assert_eq!(redondear_peso(d("10.5")), d("11"));
        assert_eq!(redondear_peso(d("10.49")), d("10"));
        assert_eq!(redondear_peso(d("0.5")), d("1"));
        assert_eq!(redondear_peso(d("-10.5")), d("-11"));
    }

    #[test]
    fn redondea_pesos_enteros_sin_cambios() {
        assert_eq!(redondear_peso(d("12345")), d("12345"));
    }

    #[test]
    fn porcentaje_simple() {
        assert_eq!(porcentaje_de(d("1000"), d("15")), d("150"));
        assert_eq!(porcentaje_de(d("1000"), Decimal::ZERO), Decimal::ZERO);
    }
}
