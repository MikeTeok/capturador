//! Servicios de shell del sistema en Linux.
//!
//! Abrir archivos usa `xdg-open`; mostrar una captura en su carpeta pide a
//! `org.freedesktop.FileManager1` que la seleccione, con `xdg-open` en la
//! carpeta padre como respaldo. Los ajustes de teclado no tienen una página
//! única y devuelven un error explícito en vez de abrir otra cosa.
//!
//! Este módulo solo se compila en Linux (y sus tests solo corren allí).

use std::{
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

const FILE_MANAGER_SERVICE: &str = "org.freedesktop.FileManager1";
const FILE_MANAGER_PATH: &str = "/org/freedesktop/FileManager1";
const FILE_MANAGER_INTERFACE: &str = "org.freedesktop.FileManager1";

/// No hay una página única de ajustes de teclado en Linux.
///
/// Cada escritorio la esconde en su propio panel; se devuelve un error
/// explícito en vez de abrir otra cosa.
pub fn open_keyboard_settings_without_window() -> Result<(), String> {
    Err("Keyboard settings do not have a single page on Linux".to_string())
}

/// Abre `path` con la aplicación predeterminada mediante `xdg-open`.
///
/// Solo se comprueba que el lanzador arranca: xdg-open puede seguir vivo
/// mientras el visor está abierto, así que se recoge en un hilo para no
/// bloquear la UI ni dejar un proceso zombi. Un fallo del visor ya no es
/// síncrono y no se puede devolver.
pub fn open_in_default_app(path: &Path) -> Result<(), String> {
    launch("xdg-open", path)
}

/// Ruta a Cajonera: primero `~/.local/bin/cajonera`, luego el `PATH`.
fn cajonera_binary() -> Option<PathBuf> {
    if let Some(home) = std::env::var_os("HOME").filter(|home| !home.is_empty()) {
        let local = PathBuf::from(home).join(".local/bin/cajonera");
        if local.is_file() {
            return Some(local);
        }
    }
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            let candidate = dir.join("cajonera");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// Muestra `path` en su carpeta.
///
/// En este escritorio el gestor de archivos es Cajonera: si está instalada se
/// abre la carpeta padre con ella. Si no se encuentra, se intenta
/// `org.freedesktop.FileManager1` para seleccionar el archivo y, por último,
/// `xdg-open` sobre la carpeta padre.
pub fn show_in_folder(path: &Path) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("The path has no parent folder: {}", path.display()))?;
    if let Some(cajonera) = cajonera_binary() {
        if let Err(error) = launch_path(&cajonera, parent) {
            eprintln!("capturador: could not launch Cajonera ({error}); trying FileManager1");
        } else {
            return Ok(());
        }
    }
    let uri = file_uri(path)?;
    let selected = async_io::block_on(futures_lite::future::or(show_items(&uri), async {
        async_io::Timer::after(Duration::from_secs(2)).await;
        Err("timed out".to_string())
    }));
    match selected {
        Ok(()) => Ok(()),
        Err(detail) => {
            eprintln!(
                "capturador: show in folder without FileManager1 ({detail}); opening parent folder"
            );
            launch("xdg-open", parent)
        }
    }
}

async fn show_items(uri: &str) -> Result<(), String> {
    let connection = zbus::Connection::session()
        .await
        .map_err(|error| format!("no session bus: {error}"))?;
    let proxy = zbus::Proxy::new(
        &connection,
        FILE_MANAGER_SERVICE,
        FILE_MANAGER_PATH,
        FILE_MANAGER_INTERFACE,
    )
    .await
    .map_err(|error| error.to_string())?;
    let uris = vec![uri];
    let response: zbus::Result<()> = proxy.call("ShowItems", &(uris, "")).await;
    response.map_err(|error| error.to_string())
}

/// URI `file://` de una ruta absoluta, con los bytes no reservados escapados.
fn file_uri(path: &Path) -> Result<String, String> {
    if !path.is_absolute() {
        return Err("The path is not absolute".to_string());
    }
    let mut uri = String::from("file://");
    for byte in path.as_os_str().as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                uri.push(char::from(*byte));
            }
            _ => uri.push_str(&format!("%{byte:02X}")),
        }
    }
    Ok(uri)
}

/// Lanza `program path` y recoge el hijo en segundo plano.
fn launch(program: &str, path: &Path) -> Result<(), String> {
    let mut child = Command::new(program)
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| launch_error(program, &error))?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

fn launch_path(program: &Path, path: &Path) -> Result<(), String> {
    let name = program.display().to_string();
    let mut child = Command::new(program)
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| launch_error(&name, &error))?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// Mensaje de usuario para un fallo de lanzamiento.
fn launch_error(program: &str, error: &std::io::Error) -> String {
    if error.kind() == std::io::ErrorKind::NotFound {
        format!("Could not find {program}: install xdg-utils.")
    } else {
        format!("Could not run {program}: {error}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_launcher_is_reported_with_its_name() {
        let error = launch("capturador-no-existe", Path::new("/")).unwrap_err();
        assert!(error.contains("capturador-no-existe"), "{error}");
    }

    #[test]
    fn file_uris_escape_spaces_and_non_ascii_bytes() {
        assert_eq!(
            file_uri(Path::new("/home/ana/una foto.png")).unwrap(),
            "file:///home/ana/una%20foto.png"
        );
        assert_eq!(
            file_uri(Path::new("/tmp/café.png")).unwrap(),
            "file:///tmp/caf%C3%A9.png"
        );
        assert!(file_uri(Path::new("relativa.png")).is_err());
    }

    #[test]
    fn keyboard_settings_are_honestly_unsupported() {
        let error = open_keyboard_settings_without_window().unwrap_err();
        assert!(error.contains("Linux"), "{error}");
    }
}
