//! Transporte de sincronización: carpeta compartida o nube.
//!
//! El motor no sabe dónde viven los datos: solo llama a listar/leer/escribir.
//! Hay tres implementaciones: una ruta local (Syncthing/Nextcloud), una carpeta
//! SAF en Android y un almacén HTTP (Cloudflare Worker + KV).

use ruta_db::{sync, Db, Snapshot};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::Duration;
use tauri::{AppHandle, Manager};

#[cfg(target_os = "android")]
use crate::saf::Saf;
use crate::supabase::{self, Supabase};
#[cfg(target_os = "android")]
use tauri::Wry;

/// Clave de `sync_estado` con la carpeta elegida (ruta o URI de SAF).
pub const CLAVE_CARPETA: &str = "carpeta_sync";
/// Clave de `sync_estado` con la URL del Worker.
pub const CLAVE_NUBE_URL: &str = "nube_url";
/// Clave de `sync_estado` con el token del Worker.
pub const CLAVE_NUBE_TOKEN: &str = "nube_token";
/// Clave de `sync_estado` con la fecha del último sync correcto.
pub const CLAVE_ULTIMO_SYNC: &str = "ultimo_sync";
/// Clave de `sync_estado` con los snapshots vistos en el último descubrimiento.
pub const CLAVE_DISPOSITIVOS: &str = "dispositivos_conocidos";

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

/// Almacén HTTP: un Cloudflare Worker con KV.
///
/// El protocolo es el mismo que el de la carpeta: listar snapshots, leer uno y
/// publicar el propio. El servidor no entiende de viajes ni de conflictos; solo
/// guarda JSON por nombre.
pub struct Nube {
    base: String,
    token: String,
    agente: ureq::Agent,
}

impl Nube {
    pub fn nuevo(base: impl Into<String>, token: impl Into<String>) -> Self {
        let base = base.into().trim().trim_end_matches('/').to_string();
        let agente = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(8))
            .timeout(Duration::from_secs(20))
            .build();

        Self {
            base,
            token: token.into(),
            agente,
        }
    }

    fn autorizacion(&self) -> String {
        format!("Bearer {}", self.token)
    }

    fn url(&self, ruta: &str) -> String {
        format!("{}{ruta}", self.base)
    }

    fn listar(&self) -> Result<Vec<String>, String> {
        #[derive(Deserialize)]
        struct Respuesta {
            #[serde(default)]
            archivos: Vec<String>,
        }

        let texto = self
            .agente
            .get(&self.url("/snapshots"))
            .set("Authorization", &self.autorizacion())
            .call()
            .map_err(error_http)?
            .into_string()
            .map_err(|e| format!("respuesta inválida de la nube: {e}"))?;

        let respuesta: Respuesta = serde_json::from_str(&texto)
            .map_err(|e| format!("respuesta inválida de la nube: {e}"))?;
        Ok(respuesta.archivos)
    }

    fn leer(&self, nombre: &str) -> Result<String, String> {
        self.agente
            .get(&self.url(&format!("/snapshots/{nombre}")))
            .set("Authorization", &self.autorizacion())
            .call()
            .map_err(error_http)?
            .into_string()
            .map_err(|e| format!("respuesta inválida de la nube: {e}"))
    }

    fn escribir(&self, nombre: &str, contenido: &str) -> Result<(), String> {
        self.agente
            .put(&self.url(&format!("/snapshots/{nombre}")))
            .set("Authorization", &self.autorizacion())
            .set("Content-Type", "application/json")
            .send_string(contenido)
            .map_err(error_http)?;
        Ok(())
    }
}

fn error_http(error: ureq::Error) -> String {
    match error {
        ureq::Error::Status(codigo, respuesta) => {
            let cuerpo = respuesta.into_string().unwrap_or_default();
            format!("la nube respondió {codigo}: {cuerpo}")
        }
        ureq::Error::Transport(transporte) => {
            format!("no se pudo conectar con la nube: {transporte}")
        }
    }
}

/// Dónde viven los snapshots.
pub enum Destino {
    Local(PathBuf),
    Nube(Nube),
    Supabase(Supabase),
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
            Destino::Nube(nube) => nube.listar(),
            Destino::Supabase(supabase) => supabase.listar(),
            #[cfg(target_os = "android")]
            Destino::Saf(saf) => saf.listar(),
        }
    }

    fn leer(&self, nombre: &str) -> Result<String, String> {
        match self {
            Destino::Local(ruta) => fs::read_to_string(ruta.join(nombre))
                .map_err(|e| format!("no se pudo leer «{nombre}»: {e}")),
            Destino::Nube(nube) => nube.leer(nombre),
            Destino::Supabase(supabase) => supabase.leer(nombre),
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
            Destino::Nube(nube) => nube.escribir(nombre, contenido),
            Destino::Supabase(supabase) => supabase.escribir(nombre, contenido),
            #[cfg(target_os = "android")]
            Destino::Saf(saf) => saf.escribir(nombre, contenido),
        }
    }
}

/// Devuelve el almacén configurado. La nube gana sobre la carpeta y SAF.
pub fn destino_configurado(app: &AppHandle, db: &Db) -> Result<Option<Destino>, String> {
    #[cfg(not(target_os = "android"))]
    let _ = app;

    // Supabase gana sobre Cloudflare y sobre la carpeta.
    if let Some(sesion) = supabase::asegurar_sesion(db)? {
        return Ok(Some(Destino::Supabase(Supabase::nueva(sesion))));
    }

    let (nube_url, nube_token) = {
        let con = db.con();
        (
            sync::leer_estado(&con, CLAVE_NUBE_URL).map_err(|e| e.to_string())?,
            sync::leer_estado(&con, CLAVE_NUBE_TOKEN).map_err(|e| e.to_string())?,
        )
    };

    if let (Some(url), Some(token)) = (
        nube_url.filter(|valor| !valor.trim().is_empty()),
        nube_token.filter(|valor| !valor.trim().is_empty()),
    ) {
        return Ok(Some(Destino::Nube(Nube::nuevo(url, token))));
    }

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

/// `(configurada, etiqueta, modo)` para mostrar en la UI.
pub fn estado_destino(app: &AppHandle, db: &Db) -> (bool, String, String) {
    #[cfg(not(target_os = "android"))]
    let _ = app;

    if supabase::hay_sesion(db) {
        return (true, supabase::url_guardada(db), "supabase".to_string());
    }

    let (nube_url, nube_token) = {
        let con = db.con();
        (
            sync::leer_estado(&con, CLAVE_NUBE_URL).ok().flatten(),
            sync::leer_estado(&con, CLAVE_NUBE_TOKEN).ok().flatten(),
        )
    };

    if let (Some(url), Some(token)) = (
        nube_url.filter(|valor| !valor.trim().is_empty()),
        nube_token.filter(|valor| !valor.trim().is_empty()),
    ) {
        let _ = token;
        return (true, url, "nube".to_string());
    }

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
                    return (true, etiqueta, "saf".to_string());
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
            (existe, ruta, "carpeta".to_string())
        }
        None => (false, String::new(), "ninguno".to_string()),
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
///
/// Con `descubrir = false` se usan los nombres vistos la última vez. Así el
/// bucle de 15 s no hace `list` en cada vuelta (Cloudflare KV limita las listas
/// del plan gratuito). Los comandos manuales y el arranque pasan `true`.
pub fn sincronizar(
    db: &Db,
    destino: &Destino,
    descubrir: bool,
) -> Result<ResumenSincronizacion, String> {
    let fusionado_inicial = {
        let con = db.con();
        sync::exportar(&con).map_err(|e| e.to_string())?
    };

    let device_id = fusionado_inicial.device_id.clone();
    let propio = format!("rutas-{device_id}.json");
    let mut fusionado = fusionado_inicial;

    let conocidos = {
        let con = db.con();
        sync::leer_estado(&con, CLAVE_DISPOSITIVOS).map_err(|e| e.to_string())?
    };

    let nombres = if descubrir || conocidos.is_none() {
        let nombres = destino.listar()?;
        let texto = serde_json::to_string(&nombres).unwrap_or_else(|_| "[]".to_string());
        {
            let con = db.con();
            let _ = sync::guardar_estado(&con, CLAVE_DISPOSITIVOS, &texto);
        }
        nombres
    } else {
        serde_json::from_str(&conocidos.unwrap_or_default()).unwrap_or_default()
    };

    let mut archivos = 0;
    for nombre in nombres {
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

/// Sincroniza solo si hay destino configurado.
pub fn sincronizar_si_configurada(
    app: &AppHandle,
    db: &Db,
    descubrir: bool,
) -> Result<Option<ResumenSincronizacion>, String> {
    let Some(destino) = destino_configurado(app, db)? else {
        return Ok(None);
    };
    sincronizar(db, &destino, descubrir).map(Some)
}

/// Hilo de fondo: sincroniza cada [`INTERVALO`] mientras la app esté abierta.
/// Descubre dispositivos nuevos cada 20 vueltas (5 minutos).
pub fn iniciar_bucle(app: AppHandle) {
    std::thread::spawn(move || {
        let mut ciclo: u32 = 0;

        loop {
            std::thread::sleep(INTERVALO);

            let Some(db) = app.try_state::<Db>() else {
                continue;
            };

            let descubrir = ciclo.is_multiple_of(20);
            ciclo = ciclo.wrapping_add(1);

            if let Err(error) = sincronizar_si_configurada(&app, &db, descubrir) {
                eprintln!("[sync] {error}");
            }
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

        let primero = sincronizar(&pc, &destino, true).unwrap();
        assert_eq!(primero.archivos, 0, "todavía no hay archivos remotos");
        assert!(primero.escribio);

        let segundo = sincronizar(&telefono, &destino, true).unwrap();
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
        sincronizar(&telefono, &destino, true).unwrap();
        sincronizar(&pc, &destino, true).unwrap();

        assert_eq!(
            viajes::contar(&pc.con(), &FiltroViajes::default()).unwrap(),
            2
        );

        // Un borrado también se propaga.
        {
            let con = pc.con();
            viajes::eliminar(&con, id).unwrap();
        }
        sincronizar(&pc, &destino, true).unwrap();
        sincronizar(&telefono, &destino, true).unwrap();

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

        assert!(sincronizar(&db, &destino, true).unwrap().escribio);
        let segundo = sincronizar(&db, &destino, true).unwrap();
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

        let resumen = sincronizar(&db, &destino, true).unwrap();
        assert_eq!(resumen.archivos, 0);
    }

    /// Servidor HTTP mínimo para probar el cliente de la nube sin red.
    fn leer_peticion(socket: &mut std::net::TcpStream) -> String {
        use std::io::Read;

        fn encontrar(pajar: &[u8], aguja: &[u8]) -> Option<usize> {
            pajar
                .windows(aguja.len())
                .position(|ventana| ventana == aguja)
        }

        let mut datos = Vec::new();
        let mut buffer = [0u8; 16 * 1024];

        loop {
            let leidos = socket.read(&mut buffer).unwrap();
            if leidos == 0 {
                break;
            }
            datos.extend_from_slice(&buffer[..leidos]);

            let Some(fin_cabeceras) = encontrar(&datos, b"\r\n\r\n") else {
                continue;
            };

            let cabeceras = String::from_utf8_lossy(&datos[..fin_cabeceras]).to_ascii_lowercase();
            let largo = cabeceras
                .lines()
                .find_map(|linea| linea.strip_prefix("content-length:"))
                .and_then(|valor| valor.trim().parse::<usize>().ok())
                .unwrap_or(0);

            if datos.len() >= fin_cabeceras + 4 + largo {
                break;
            }
        }

        String::from_utf8_lossy(&datos).to_string()
    }

    fn servidor_http(
        estado: &'static str,
        cuerpo: &'static str,
        linea_esperada: &'static str,
    ) -> (String, std::thread::JoinHandle<String>) {
        use std::io::Write;

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let puerto = listener.local_addr().unwrap().port();

        let hilo = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let peticion = leer_peticion(&mut socket);

            assert!(
                peticion.starts_with(linea_esperada),
                "petición inesperada: {peticion}"
            );

            let respuesta = format!(
                "HTTP/1.1 {estado}\r\nContent-Type: application/json\r\n\
                 Content-Length: {}\r\nConnection: close\r\n\r\n{cuerpo}",
                cuerpo.len()
            );
            socket.write_all(respuesta.as_bytes()).unwrap();
            peticion
        });

        (format!("http://127.0.0.1:{puerto}"), hilo)
    }

    #[test]
    fn la_nube_lista_snapshots_con_autorizacion() {
        let (url, hilo) = servidor_http(
            "200 OK",
            r#"{"archivos":["rutas-a.json","rutas-b.json"]}"#,
            "GET /snapshots HTTP/1.1",
        );

        let nube = Nube::nuevo(url, "secreto");
        assert_eq!(nube.listar().unwrap(), vec!["rutas-a.json", "rutas-b.json"]);

        let peticion = hilo.join().unwrap().to_ascii_lowercase();
        assert!(peticion.contains("authorization: bearer secreto"));
    }

    #[test]
    fn la_nube_publica_el_snapshot_propio() {
        let (url, hilo) = servidor_http(
            "200 OK",
            r#"{"ok":true}"#,
            "PUT /snapshots/rutas-abc.json HTTP/1.1",
        );

        let nube = Nube::nuevo(url, "secreto");
        nube.escribir("rutas-abc.json", r#"{"version":1}"#).unwrap();

        let peticion = hilo.join().unwrap();
        assert!(peticion.contains(r#"{"version":1}"#));
    }

    #[test]
    fn la_nube_lee_un_snapshot() {
        let (url, hilo) = servidor_http(
            "200 OK",
            r#"{"version":1,"viajes":[]}"#,
            "GET /snapshots/rutas-abc.json HTTP/1.1",
        );

        let nube = Nube::nuevo(url, "secreto");
        assert_eq!(
            nube.leer("rutas-abc.json").unwrap(),
            r#"{"version":1,"viajes":[]}"#
        );
        hilo.join().unwrap();
    }

    #[test]
    fn la_nube_reporta_errores_http() {
        let (url, hilo) = servidor_http(
            "401 Unauthorized",
            r#"{"error":"no autorizado"}"#,
            "GET /snapshots HTTP/1.1",
        );

        let nube = Nube::nuevo(url, "malo");
        let error = nube.listar().unwrap_err();
        assert!(error.contains("401"), "error inesperado: {error}");

        hilo.join().unwrap();
    }
}
