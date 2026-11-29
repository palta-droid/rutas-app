//! Errores de la capa de datos.

use ruta_core::ErrorValidacion;
use std::fmt;

#[derive(Debug)]
pub enum ErrorDb {
    /// Error de SQLite (I/O, constraint, SQL mal formado…).
    Sqlite(rusqlite::Error),
    /// Datos de entrada rechazados por las reglas de negocio de `ruta-core`.
    Validacion(Vec<ErrorValidacion>),
    /// Un valor guardado como TEXT no se pudo interpretar como decimal.
    Decimal {
        columna: &'static str,
        valor: String,
    },
    /// La base fue creada por una versión más nueva de la app.
    EsquemaFuturo { encontrada: i64, soportada: i64 },
    /// Se intentó actualizar algo sin id.
    IdRequerido { entidad: &'static str },
    /// No existe la fila indicada.
    NoEncontrado { entidad: &'static str, id: i64 },
    /// Error de sistema de archivos al preparar el directorio de datos.
    Io(std::io::Error),
}

impl ErrorDb {
    /// Convierte la lista de errores de validación en `Result`, para encadenar
    /// con `?` en los repositorios.
    pub(crate) fn validar(errores: Vec<ErrorValidacion>) -> Result<(), ErrorDb> {
        if errores.is_empty() {
            Ok(())
        } else {
            Err(ErrorDb::Validacion(errores))
        }
    }
}

impl fmt::Display for ErrorDb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ErrorDb::Sqlite(e) => write!(f, "error de base de datos: {e}"),
            ErrorDb::Validacion(errores) => {
                let mensajes: Vec<&str> = errores.iter().map(|e| e.mensaje.as_str()).collect();
                write!(f, "datos inválidos: {}", mensajes.join("; "))
            }
            ErrorDb::Decimal { columna, valor } => write!(
                f,
                "el valor '{valor}' de la columna '{columna}' no es un número válido"
            ),
            ErrorDb::EsquemaFuturo {
                encontrada,
                soportada,
            } => write!(
                f,
                "la base usa el esquema v{encontrada}, más nuevo que el soportado (v{soportada})"
            ),
            ErrorDb::IdRequerido { entidad } => {
                write!(f, "{entidad} sin id: guárdalo antes de actualizarlo")
            }
            ErrorDb::NoEncontrado { entidad, id } => {
                write!(f, "no existe {entidad} con id {id}")
            }
            ErrorDb::Io(e) => write!(f, "error de archivos: {e}"),
        }
    }
}

impl std::error::Error for ErrorDb {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ErrorDb::Sqlite(e) => Some(e),
            ErrorDb::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<rusqlite::Error> for ErrorDb {
    fn from(e: rusqlite::Error) -> Self {
        ErrorDb::Sqlite(e)
    }
}

impl From<std::io::Error> for ErrorDb {
    fn from(e: std::io::Error) -> Self {
        ErrorDb::Io(e)
    }
}
