#[derive(Clone, Copy, Default, Debug)]
pub struct Crop {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub frame: (i32, i32),
}
impl Crop {
    pub fn from_drag(frame: (i32, i32), start: (f32, f32), end: (f32, f32)) -> Self {
        Self::exact(frame, start, end).even()
    }
    fn even(mut self) -> Self {
        self.width &= !1;
        self.height &= !1;
        self
    }
    fn exact(frame: (i32, i32), start: (f32, f32), end: (f32, f32)) -> Self {
        let span = |a: f32, b: f32, n: i32| {
            let coord = |f: f32| (f.clamp(0., 1.) * n as f32).round() as i32;
            (coord(a.min(b)), (coord(a) - coord(b)).abs())
        };
        let (left, width) = span(start.0, end.0, frame.0);
        let (top, height) = span(start.1, end.1, frame.1);
        Self {
            left,
            top,
            width,
            height,
            frame,
        }
    }
}
/// Render a region in physical pixels independently of the preview scale.
pub fn selector<S: 'static>(
    pixels: &rune::Pixels,
    crop: Crop,
    bounds: (f32, f32),
    accent: rune::Color,
    update: impl Fn(&mut S, Crop) + 'static,
) -> rune::El {
    select_pixels(pixels, crop, bounds, accent, move |s, next, _, _| {
        update(s, next.even())
    })
}

/// Exact pixel selection for still images. A cancelled gesture never commits.
pub fn select_pixels<S: 'static>(
    pixels: &rune::Pixels,
    crop: Crop,
    bounds: (f32, f32),
    accent: rune::Color,
    update: impl Fn(&mut S, Crop, bool, &mut rune::Tx) + 'static,
) -> rune::El {
    use rune::el;
    let (fw, fh) = (crop.frame.0 as f32, crop.frame.1 as f32);
    if fw <= 0. || fh <= 0. {
        return el().key("preview");
    }
    let scale = (bounds.0 / fw).min(bounds.1 / fh).max(0.);
    let screen_w = fw * scale;
    let screen_h = fh * scale;
    // Selection bounds in displayed points, clamped to the image. Before the
    // first drag the crop is empty and the whole screen stays dimmed.
    let sel_left = (crop.left as f32 * scale).clamp(0., screen_w);
    let sel_top = (crop.top as f32 * scale).clamp(0., screen_h);
    let sel_right = ((crop.left + crop.width) as f32 * scale).clamp(sel_left, screen_w);
    let sel_bottom = ((crop.top + crop.height) as f32 * scale).clamp(sel_top, screen_h);
    let has_selection = sel_right > sel_left && sel_bottom > sel_top;
    let dim = rune::Color::BLACK.alpha(0.55);
    let mut preview = el()
        .key("preview")
        .size(screen_w, screen_h)
        .pixels(pixels)
        .on_drag(move |s: &mut S, d, tx| {
            let frame = crop.frame;
            let next = if d.cancelled() || d.w <= 0. || d.h <= 0. {
                Crop {
                    frame,
                    ..Default::default()
                }
            } else {
                Crop::exact(
                    frame,
                    (d.start_x / d.w, d.start_y / d.h),
                    (d.x / d.w, d.y / d.h),
                )
            };
            update(s, next, d.phase == rune::Phase::Up && !d.cancelled(), tx);
        });
    if has_selection {
        // Four opaque-dim rectangles leave the selected crop clear while the
        // frozen screenshot underneath shows the original colors.
        if sel_top > 0. {
            preview = preview.child(
                el().key("dim-top")
                    .absolute(0., 0.)
                    .size(screen_w, sel_top)
                    .fill(dim),
            );
        }
        if sel_bottom < screen_h {
            preview = preview.child(
                el().key("dim-bottom")
                    .absolute(0., sel_bottom)
                    .size(screen_w, screen_h - sel_bottom)
                    .fill(dim),
            );
        }
        if sel_left > 0. {
            preview = preview.child(
                el().key("dim-left")
                    .absolute(0., sel_top)
                    .size(sel_left, sel_bottom - sel_top)
                    .fill(dim),
            );
        }
        if sel_right < screen_w {
            preview = preview.child(
                el().key("dim-right")
                    .absolute(sel_right, sel_top)
                    .size(screen_w - sel_right, sel_bottom - sel_top)
                    .fill(dim),
            );
        }
    } else {
        preview = preview.child(
            el().key("dim-all")
                .absolute(0., 0.)
                .size(screen_w, screen_h)
                .fill(dim),
        );
    }
    preview.child(
        el().key("selection-border")
            .absolute(sel_left, sel_top)
            .size(
                (sel_right - sel_left).max(0.),
                (sel_bottom - sel_top).max(0.),
            )
            .border(2., accent)
            .child(
                el().absolute(2., 2.)
                    .size(
                        ((sel_right - sel_left) - 4.).max(0.),
                        ((sel_bottom - sel_top) - 4.).max(0.),
                    )
                    .border(
                        1.,
                        if accent.luminance() > 0.179 {
                            rune::Color::BLACK
                        } else {
                            rune::Color::WHITE
                        },
                    ),
            ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reverse_drag_clips_to_source_and_preserves_odd_pixels_for_stills() {
        let frame = (101, 75);
        let start = (1.2, 1.);
        let end = (-0.1, 0.);
        let still = Crop::exact(frame, start, end);
        let video = Crop::from_drag(frame, start, end);
        assert_eq!(
            (still.left, still.top, still.width, still.height),
            (0, 0, 101, 75)
        );
        assert_eq!((video.width, video.height), (100, 74));
    }
}
