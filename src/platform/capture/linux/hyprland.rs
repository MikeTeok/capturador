//! Captura nativa para Hyprland: `grim` + geometría de `hyprctl`.
//!
//! Evita el diálogo «Select what to share» del portal ScreenCast para las
//! capturas normales. La selección de región se dibuja en un overlay propio de
//! Capturador (ver `ui::scroll::hyprland_region`); este módulo solo obtiene la
//! instantánea y resuelve las geometrías de ventana/monitor/escritorio.

use std::io::Cursor;
use std::process::Command;
use std::time::Duration;

use image::{DynamicImage, ImageDecoder, codecs::png::PngDecoder};

use super::{CaptureMode, Region};
use crate::preferences::json::{Json, JsonObject, obj_get};

/// `true` en una sesión Wayland de Hyprland.
pub fn available() -> bool {
    crate::platform::session::current().is_wayland()
        && std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some_and(|value| !value.is_empty())
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Monitor {
    name: String,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    focused: bool,
}

fn number(value: &Json) -> Option<f64> {
    match value {
        Json::Number(raw) => raw.parse::<f64>().ok().filter(|number| number.is_finite()),
        _ => None,
    }
}

fn string<'a>(value: &'a Json) -> Option<&'a str> {
    match value {
        Json::String(text) => Some(text),
        _ => None,
    }
}

fn bool_value(value: Option<&Json>) -> bool {
    matches!(value, Some(Json::Bool(true)))
}

fn object_number(object: &JsonObject, key: &str) -> Option<f64> {
    obj_get(object, key).and_then(number)
}

fn parse_monitors(value: &Json) -> Result<Vec<Monitor>, String> {
    let Json::Array(items) = value else {
        return Err("hyprctl no devolvió una lista de monitores.".into());
    };
    let mut monitors = Vec::new();
    for item in items {
        let Json::Object(object) = item else {
            continue;
        };
        if bool_value(obj_get(object, "disabled")) {
            continue;
        }
        let Some(name) = obj_get(object, "name").and_then(string) else {
            continue;
        };
        let Some(width) = object_number(object, "width") else {
            continue;
        };
        let Some(height) = object_number(object, "height") else {
            continue;
        };
        if width <= 0.0 || height <= 0.0 {
            continue;
        }
        monitors.push(Monitor {
            name: name.to_owned(),
            x: object_number(object, "x").unwrap_or(0.0).round() as i32,
            y: object_number(object, "y").unwrap_or(0.0).round() as i32,
            width: width.round() as i32,
            height: height.round() as i32,
            focused: bool_value(obj_get(object, "focused")),
        });
    }
    Ok(monitors)
}

fn run_json(args: &[&str]) -> Result<Json, String> {
    let output = Command::new("hyprctl")
        .arg("-j")
        .args(args)
        .output()
        .map_err(|error| format!("no se pudo ejecutar hyprctl: {error}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("hyprctl falló: {}", stderr.trim()));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    Json::parse(&text).map_err(|error| format!("JSON de hyprctl inválido: {error}"))
}

fn monitors() -> Result<Vec<Monitor>, String> {
    let value = run_json(&["monitors"])?;
    let monitors = parse_monitors(&value)?;
    if monitors.is_empty() {
        return Err("Hyprland no informó ningún monitor activo.".into());
    }
    Ok(monitors)
}

fn cursor_position() -> Option<(f64, f64)> {
    let value = run_json(&["cursorpos"]).ok()?;
    let Json::Object(object) = value else {
        return None;
    };
    Some((object_number(&object, "x")?, object_number(&object, "y")?))
}

fn monitor_under_pointer(monitors: &[Monitor], cursor: Option<(f64, f64)>) -> Option<&Monitor> {
    if let Some((x, y)) = cursor
        && let Some(monitor) = monitors.iter().find(|monitor| {
            x >= f64::from(monitor.x)
                && x < f64::from(monitor.x + monitor.width)
                && y >= f64::from(monitor.y)
                && y < f64::from(monitor.y + monitor.height)
        })
    {
        return Some(monitor);
    }
    monitors
        .iter()
        .find(|monitor| monitor.focused)
        .or_else(|| monitors.first())
}

fn focused_monitor(monitors: &[Monitor]) -> Option<&Monitor> {
    monitors
        .iter()
        .find(|monitor| monitor.focused)
        .or_else(|| monitors.first())
}

fn run_grim(args: &[&str]) -> Result<(u32, u32, Vec<u8>), String> {
    let output = Command::new("grim")
        .args(args)
        .output()
        .map_err(|error| format!("no se pudo ejecutar grim (instala el paquete grim): {error}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("grim falló: {}", stderr.trim()));
    }
    decode_png(&output.stdout)
}

fn decode_png(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let decoder = PngDecoder::new(Cursor::new(bytes))
        .map_err(|error| format!("PNG de grim inválido: {error}"))?;
    let (width, height) = decoder.dimensions();
    let rgba = DynamicImage::from_decoder(decoder)
        .map_err(|error| format!("no se pudo leer el PNG de grim: {error}"))?
        .into_rgba8()
        .into_raw();
    Ok((width, height, rgba))
}

fn grab_output(output: Option<&str>) -> Result<(u32, u32, Vec<u8>), String> {
    match output {
        Some(name) => run_grim(&["-t", "png", "-o", name, "-"]),
        None => run_grim(&["-t", "png", "-"]),
    }
}

fn grab_geometry(x: i32, y: i32, width: i32, height: i32) -> Result<(u32, u32, Vec<u8>), String> {
    let geometry = format!("{x},{y} {width}x{height}");
    run_grim(&["-t", "png", "-g", &geometry, "-"])
}

fn active_window_geometry() -> Result<(i32, i32, i32, i32), String> {
    let value = run_json(&["activewindow"])?;
    let Json::Object(object) = value else {
        return Err("Hyprland no devolvió la ventana activa.".into());
    };
    let pair = |key: &str| -> Option<(i32, i32)> {
        let Json::Array(items) = obj_get(&object, key)? else {
            return None;
        };
        if items.len() != 2 {
            return None;
        }
        let a = number(&items[0])?;
        let b = number(&items[1])?;
        Some((a.round() as i32, b.round() as i32))
    };
    let (x, y) = pair("at").ok_or("La ventana activa no tiene posición.")?;
    let (width, height) = pair("size").ok_or("La ventana activa no tiene tamaño.")?;
    if width <= 0 || height <= 0 {
        return Err("La ventana activa no tiene un tamaño válido.".into());
    }
    Ok((x, y, width, height))
}

fn region_from_frame((width, height, rgba): (u32, u32, Vec<u8>)) -> Region {
    Region {
        width,
        height,
        rgba,
        hdr: None,
    }
}

/// Deja que el bucle de UI de Rune oculte el panel antes de que `grim` lea el
/// escritorio. `hide_now` en Wayland es una petición asíncrona al compositor.
fn settle_hidden_windows() {
    std::thread::sleep(Duration::from_millis(75));
}

/// Instantánea del monitor bajo el puntero para el overlay de selección.
pub fn capture_frame_for_region() -> Result<(u32, u32, Vec<u8>), String> {
    settle_hidden_windows();
    let monitors = monitors()?;
    let cursor = cursor_position();
    let monitor = monitor_under_pointer(&monitors, cursor)
        .ok_or("No hay un monitor activo para capturar.")?;
    grab_output(Some(&monitor.name))
}

/// Captura directa de los modos que no necesitan overlay interactivo.
pub fn capture(mode: CaptureMode) -> Result<Option<Region>, String> {
    settle_hidden_windows();
    let frame = match mode {
        CaptureMode::Region => capture_frame_for_region()?,
        CaptureMode::Window => {
            let (x, y, width, height) = active_window_geometry()?;
            grab_geometry(x, y, width, height)?
        }
        CaptureMode::Monitor => {
            let monitors = monitors()?;
            let cursor = cursor_position();
            let monitor = monitor_under_pointer(&monitors, cursor)
                .ok_or("No hay un monitor activo para capturar.")?;
            grab_output(Some(&monitor.name))?
        }
        CaptureMode::Primary => {
            let monitors = monitors()?;
            let monitor =
                focused_monitor(&monitors).ok_or("No hay un monitor principal para capturar.")?;
            grab_output(Some(&monitor.name))?
        }
        CaptureMode::Desktop => grab_output(None)?,
    };
    Ok(Some(region_from_frame(frame)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hyprland_monitors_and_picks_the_pointer_output() {
        let value = Json::parse(
            r#"[
              {"name":"HDMI-A-1","x":0,"y":0,"width":1920,"height":1080,"focused":true,"disabled":false},
              {"name":"DP-1","x":1920,"y":0,"width":2560,"height":1440,"focused":false,"disabled":false},
              {"name":"OFF","x":0,"y":0,"width":0,"height":0,"focused":false,"disabled":true}
            ]"#,
        )
        .unwrap();
        let monitors = parse_monitors(&value).unwrap();
        assert_eq!(monitors.len(), 2);
        assert_eq!(
            monitor_under_pointer(&monitors, Some((2000.0, 100.0))).map(|m| m.name.as_str()),
            Some("DP-1")
        );
        assert_eq!(
            monitor_under_pointer(&monitors, Some((9999.0, 9999.0))).map(|m| m.name.as_str()),
            Some("HDMI-A-1"),
            "fuera de todos cae al monitor enfocado"
        );
        assert_eq!(
            focused_monitor(&monitors).map(|m| m.name.as_str()),
            Some("HDMI-A-1")
        );
    }
}
