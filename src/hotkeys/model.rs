//! Modelo del atajo: modificadores, atajo analizado, errores y constantes base.

use std::fmt;

/// Atajo por defecto en forma canónica lista para `rune::Shortcut::from_str`.
pub const DEFAULT_SHORTCUT: &str = "ctrl+shift+s";
/// Atajo por defecto tal y como se guarda en preferencias (etiquetas Windows).
pub const DEFAULT_STORED_SHORTCUT: &str = "Ctrl+Mayús+S";
/// Atajo por defecto para mostrar al usuario.
pub const DEFAULT_DISPLAY: &str = "Ctrl+Mayús+S";
/// `Ctrl+S` pertenece a la ventana (guardado local); nunca se registra global.
pub const LOCAL_SAVE_SHORTCUT: &str = "ctrl+s";

/// Modificador reconocido, en el orden en que se muestra/canonicaliza.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modifier {
    Control,
    Alt,
    Shift,
    Super,
}

impl Modifier {
    /// Token canónico que se pasa a `rune::Shortcut`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Control => "ctrl",
            Self::Alt => "alt",
            Self::Shift => "shift",
            Self::Super => "super",
        }
    }

    /// Nombre para mostrar al usuario, como lo hace Windows en español.
    pub fn display(self) -> &'static str {
        match self {
            Self::Control => "Ctrl",
            Self::Alt => "Alt",
            Self::Shift => "Mayús",
            Self::Super => "Windows",
        }
    }
}

impl fmt::Display for Modifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.display())
    }
}

/// Atajo validado y normalizado.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedShortcut {
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
    pub super_key: bool,
    /// Tecla final en forma canónica (`s`, `f11`, `printscreen`, ...).
    pub key: String,
}

impl ParsedShortcut {
    /// Modificadores presentes, en orden canónico.
    pub fn modifiers(&self) -> Vec<Modifier> {
        let mut modifiers = Vec::with_capacity(4);
        if self.control {
            modifiers.push(Modifier::Control);
        }
        if self.alt {
            modifiers.push(Modifier::Alt);
        }
        if self.shift {
            modifiers.push(Modifier::Shift);
        }
        if self.super_key {
            modifiers.push(Modifier::Super);
        }
        modifiers
    }

    /// La regla del producto: el atajo global debe llevar `Ctrl` o `Alt`.
    pub fn has_required_modifier(&self) -> bool {
        self.control || self.alt
    }

    /// Teclas que pueden usarse solas como atajo global: las funciones
    /// `F1`–`F24` y `Print Screen`. El resto de teclas necesita `Ctrl` o `Alt`.
    pub fn allows_standalone_global(&self) -> bool {
        if self.control || self.alt || self.shift || self.super_key {
            return false;
        }
        if self.key == "printscreen" {
            return true;
        }
        self.key
            .strip_prefix('f')
            .and_then(|rest| rest.parse::<u8>().ok())
            .is_some_and(|number| (1..=24).contains(&number))
    }

    /// Cadena canónica para `rune::Shortcut::from_str`.
    pub fn canonical(&self) -> String {
        let mut parts = Vec::with_capacity(5);
        for modifier in self.modifiers() {
            parts.push(modifier.as_str());
        }
        parts.push(self.key.as_str());
        parts.join("+")
    }

    /// Cadena para mostrar al usuario (`Ctrl+Mayús+S`).
    pub fn display(&self) -> String {
        let mut parts = Vec::with_capacity(5);
        for modifier in self.modifiers() {
            parts.push(modifier.display());
        }
        let key = display_key(&self.key);
        parts.push(key.as_str());
        parts.join("+")
    }
}

impl fmt::Display for ParsedShortcut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.canonical())
    }
}

/// Error de especificación de atajo. Todos son deterministas y no dependen del
/// sistema: un atajo válido aquí puede seguir chocando con otra aplicación al
/// registrarlo, y eso lo reporta `ui.rs` con `ShortcutError::Conflict`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShortcutSpecError {
    /// Cadena vacía o solo espacios.
    Empty,
    /// Separador `+` sin contenido (`ctrl++s`, `ctrl+`).
    EmptyPart,
    /// El mismo modificador aparece dos veces (tras traducir sinónimos).
    DuplicateModifier(Modifier),
    /// No hay ni `Ctrl` ni `Alt`.
    MissingModifier,
    /// Solo modificadores, sin tecla final.
    MissingKey,
    /// Más de una tecla final.
    MultipleKeys { first: String, second: String },
    /// La tecla no está en el conjunto reconocido.
    UnknownKey(String),
    /// `Ctrl+S` es local de la ventana y no se registra globalmente.
    ReservedForLocalEditing,
}

impl ShortcutSpecError {
    /// Texto visible en el idioma pedido.
    pub fn localized(&self, english: bool) -> String {
        if english {
            return match self {
                Self::Empty => "The shortcut is empty.".into(),
                Self::EmptyPart => {
                    "The shortcut has a “+” separator with no key or modifier.".into()
                }
                Self::DuplicateModifier(modifier) => {
                    format!(
                        "The modifier “{}” is repeated.",
                        modifier_name(*modifier, true)
                    )
                }
                Self::MissingModifier => {
                    "Use Ctrl or Alt, or a function key (F1–F24) or Print Screen.".into()
                }
                Self::MissingKey => "The shortcut is missing its final key.".into(),
                Self::MultipleKeys { first, second } => {
                    format!("Only one final key is allowed; found “{first}” and “{second}”.")
                }
                Self::UnknownKey(key) => format!("“{key}” is not a recognized key."),
                Self::ReservedForLocalEditing => {
                    "“Ctrl+S” is the window's local shortcut; it is not registered globally.".into()
                }
            };
        }
        match self {
            Self::Empty => "El atajo está vacío.".into(),
            Self::EmptyPart => "El atajo tiene un separador «+» sin tecla o modificador.".into(),
            Self::DuplicateModifier(modifier) => {
                format!(
                    "El modificador «{}» está repetido.",
                    modifier_name(*modifier, false)
                )
            }
            Self::MissingModifier => {
                "El atajo debe incluir Ctrl o Alt, o ser F1–F24 / Impr Pant.".into()
            }
            Self::MissingKey => "Falta la tecla final del atajo.".into(),
            Self::MultipleKeys { first, second } => {
                format!("Solo se admite una tecla final; se encontraron «{first}» y «{second}».")
            }
            Self::UnknownKey(key) => format!("«{key}» no es una tecla reconocida."),
            Self::ReservedForLocalEditing => {
                "«Ctrl+S» es el atajo local de la ventana; no se registra globalmente.".into()
            }
        }
    }
}

fn modifier_name(modifier: Modifier, english: bool) -> &'static str {
    match (modifier, english) {
        (Modifier::Control, _) => "Ctrl",
        (Modifier::Alt, _) => "Alt",
        (Modifier::Shift, true) => "Shift",
        (Modifier::Shift, false) => "Mayús",
        (Modifier::Super, _) => "Windows",
    }
}

impl fmt::Display for ShortcutSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.localized(false))
    }
}

impl std::error::Error for ShortcutSpecError {}

fn display_key(key: &str) -> String {
    match key {
        "printscreen" => "Impr Pant".into(),
        "escape" => "Esc".into(),
        "enter" => "Intro".into(),
        "backspace" => "Retroceso".into(),
        "delete" => "Supr".into(),
        "insert" => "Insert".into(),
        "home" => "Inicio".into(),
        "end" => "Fin".into(),
        "pageup" => "Re Pág".into(),
        "pagedown" => "Av Pág".into(),
        "up" => "Arriba".into(),
        "down" => "Abajo".into(),
        "left" => "Izquierda".into(),
        "right" => "Derecha".into(),
        "space" => "Espacio".into(),
        other => other.to_uppercase(),
    }
}
