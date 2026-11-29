//! Traducción de errores internos a errores de formulario.

use ruta_core::ErrorValidacion;
use ruta_db::ErrorDb;

/// Convierte cualquier error en la lista de `{ campo, mensaje }` que entiende la
/// UI. Los de validación conservan su campo; el resto va a `general`.
pub fn a_errores(error: ErrorDb) -> Vec<ErrorValidacion> {
    match error {
        ErrorDb::Validacion(errores) => errores,
        otro => vec![ErrorValidacion::nuevo("general", otro.to_string())],
    }
}
