//! Cliente mínimo de Supabase para sincronizar snapshots.
//!
//! Usa Auth (email/contraseña) y PostgREST. La tabla `snapshots` guarda un
//! `payload` de texto por usuario y dispositivo; el merge sigue siendo local.
//!
//! La `anon key` es pública; la protección real son las políticas RLS de
//! Supabase. Nunca se usa la `service_role` en la app.

use ruta_db::{sync, Connection, Db, ErrorDb};
use serde::Deserialize;
use serde_json::{json, Value};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const CLAVE_URL: &str = "supabase_url";
pub const CLAVE_ANON: &str = "supabase_anon";
pub const CLAVE_ACCESS: &str = "supabase_access_token";
pub const CLAVE_REFRESH: &str = "supabase_refresh_token";
pub const CLAVE_EXPIRA: &str = "supabase_expira_en";
pub const CLAVE_USER: &str = "supabase_user_id";
pub const CLAVE_EMAIL: &str = "supabase_email";

/// Sesión guardada en la base local.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sesion {
    pub url: String,
    pub anon: String,
    pub access: String,
    pub refresh: String,
    pub expira_en: i64,
    pub user_id: String,
    pub email: String,
}

impl Sesion {
    fn por_expirar(&self) -> bool {
        self.expira_en <= ahora() + 60
    }
}

fn ahora() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duracion| duracion.as_secs() as i64)
        .unwrap_or(0)
}

fn normalizar(url: &str) -> String {
    url.trim().trim_end_matches('/').to_string()
}

fn agente() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(8))
        .timeout(Duration::from_secs(20))
        .build()
}

fn error_http(error: ureq::Error) -> String {
    match error {
        ureq::Error::Status(codigo, respuesta) => {
            let cuerpo = respuesta.into_string().unwrap_or_default();
            let mensaje = serde_json::from_str::<Value>(&cuerpo)
                .ok()
                .and_then(|valor| {
                    valor
                        .get("msg")
                        .or_else(|| valor.get("message"))
                        .or_else(|| valor.get("error_description"))
                        .or_else(|| valor.get("error"))
                        .and_then(|v| v.as_str().map(str::to_string))
                })
                .unwrap_or(cuerpo);
            format!("Supabase respondió {codigo}: {mensaje}")
        }
        ureq::Error::Transport(transporte) => {
            format!("no se pudo conectar con Supabase: {transporte}")
        }
    }
}

fn post_json(
    url: &str,
    apikey: &str,
    bearer: Option<&str>,
    cuerpo: &Value,
    contexto: &str,
) -> Result<Value, String> {
    let mut peticion = agente()
        .post(url)
        .set("Content-Type", "application/json")
        .set("apikey", apikey);

    if let Some(token) = bearer.filter(|token| !token.is_empty()) {
        peticion = peticion.set("Authorization", &format!("Bearer {token}"));
    }

    let respuesta = peticion
        .send_string(&cuerpo.to_string())
        .map_err(|error| format!("{contexto}: {}", error_http(error)))?;
    let texto = respuesta
        .into_string()
        .map_err(|error| format!("{contexto}: respuesta inválida: {error}"))?;

    if texto.trim().is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(&texto).map_err(|error| format!("{contexto}: respuesta inválida: {error}"))
}

#[derive(Debug, Default, Deserialize)]
struct Usuario {
    #[serde(default)]
    id: String,
    #[serde(default)]
    email: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RespuestaSesion {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    expires_in: Option<i64>,
    #[serde(default)]
    expires_at: Option<i64>,
    #[serde(default)]
    user: Option<Usuario>,
}

fn sesion_desde(
    valor: Value,
    url: String,
    anon: String,
    email_previo: String,
    user_previo: String,
) -> Result<Sesion, String> {
    let respuesta: RespuestaSesion = serde_json::from_value(valor)
        .map_err(|error| format!("respuesta de sesión inválida: {error}"))?;

    let usuario = respuesta.user.unwrap_or_default();
    let user_id = if usuario.id.is_empty() {
        user_previo
    } else {
        usuario.id
    };
    if user_id.is_empty() {
        return Err("Supabase no devolvió el id de usuario.".into());
    }

    let email = usuario
        .email
        .filter(|valor| !valor.is_empty())
        .unwrap_or(email_previo);

    Ok(Sesion {
        url,
        anon,
        access: respuesta.access_token,
        refresh: respuesta.refresh_token.unwrap_or_default(),
        expira_en: respuesta
            .expires_at
            .unwrap_or_else(|| ahora() + respuesta.expires_in.unwrap_or(3600)),
        user_id,
        email,
    })
}

/// Inicia sesión con email y contraseña.
pub fn iniciar_sesion(
    url: &str,
    anon: &str,
    email: &str,
    password: &str,
) -> Result<Sesion, String> {
    let base = normalizar(url);
    let valor = post_json(
        &format!("{base}/auth/v1/token?grant_type=password"),
        anon,
        None,
        &json!({ "email": email.trim(), "password": password }),
        "no se pudo iniciar sesión",
    )?;
    sesion_desde(
        valor,
        base,
        anon.to_string(),
        email.trim().to_string(),
        String::new(),
    )
}

/// Crea una cuenta. Devuelve `None` si Supabase exige confirmar el email.
pub fn registrar(
    url: &str,
    anon: &str,
    email: &str,
    password: &str,
) -> Result<Option<Sesion>, String> {
    let base = normalizar(url);
    let valor = post_json(
        &format!("{base}/auth/v1/signup"),
        anon,
        None,
        &json!({ "email": email.trim(), "password": password }),
        "no se pudo crear la cuenta",
    )?;

    if valor.get("access_token").is_none() {
        return Ok(None);
    }

    sesion_desde(
        valor,
        base,
        anon.to_string(),
        email.trim().to_string(),
        String::new(),
    )
    .map(Some)
}

fn refrescar(sesion: &Sesion) -> Result<Sesion, String> {
    let valor = post_json(
        &format!("{}/auth/v1/token?grant_type=refresh_token", sesion.url),
        &sesion.anon,
        None,
        &json!({ "refresh_token": sesion.refresh }),
        "la sesión de Supabase expiró",
    )?;

    sesion_desde(
        valor,
        sesion.url.clone(),
        sesion.anon.clone(),
        sesion.email.clone(),
        sesion.user_id.clone(),
    )
}

fn cerrar_remoto(sesion: &Sesion) {
    let _ = agente()
        .post(&format!("{}/auth/v1/logout", sesion.url))
        .set("apikey", &sesion.anon)
        .set("Authorization", &format!("Bearer {}", sesion.access))
        .call();
}

fn leer_sesion(con: &Connection) -> Result<Option<Sesion>, ErrorDb> {
    let Some(url) = sync::leer_estado(con, CLAVE_URL)? else {
        return Ok(None);
    };
    let Some(anon) = sync::leer_estado(con, CLAVE_ANON)? else {
        return Ok(None);
    };
    let Some(access) = sync::leer_estado(con, CLAVE_ACCESS)? else {
        return Ok(None);
    };
    let Some(refresh) = sync::leer_estado(con, CLAVE_REFRESH)? else {
        return Ok(None);
    };
    let Some(user_id) = sync::leer_estado(con, CLAVE_USER)? else {
        return Ok(None);
    };
    if url.is_empty() || anon.is_empty() || access.is_empty() || refresh.is_empty() {
        return Ok(None);
    }

    Ok(Some(Sesion {
        url,
        anon,
        access,
        refresh,
        expira_en: sync::leer_estado(con, CLAVE_EXPIRA)?
            .and_then(|valor| valor.parse().ok())
            .unwrap_or(0),
        user_id,
        email: sync::leer_estado(con, CLAVE_EMAIL)?.unwrap_or_default(),
    }))
}

fn guardar_sesion(con: &Connection, sesion: &Sesion) -> Result<(), ErrorDb> {
    sync::guardar_estado(con, CLAVE_URL, &sesion.url)?;
    sync::guardar_estado(con, CLAVE_ANON, &sesion.anon)?;
    sync::guardar_estado(con, CLAVE_ACCESS, &sesion.access)?;
    sync::guardar_estado(con, CLAVE_REFRESH, &sesion.refresh)?;
    sync::guardar_estado(con, CLAVE_EXPIRA, &sesion.expira_en.to_string())?;
    sync::guardar_estado(con, CLAVE_USER, &sesion.user_id)?;
    sync::guardar_estado(con, CLAVE_EMAIL, &sesion.email)?;
    Ok(())
}

fn borrar_sesion(con: &Connection) -> Result<(), ErrorDb> {
    sync::borrar_estado(con, CLAVE_ACCESS)?;
    sync::borrar_estado(con, CLAVE_REFRESH)?;
    sync::borrar_estado(con, CLAVE_EXPIRA)?;
    sync::borrar_estado(con, CLAVE_USER)?;
    sync::borrar_estado(con, CLAVE_EMAIL)?;
    Ok(())
}

/// Guarda una sesión recién creada.
pub fn conectar(db: &Db, sesion: &Sesion) -> Result<(), String> {
    let con = db.con();
    guardar_sesion(&con, sesion).map_err(|error| error.to_string())
}

/// Cierra la sesión local (y avisa a Supabase, sin bloquear si falla).
pub fn desconectar(db: &Db) -> Result<(), String> {
    let sesion = {
        let con = db.con();
        leer_sesion(&con).map_err(|error| error.to_string())?
    };
    if let Some(sesion) = sesion {
        cerrar_remoto(&sesion);
    }
    let con = db.con();
    borrar_sesion(&con).map_err(|error| error.to_string())
}

/// `true` si hay una sesión guardada (aunque el token esté vencido).
pub fn hay_sesion(db: &Db) -> bool {
    let con = db.con();
    leer_sesion(&con).ok().flatten().is_some()
}

/// URL guardada, para prefill de la UI aunque no haya sesión.
pub fn url_guardada(db: &Db) -> String {
    let con = db.con();
    sync::leer_estado(&con, CLAVE_URL)
        .ok()
        .flatten()
        .unwrap_or_default()
}

/// Email guardado, para mostrar en la UI.
pub fn email_guardado(db: &Db) -> String {
    let con = db.con();
    sync::leer_estado(&con, CLAVE_EMAIL)
        .ok()
        .flatten()
        .unwrap_or_default()
}

/// Anon key guardada (es pública), para prefill de la UI.
pub fn anon_guardada(db: &Db) -> String {
    let con = db.con();
    sync::leer_estado(&con, CLAVE_ANON)
        .ok()
        .flatten()
        .unwrap_or_default()
}

/// Devuelve una sesión válida, renovándola si está por vencer.
///
/// La red se usa fuera del lock de SQLite para no bloquear la UI.
pub fn asegurar_sesion(db: &Db) -> Result<Option<Sesion>, String> {
    let sesion = {
        let con = db.con();
        leer_sesion(&con).map_err(|error| error.to_string())?
    };

    let Some(sesion) = sesion else {
        return Ok(None);
    };
    if !sesion.por_expirar() {
        return Ok(Some(sesion));
    }

    let nueva = refrescar(&sesion)?;
    {
        let con = db.con();
        guardar_sesion(&con, &nueva).map_err(|error| error.to_string())?;
    }
    Ok(Some(nueva))
}

/// Cliente PostgREST listo para operar.
pub struct Supabase {
    base: String,
    anon: String,
    access: String,
    user_id: String,
    agente: ureq::Agent,
}

impl Supabase {
    pub fn nueva(sesion: Sesion) -> Self {
        Self {
            base: normalizar(&sesion.url),
            anon: sesion.anon,
            access: sesion.access,
            user_id: sesion.user_id,
            agente: agente(),
        }
    }

    fn con_auth(&self, peticion: ureq::Request) -> ureq::Request {
        peticion
            .set("apikey", &self.anon)
            .set("Authorization", &format!("Bearer {}", self.access))
    }

    pub fn listar(&self) -> Result<Vec<String>, String> {
        #[derive(Deserialize)]
        struct Fila {
            device_id: String,
        }

        let url = format!("{}/rest/v1/snapshots?select=device_id", self.base);
        let texto = self
            .con_auth(self.agente.get(&url))
            .call()
            .map_err(error_http)?
            .into_string()
            .map_err(|error| format!("respuesta inválida de Supabase: {error}"))?;

        let filas: Vec<Fila> = serde_json::from_str(&texto)
            .map_err(|error| format!("respuesta inválida de Supabase: {error}"))?;

        Ok(filas
            .into_iter()
            .map(|fila| format!("rutas-{}.json", fila.device_id))
            .collect())
    }

    pub fn leer(&self, nombre: &str) -> Result<String, String> {
        #[derive(Deserialize)]
        struct Fila {
            payload: String,
        }

        let device = dispositivo_de(nombre)?;
        let url = format!(
            "{}/rest/v1/snapshots?select=payload&device_id=eq.{device}",
            self.base
        );
        let texto = self
            .con_auth(self.agente.get(&url))
            .call()
            .map_err(error_http)?
            .into_string()
            .map_err(|error| format!("respuesta inválida de Supabase: {error}"))?;

        let filas: Vec<Fila> = serde_json::from_str(&texto)
            .map_err(|error| format!("respuesta inválida de Supabase: {error}"))?;

        filas
            .into_iter()
            .next()
            .map(|fila| fila.payload)
            .ok_or_else(|| format!("no existe el snapshot «{nombre}»"))
    }

    pub fn escribir(&self, nombre: &str, contenido: &str) -> Result<(), String> {
        let device = dispositivo_de(nombre)?;
        let url = format!(
            "{}/rest/v1/snapshots?on_conflict=user_id,device_id",
            self.base
        );
        let cuerpo = json!([{
            "user_id": self.user_id,
            "device_id": device,
            "payload": contenido,
        }]);

        self.con_auth(self.agente.post(&url))
            .set("Content-Type", "application/json")
            .set("Prefer", "resolution=merge-duplicates,return=minimal")
            .send_string(&cuerpo.to_string())
            .map_err(error_http)?;

        Ok(())
    }
}

fn dispositivo_de(nombre: &str) -> Result<&str, String> {
    nombre
        .strip_prefix("rutas-")
        .and_then(|resto| resto.strip_suffix(".json"))
        .filter(|device| !device.is_empty())
        .ok_or_else(|| format!("nombre de snapshot inválido: {nombre}"))
}

#[cfg(test)]
mod tests {
    use super::*;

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

    fn cliente(url: String) -> Supabase {
        Supabase {
            base: normalizar(&url),
            anon: "anon".into(),
            access: "access".into(),
            user_id: "usuario-1".into(),
            agente: agente(),
        }
    }

    #[test]
    fn extrae_el_dispositivo_del_nombre() {
        assert_eq!(
            dispositivo_de("rutas-0b6f6f0e-1234-5678-9abc-def012345678.json").unwrap(),
            "0b6f6f0e-1234-5678-9abc-def012345678"
        );
        assert!(dispositivo_de("otro.json").is_err());
        assert!(dispositivo_de("rutas-.json").is_err());
    }

    #[test]
    fn normaliza_la_url() {
        assert_eq!(
            normalizar(" https://x.supabase.co/ "),
            "https://x.supabase.co"
        );
    }

    #[test]
    fn una_sesion_sin_token_esta_por_expirar() {
        let sesion = Sesion {
            url: "https://x".into(),
            anon: "anon".into(),
            access: "access".into(),
            refresh: "refresh".into(),
            expira_en: ahora() - 1,
            user_id: "user".into(),
            email: "a@b.c".into(),
        };
        assert!(sesion.por_expirar());
    }

    #[test]
    fn inicia_sesion_con_email_y_password() {
        let (url, hilo) = servidor_http(
            "200 OK",
            r#"{"access_token":"a","refresh_token":"r","expires_in":3600,
                "user":{"id":"u1","email":"e@x.cl"}}"#,
            "POST /auth/v1/token?grant_type=password HTTP/1.1",
        );

        let sesion = iniciar_sesion(&url, "anon", "e@x.cl", "secreta").unwrap();
        assert_eq!(sesion.access, "a");
        assert_eq!(sesion.refresh, "r");
        assert_eq!(sesion.user_id, "u1");
        assert_eq!(sesion.email, "e@x.cl");

        let peticion = hilo.join().unwrap().to_ascii_lowercase();
        assert!(peticion.contains("apikey: anon"));
        assert!(peticion.contains("\"email\":\"e@x.cl\""));
        assert!(peticion.contains("\"password\":\"secreta\""));
    }

    #[test]
    fn lista_los_snapshots_del_usuario() {
        let (url, hilo) = servidor_http(
            "200 OK",
            r#"[{"device_id":"d1"},{"device_id":"d2"}]"#,
            "GET /rest/v1/snapshots?select=device_id HTTP/1.1",
        );

        let nombres = cliente(url).listar().unwrap();
        assert_eq!(nombres, vec!["rutas-d1.json", "rutas-d2.json"]);

        let peticion = hilo.join().unwrap().to_ascii_lowercase();
        assert!(peticion.contains("authorization: bearer access"));
    }

    #[test]
    fn publica_un_snapshot_con_upsert() {
        let (url, hilo) = servidor_http(
            "201 Created",
            r#"[]"#,
            "POST /rest/v1/snapshots?on_conflict=user_id,device_id HTTP/1.1",
        );

        cliente(url)
            .escribir("rutas-d1.json", r#"{"version":1}"#)
            .unwrap();

        let peticion = hilo.join().unwrap();
        assert!(peticion.contains("\"user_id\":\"usuario-1\""));
        assert!(peticion.contains("\"device_id\":\"d1\""));
        assert!(peticion.contains(r#""payload":"{\"version\":1}""#));
        assert!(peticion
            .to_ascii_lowercase()
            .contains("prefer: resolution=merge-duplicates"));
    }

    #[test]
    fn lee_un_snapshot_por_dispositivo() {
        let (url, hilo) = servidor_http(
            "200 OK",
            r#"[{"payload":"{\"version\":1,\"viajes\":[]}"}]"#,
            "GET /rest/v1/snapshots?select=payload&device_id=eq.d1 HTTP/1.1",
        );

        let contenido = cliente(url).leer("rutas-d1.json").unwrap();
        assert_eq!(contenido, r#"{"version":1,"viajes":[]}"#);
        hilo.join().unwrap();
    }
}
