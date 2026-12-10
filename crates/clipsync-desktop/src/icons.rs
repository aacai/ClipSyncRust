//! Material icon geometry, rasterised once into a texture atlas.
//!
//! The path data is the same 24x24 viewport data `UiIcons.kt` hands to Compose's
//! `ImageVector`, so both clients draw identical outlines. egui can only fill
//! convex polygons, so the shapes are filled on the CPU with a non-zero winding
//! scanline fill and uploaded as one atlas.

use std::sync::OnceLock;

use eframe::egui::{
    self, Color32, ColorImage, CornerRadius, CursorIcon, Pos2, Rect, Response, Sense, Shape,
    TextureId, TextureOptions, Ui, Vec2,
};

use crate::icon_paths::ALL;
use crate::theme;
pub use crate::icon_paths::Icon;

const VIEWPORT: f32 = 24.0;
const CELL: usize = 64;
const COLS: usize = 8;
const SUB_ROWS: usize = 4;

struct Atlas {
    texture: TextureId,
    uv: [Rect; ALL.len()],
}

static ATLAS: OnceLock<Atlas> = OnceLock::new();

pub fn install(ctx: &egui::Context) {
    if ATLAS.get().is_some() {
        return;
    }

    let rows = ALL.len().div_ceil(COLS);
    let width = COLS * CELL;
    let height = rows * CELL;
    let mut pixels = vec![Color32::TRANSPARENT; width * height];
    let mut uv = [Rect::NOTHING; ALL.len()];

    for (slot, icon) in ALL.iter().enumerate() {
        let col = (slot % COLS) * CELL;
        let row = slot / COLS * CELL;
        rasterize(&contours(*icon), |x, y, coverage| {
            pixels[(row + y) * width + col + x] = Color32::from_gray(coverage);
        });
        uv[slot] = Rect::from_min_max(
            Pos2::new(col as f32 / width as f32, row as f32 / height as f32),
            Pos2::new(
                (col + CELL) as f32 / width as f32,
                (row + CELL) as f32 / height as f32,
            ),
        );
    }

    let texture = ctx.tex_manager().write().alloc(
        "clipsync-icons".to_owned(),
        ColorImage::new([width, height], pixels).into(),
        TextureOptions {
            magnification: egui::TextureFilter::Linear,
            minification: egui::TextureFilter::Linear,
            wrap_mode: egui::TextureWrapMode::ClampToEdge,
            mipmap_mode: Some(egui::TextureFilter::Linear),
        },
    );

    let _ = ATLAS.set(Atlas { texture, uv });
}

pub fn paint(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let Some(atlas) = ATLAS.get() else {
        return;
    };
    let slot = ALL
        .iter()
        .position(|candidate| *candidate == icon)
        .unwrap_or(0);
    painter.add(Shape::image(atlas.texture, rect, atlas.uv[slot], color));
}

/// 应用 logo，和安装包里的 `.icns` / `.ico` 是同一张图（`packaging/app.png`）。
const APP_ICON_PNG: &[u8] = include_bytes!("../packaging/app.png");
/// 托盘槽位只有 16~24px，拿 256 的原图过去会被系统缩成一团糊。
const TRAY_ICON_PNG: &[u8] = include_bytes!("../packaging/hicolor/32x32/apps/clipsync-rust.png");

fn decode(png: &[u8]) -> egui::IconData {
    let decoded = image::load_from_memory(png)
        .expect("内嵌的 app 图标解不开")
        .to_rgba8();
    let (width, height) = decoded.dimensions();
    egui::IconData {
        rgba: decoded.into_raw(),
        width,
        height,
    }
}

/// 任务栏 / 窗口图标要的位图。自己画的剪贴板底板和真正的 app 图标对不上，
/// 装完系统在任务栏里看着就不是同一个应用。
pub fn app_icon() -> egui::IconData {
    decode(APP_ICON_PNG)
}

pub fn tray_icon() -> egui::IconData {
    decode(TRAY_ICON_PNG)
}

pub fn icon_button(ui: &mut Ui, icon: Icon, enabled: bool, tip: &str) -> Response {
    icon_button_tinted(ui, icon, theme::p().text, enabled, tip)
}
pub fn icon_button_tinted(
    ui: &mut Ui,
    icon: Icon,
    color: Color32,
    enabled: bool,
    tip: &str,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(
        Vec2::splat(33.0),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    if enabled && response.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(10), Color32::from_white_alpha(10));
    }
    let color = if enabled { color } else { theme::p().faint };
    paint(
        ui.painter(),
        Rect::from_center_size(rect.center(), Vec2::splat(19.0)),
        icon,
        color,
    );
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    if tip.is_empty() {
        response
    } else {
        response.on_hover_text(tip)
    }
}

// ------------------------------------------------------------------------------------
// geometry
// ------------------------------------------------------------------------------------

type Contour = Vec<Pos2>;

fn contours(icon: Icon) -> Vec<Contour> {
    parse(icon.path())
}

/// Flatten an SVG path into polygons in the 24x24 icon viewport.
fn parse(data: &str) -> Vec<Contour> {
    let mut scan = Scan::new(data);
    let mut contours: Vec<Contour> = Vec::new();
    let mut current = Contour::new();
    let mut start = Pos2::ZERO;
    let mut cursor = Pos2::ZERO;
    // Second control point of the previous cubic, reflected by smooth cubics.
    let mut last_control: Option<Pos2> = None;
    let mut previous = 0u8;

    loop {
        let before = scan.index;
        let Some(command) = scan.command(previous) else {
            break;
        };
        previous = command;
        let relative = command.is_ascii_lowercase();
        match command.to_ascii_uppercase() {
            b'M' => {
                cursor = scan.point(cursor, relative);
                close(&mut contours, &mut current);
                current.push(cursor);
                start = cursor;
                last_control = None;
                while let Some(point) = scan.optional_point(cursor, relative) {
                    current.push(point);
                    cursor = point;
                }
            }
            b'L' => {
                while let Some(point) = scan.optional_point(cursor, relative) {
                    current.push(point);
                    cursor = point;
                }
                last_control = None;
            }
            b'H' => {
                while let Some(x) = scan.number() {
                    cursor.x = if relative { cursor.x + x } else { x };
                    current.push(cursor);
                }
                last_control = None;
            }
            b'V' => {
                while let Some(y) = scan.number() {
                    cursor.y = if relative { cursor.y + y } else { y };
                    current.push(cursor);
                }
                last_control = None;
            }
            b'C' => {
                while let Some(first) = scan.optional_point(cursor, relative) {
                    let second = scan.point(cursor, relative);
                    let end = scan.point(cursor, relative);
                    cubic(&mut current, cursor, first, second, end);
                    last_control = Some(second);
                    cursor = end;
                }
            }
            b'S' => {
                while let Some(second) = scan.optional_point(cursor, relative) {
                    let first = match last_control {
                        Some(control) => {
                            Pos2::new(2.0 * cursor.x - control.x, 2.0 * cursor.y - control.y)
                        }
                        None => cursor,
                    };
                    let end = scan.point(cursor, relative);
                    cubic(&mut current, cursor, first, second, end);
                    last_control = Some(second);
                    cursor = end;
                }
            }
            b'A' => {
                while let Some(rx) = scan.optional_number() {
                    let ry = scan.number().unwrap_or(0.0);
                    let rotation = scan.number().unwrap_or(0.0);
                    let large = scan.flag();
                    let sweep = scan.flag();
                    let end = scan.point(cursor, relative);
                    arc(&mut current, cursor, end, rx, ry, rotation, large, sweep);
                    last_control = None;
                    cursor = end;
                }
            }
            b'Z' => {
                if current.first() != current.last() {
                    current.push(start);
                }
                close(&mut contours, &mut current);
                cursor = start;
                last_control = None;
            }
            other => unreachable!("unsupported path command {}", other as char),
        }
        if scan.index == before {
            break;
        }
    }

    close(&mut contours, &mut current);
    contours
}

fn close(contours: &mut Vec<Contour>, current: &mut Contour) {
    if current.len() > 2 {
        contours.push(std::mem::take(current));
    } else {
        current.clear();
    }
}

fn cubic(out: &mut Contour, p0: Pos2, p1: Pos2, p2: Pos2, p3: Pos2) {
    flatten(out, p0, p1, p2, p3, 0);
}

/// Subdivide until the curve is flatter than the raster grid, then emit the chord.
fn flatten(out: &mut Contour, p0: Pos2, p1: Pos2, p2: Pos2, p3: Pos2, depth: u8) {
    let chord = p3 - p0;
    let length = chord.length();
    if depth > 12 || length < 0.02 {
        out.push(p3);
        return;
    }
    let normal = Vec2::new(chord.y, -chord.x) / length;
    let bow = ((p1 - p0).dot(normal) + (p2 - p0).dot(normal))
        .abs()
        .max(((p1 - p3).dot(normal) + (p2 - p3).dot(normal)).abs());
    if bow < 0.02 {
        out.push(p3);
        return;
    }
    let a = lerp(p0, p1, 0.5);
    let b = lerp(p1, p2, 0.5);
    let c = lerp(p2, p3, 0.5);
    let d = lerp(a, b, 0.5);
    let e = lerp(b, c, 0.5);
    let mid = lerp(d, e, 0.5);
    flatten(out, p0, a, d, mid, depth + 1);
    flatten(out, mid, e, c, p3, depth + 1);
}

/// Convert an SVG elliptical arc into cubic beziers, then flatten them.
fn arc(
    out: &mut Contour,
    p0: Pos2,
    p1: Pos2,
    rx: f32,
    ry: f32,
    degrees: f32,
    large: bool,
    sweep: bool,
) {
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if rx == 0.0 || ry == 0.0 {
        out.push(p1);
        return;
    }
    let angle = degrees.to_radians();
    let (cos_a, sin_a) = (angle.cos(), angle.sin());

    let half = (p0 - p1) / 2.0;
    let x1 = cos_a * half.x + sin_a * half.y;
    let y1 = -sin_a * half.x + cos_a * half.y;

    let lambda = (x1 * x1) / (rx * rx) + (y1 * y1) / (ry * ry);
    if lambda > 1.0 {
        let scale = lambda.sqrt();
        rx *= scale;
        ry *= scale;
    }

    let shared = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    let numerator = (rx * rx * ry * ry - shared).max(0.0);
    let factor =
        (numerator / shared.max(f32::EPSILON)).sqrt() * if large == sweep { -1.0 } else { 1.0 };
    let cx = factor * rx * y1 / ry;
    let cy = factor * -(ry * x1 / rx);
    let center = Pos2::new(
        cos_a * cx - sin_a * cy + (p0.x + p1.x) / 2.0,
        sin_a * cx + cos_a * cy + (p0.y + p1.y) / 2.0,
    );

    let start = angle_of((x1 - cx) / rx, (y1 - cy) / ry);
    let mut delta = angle_of((-x1 - cx) / rx, (-y1 - cy) / ry) - start;
    if !sweep && delta > 0.0 {
        delta -= std::f32::consts::TAU;
    } else if sweep && delta < 0.0 {
        delta += std::f32::consts::TAU;
    }

    let segments = (delta.abs() / std::f32::consts::FRAC_PI_2).ceil().max(1.0) as usize;
    let step = delta / segments as f32;
    let alpha = (step / 4.0).tan() * 4.0 / 3.0;

    let point = |theta: f32| {
        let (c, s) = (theta.cos(), theta.sin());
        Pos2::new(
            cos_a * rx * c - sin_a * ry * s + center.x,
            sin_a * rx * c + cos_a * ry * s + center.y,
        )
    };
    let tangent = |theta: f32| {
        let (c, s) = (theta.cos(), theta.sin());
        Vec2::new(
            -cos_a * rx * s - sin_a * ry * c,
            -sin_a * rx * s + cos_a * ry * c,
        )
    };

    let mut theta = start;
    for _ in 0..segments {
        let at = point(theta);
        let until = point(theta + step);
        cubic(
            out,
            at,
            at + tangent(theta) * alpha,
            until - tangent(theta + step) * alpha,
            until,
        );
        theta += step;
    }
}

/// Signed angle of a vector, matching SVG's `angleTo` helper.
fn angle_of(x: f32, y: f32) -> f32 {
    let magnitude = (x * x + y * y).sqrt();
    let value = (x / magnitude.max(f32::EPSILON)).clamp(-1.0, 1.0).acos();
    if y < 0.0 {
        -value
    } else {
        value
    }
}

fn lerp(a: Pos2, b: Pos2, t: f32) -> Pos2 {
    a + (b - a) * t
}

struct Scan<'a> {
    bytes: &'a [u8],
    index: usize,
}

impl<'a> Scan<'a> {
    fn new(data: &'a str) -> Self {
        Self {
            bytes: data.as_bytes(),
            index: 0,
        }
    }

    fn skip_separators(&mut self) {
        while matches!(
            self.bytes.get(self.index).copied(),
            Some(b' ' | b',' | b'\t' | b'\n' | b'\r')
        ) {
            self.index += 1;
        }
    }

    /// Consume a command letter, or repeat the previous one for implicit chains.
    fn command(&mut self, previous: u8) -> Option<u8> {
        self.skip_separators();
        match self.bytes.get(self.index).copied() {
            Some(byte) if byte.is_ascii_alphabetic() => {
                self.index += 1;
                Some(byte)
            }
            Some(_)
                if matches!(
                    previous.to_ascii_uppercase(),
                    b'L' | b'H' | b'V' | b'C' | b'S' | b'A'
                ) =>
            {
                Some(previous)
            }
            _ => None,
        }
    }

    /// Arc flags are single digits that may sit flush against the next number.
    fn flag(&mut self) -> bool {
        self.skip_separators();
        match self.bytes.get(self.index).copied() {
            Some(b'1') => {
                self.index += 1;
                true
            }
            Some(b'0') => {
                self.index += 1;
                false
            }
            _ => self.number().unwrap_or(0.0) != 0.0,
        }
    }

    fn number(&mut self) -> Option<f32> {
        self.skip_separators();
        let start = self.index;
        let mut end = self.index;
        if matches!(self.bytes.get(end).copied(), Some(b'+') | Some(b'-')) {
            end += 1;
        }
        let mut digits = 0;
        while matches!(self.bytes.get(end).copied(), Some(byte) if byte.is_ascii_digit()) {
            end += 1;
            digits += 1;
        }
        if self.bytes.get(end).copied() == Some(b'.') {
            end += 1;
            while matches!(self.bytes.get(end).copied(), Some(byte) if byte.is_ascii_digit()) {
                end += 1;
                digits += 1;
            }
        }
        if digits == 0 {
            self.index = start;
            return None;
        }
        if matches!(self.bytes.get(end).copied(), Some(b'e') | Some(b'E')) {
            let mut exponent = end + 1;
            if matches!(self.bytes.get(exponent).copied(), Some(b'+') | Some(b'-')) {
                exponent += 1;
            }
            let mut exponent_digits = 0;
            while matches!(self.bytes.get(exponent).copied(), Some(byte) if byte.is_ascii_digit()) {
                exponent += 1;
                exponent_digits += 1;
            }
            if exponent_digits > 0 {
                end = exponent;
            }
        }
        self.index = end;
        std::str::from_utf8(&self.bytes[start..end])
            .ok()?
            .parse::<f32>()
            .ok()
    }

    fn optional_number(&mut self) -> Option<f32> {
        self.number()
    }

    fn point(&mut self, origin: Pos2, relative: bool) -> Pos2 {
        let x = self.number().unwrap_or(0.0);
        let y = self.number().unwrap_or(0.0);
        offset(origin, x, y, relative)
    }

    fn optional_point(&mut self, origin: Pos2, relative: bool) -> Option<Pos2> {
        let mark = self.index;
        let Some(x) = self.number() else {
            self.index = mark;
            return None;
        };
        let Some(y) = self.number() else {
            self.index = mark;
            return None;
        };
        Some(offset(origin, x, y, relative))
    }
}

fn offset(origin: Pos2, x: f32, y: f32, relative: bool) -> Pos2 {
    if relative {
        Pos2::new(origin.x + x, origin.y + y)
    } else {
        Pos2::new(x, y)
    }
}

// ------------------------------------------------------------------------------------
// fill
// ------------------------------------------------------------------------------------

/// Non-zero winding scanline fill of the 24x24 viewport into a `CELL` grid.
fn rasterize(contours: &[Contour], mut put: impl FnMut(usize, usize, u8)) {
    let scale = CELL as f32 / VIEWPORT;
    let mut coverage = vec![0.0f32; CELL * CELL];
    let mut crossings: Vec<(f32, f32)> = Vec::new();

    for row in 0..CELL {
        for sub in 0..SUB_ROWS {
            let y = row as f32 + (sub as f32 + 0.5) / SUB_ROWS as f32;
            crossings.clear();
            for contour in contours {
                let edges = contour.len();
                if edges < 2 {
                    continue;
                }
                for index in 0..edges {
                    let a = contour[index] * scale;
                    let b = contour[(index + 1) % edges] * scale;
                    let (from, to, direction) = if a.y < b.y { (a, b, 1.0) } else { (b, a, -1.0) };
                    if from.y <= y && y < to.y && to.y > from.y {
                        let t = (y - from.y) / (to.y - from.y);
                        crossings.push((from.x + t * (to.x - from.x), direction));
                    }
                }
            }
            if crossings.is_empty() {
                continue;
            }
            crossings.sort_by(|a, b| a.0.total_cmp(&b.0));

            let mut winding = 0.0f32;
            let mut span = 0.0f32;
            for (x, direction) in std::mem::take(&mut crossings) {
                let before = winding;
                winding += direction;
                if before == 0.0 && winding != 0.0 {
                    span = x;
                } else if before != 0.0 && winding == 0.0 {
                    paint_span(&mut coverage, row, span, x);
                }
            }
        }
    }

    for row in 0..CELL {
        for col in 0..CELL {
            let value = coverage[row * CELL + col] / SUB_ROWS as f32;
            if value > 0.0 {
                put(col, row, (value * 255.0).round().clamp(1.0, 255.0) as u8);
            }
        }
    }
}

fn paint_span(coverage: &mut [f32], row: usize, from: f32, to: f32) {
    if to <= from {
        return;
    }
    let first = from.max(0.0) as usize;
    let last = (to.ceil() as usize).min(CELL);
    for col in first..last {
        let overlap = to.min(col as f32 + 1.0) - from.max(col as f32);
        if overlap > 0.0 {
            coverage[row * CELL + col] += overlap;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha(icon: Icon) -> Vec<u8> {
        let mut grid = vec![0u8; CELL * CELL];
        rasterize(&contours(icon), |x, y, value| grid[y * CELL + x] = value);
        grid
    }

    #[test]
    fn app_logo_decodes_for_the_tray_and_the_window() {
        let data = app_icon();
        assert_eq!((data.width, data.height), (256, 256));
        assert_eq!(data.rgba.len(), (256 * 256 * 4) as usize);
        let opaque = data.rgba.chunks_exact(4).filter(|p| p[3] > 0).count();
        assert!(
            opaque > data.rgba.len() / 8,
            "logo 几乎是空的：{opaque} 个像素"
        );

        // 托盘切片和窗口那张是同一个 logo 缩出来的，别哪天只剩一个尺寸。
        let tray = tray_icon();
        assert_eq!((tray.width, tray.height), (32, 32));
        assert_eq!(tray.rgba.len(), (32 * 32 * 4) as usize);
    }

    #[test]
    fn absolute_and_relative_commands_agree() {
        let relative = parse("M2,3 h4 v4 h-4 z");
        let absolute = parse("M2,3 L6,3 L6,7 L2,7 Z");
        assert_eq!(relative[0].len(), 5);
        for (a, b) in relative[0].iter().zip(&absolute[0]) {
            assert_eq!((a.x, a.y), (b.x, b.y));
        }
    }

    #[test]
    fn implicit_lineto_after_moveto() {
        // Send is a moveto followed by bare coordinate pairs.
        let contours = parse("M2.01,21L23,12 2.01,3 2,10l15,2 -15,2z");
        assert_eq!(contours.len(), 1);
        assert_eq!(contours[0].len(), 7);
        assert_eq!(contours[0][1], Pos2::new(23.0, 12.0));
        assert_eq!(contours[0][2], Pos2::new(2.01, 3.0));
    }

    #[test]
    fn smooth_cubic_reflects_the_previous_control_point() {
        let straight = parse("M0,0 C0,10 10,10 10,10 S10,10 20,20");
        let mirrored = parse("M0,0 C0,10 10,10 10,10 C10,10 10,10 20,20");
        assert_eq!(straight.len(), 1);
        let last = |contours: &Vec<Contour>| contours[0][contours[0].len() - 1];
        assert_eq!(last(&straight), last(&mirrored));
        assert!(straight[0].len() > 2);
    }

    #[test]
    fn arcs_stay_on_the_circle() {
        let contours = parse("M2,12 A10,10 0 0,1 22,12");
        let radius = 10.0;
        for point in &contours[0] {
            let offset = *point - Pos2::new(12.0, 12.0);
            assert!(
                (offset.length() - radius).abs() < 0.1,
                "{point:?} left the circle"
            );
        }
    }

    #[test]
    fn winding_rule_punches_holes() {
        let ring = parse("M0,0 H24 V24 H0 Z M6,6 V18 H18 V6 Z");
        let grid = {
            let mut grid = vec![0u8; CELL * CELL];
            rasterize(&ring, |x, y, value| grid[y * CELL + x] = value);
            grid
        };
        assert_eq!(grid[0], 255);
        assert_eq!(grid[(CELL / 2) * CELL + CELL / 2], 0);

        let same_winding = parse("M0,0 H24 V24 H0 Z M6,6 H18 V18 V6 Z");
        let filled = {
            let mut grid = vec![0u8; CELL * CELL];
            rasterize(&same_winding, |x, y, value| grid[y * CELL + x] = value);
            grid
        };
        assert_eq!(filled[(CELL / 2) * CELL + CELL / 2], 255);
    }

    #[test]
    fn every_icon_is_inked_and_fits_the_cell() {
        for icon in ALL {
            let grid = alpha(*icon);
            let inked: usize = grid.iter().filter(|value| **value > 8).count();
            let area = inked as f32 / (CELL * CELL) as f32;
            assert!(area > 0.01, "{icon:?} renders nothing");
            assert!(area < 0.9, "{icon:?} floods the cell");
        }
    }
}
