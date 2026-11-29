//! Errores de validación de entrada.

use serde::Serialize;
use std::fmt;

/// Un problema concreto en un campo del formulario.
///
/// Se devuelve como lista (`Vec<ErrorValidacion>`) para que la UI pueda marcar
/// todos los campos inválidos de una vez y no solo el primero.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ErrorValidacion {
    /// Identificador estable del campo (ej. `"rendimiento_km_l"`), útil para
    /// resaltarlo en el formulario.
    pub campo: String,
    /// Mensaje listo para mostrar al usuario.
    pub mensaje: String,
}

impl ErrorValidacion {
    pub fn nuevo(campo: impl Into<String>, mensaje: impl Into<String>) -> Self {
        Self {
            campo: campo.into(),
            mensaje: mensaje.into(),
        }
    }
}

impl fmt::Display for ErrorValidacion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.campo, self.mensaje)
    }
}

impl std::error::Error for ErrorValidacion {}
