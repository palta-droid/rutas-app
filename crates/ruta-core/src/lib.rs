//! Lógica de dominio de la aplicación de costos de ruta.
//!
//! Este crate es **puro**: no toca base de datos, red, archivos ni GUI. Solo
//! tipos, validaciones y las fórmulas de costo. Eso permite testear las reglas
//! del negocio sin levantar Tauri ni SQLite.
//!
//! # Decisiones de cálculo (acordadas)
//! - Consumo en **km/L**.
//! - Horas de conducción las ingresa el usuario (no se derivan de la velocidad).
//! - El recargo nocturno es **manual** (checkbox) y se aplica sobre el precio
//!   al cliente (costo + ganancia).
//! - Moneda **CLP sin decimales**: cada línea monetaria se redondea al peso
//!   (mitad hacia arriba) y los totales se construyen sumando líneas ya
//!   redondeadas, para que el desglose siempre cuadre con el total.
//! - Sin IVA: el precio final es el monto a cobrar.

pub mod calculo;
pub mod dinero;
pub mod error;
pub mod modelos;
pub mod reportes;

pub use calculo::{calcular, CostoAdicional, DesgloseCosto, EntradaCalculo};
pub use dinero::{redondear_peso, PESO_SIN_DECIMALES};
pub use error::ErrorValidacion;
pub use modelos::{fecha_valida, Configuracion, Vehiculo, Viaje};
pub use reportes::{por_mes, resumir, ResumenMes, Totales};
