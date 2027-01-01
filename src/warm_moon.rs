//! Paleta viva del tema «Warm Moon» (Crabshell).
//!
//! Warm Moon guarda sus once colores y la opacidad compartida en
//! `$XDG_STATE_HOME/warm-moon/state.json` (normalmente
//! `~/.local/state/warm-moon/state.json`), bajo
//! `warm-moon preferences`. Este módulo lee ese documento con el parser JSON
//! propio de Capturador, lo convierte en una [`Palette`] semántica y mantiene
//! una instantánea en memoria para que todas las vistas de la app compartan la
//! misma paleta sin tocar disco en cada fotograma.
//!
//! La instantánea se refresca desde el bucle de la app cuando el tema Warm Moon
//! está activo; un archivo ausente o ilegible conserva la última paleta válida
//! (o los colores Rosé Pine Moon por defecto si aún no se había leído).

use std::path::PathBuf;
use std::sync::{OnceLock, RwLock};

use rune::Color;

use crate::panel_theme::{self, Palette};
use crate::preferences::json::{self, Json, JsonObject};

/// Los once roles editables de Warm Moon, con los valores Rosé Pine Moon por
/// defecto.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WarmMoonColors {
    pub base: Color,
    pub panel: Color,
    pub border: Color,
    pub text: Color,
    pub muted: Color,
    pub accent: Color,
    pub secondary: Color,
    pub highlight: Color,
    pub danger: Color,
    pub info: Color,
    pub active: Color,
}

impl Default for WarmMoonColors {
    fn default() -> Self {
        Self {
            base: hex_color("#232136"),
            panel: hex_color("#2a273f"),
            border: hex_color("#56526e"),
            text: hex_color("#e0def4"),
            muted: hex_color("#908caa"),
            accent: hex_color("#c4a7e7"),
            secondary: hex_color("#3e8fb0"),
            highlight: hex_color("#f6c177"),
            danger: hex_color("#eb6f92"),
            info: hex_color("#9ccfd8"),
            active: hex_color("#ea9a97"),
        }
    }
}

impl WarmMoonColors {
    /// Extrae los once roles del documento de estado. Cada campo ausente o con
    /// un valor que no sea `#RRGGBB` usa su valor por defecto de Warm Moon.
    pub fn from_json(value: &Json) -> Self {
        let default = Self::default();
        let palette = value
            .as_object()
            .and_then(|root| obj_get(root, "warm-moon preferences"))
            .and_then(Json::as_object)
            .and_then(|prefs| obj_get(prefs, "palette"))
            .and_then(Json::as_object);
        let field = |name: &str, fallback: Color| -> Color {
            palette
                .and_then(|table| obj_get(table, name))
                .and_then(Json::as_str)
                .and_then(parse_hex)
                .unwrap_or(fallback)
        };
        Self {
            base: field("base", default.base),
            panel: field("panel", default.panel),
            border: field("border", default.border),
            text: field("text", default.text),
            muted: field("muted", default.muted),
            accent: field("accent", default.accent),
            secondary: field("secondary", default.secondary),
            highlight: field("highlight", default.highlight),
            danger: field("danger", default.danger),
            info: field("info", default.info),
            active: field("active", default.active),
        }
    }

    /// Convierte los roles de Warm Moon en los tokens del panel de Capturador.
    ///
    /// `opacity` es la opacidad compartida de Warm Moon en porcentaje (60
    /// significa alfa 0.60). Alimenta `window_tint` y `window_fill`: las
    /// ventanas transparentes de Capturador pintan su superficie con ese alfa
    /// y dejan ver el escritorio. `window_opaque` conserva el `base` sólido
    /// para contraste y capas interiores.
    pub fn to_palette(self, opacity: Option<f32>) -> Palette {
        let dark = luminance(self.base) < 0.4;
        let tint_alpha = opacity
            .filter(|value| value.is_finite())
            .map(|value| value.clamp(0.0, 100.0) / 100.0)
            .unwrap_or(0.60);
        let window_tint = Color {
            a: tint_alpha,
            ..self.base
        };
        let surface = self.panel;
        let text = self.text;
        let border = self.border;
        let accent = self.accent;
        let danger = self.danger;
        Palette {
            dark,
            window_tint,
            // El tinte de Warm Moon es el propio `base`: compuesto sobre sí
            // mismo sigue dando `base` opaco.
            window_opaque: self.base,
            window_fill: window_tint,
            surface,
            card_fill: panel_theme::mix(surface, border, 0.08),
            surface_hover: panel_theme::mix(surface, border, 0.30),
            surface_active: panel_theme::mix(surface, border, 0.42),
            border: panel_theme::alpha(border, 165),
            border_strong: panel_theme::mix(border, text, 0.30),
            text,
            text_secondary: panel_theme::mix(text, self.muted, 0.35),
            text_tertiary: panel_theme::mix(self.muted, text, 0.32),
            accent,
            accent_hover: panel_theme::mix(accent, text, 0.18),
            on_accent: self.base,
            danger,
            // Rosa de peligro oscurecido para que la tinta blanca de un botón
            // destructivo supere 4.5:1.
            danger_solid: panel_theme::mix(danger, self.base, 0.50),
            success: self.info,
            shadow: panel_theme::alpha(Color::BLACK, 130),
            focus: panel_theme::alpha(panel_theme::mix(accent, text, 0.12), 210),
            focus_fill: panel_theme::mix(surface, accent, 0.16),
            focus_text: text,
            scrim: panel_theme::alpha(panel_theme::mix(self.base, Color::BLACK, 0.35), 150),
        }
    }
}

impl Json {
    fn as_object(&self) -> Option<&JsonObject> {
        match self {
            Json::Object(object) => Some(object),
            _ => None,
        }
    }

    fn as_str(&self) -> Option<&str> {
        match self {
            Json::String(value) => Some(value),
            _ => None,
        }
    }
}

fn obj_get<'a>(object: &'a JsonObject, key: &str) -> Option<&'a Json> {
    json::obj_get(object, key)
}

fn luminance(color: Color) -> f32 {
    0.2126 * color.r + 0.7152 * color.g + 0.0722 * color.b
}

fn hex_color(hex: &str) -> Color {
    parse_hex(hex).expect("color hex de Warm Moon válido")
}

fn parse_hex(text: &str) -> Option<Color> {
    let hex = text.strip_prefix('#')?;
    if hex.len() != 6 || !hex.is_ascii() {
        return None;
    }
    let channel =
        |range: std::ops::Range<usize>| -> Option<u8> { u8::from_str_radix(&hex[range], 16).ok() };
    Some(panel_theme::rgb8(
        channel(0..2)?,
        channel(2..4)?,
        channel(4..6)?,
    ))
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct WarmMoonState {
    colors: WarmMoonColors,
    opacity: Option<f32>,
}

impl WarmMoonState {
    fn default_state() -> Self {
        Self {
            colors: WarmMoonColors::default(),
            opacity: None,
        }
    }

    fn from_json(value: &Json) -> Self {
        let prefs = value
            .as_object()
            .and_then(|root| obj_get(root, "warm-moon preferences"))
            .and_then(Json::as_object);
        let opacity = prefs
            .and_then(|prefs| obj_get(prefs, "opacity"))
            .and_then(|value| match value {
                Json::Number(raw) => raw.parse::<f32>().ok(),
                _ => None,
            })
            .filter(|value| value.is_finite())
            .map(|value| value.clamp(0.0, 100.0));
        Self {
            colors: WarmMoonColors::from_json(value),
            opacity,
        }
    }

    fn parse(text: &str) -> Option<Self> {
        Json::parse(text).ok().map(|value| Self::from_json(&value))
    }

    fn palette(self) -> Palette {
        self.colors.to_palette(self.opacity)
    }
}

struct Cached {
    state: WarmMoonState,
    palette: Palette,
    generation: u64,
}

fn cache() -> &'static RwLock<Cached> {
    static CACHE: OnceLock<RwLock<Cached>> = OnceLock::new();
    CACHE.get_or_init(|| {
        let state = WarmMoonState::default_state();
        RwLock::new(Cached {
            palette: state.palette(),
            state,
            generation: 0,
        })
    })
}

fn read_cached() -> Cached {
    let guard = cache()
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    Cached {
        state: guard.state,
        palette: guard.palette,
        generation: guard.generation,
    }
}

/// Ruta del documento de estado de Warm Moon, respetando `XDG_STATE_HOME`.
fn state_path() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("XDG_STATE_HOME").filter(|dir| !dir.is_empty()) {
        return Some(PathBuf::from(dir).join("warm-moon").join("state.json"));
    }
    std::env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .map(|home| {
            PathBuf::from(home)
                .join(".local")
                .join("state")
                .join("warm-moon")
                .join("state.json")
        })
}

/// Relee el estado de Warm Moon y actualiza la instantánea si cambió.
///
/// Devuelve la generación vigente: cada cambio real de paleta u opacidad
/// incrementa la generación una sola vez, y las vistas la usan para saber si
/// deben repintarse. Un archivo ausente vuelve a los valores por defecto; un
/// archivo ilegible o a medio escribir conserva la última paleta buena.
pub fn refresh() -> u64 {
    let next = match state_path() {
        Some(path) if path.exists() => match std::fs::read_to_string(&path) {
            Ok(text) => match WarmMoonState::parse(&text) {
                Some(state) => state,
                None => return read_cached().generation,
            },
            Err(_) => return read_cached().generation,
        },
        _ => WarmMoonState::default_state(),
    };
    let mut guard = cache()
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if guard.state == next {
        return guard.generation;
    }
    guard.state = next;
    guard.palette = next.palette();
    guard.generation = guard.generation.wrapping_add(1);
    guard.generation
}

/// Generación actual de la paleta Warm Moon.
pub fn current_generation() -> u64 {
    read_cached().generation
}

/// Paleta viva de Warm Moon (instantánea en memoria).
pub fn current_palette() -> Palette {
    read_cached().palette
}

/// `true` si la paleta viva de Warm Moon es oscura.
pub fn is_dark() -> bool {
    current_palette().dark
}

#[cfg(test)]
mod tests {
    use super::*;

    fn relative_luminance(color: Color) -> f32 {
        0.2126 * color.r + 0.7152 * color.g + 0.0722 * color.b
    }

    fn contrast(a: Color, b: Color) -> f32 {
        let (la, lb) = (relative_luminance(a), relative_luminance(b));
        let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
        (hi + 0.05) / (lo + 0.05)
    }

    #[test]
    fn default_palette_matches_warm_moon_rose_pine_moon() {
        let palette = WarmMoonColors::default().to_palette(None);
        assert_eq!(palette.window_opaque, hex_color("#232136"));
        assert_eq!(palette.surface, hex_color("#2a273f"));
        assert_eq!(palette.text, hex_color("#e0def4"));
        assert_eq!(palette.accent, hex_color("#c4a7e7"));
        assert!(palette.dark);
    }

    #[test]
    fn reads_palette_and_opacity_from_warm_moon_state() {
        let state = WarmMoonState::parse(
            r##"{
              "warm-moon preferences": {
                "opacity": 60.0,
                "palette": {
                  "base": "#101112",
                  "panel": "#202122",
                  "border": "#303132",
                  "text": "#f0f0f0",
                  "muted": "#a0a0a0",
                  "accent": "#ff8800",
                  "secondary": "#00aacc",
                  "highlight": "#ffcc00",
                  "danger": "#ee3344",
                  "info": "#33ccff",
                  "active": "#44dd88"
                }
              }
            }"##,
        )
        .expect("estado válido");
        let palette = state.palette();
        assert_eq!(palette.window_opaque, hex_color("#101112"));
        assert_eq!(palette.surface, hex_color("#202122"));
        assert_eq!(palette.accent, hex_color("#ff8800"));
        assert_eq!(palette.text, hex_color("#f0f0f0"));
        assert_eq!(palette.success, hex_color("#33ccff"));
        assert_eq!(state.opacity, Some(60.0));
        assert!((palette.window_tint.a - 0.60).abs() < 1e-6);
        assert_eq!(palette.window_fill, palette.window_tint);
        assert_eq!(palette.window_opaque.a, 1.0);
    }

    #[test]
    fn missing_or_invalid_fields_fall_back_to_warm_moon_defaults() {
        let state = WarmMoonState::parse(
            r##"{"warm-moon preferences":{"palette":{"accent":"not-a-color","base":"#AABBCC"}}}"##,
        )
        .expect("estado válido");
        let palette = state.palette();
        assert_eq!(palette.window_opaque, hex_color("#aabbcc"));
        assert_eq!(palette.accent, WarmMoonColors::default().accent);
        assert_eq!(palette.surface, WarmMoonColors::default().panel);
        assert_eq!(state.opacity, None);
        assert!(!palette.dark, "un base claro produce una paleta clara");
    }

    #[test]
    fn opacity_is_clamped_to_the_warm_moon_percentage_range() {
        let state = |opacity: &str| {
            WarmMoonState::parse(&format!(
                r#"{{"warm-moon preferences": {{"opacity": {opacity}}}}}"#
            ))
            .and_then(|state| state.opacity)
        };
        assert_eq!(state("60.0"), Some(60.0));
        assert_eq!(state("150"), Some(100.0));
        assert_eq!(state("-5"), Some(0.0));
        assert_eq!(state("\"60\""), None);
    }

    #[test]
    fn warm_moon_palette_meets_wcag_text_contrast() {
        let palette = WarmMoonColors::default().to_palette(Some(60.0));
        for (name, fg, bg) in [
            ("text/window", palette.text, palette.window_opaque),
            ("text/surface", palette.text, palette.surface),
            ("text/card", palette.text, palette.card_fill),
            (
                "secondary/window",
                palette.text_secondary,
                palette.window_opaque,
            ),
            ("secondary/surface", palette.text_secondary, palette.surface),
            ("secondary/card", palette.text_secondary, palette.card_fill),
            (
                "tertiary/window",
                palette.text_tertiary,
                palette.window_opaque,
            ),
            ("tertiary/surface", palette.text_tertiary, palette.surface),
            ("tertiary/card", palette.text_tertiary, palette.card_fill),
            ("accent/window", palette.accent, palette.window_opaque),
            ("accent/on_accent", palette.accent, palette.on_accent),
            (
                "accent_hover/on_accent",
                palette.accent_hover,
                palette.on_accent,
            ),
            ("danger/surface", palette.danger, palette.surface),
            ("danger/card", palette.danger, palette.card_fill),
            ("success/surface", palette.success, palette.surface),
            ("success/card", palette.success, palette.card_fill),
            (
                "focus_text/focus_fill",
                palette.focus_text,
                palette.focus_fill,
            ),
        ] {
            let ratio = contrast(fg, bg);
            assert!(ratio >= 4.5, "{name}: {ratio:.3}");
        }
        let destroy = palette.look().tone(rune_settings::Tone::Destroy);
        let painted = Color {
            r: destroy.fill.r * destroy.fill.a + palette.window_opaque.r * (1.0 - destroy.fill.a),
            g: destroy.fill.g * destroy.fill.a + palette.window_opaque.g * (1.0 - destroy.fill.a),
            b: destroy.fill.b * destroy.fill.a + palette.window_opaque.b * (1.0 - destroy.fill.a),
            a: 1.0,
        };
        let ratio = contrast(destroy.ink, painted);
        assert!(ratio >= 4.5, "destructivo: {ratio:.3}");
    }
}
