//! Comprobación del entorno gráfico en Linux.
//!
//! Cuando no hay servidor gráfico, Tauri/GTK aborta con un panic poco claro
//! (`Failed to initialize GTK`). Esta comprobación corre antes de arrancar y,
//! si detecta que ni Wayland ni X11 responden, explica el problema. Es el caso
//! típico de WSL cuando WSLg se cae.

use std::path::{Path, PathBuf};

/// Devuelve una explicación del problema o `None` si parece haber un servidor
/// gráfico.
///
/// Es conservador a propósito: si la configuración no se puede interpretar
/// (por ejemplo, un X remoto por TCP), deja que Tauri lo intente en vez de
/// bloquear un entorno que podría ser válido.
#[cfg(target_os = "linux")]
pub fn problema() -> Option<String> {
    let wayland = std::env::var("WAYLAND_DISPLAY").ok();
    let x11 = std::env::var("DISPLAY").ok();
    let xdg = std::env::var("XDG_RUNTIME_DIR").ok();

    if wayland.is_none() && x11.is_none() {
        return Some(
            "No están definidas las variables DISPLAY ni WAYLAND_DISPLAY, así que no hay \
             servidor gráfico al que conectarse.\n\
             Si estás en WSL, ejecuta `wsl --shutdown` en PowerShell, vuelve a abrir \
             Ubuntu y reintenta."
                .to_string(),
        );
    }

    if let Some(nombre) = wayland.as_deref() {
        if let Some(ruta) = ruta_wayland(nombre, xdg.as_deref()) {
            if responde(&ruta) {
                return None;
            }
        }
    }

    if let Some(display) = x11.as_deref() {
        match ruta_x11(display) {
            Some(ruta) if !responde(&ruta) => {}
            // Socket local que responde, o display remoto: no opinamos.
            _ => return None,
        }
    }

    Some(
        "Las variables de pantalla apuntan a sockets que no responden \
         (conexión rechazada).\n\
         En WSL esto significa que WSLg se cayó: ejecuta `wsl --shutdown` en \
         PowerShell, vuelve a abrir Ubuntu y reintenta. Si se repite, actualiza WSL \
         con `wsl --update`."
            .to_string(),
    )
}

fn responde(ruta: &Path) -> bool {
    std::os::unix::net::UnixStream::connect(ruta).is_ok()
}

/// Ruta del socket de Wayland. `None` si no se puede determinar.
fn ruta_wayland(nombre: &str, xdg_runtime_dir: Option<&str>) -> Option<PathBuf> {
    if nombre.starts_with('/') {
        return Some(PathBuf::from(nombre));
    }
    let dir = xdg_runtime_dir?;
    Some(Path::new(dir).join(nombre))
}

/// Ruta del socket local de X11 (`:0` → `/tmp/.X11-unix/X0`).
///
/// Devuelve `None` para displays remotos (`host:0`, `tcp/…`), donde esta
/// comprobación no aplica.
fn ruta_x11(display: &str) -> Option<PathBuf> {
    let numero = display
        .strip_prefix(':')
        .or_else(|| display.strip_prefix("unix:"))?;
    let numero = numero.split('.').next()?;
    if numero.is_empty() || !numero.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(PathBuf::from(format!("/tmp/.X11-unix/X{numero}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interpreta_displays_locales() {
        assert_eq!(ruta_x11(":0"), Some(PathBuf::from("/tmp/.X11-unix/X0")));
        assert_eq!(ruta_x11(":1.0"), Some(PathBuf::from("/tmp/.X11-unix/X1")));
        assert_eq!(ruta_x11("unix:2"), Some(PathBuf::from("/tmp/.X11-unix/X2")));
    }

    #[test]
    fn ignora_displays_remotos_o_invalidos() {
        assert_eq!(ruta_x11("localhost:10.0"), None);
        assert_eq!(ruta_x11("192.168.1.5:0"), None);
        assert_eq!(ruta_x11("tcp/localhost:0"), None);
        assert_eq!(ruta_x11(":abc"), None);
        assert_eq!(ruta_x11(":"), None);
    }

    #[test]
    fn resuelve_el_socket_de_wayland() {
        assert_eq!(
            ruta_wayland("wayland-0", Some("/run/user/1000")),
            Some(PathBuf::from("/run/user/1000/wayland-0"))
        );
        assert_eq!(
            ruta_wayland("/mnt/wslg/runtime-dir/wayland-0", None),
            Some(PathBuf::from("/mnt/wslg/runtime-dir/wayland-0"))
        );
        // Sin XDG_RUNTIME_DIR no se puede resolver un nombre relativo.
        assert_eq!(ruta_wayland("wayland-0", None), None);
    }
}
