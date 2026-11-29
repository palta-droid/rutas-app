//! Persistencia SQLite: conexión, migraciones y repositorios.
//!
//! Este crate no sabe nada de Tauri: recibe una ruta de archivo (o abre una BD
//! en memoria) y devuelve tipos de `ruta_core`. Eso permite testear toda la
//! capa de datos con `cargo test -p ruta-db`, sin GTK ni WebKit.
//!
//! La app resuelve la ruta real con `app_data_dir()` de Tauri y llama a
//! [`Db::abrir`].

mod error;
mod migraciones;
mod valor;

pub mod configuracion;
pub mod sync;
pub mod vehiculos;
pub mod viajes;

pub use error::ErrorDb;
pub use rusqlite::Connection;
pub use ruta_sync::VERSION;
pub use sync::{ResumenSync, Snapshot};
pub use viajes::FiltroViajes;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

/// Nombre del archivo de base de datos dentro del directorio de datos de la app.
pub const NOMBRE_ARCHIVO: &str = "rutas.sqlite3";

/// Conexión SQLite compartida.
///
/// Tauri atiende los comandos desde varios hilos, así que la conexión va dentro
/// de un `Mutex`. Los comandos deben pedir el guard y soltarlo cuanto antes:
///
/// ```no_run
/// # use ruta_db::Db;
/// # fn ejemplo(db: &Db) -> Result<(), ruta_db::ErrorDb> {
/// let con = db.con();
/// let total = ruta_db::viajes::contar(&con, &ruta_db::FiltroViajes::default())?;
/// # let _ = total;
/// # Ok(())
/// # }
/// ```
pub struct Db {
    con: Mutex<Connection>,
    ruta: Option<PathBuf>,
}

impl Db {
    /// Abre (o crea) la base en `ruta`, aplica PRAGMAs y migra el esquema.
    pub fn abrir(ruta: impl AsRef<Path>) -> Result<Self, ErrorDb> {
        let ruta = ruta.as_ref().to_path_buf();

        if let Some(dir) = ruta.parent() {
            if !dir.as_os_str().is_empty() {
                fs::create_dir_all(dir)?;
            }
        }

        let con = Connection::open(&ruta)?;
        let db = Self::preparar(con, Some(ruta))?;
        Ok(db)
    }

    /// Base de datos efímera, para tests y para el modo demo.
    pub fn en_memoria() -> Result<Self, ErrorDb> {
        let con = Connection::open_in_memory()?;
        Self::preparar(con, None)
    }

    fn preparar(con: Connection, ruta: Option<PathBuf>) -> Result<Self, ErrorDb> {
        // FK activas por conexión, no por archivo.
        con.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;",
        )?;
        con.busy_timeout(Duration::from_secs(5))?;

        let mut con = con;
        migraciones::aplicar(&mut con)?;

        Ok(Self {
            con: Mutex::new(con),
            ruta,
        })
    }

    /// Toma la conexión. Si otro hilo paniqueó con el lock tomado, se recupera
    /// el estado en vez de propagar el pánico.
    pub fn con(&self) -> MutexGuard<'_, Connection> {
        self.con
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Ruta del archivo, o `None` si es en memoria.
    pub fn ruta(&self) -> Option<&Path> {
        self.ruta.as_deref()
    }

    /// Versión actual del esquema (`PRAGMA user_version`).
    pub fn version_esquema(&self) -> Result<i64, ErrorDb> {
        let con = self.con();
        Ok(con.query_row("PRAGMA user_version", [], |fila| fila.get(0))?)
    }
}
