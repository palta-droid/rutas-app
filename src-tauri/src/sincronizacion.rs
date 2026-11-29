//! Transporte por carpeta compartida: lee los snapshots de los demás
//! dispositivos, los fusiona con el local y publica el estado propio.
//!
//! La carpeta puede ser una ruta normal (escritorio, por ejemplo la que sincroniza
//! Syncthing) o una carpeta elegida con SAF en Android. El motor no sabe cuál:
//! solo llama a listar/leer/escribir.

use ruta_db::{sync, Db, Snapshot};
use serde::Serialize;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;
use tauri::{AppHandle, Manager};

#[cfg(target_os = "android")]
use crate::saf::Saf;
#[cfg(target_os = "android")]
use tauri::Wry;

/// Clave de `sync_estado` con la carpeta elegida (ruta o URI de SAF).
pub const CLAVE_CARPETA: &str = "carpeta_sync";
/// Clave de `sync_estado` con la fecha del último sync correcto.
pub const CLAVE_ULTIMO_SYNC: &str = "ultimo_sync";

const INTERVALO: Duration = Duration::from_secs(15);

/// Resultado de un ciclo de sincronización.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ResumenSincronizacion {
    /// Archivos remotos leídos correctamente.
    pub archivos: usize,
    pub viajes: usize,
    pub vehiculos: usize,
    pub configuracion: usize,
    pub borrados: usize,
    pub omitidos: usize,
    /// `true` si el archivo propio cambió y se volvió a escribir.
    pub escribio: bool,
    pub fecha: String,
}

/// Dónde vive la carpeta compartida.
pub enum Destino {
    Local(PathBuf),
    #[cfg(target_os = "android")]
    Saf(Saf<Wry>),
}

impl Destino {
    fn listar(&self) -> Result<Vec<String>, String> {
        match self {
            Destino::Local(ruta) => {
                let mut archivos = Vec::new();
                for entrada in fs::read_dir(ruta)
                    .map_err(|e| format!("no se pudo leer «{}»: {e}", ruta.display()))?
                {
                    let entrada =
                        entrada.map_err(|e| format!("no se pudo leer la carpeta: {e}"))?;
                    if !entrada.file_type().map(|t| t.is_file()).unwrap_or(false) {
                        continue;
                    }
                    if let Some(nombre) = entrada.file_name().to_str() {
                        archivos.push(nombre.to_string());
                    }
                }
                Ok(archivos)
            }
            #[cfg(target_os = "android")]
            Destino::Saf(saf) => saf.listar(),
        }
    }

    fn leer(&self, nombre: &str) -> Result<String, String> {
        match self {
            Destino::Local(ruta) => fs::read_to_string(ruta.join(nombre))
                .map_err(|e| format!("no se pudo leer «{nombre}»: {e}")),
            #[cfg(target_os = "android")]
            Destino::Saf(saf) => saf.leer(nombre),
        }
    }

    fn escribir(&self, nombre: &str, contenido: &str) -> Result<(), String> {
        match self {
            Destino::Local(ruta) => {
                fs::create_dir_all(ruta)
                    .map_err(|e| format!("no se pudo crear «{}»: {e}", ruta.display()))?;

                // Escribir a un temporal y renombrar evita que otro dispositivo
                // lea el archivo a medio escribir. El prefijo `.syncthing.` y el
                // sufijo `.tmp` hacen que Syncthing ignore el temporal.
                let temporal = ruta.join(format!(".syncthing.{nombre}.tmp"));
                fs::write(&temporal, contenido)
                    .map_err(|e| format!("no se pudo escribir «{nombre}»: {e}"))?;

                let final_ = ruta.join(nombre);
                if fs::rename(&temporal, &final_).is_err() {
                    fs::copy(&temporal, &final_)
                        .map_err(|e| format!("no se pudo publicar «{nombre}»: {e}"))?;
                    let _ = fs::remove_file(&temporal);
                }
                Ok(())
            }
            #[cfg(target_os = "android")]
            Destino::Saf(saf) => saf.escribir(nombre, contenido),
        }
    }
}

/// Devuelve la carpeta configurada, si existe.
pub fn destino_configurado(app: &AppHandle, db: &Db) -> Result<Option<Destino>, String> {
    #[cfg(not(target_os = "android"))]
    let _ = app;

    #[cfg(target_os = "android")]
    {
        if let Some(saf) = app.try_state::<Saf<Wry>>() {
            let estado = saf.estado()?;
            if estado.configurada {
                return Ok(Some(Destino::Saf(saf.inner().clone())));
            }
        }
    }

    let ruta = {
        let con = db.con();
        sync::leer_estado(&con, CLAVE_CARPETA).map_err(|e| e.to_string())?
    };

    let Some(ruta) = ruta.filter(|r| !r.trim().is_empty()) else {
        return Ok(None);
    };

    let ruta = PathBuf::from(ruta);
    if !ruta.is_dir() {
        return Ok(None);
    }

    Ok(Some(Destino::Local(ruta)))
}

/// `(configurada, etiqueta)` para mostrar en la UI.
pub fn estado_carpeta(app: &AppHandle, db: &Db) -> (bool, String) {
    #[cfg(not(target_os = "android"))]
    let _ = app;

    #[cfg(target_os = "android")]
    {
        if let Some(saf) = app.try_state::<Saf<Wry>>() {
            if let Ok(estado) = saf.estado() {
                let etiqueta = if estado.nombre.is_empty() {
                    estado.uri.clone()
                } else {
                    estado.nombre.clone()
                };
                if estado.configurada {
                    return (true, etiqueta);
                }
            }
        }
    }

    let ruta = {
        let con = db.con();
        sync::leer_estado(&con, CLAVE_CARPETA).ok().flatten()
    };

    match ruta.filter(|r| !r.trim().is_empty()) {
        Some(ruta) => {
            let existe = PathBuf::from(&ruta).is_dir();
            (existe, ruta)
        }
        None => (false, String::new()),
    }
}

/// Fecha del último sync correcto.
pub fn ultimo_sync(db: &Db) -> Option<String> {
    let con = db.con();
    sync::leer_estado(&con, CLAVE_ULTIMO_SYNC).ok().flatten()
}

/// Compara ignorando `generated_at`/`device_name`, que cambian en cada export.
fn mismo_contenido(existente: &str, actual: &Snapshot) -> bool {
    let Ok(mut previo) = serde_json::from_str::<Snapshot>(existente) else {
        return false;
    };
    previo.generated_at = actual.generated_at.clone();
    previo.device_name = actual.device_name.clone();
    previo == *actual
}

/// Un ciclo completo: exportar, fusionar los remotos, aplicar y publicar.
pub fn sincronizar(db: &Db, destino: &Destino) -> Result<ResumenSincronizacion, String> {
    let fusionado_inicial = {
        let con = db.con();
        sync::exportar(&con).map_err(|e| e.to_string())?
    };

    let device_id = fusionado_inicial.device_id.clone();
    let propio = format!("rutas-{device_id}.json");
    let mut fusionado = fusionado_inicial;

    let mut archivos = 0;
    for nombre in destino.listar()? {
        if nombre == propio || !nombre.starts_with("rutas-") || !nombre.ends_with(".json") {
            continue;
        }

        // Un archivo a medio escribir o de una versión futura no debe romper el
        // ciclo: se ignora y se reintenta en la próxima vuelta.
        let Ok(texto) = destino.leer(&nombre) else {
            continue;
        };
        let Ok(remoto) = serde_json::from_str::<Snapshot>(&texto) else {
            continue;
        };
        if remoto.version > ruta_db::VERSION {
            continue;
        }

        fusionado.fusionar(&remoto);
        archivos += 1;
    }

    let (aplicado, actual) = {
        let mut con = db.con();
        let aplicado = sync::aplicar(&mut con, &fusionado).map_err(|e| e.to_string())?;
        let actual = sync::exportar(&con).map_err(|e| e.to_string())?;
        (aplicado, actual)
    };

    let json = serde_json::to_string_pretty(&actual)
        .map_err(|e| format!("no se pudo serializar el snapshot: {e}"))?;

    let escribio = match destino.leer(&propio) {
        Ok(existente) if mismo_contenido(&existente, &actual) => false,
        _ => {
            destino.escribir(&propio, &json)?;
            true
        }
    };

    {
        let con = db.con();
        sync::guardar_estado(&con, CLAVE_ULTIMO_SYNC, &actual.generated_at)
            .map_err(|e| e.to_string())?;
    }

    Ok(ResumenSincronizacion {
        archivos,
        viajes: aplicado.viajes,
        vehiculos: aplicado.vehiculos,
        configuracion: aplicado.configuracion,
        borrados: aplicado.borrados,
        omitidos: aplicado.omitidos,
        escribio,
        fecha: actual.generated_at,
    })
}

/// Sincroniza solo si hay carpeta configurada.
pub fn sincronizar_si_configurada(
    app: &AppHandle,
    db: &Db,
) -> Result<Option<ResumenSincronizacion>, String> {
    let Some(destino) = destino_configurado(app, db)? else {
        return Ok(None);
    };
    sincronizar(db, &destino).map(Some)
}

/// Hilo de fondo: sincroniza cada [`INTERVALO`] mientras la app esté abierta.
pub fn iniciar_bucle(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(INTERVALO);

        let Some(db) = app.try_state::<Db>() else {
            continue;
        };

        if let Err(error) = sincronizar_si_configurada(&app, &db) {
            eprintln!("[sync] {error}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use ruta_core::{CostoAdicional, EntradaCalculo, Viaje};
    use ruta_db::{viajes, FiltroViajes};
    use std::str::FromStr;

    fn d(valor: &str) -> rust_decimal::Decimal {
        rust_decimal::Decimal::from_str(valor).unwrap()
    }

    fn viaje(destino: &str) -> Viaje {
        let entrada = EntradaCalculo {
            distancia_km: d("120"),
            precio_combustible_l: d("1200"),
            rendimiento_km_l: d("12"),
            horas_conduccion: d("2.5"),
            tarifa_hora: d("8000"),
            porcentaje_ganancia: d("15"),
            recargo_nocturno_pct: d("20"),
            es_nocturno: false,
            costos_adicionales: vec![CostoAdicional::nuevo("Peaje", d("2000"))],
        };
        let desglose = entrada.calcular().unwrap();
        Viaje::desde_calculo(&entrada, &desglose, "2026-11-29", "Santiago", destino)
    }

    fn db_en(ruta: &std::path::Path) -> Db {
        Db::abrir(ruta).unwrap()
    }

    #[test]
    fn los_viajes_viajan_entre_dos_bases_por_la_carpeta() {
        let base = tempfile::tempdir().unwrap();
        let carpeta = base.path().join("sync");
        fs::create_dir_all(&carpeta).unwrap();
        let destino = Destino::Local(carpeta);

        let pc = db_en(&base.path().join("pc.sqlite3"));
        let telefono = db_en(&base.path().join("telefono.sqlite3"));

        let id = {
            let mut con = pc.con();
            viajes::guardar(&mut con, &viaje("Valparaíso")).unwrap()
        };

        let primero = sincronizar(&pc, &destino).unwrap();
        assert_eq!(primero.archivos, 0, "todavía no hay archivos remotos");
        assert!(primero.escribio);

        let segundo = sincronizar(&telefono, &destino).unwrap();
        assert_eq!(segundo.archivos, 1);
        assert_eq!(
            viajes::contar(&telefono.con(), &FiltroViajes::default()).unwrap(),
            1
        );

        // El teléfono agrega un viaje y el PC lo recibe en la vuelta siguiente.
        {
            let mut con = telefono.con();
            viajes::guardar(&mut con, &viaje("La Serena")).unwrap();
        }
        sincronizar(&telefono, &destino).unwrap();
        sincronizar(&pc, &destino).unwrap();

        assert_eq!(
            viajes::contar(&pc.con(), &FiltroViajes::default()).unwrap(),
            2
        );

        // Un borrado también se propaga.
        {
            let con = pc.con();
            viajes::eliminar(&con, id).unwrap();
        }
        sincronizar(&pc, &destino).unwrap();
        sincronizar(&telefono, &destino).unwrap();

        assert_eq!(
            viajes::contar(&telefono.con(), &FiltroViajes::default()).unwrap(),
            1
        );
    }

    #[test]
    fn no_reescribe_el_archivo_si_nada_cambio() {
        let base = tempfile::tempdir().unwrap();
        let carpeta = base.path().join("sync");
        fs::create_dir_all(&carpeta).unwrap();
        let destino = Destino::Local(carpeta);

        let db = db_en(&base.path().join("pc.sqlite3"));
        {
            let mut con = db.con();
            viajes::guardar(&mut con, &viaje("Rancagua")).unwrap();
        }

        assert!(sincronizar(&db, &destino).unwrap().escribio);
        let segundo = sincronizar(&db, &destino).unwrap();
        assert!(!segundo.escribio);
        assert_eq!(segundo.viajes, 0, "no se reaplican filas idénticas");
    }

    #[test]
    fn un_archivo_corrupto_no_rompe_el_ciclo() {
        let base = tempfile::tempdir().unwrap();
        let carpeta = base.path().join("sync");
        fs::create_dir_all(&carpeta).unwrap();
        fs::write(carpeta.join("rutas-roto.json"), "{ esto no es json").unwrap();

        let destino = Destino::Local(carpeta);
        let db = db_en(&base.path().join("pc.sqlite3"));

        let resumen = sincronizar(&db, &destino).unwrap();
        assert_eq!(resumen.archivos, 0);
    }
}
