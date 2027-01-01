//! Ciclo de vida del proceso Linux: instancia única y reporte de errores.
//!
//! Pendiente de compilar en un Linux real.

/// Identificador de la aplicación.
///
/// Rune lo usa para el socket de instancia única en XDG_RUNTIME_DIR (con
/// respaldo en un directorio temporal propio) y, si la app sirve D-Bus, para
/// su nombre en la sesión.
pub const APP_ID: &str = "com.capturador.Capturador";

/// Instancia única del proceso.
///
/// El estado real vive dentro de Rune (single_instance); este tipo existe
/// para que el arranque compile igual que en Windows. No hay handle que
/// cerrar: el proceso libera el socket al salir.
#[derive(Debug)]
pub struct Instance {
    forwarded: bool,
}

impl Instance {
    /// `true` cuando Rune ya entregó esta ejecución (`--capture`, abrir panel)
    /// a la instancia primaria; este proceso debe terminar en silencio.
    pub fn is_forwarded(&self) -> bool {
        self.forwarded
    }
}

/// Toma la instancia única del proceso.
///
/// Rune usa un socket en XDG_RUNTIME_DIR y, si no existe, un directorio
/// temporal propio del usuario (nunca /tmp directamente). Si ya hay otra
/// instancia viva, Rune reenvía los argumentos a la primaria
/// (`App::on_open_args`) y devuelve `false`: la nueva ejecución termina sin
/// error.
pub fn initialize() -> Result<Instance, String> {
    let primary = rune::single_instance(APP_ID);
    Ok(Instance {
        forwarded: !primary,
    })
}

/// Muestra un error de arranque al usuario.
///
/// Rune usa zenity o kdialog en Linux; si no hay ninguno (o la app corre
/// headless), show devuelve None y el mensaje queda en stderr.
pub fn report(message: &str) {
    if rune::MessageDialog::info(message)
        .title("Capturador")
        .show()
        .is_none()
    {
        eprintln!("{message}");
    }
}
