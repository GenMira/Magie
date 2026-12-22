//! Standalone SVG export for class and deployment scenes.

use crate::deploy::{DeployLink, DeploymentScene};
use crate::ir::{ClassFile, GrimoireProject, PlaneKind};
use crate::rune::{encode_word, GlyphKind, GlyphToken};
use crate::scene::{ClassScene, DrawCmd, RingStyle};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};
use std::fmt::{Arguments, Write};

const EMBEDDED_GLYPHS: &str = include_str!("../../../web/public/glyphs/glyph-pack.json");
const DEFAULT_VIEW_BOX: &str = "0 0 24 24";
const DISC_INK: &str = "#f4f7ff";
const ERROR_INK: &str = "#e63956";
const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const PAYLOAD_ID: &str = "magie-payload";
const PAYLOAD_VERSION: &str = "1";
const CORRUPT_PAYLOAD: &str = "SVG 内の magie の術式データが壊れています";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "scope", rename_all = "snake_case")]
#[allow(clippy::large_enum_variant)]
pub enum SvgPayload {
    Project { project: GrimoireProject },
    Class { class_file: ClassFile },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GlyphPack {
    default_view_box: Option<String>,
    glyphs: HashMap<String, GlyphEntry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GlyphEntry {
    path: Option<String>,
    view_box: Option<String>,
    scale: Option<f64>,
    #[serde(skip)]
    bounds: Bounds,
}

/// Render a single class scene with the embedded glyph pack or a supplied JSON pack.
pub fn render_class_scene_svg(
    scene: &ClassScene,
    light: bool,
    custom_glyph_pack_json: Option<&str>,
) -> Result<String, String> {
    let mut svg = Svg::new(scene.width, scene.height, light, custom_glyph_pack_json)?;
    svg.class(scene);
    Ok(svg.finish())
}

/// Render the deployment and all of its class scenes as one standalone SVG.
pub fn render_deployment_scene_svg(
    scene: &DeploymentScene,
    light: bool,
    custom_glyph_pack_json: Option<&str>,
) -> Result<String, String> {
    let mut svg = Svg::new(scene.width, scene.height, light, custom_glyph_pack_json)?;
    svg.deployment(scene);
    Ok(svg.finish())
}

/// Render a class SVG with its editable source embedded in metadata.
pub fn render_class_scene_svg_with_payload(
    scene: &ClassScene,
    class_file: &ClassFile,
    light: bool,
    custom_glyph_pack_json: Option<&str>,
) -> Result<String, String> {
    embed_payload(
        render_class_scene_svg(scene, light, custom_glyph_pack_json)?,
        SvgPayload::Class {
            class_file: class_file.clone(),
        },
    )
}

/// Render a deployment SVG with its entire project embedded in metadata.
pub fn render_deployment_scene_svg_with_payload(
    scene: &DeploymentScene,
    project: &GrimoireProject,
    light: bool,
    custom_glyph_pack_json: Option<&str>,
) -> Result<String, String> {
    embed_payload(
        render_deployment_scene_svg(scene, light, custom_glyph_pack_json)?,
        SvgPayload::Project {
            project: project.clone(),
        },
    )
}

fn embed_payload(mut svg: String, payload: SvgPayload) -> Result<String, String> {
    let scope = match &payload {
        SvgPayload::Project { .. } => "project",
        SvgPayload::Class { .. } => "class",
    };
    let json = serde_json::to_vec(&payload)
        .map_err(|err| format!("magie の術式データを JSON に変換できません: {err}"))?;
    let body = encode_base64(&json);
    let metadata = format!(
        "<metadata id=\"{PAYLOAD_ID}\" data-magie-version=\"{PAYLOAD_VERSION}\" data-magie-scope=\"{scope}\">{body}</metadata>\n"
    );
    // The writer emits the XML declaration and root opening tag on their own lines.
    let position = svg.match_indices('\n').nth(1).unwrap().0 + 1;
    svg.insert_str(position, &metadata);
    Ok(svg)
}

/// Read the embedded project or class from a magie SVG.
pub fn extract_svg_payload(mut svg_text: &str) -> Result<SvgPayload, String> {
    while let Some((_, tag)) = next_xml_tag(&mut svg_text) {
        let Some(attrs) = tag.strip_prefix("metadata") else {
            continue;
        };
        if !attrs.starts_with(|c: char| c.is_ascii_whitespace()) {
            continue;
        }
        let (mut id, mut version) = (None, None);
        for (name, value) in XmlAttributes(attrs) {
            match name {
                "id" => id = Some(value),
                "data-magie-version" => version = Some(value),
                _ => {}
            }
        }
        if id != Some(PAYLOAD_ID) {
            continue;
        }
        if let Some(version) = version {
            if version != PAYLOAD_VERSION {
                return Err(format!(
                    "この SVG の magie 術式データのバージョン（{version}）には対応していません"
                ));
            }
        }
        let body = next_xml_tag(&mut svg_text)
            .filter(|(_, end)| end.trim_ascii_end() == "/metadata" && !tag.ends_with('/'))
            .map(|(body, _)| body)
            .ok_or_else(|| format!("{CORRUPT_PAYLOAD}（metadata の形式が不正です）"))?;
        let bytes = decode_base64(body)
            .ok_or_else(|| format!("{CORRUPT_PAYLOAD}（Base64 の形式が不正です）"))?;
        let json = std::str::from_utf8(&bytes)
            .map_err(|_| format!("{CORRUPT_PAYLOAD}（UTF-8 の形式が不正です）"))?;
        return serde_json::from_str(json)
            .map_err(|err| format!("{CORRUPT_PAYLOAD}（JSON の形式が不正です: {err}）"));
    }
    Err("この SVG には magie の術式データ（magie-payload）が埋め込まれていません".into())
}

// Scan real tags without treating tag-like strings in attributes or comments as elements.
fn next_xml_tag<'a>(text: &mut &'a str) -> Option<(&'a str, &'a str)> {
    let (before, tag) = text.split_once('<')?;
    for (start, end) in [("!--", "-->"), ("![CDATA[", "]]>"), ("?", "?>")] {
        if let Some(content) = tag.strip_prefix(start) {
            let (content, rest) = content.split_once(end)?;
            *text = rest;
            return Some((before, &tag[..start.len() + content.len()]));
        }
    }

    let mut quote = None;
    let mut brackets = 0;
    for (index, byte) in tag.bytes().enumerate() {
        match (quote, byte) {
            (Some(open), close) if open == close => quote = None,
            (None, b'\'' | b'"') => quote = Some(byte),
            (None, b'[') if tag.starts_with('!') => brackets += 1,
            (None, b']') if brackets > 0 => brackets -= 1,
            (None, b'>') if brackets == 0 => {
                *text = &tag[index + 1..];
                return Some((before, &tag[..index]));
            }
            _ => {}
        }
    }
    None
}

struct XmlAttributes<'a>(&'a str);

impl<'a> Iterator for XmlAttributes<'a> {
    type Item = (&'a str, &'a str);

    fn next(&mut self) -> Option<Self::Item> {
        let (name, rest) = self.0.trim_ascii_start().split_once('=')?;
        let quoted = rest.trim_ascii_start();
        let quote = quoted.chars().next()?;
        if !matches!(quote, '\'' | '"') {
            return None;
        }
        let (value, rest) = quoted[1..].split_once(quote)?;
        self.0 = rest;
        Some((name.trim_ascii_end(), value))
    }
}

fn encode_base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let a = chunk[0];
        let b = chunk.get(1).copied().unwrap_or(0);
        let c = chunk.get(2).copied().unwrap_or(0);
        out.push(BASE64[(a >> 2) as usize] as char);
        out.push(BASE64[((a & 3) << 4 | b >> 4) as usize] as char);
        out.push(if chunk.len() >= 2 {
            BASE64[((b & 15) << 2 | c >> 6) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() == 3 {
            BASE64[(c & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn decode_base64(text: &str) -> Option<Vec<u8>> {
    let mut data = text
        .bytes()
        .filter(|byte| !byte.is_ascii_whitespace() && *byte != b'\x0b');
    let mut out = Vec::new();
    while let Some(a) = data.next() {
        let a = base64_digit(a)?;
        let b = base64_digit(data.next()?)?;
        let c = data.next()?;
        let d = data.next()?;
        out.push(a << 2 | b >> 4);
        if c == b'=' {
            return (d == b'=' && b & 15 == 0 && data.next().is_none()).then_some(out);
        }
        let c = base64_digit(c)?;
        out.push(b << 4 | c >> 2);
        if d == b'=' {
            return (c & 3 == 0 && data.next().is_none()).then_some(out);
        }
        out.push(c << 6 | base64_digit(d)?);
    }
    Some(out)
}

fn base64_digit(byte: u8) -> Option<u8> {
    Some(match byte {
        b'A'..=b'Z' => byte - b'A',
        b'a'..=b'z' => byte - b'a' + 26,
        b'0'..=b'9' => byte - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => return None,
    })
}

type Point = (f64, f64);

#[derive(Clone, Copy)]
struct Bounds {
    min: Point,
    max: Point,
}

impl Default for Bounds {
    fn default() -> Self {
        Self {
            min: (f64::INFINITY, f64::INFINITY),
            max: (f64::NEG_INFINITY, f64::NEG_INFINITY),
        }
    }
}

impl Bounds {
    fn include(&mut self, (x, y): Point, pad: f64) {
        self.min.0 = self.min.0.min(x - pad);
        self.min.1 = self.min.1.min(y - pad);
        self.max.0 = self.max.0.max(x + pad);
        self.max.1 = self.max.1.max(y + pad);
    }

    fn is_empty(self) -> bool {
        self.min.0 > self.max.0
    }

    fn include_transformed(&mut self, bounds: Self, transform: Transform, pad: f64) {
        if !bounds.is_empty() {
            for x in [bounds.min.0, bounds.max.0] {
                for y in [bounds.min.1, bounds.max.1] {
                    self.include(transform.point((x, y)), pad * transform.scale.abs());
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Transform {
    origin: Point,
    angle: f64,
    scale: f64,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            origin: (0.0, 0.0),
            angle: 0.0,
            scale: 1.0,
        }
    }
}

impl Transform {
    fn point(self, (x, y): Point) -> Point {
        let (sin, cos) = self.angle.sin_cos();
        (
            self.origin.0 + self.scale * (x * cos - y * sin),
            self.origin.1 + self.scale * (x * sin + y * cos),
        )
    }

    fn translate(&mut self, point: Point) {
        self.origin = self.point(point);
    }
}

// Read the SVG path grammar used by the renderer and by custom glyph packs.
// Measure arc extrema along the actual sweep to keep short crown arches tight.
// Cubic Béziers use their control hulls as conservative bounds.
fn path_bounds(data: &str) -> Bounds {
    let mut path = PathData(data);
    let mut bounds = Bounds::default();
    path.measure(&mut bounds);
    bounds
}

struct PathData<'a>(&'a str);

impl PathData<'_> {
    fn measure(&mut self, bounds: &mut Bounds) -> Option<()> {
        let mut command = b'M';
        let mut current = (0.0, 0.0);
        let mut start = current;
        let mut control = current;
        let mut previous = b'M';
        while let Some(&first) = self.separators().as_bytes().first() {
            if first.is_ascii_alphabetic() {
                command = first;
                self.0 = &self.0[1..];
            }
            let origin = if command.is_ascii_lowercase() {
                current
            } else {
                (0.0, 0.0)
            };
            let kind = command.to_ascii_uppercase();
            let next = match kind {
                b'M' => {
                    start = self.point(origin)?;
                    command = if command == b'M' { b'L' } else { b'l' };
                    start
                }
                b'L' => self.point(origin)?,
                b'H' => (origin.0 + self.number()?, current.1),
                b'V' => (current.0, origin.1 + self.number()?),
                b'Q' | b'T' | b'C' | b'S' => {
                    let first = match kind {
                        b'T' if matches!(previous, b'Q' | b'T') => {
                            reflected_control(current, control)
                        }
                        b'S' if matches!(previous, b'C' | b'S') => {
                            reflected_control(current, control)
                        }
                        b'T' | b'S' => current,
                        _ => self.point(origin)?,
                    };
                    control = if matches!(kind, b'C' | b'S') {
                        self.point(origin)?
                    } else {
                        first
                    };
                    let end = self.point(origin)?;
                    if matches!(kind, b'Q' | b'T') {
                        include_quadratic_extrema(bounds, current, control, end);
                    } else {
                        bounds.include(first, 0.0);
                        bounds.include(control, 0.0);
                    }
                    end
                }
                b'A' => {
                    let radii = self.point((0.0, 0.0))?;
                    let rotation = self.number()?.to_radians();
                    let (large, sweep) = (self.flag()?, self.flag()?);
                    let end = self.point(origin)?;
                    include_ellipse_arc(bounds, current, end, radii, rotation, large, sweep);
                    end
                }
                b'Z' if first.is_ascii_alphabetic() => start,
                _ => return None,
            };
            bounds.include(next, 0.0);
            current = next;
            previous = kind;
        }
        Some(())
    }

    fn separators(&mut self) -> &str {
        self.0 = self
            .0
            .trim_start_matches(|c: char| c.is_ascii_whitespace() || c == ',');
        self.0
    }

    fn point(&mut self, (x, y): Point) -> Option<Point> {
        Some((x + self.number()?, y + self.number()?))
    }

    fn flag(&mut self) -> Option<bool> {
        let flag = match self.separators().as_bytes().first()? {
            b'0' => false,
            b'1' => true,
            _ => return None,
        };
        self.0 = &self.0[1..];
        Some(flag)
    }

    fn number(&mut self) -> Option<f64> {
        let start = self.separators();
        let bytes = start.as_bytes();
        let mut end = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
        end += bytes[end..]
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count();
        if bytes.get(end) == Some(&b'.') {
            end += 1;
            end += bytes[end..]
                .iter()
                .take_while(|b| b.is_ascii_digit())
                .count();
        }
        if matches!(bytes.get(end), Some(b'e' | b'E')) {
            end += 1;
            end += usize::from(matches!(bytes.get(end), Some(b'+' | b'-')));
            end += bytes[end..]
                .iter()
                .take_while(|b| b.is_ascii_digit())
                .count();
        }
        let number: f64 = start[..end].parse().ok()?;
        self.0 = &self.0[end..];
        number.is_finite().then_some(number)
    }
}

fn reflected_control((x, y): Point, (cx, cy): Point) -> Point {
    (2.0 * x - cx, 2.0 * y - cy)
}

fn include_quadratic_extrema(bounds: &mut Bounds, from: Point, control: Point, to: Point) {
    for (a, b, c) in [(from.0, control.0, to.0), (from.1, control.1, to.1)] {
        let t = (a - b) / (a - 2.0 * b + c);
        if t > 0.0 && t < 1.0 {
            bounds.include(lerp(lerp(from, control, t), lerp(control, to, t), t), 0.0);
        }
    }
}

fn include_ellipse_arc(
    bounds: &mut Bounds,
    from: Point,
    to: Point,
    (rx, ry): Point,
    rotation: f64,
    large: bool,
    sweep: bool,
) {
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if from == to || rx == 0.0 || ry == 0.0 {
        return;
    }
    let (sin, cos) = rotation.sin_cos();
    let ((x1, y1), (x2, y2)) = (from, to);
    let (dx, dy) = ((x1 - x2) / 2.0, (y1 - y2) / 2.0);
    let (x, y) = (cos * dx + sin * dy, -sin * dx + cos * dy);
    let radii_scale = (x / rx).hypot(y / ry).max(1.0);
    rx *= radii_scale;
    ry *= radii_scale;
    let (nx, ny) = (x / rx, y / ry);
    let length = nx.hypot(ny);
    let sign = if large == sweep { -1.0 } else { 1.0 };
    let factor = sign * (1.0 - length * length).max(0.0).sqrt() / length;
    let (cx, cy) = (factor * ny, -factor * nx);
    let start = (ny - cy).atan2(nx - cx);
    let end = (-ny - cy).atan2(-nx - cx);
    let direction = if sweep { 1.0 } else { -1.0 };
    let span = ((end - start) * direction).rem_euclid(TAU);
    let (cx, cy) = (cx * rx, cy * ry);
    let center = (
        cos * cx - sin * cy + (x1 + x2) / 2.0,
        sin * cx + cos * cy + (y1 + y2) / 2.0,
    );
    let x_extreme = (-ry * sin).atan2(rx * cos);
    let y_extreme = (ry * cos).atan2(rx * sin);
    for angle in [x_extreme, x_extreme + PI, y_extreme, y_extreme + PI] {
        if ((angle - start) * direction).rem_euclid(TAU) <= span {
            let (s, c) = angle.sin_cos();
            bounds.include(
                (
                    center.0 + rx * cos * c - ry * sin * s,
                    center.1 + rx * sin * c + ry * cos * s,
                ),
                0.0,
            );
        }
    }
}

fn polar((x, y): Point, radius: f64, angle: f64) -> Point {
    (x + radius * angle.cos(), y + radius * angle.sin())
}

fn lerp((x1, y1): Point, (x2, y2): Point, t: f64) -> Point {
    (x1 + (x2 - x1) * t, y1 + (y2 - y1) * t)
}

fn offset((x, y): Point, (dx, dy): Point, amount: f64) -> Point {
    (x + dx * amount, y + dy * amount)
}

fn normal((x1, y1): Point, (x2, y2): Point) -> Point {
    let (dx, dy) = (x2 - x1, y2 - y1);
    let len = dx.hypot(dy);
    if len == 0.0 {
        return (0.0, 0.0);
    }
    (-dy / len, dx / len)
}

fn xml_escape(s: &str) -> String {
    let mut escaped = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            '\t'
            | '\n'
            | '\r'
            | ' '..='\u{d7ff}'
            | '\u{e000}'..='\u{fffd}'
            | '\u{10000}'..='\u{10ffff}' => escaped.push(ch),
            _ => escaped.push('\u{fffd}'),
        }
    }
    escaped
}

fn stroke_width(width: f64) -> String {
    if width == 0.0 {
        String::new()
    } else {
        format!(" stroke-width=\"{width}\"")
    }
}

fn parse_view_box(view_box: &str) -> Option<(f64, f64, f64, f64)> {
    let mut data = PathData(view_box);
    let (x, y) = data.point((0.0, 0.0))?;
    let (width, height) = data.point((0.0, 0.0))?;
    (width > 0.0 && height > 0.0).then_some((x, y, width, height))
}

#[derive(Clone, Copy)]
struct Arc {
    center: Point,
    radius: f64,
    start: f64,
    end: f64,
}

impl Arc {
    fn new(center: Point, radius: f64, start: f64, end: f64) -> Self {
        Self {
            center,
            radius,
            start,
            end,
        }
    }

    fn path(self) -> String {
        let (x, y) = polar(self.center, self.radius, self.start);
        let mut path = format!("M {x:.3} {y:.3}");
        self.append_to(&mut path);
        path
    }

    fn append_to(self, path: &mut String) {
        let span = self.end - self.start;
        let sweep = u8::from(span >= 0.0);
        let r = self.radius;
        // A closed circle needs two SVG arc segments.
        let end = if span.abs() >= TAU - 1e-6 {
            let (x, y) = polar(self.center, r, self.start + span.signum() * PI);
            write!(path, " A {r:.3} {r:.3} 0 0 {sweep} {x:.3} {y:.3}").unwrap();
            self.start
        } else {
            self.end
        };
        let (x, y) = polar(self.center, r, end);
        let large = u8::from(span.abs() > PI && end != self.start);
        write!(path, " A {r:.3} {r:.3} 0 {large} {sweep} {x:.3} {y:.3}").unwrap();
    }
}

struct Svg {
    out: String,
    pack: GlyphPack,
    bounds: Bounds,
    fallback_size: Point,
    transform: Transform,
    transforms: Vec<Transform>,
    surface: &'static str,
    ink: &'static str,
    disc: &'static str,
    grand_band: &'static str,
    accent: &'static str,
}

impl Svg {
    fn new(width: f64, height: f64, light: bool, glyphs: Option<&str>) -> Result<Self, String> {
        let mut pack: GlyphPack = serde_json::from_str(glyphs.unwrap_or(EMBEDDED_GLYPHS))
            .map_err(|err| format!("invalid glyph pack JSON: {err}"))?;
        for entry in pack.glyphs.values_mut() {
            if let Some(path) = &entry.path {
                entry.bounds = path_bounds(path);
            }
        }
        let (surface, ink, disc, grand_band, accent) = if light {
            ("#f7f6f2", "#101218", "#141720", "#141720", "#0077aa")
        } else {
            ("#05070b", "#f2f6ff", "#060911", "#0b101b", "#7aeaff")
        };
        Ok(Self {
            out: String::new(),
            pack,
            bounds: Bounds::default(),
            fallback_size: (width, height),
            transform: Transform::default(),
            transforms: Vec::new(),
            surface,
            ink,
            disc,
            grand_band,
            accent,
        })
    }

    fn finish(self) -> String {
        const MARGIN: f64 = 20.0;
        let (x, y, width, height) = if self.bounds.is_empty() {
            (0.0, 0.0, self.fallback_size.0, self.fallback_size.1)
        } else {
            let (x, y) = (
                self.bounds.min.0.floor() - MARGIN,
                self.bounds.min.1.floor() - MARGIN,
            );
            (
                x,
                y,
                self.bounds.max.0.ceil() + MARGIN - x,
                self.bounds.max.1.ceil() + MARGIN - y,
            )
        };
        let (ink, surface) = (self.ink, self.surface);
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" viewBox=\"{x} {y} {width} {height}\" color=\"{ink}\" fill=\"none\">\n\
             <rect x=\"{x}\" y=\"{y}\" width=\"{width}\" height=\"{height}\" fill=\"{surface}\"/>\n\
             {}</svg>\n",
            self.out
        )
    }

    fn group(&mut self, attributes: Arguments<'_>) {
        self.transforms.push(self.transform);
        writeln!(self.out, "<g {attributes}>").unwrap();
    }

    fn end_group(&mut self) {
        self.transform = self.transforms.pop().unwrap();
        self.out.push_str("</g>\n");
    }

    fn place(&mut self, (x, y): Point, degrees: f64) {
        self.group(format_args!(
            "transform=\"translate({x:.3} {y:.3}) rotate({degrees:.3})\""
        ));
        self.transform.translate((x, y));
        self.transform.angle += degrees.to_radians();
    }

    fn circle(&mut self, (x, y): Point, r: f64, width: f64, attributes: Arguments<'_>) {
        self.bounds.include(
            self.transform.point((x, y)),
            (r + width * 0.5) * self.transform.scale.abs(),
        );
        let stroke_width = stroke_width(width);
        writeln!(
            self.out,
            "<circle cx=\"{x:.3}\" cy=\"{y:.3}\" r=\"{r:.3}\"{stroke_width} {attributes}/>"
        )
        .unwrap();
    }

    fn ring(&mut self, center: Point, r: f64, width: f64, attributes: Arguments<'_>) {
        if r > 0.0 {
            self.circle(
                center,
                r,
                width,
                format_args!("stroke=\"currentColor\" {attributes}"),
            );
        }
    }

    fn line(&mut self, (x1, y1): Point, (x2, y2): Point, width: f64, attributes: Arguments<'_>) {
        for point in [(x1, y1), (x2, y2)] {
            self.bounds.include(
                self.transform.point(point),
                width * 0.5 * self.transform.scale.abs(),
            );
        }
        writeln!(self.out,
            "<line x1=\"{x1:.3}\" y1=\"{y1:.3}\" x2=\"{x2:.3}\" y2=\"{y2:.3}\" stroke=\"currentColor\" stroke-width=\"{width}\" {attributes}/>"
        ).unwrap();
    }

    fn polygon(&mut self, points: &[Point], width: f64, attributes: Arguments<'_>) {
        self.out.push_str("<polygon points=\"");
        for &(x, y) in points {
            self.bounds.include(
                self.transform.point((x, y)),
                2.0 * width * self.transform.scale.abs(),
            );
            write!(self.out, "{x:.3},{y:.3} ").unwrap();
        }
        writeln!(self.out, "\"{} {attributes}/>", stroke_width(width)).unwrap();
    }

    // Geometry paths are generated internally. Glyph data is escaped separately.
    fn path(&mut self, data: &str, width: f64, attributes: Arguments<'_>) {
        // The default miter limit is four times the half stroke width.
        self.bounds
            .include_transformed(path_bounds(data), self.transform, 2.0 * width);
        writeln!(
            self.out,
            "<path d=\"{data}\"{} {attributes}/>",
            stroke_width(width)
        )
        .unwrap();
    }

    fn title(&mut self, title: &str) {
        writeln!(self.out, "<title>{}</title>", xml_escape(title)).unwrap();
    }

    fn hatches(
        &mut self,
        center: Point,
        r: f64,
        count: usize,
        width: f64,
        attributes: Arguments<'_>,
    ) {
        let mut path = String::new();
        for i in 0..count {
            let angle = i as f64 / count as f64 * TAU;
            let half = if i % 6 == 0 { 4.0 } else { 2.0 };
            append_tick(&mut path, center, r, half, angle);
        }
        self.path(&path, width, attributes);
    }

    fn scale(&self, key: &str) -> Option<f64> {
        self.pack
            .glyphs
            .get(key)?
            .scale
            .filter(|scale| scale.is_finite() && *scale > 0.0)
    }

    fn glyph(&mut self, key: &str, plain: &str, uppercase: bool, size: f64, width: f64) {
        if let Some((glyph, path)) = self.pack.glyphs.get(key).and_then(|entry| {
            Some((
                entry,
                entry.path.as_deref().filter(|path| !path.is_empty())?,
            ))
        }) {
            let view_box = glyph
                .view_box
                .as_deref()
                .or(self.pack.default_view_box.as_deref())
                .unwrap_or(DEFAULT_VIEW_BOX);
            let (x, y, w, h) = parse_view_box(view_box).unwrap_or((0.0, 0.0, 24.0, 24.0));
            let mut transform = self.transform;
            let scale = size / w.max(h);
            // A square nested SVG uses the default xMidYMid meet alignment.
            transform.translate((-(x + w / 2.0) * scale, -(y + h / 2.0) * scale));
            transform.scale *= scale;
            self.bounds
                .include_transformed(glyph.bounds, transform, width / 2.0);
            let start = -size / 2.0;
            writeln!(self.out,
                "<svg x=\"{start:.3}\" y=\"{start:.3}\" width=\"{size:.3}\" height=\"{size:.3}\" viewBox=\"{}\" stroke=\"currentColor\" stroke-width=\"{width}\" stroke-linecap=\"round\" stroke-linejoin=\"round\" overflow=\"visible\"><path d=\"{}\"/></svg>",
                xml_escape(view_box), xml_escape(path)
            ).unwrap();
            if uppercase {
                self.circle(
                    (0.0, start - 2.1),
                    1.1,
                    0.0,
                    format_args!("fill=\"currentColor\" opacity=\"0.9\""),
                );
            }
        } else {
            let font_size = size * 0.85;
            let half_width = plain.chars().count() as f64 * font_size * 0.6;
            let text_bounds = Bounds {
                min: (-half_width, size * 0.35 - font_size),
                max: (half_width, size * 0.35 + font_size / 3.0),
            };
            self.bounds
                .include_transformed(text_bounds, self.transform, 0.0);
            writeln!(self.out,
                "<text x=\"0\" y=\"{:.3}\" text-anchor=\"middle\" font-size=\"{:.3}\" fill=\"currentColor\" font-family=\"monospace\">{}</text>",
                size * 0.35, font_size, xml_escape(plain)
            ).unwrap();
        }
    }

    fn token(&mut self, token: &GlyphToken, point: Point, degrees: f64, size: f64, width: f64) {
        self.place(point, degrees);
        let size = size * self.scale(&token.key).unwrap_or(1.0);
        self.glyph(&token.key, &token.plain, token.uppercase, size, width);
        self.end_group();
    }

    fn inline_tokens(
        &mut self,
        (x, y): Point,
        tokens: &[GlyphToken],
        max_width: f64,
        max_size: f64,
        width: f64,
    ) {
        let visible = tokens.iter().filter(|t| t.kind != GlyphKind::Space);
        let count = visible.clone().count() as f64;
        let size = (max_width / (count * 0.86).max(1.0)).clamp(5.5, max_size);
        for (i, token) in visible.enumerate() {
            let px = x + (i as f64 - (count - 1.0) / 2.0) * size * 0.86;
            self.token(token, (px, y), 0.0, size, width);
        }
    }

    fn line_tokens(&mut self, from: Point, to: Point, tokens: &[GlyphToken]) {
        let ((x1, y1), (x2, y2)) = if to.0 < from.0 {
            (to, from)
        } else {
            (from, to)
        };
        let (dx, dy) = (x2 - x1, y2 - y1);
        let len = dx.hypot(dy);
        if len < 20.0 || tokens.is_empty() {
            return;
        }
        let angle = dy.atan2(dx).to_degrees();
        let count = tokens.len() as f64;
        let usable = len * 0.9;
        let size = (usable / (count * 1.12).max(8.0)).clamp(7.2, 11.5);
        let span = (count * size * 1.06).min(usable);
        for (i, token) in tokens
            .iter()
            .enumerate()
            .filter(|(_, t)| t.kind != GlyphKind::Space)
        {
            let t = centered_index(i, tokens.len());
            let frac = 0.5 + (t - 0.5) * span / len;
            self.token(token, (x1 + dx * frac, y1 + dy * frac), angle, size, 1.4);
        }
    }

    fn arc_tokens(
        &mut self,
        arc: Arc,
        tokens: &[GlyphToken],
        max_size: f64,
        fixed_size: Option<f64>,
        width: f64,
    ) {
        if tokens.is_empty() || arc.radius <= 0.0 {
            return;
        }
        let span = arc.end - arc.start;
        let arc_len = span.abs() * arc.radius;
        let total: f64 = tokens.iter().map(weight).sum();
        let size = match fixed_size {
            Some(size) => (arc_len / (total * 1.12).max(1.0)).min(size).max(6.2),
            None => (arc_len / (total * 1.18).max(9.0)).min(max_size).max(6.8),
        };
        let used_span = (total * size * 1.12 / arc.radius).min(span.abs()) * span.signum();
        let start = arc.start + (span - used_span) / 2.0;
        let mut advance = 0.0;
        let surface = self.surface;
        for token in tokens {
            let w = weight(token);
            let angle = start + (advance + w / 2.0) / total * used_span;
            advance += w;
            if token.kind == GlyphKind::Space {
                continue;
            }
            let big = matches!(token.kind, GlyphKind::Operator | GlyphKind::Keyword);
            let size = size
                * self
                    .scale(&token.key)
                    .unwrap_or(if big { 1.55 } else { 1.0 });
            self.place(
                polar(arc.center, arc.radius, angle),
                angle.to_degrees() + 90.0,
            );
            if big {
                self.ring(
                    (0.0, 0.0),
                    size * 0.54,
                    0.75,
                    format_args!("fill=\"{surface}\""),
                );
            }
            self.glyph(&token.key, &token.plain, token.uppercase, size, width);
            self.end_group();
        }
    }

    fn class(&mut self, scene: &ClassScene) {
        self.group(format_args!(""));
        self.title(&scene.class_name);
        for command in &scene.commands {
            self.draw_command(command, scene.plane_kind);
        }
        self.end_group();
    }

    fn draw_command(&mut self, command: &DrawCmd, kind: PlaneKind) {
        let (surface, disc, accent) = (self.surface, self.disc, self.accent);
        match *command {
            DrawCmd::Ring {
                cx,
                cy,
                r,
                stroke_width,
                style,
                opacity,
                fill_core,
                ..
            } => {
                let center = (cx, cy);
                let fill = if fill_core { disc } else { "none" };
                let dash = if style == RingStyle::Dotted {
                    "stroke-dasharray=\"2 5\""
                } else {
                    ""
                };
                self.group(format_args!("opacity=\"{opacity}\""));
                self.ring(
                    center,
                    r,
                    stroke_width,
                    format_args!("fill=\"{fill}\" {dash}"),
                );
                match style {
                    RingStyle::Double => {
                        self.ring(center, r - 5.5, stroke_width * 0.55, format_args!(""))
                    }
                    RingStyle::HatchedScale => {
                        self.hatches(center, r, 144, 0.8, format_args!("stroke=\"currentColor\""))
                    }
                    RingStyle::Solid | RingStyle::ThickBand | RingStyle::Dotted => {}
                }
                self.end_group();
            }
            DrawCmd::CoreEmblem {
                cx,
                cy,
                r,
                plane_kind,
                ref name_tokens,
                seed,
                has_invariants,
                ..
            } => {
                let center = (cx, cy);
                let interface = plane_kind == PlaneKind::Interface;
                let attrs = if interface { "" } else { "color=\"#f4f7ff\"" };
                let inner = r * 0.58;
                let (right, left, shoulder, tip) = (
                    cx + inner * 0.55,
                    cx - inner * 0.55,
                    cy - inner * 0.45,
                    cy - inner * 1.05,
                );
                let petal = format!("M {cx:.3} {cy:.3} Q {right:.3} {shoulder:.3} {cx:.3} {tip:.3} Q {left:.3} {shoulder:.3} {cx:.3} {cy:.3}");
                let petals = if seed % 2 == 0 { 6 } else { 8 };
                self.group(format_args!("{attrs}"));
                for i in 0..petals {
                    let deg = i as f64 / petals as f64 * 360.0;
                    self.group(format_args!("transform=\"rotate({deg} {cx} {cy})\""));
                    self.transform.translate(center);
                    self.transform.angle += deg.to_radians();
                    self.transform.translate((-cx, -cy));
                    self.path(
                        &petal,
                        0.95,
                        format_args!("stroke=\"currentColor\" opacity=\"0.72\""),
                    );
                    self.end_group();
                }
                if interface {
                    self.ring(
                        center,
                        inner * 0.52,
                        1.25,
                        format_args!("stroke-dasharray=\"4 4\""),
                    );
                } else {
                    self.ring(center, inner * 0.52, 1.25, format_args!("fill=\"{disc}\""));
                }
                if has_invariants {
                    self.circle(
                        center,
                        inner * 0.78,
                        1.0,
                        format_args!(
                            "stroke=\"{accent}\" stroke-dasharray=\"3 3\" opacity=\"0.85\""
                        ),
                    );
                }
                self.inline_tokens(center, name_tokens, inner * 0.88, 14.5, 1.75);
                self.end_group();
            }
            DrawCmd::HexEdge {
                x1,
                y1,
                x2,
                y2,
                outer_x1,
                outer_y1,
                outer_x2,
                outer_y2,
                inner_x1,
                inner_y1,
                inner_x2,
                inner_y2,
                is_thick_ribbon,
                ref tokens,
                text_t_start,
                text_t_end,
                ..
            } => {
                let outer = [(outer_x1, outer_y1), (outer_x2, outer_y2)];
                let inner = [(inner_x1, inner_y1), (inner_x2, inner_y2)];
                if is_thick_ribbon {
                    self.polygon(
                        &[outer[0], outer[1], inner[1], inner[0]],
                        0.0,
                        format_args!("fill=\"{surface}\" fill-opacity=\"0.92\""),
                    );
                }
                let width = if is_thick_ribbon { 1.85 } else { 1.05 };
                for [from, to] in [outer, inner] {
                    self.line(from, to, width, format_args!("stroke-linecap=\"round\""));
                }
                let (from, to) = ((x1, y1), (x2, y2));
                self.line_tokens(
                    lerp(from, to, text_t_start),
                    lerp(from, to, text_t_end),
                    tokens,
                );
            }
            DrawCmd::DotNode {
                cx, cy, r, filled, ..
            } => {
                let (fill, width) = if filled {
                    ("currentColor", 0.8)
                } else {
                    (surface, 1.5)
                };
                self.ring((cx, cy), r, width, format_args!("fill=\"{fill}\""));
            }
            DrawCmd::ArcSector {
                cx,
                cy,
                r_inner,
                r_outer,
                start_angle,
                end_angle,
                ref tokens,
                font_size,
                is_section_header,
                draw_start_divider,
                is_error,
                ..
            } => {
                let arc = Arc::new((cx, cy), (r_inner + r_outer) / 2.0, start_angle, end_angle);
                if is_error {
                    self.group(format_args!("color=\"{ERROR_INK}\""));
                } else {
                    self.group(format_args!(""));
                }
                self.sector(
                    arc,
                    r_inner,
                    r_outer,
                    is_error,
                    is_section_header,
                    draw_start_divider,
                );
                if tokens.is_empty() {
                    let angle = (start_angle + end_angle) / 2.0;
                    self.place(
                        polar(arc.center, arc.radius, angle),
                        angle.to_degrees() + 90.0,
                    );
                    self.path(
                        "M 0 -5 L 5 0 L 0 5 L -5 0 Z",
                        0.95,
                        format_args!(
                            "stroke=\"currentColor\" stroke-dasharray=\"2 2\" opacity=\"0.65\""
                        ),
                    );
                    self.end_group();
                } else {
                    let fixed = (font_size > 0.0).then_some(font_size);
                    let pad = ((end_angle - start_angle) * 0.08)
                        .min(fixed.unwrap_or(10.5) * 0.52 / arc.radius.max(1.0));
                    let track = Arc {
                        start: start_angle + pad,
                        end: end_angle - pad,
                        ..arc
                    };
                    self.arc_tokens(
                        track,
                        tokens,
                        12.5,
                        fixed,
                        if is_section_header { 1.75 } else { 1.45 },
                    );
                }
                self.end_group();
            }
            DrawCmd::DelimiterGlyph {
                cx,
                cy,
                r_inner,
                r_outer,
                angle,
                ref glyph_key,
                is_major,
                size,
                ..
            } => {
                let center = (cx, cy);
                if is_major {
                    self.line(
                        polar(center, r_inner, angle),
                        polar(center, r_outer, angle),
                        1.35,
                        format_args!("opacity=\"0.82\""),
                    );
                }
                self.place(
                    polar(center, (r_inner + r_outer) / 2.0, angle),
                    angle.to_degrees() + 90.0,
                );
                if is_major {
                    self.ring(
                        (0.0, 0.0),
                        size * 0.62,
                        1.0,
                        format_args!("fill=\"{surface}\""),
                    );
                }
                let (fallback, width) = if is_major {
                    ("❖", 1.5)
                } else {
                    ("◈", 1.35)
                };
                self.glyph(
                    glyph_key,
                    fallback,
                    false,
                    size * self.scale(glyph_key).unwrap_or(1.0).min(1.35),
                    width,
                );
                self.end_group();
            }
            DrawCmd::TailArc {
                cx,
                cy,
                r_inner,
                r_outer,
                start_angle,
                end_angle,
                ..
            } => {
                let arc = Arc::new((cx, cy), (r_inner + r_outer) / 2.0, start_angle, end_angle);
                self.tail(arc, r_outer - r_inner);
            }
            DrawCmd::MoonStruct {
                cx,
                cy,
                r,
                ref title_tokens,
                ref member_lines,
                ..
            } => {
                self.group(format_args!("color=\"{DISC_INK}\""));
                self.ring((cx, cy), r, 2.0, format_args!("fill=\"{disc}\""));
                self.ring((cx, cy), r - 5.0, 0.9, format_args!(""));
                let (x, top, bottom, outer, inner) = (
                    cx + r * 0.28,
                    cy - r * 0.62,
                    cy + r * 0.62,
                    r * 0.65,
                    r * 0.50,
                );
                self.path(&format!("M {x:.3} {top:.3} A {outer:.3} {outer:.3} 0 1 1 {x:.3} {bottom:.3} A {inner:.3} {inner:.3} 0 1 0 {x:.3} {top:.3} Z"),
                    0.9, format_args!("fill=\"currentColor\" fill-opacity=\"0.22\" stroke=\"currentColor\""));
                self.inline_tokens((cx - 2.0, cy), title_tokens, r * 1.18, 10.5, 1.55);
                let mut members = Vec::new();
                for (i, line) in member_lines.iter().enumerate() {
                    if i > 0 {
                        members.extend(encode_word("."));
                    }
                    members.extend_from_slice(line);
                }
                self.arc_tokens(
                    Arc::new((cx, cy), r - 11.5, -PI * 0.85, PI * 0.45),
                    &members,
                    7.5,
                    None,
                    1.45,
                );
                self.end_group();
            }
            DrawCmd::ConstructorCircle {
                cx,
                cy,
                r,
                ref seal_tokens,
                ref header_tokens,
                ref line_arcs,
                ..
            } => {
                let center = (cx, cy);
                self.ring(
                    center,
                    r,
                    2.1,
                    format_args!("fill=\"{surface}\" fill-opacity=\"0.78\""),
                );
                self.ring(center, r - 5.0, 1.0, format_args!(""));
                self.ring(
                    center,
                    r - 23.0,
                    0.9,
                    format_args!("stroke-dasharray=\"4 3\""),
                );
                self.ring(center, 20.0, 1.2, format_args!("fill=\"{disc}\""));
                self.group(format_args!("color=\"{DISC_INK}\""));
                self.inline_tokens(center, seal_tokens, 28.0, 8.5, 1.6);
                self.end_group();
                self.arc_tokens(
                    Arc::new(center, r - 13.5, -PI * 0.85, PI * 0.85),
                    header_tokens,
                    8.6,
                    None,
                    1.45,
                );
                let max_r = r - 34.0;
                let step = if line_arcs.len() <= 1 {
                    18.0
                } else {
                    ((max_r - 32.0) / (line_arcs.len() - 1) as f64).min(18.0)
                };
                for (i, (_, tokens, _)) in line_arcs.iter().enumerate() {
                    let r = max_r - i as f64 * step;
                    if r < 27.0 {
                        continue;
                    }
                    self.ring(center, r, 0.55, format_args!("opacity=\"0.42\""));
                    if tokens.is_empty() {
                        self.place((cx, cy - r), 0.0);
                        self.path(
                            "M 0 -4 L 4 0 L 0 4 L -4 0 Z",
                            1.1,
                            format_args!("stroke=\"currentColor\""),
                        );
                        self.end_group();
                    } else {
                        self.arc_tokens(
                            Arc::new(center, r, -PI * 0.72, PI * 0.72),
                            tokens,
                            8.2,
                            None,
                            1.45,
                        );
                    }
                }
            }
            DrawCmd::RimMedallion {
                cx,
                cy,
                r,
                ref tokens,
                is_public,
                ..
            } => {
                self.group(format_args!("color=\"{DISC_INK}\""));
                let dash = if is_public {
                    ""
                } else {
                    "stroke-dasharray=\"4 3\""
                };
                self.ring((cx, cy), r, 1.6, format_args!("fill=\"{disc}\" {dash}"));
                self.ring((cx, cy), r - 4.0, 0.75, format_args!(""));
                let count = tokens.len().min(3);
                for (i, token) in tokens.iter().take(count).enumerate() {
                    self.token(
                        token,
                        (cx + (i as f64 - (count - 1) as f64 / 2.0) * 8.5, cy),
                        0.0,
                        9.5,
                        1.65,
                    );
                }
                self.end_group();
            }
            DrawCmd::ArcRunes {
                cx,
                cy,
                r,
                start_angle,
                end_angle,
                ref tokens,
                ..
            } => {
                let style = if kind == PlaneKind::Interface {
                    ""
                } else {
                    "color=\"#f4f7ff\""
                };
                self.group(format_args!("{style}"));
                self.arc_tokens(
                    Arc::new((cx, cy), r, start_angle, end_angle),
                    tokens,
                    9.5,
                    None,
                    1.45,
                );
                self.end_group();
            }
        }
    }

    fn sector(
        &mut self,
        arc: Arc,
        inner: f64,
        outer: f64,
        error: bool,
        header: bool,
        divider: bool,
    ) {
        let Arc {
            center, start, end, ..
        } = arc;
        let full = (end - start).abs() >= TAU - 0.003;
        let opacity = if error { 0.18 } else { 0.06 };
        if full {
            if error || header {
                self.ring(
                    center,
                    arc.radius,
                    outer - inner,
                    format_args!("stroke-opacity=\"{opacity}\""),
                );
            }
            if error {
                for r in [inner, outer] {
                    self.ring(center, r, 1.9, format_args!(""));
                }
            }
        } else if error || header {
            let mut path = Arc {
                radius: outer,
                ..arc
            }
            .path();
            let (x, y) = polar(center, inner, end);
            write!(path, " L {x:.3} {y:.3}").unwrap();
            Arc::new(center, inner, end, start).append_to(&mut path);
            path.push_str(" Z");
            if error {
                self.path(
                    &path,
                    1.9,
                    format_args!(
                        "fill=\"{ERROR_INK}\" fill-opacity=\"{opacity}\" stroke=\"{ERROR_INK}\""
                    ),
                );
            } else {
                self.path(
                    &path,
                    0.0,
                    format_args!("fill=\"currentColor\" fill-opacity=\"{opacity}\""),
                );
            }
        }
        if header && !full && outer - inner > 6.4 {
            for radius in [inner + 3.2, outer - 3.2] {
                self.path(
                    &Arc { radius, ..arc }.path(),
                    0.9,
                    format_args!("stroke=\"currentColor\" opacity=\"0.48\""),
                );
            }
        }
        if divider && !full {
            self.line(
                polar(center, inner, start),
                polar(center, outer, start),
                0.95,
                format_args!("opacity=\"0.8\""),
            );
        }
    }

    fn tail(&mut self, arc: Arc, band_height: f64) {
        let span = arc.end - arc.start;
        if span <= 0.04 {
            return;
        }
        let surface = self.surface;
        self.group(format_args!("opacity=\"0.34\""));
        if span >= PI * 1.99 {
            self.ring(
                arc.center,
                arc.radius,
                0.8,
                format_args!("stroke-dasharray=\"2 5\""),
            );
        } else {
            self.path(
                &arc.path(),
                0.8,
                format_args!("stroke=\"currentColor\" stroke-dasharray=\"2 5\""),
            );
        }
        let tick_count = ((span * arc.radius / 11.0) as usize).max(2);
        let mut ticks = String::new();
        for i in 1..tick_count {
            let angle = arc.start + i as f64 / tick_count as f64 * span;
            let major = i % 5 == 0;
            let half = band_height * if major { 0.24 } else { 0.12 };
            append_tick(&mut ticks, arc.center, arc.radius, half, angle);
        }
        self.path(&ticks, 0.75, format_args!("stroke=\"currentColor\""));
        for i in (5..tick_count).step_by(5) {
            let angle = arc.start + i as f64 / tick_count as f64 * span;
            self.place(
                polar(arc.center, arc.radius, angle),
                angle.to_degrees() + 90.0,
            );
            self.path(
                "M 0 -3.2 L 2.2 0 L 0 3.2 L -2.2 0 Z",
                0.85,
                format_args!("fill=\"{surface}\" stroke=\"currentColor\""),
            );
            self.end_group();
        }
        self.end_group();
    }

    fn deployment(&mut self, scene: &DeploymentScene) {
        let center = (scene.center_x, scene.center_y);
        let (surface, grand_band) = (self.surface, self.grand_band);
        self.title(&scene.project_name);
        self.grand_ring(scene, center);

        for crown in &scene.crown_arcs {
            if crown.end_angle - crown.start_angle > 0.01 {
                let arc = Arc::new(
                    (crown.cx, crown.cy),
                    crown.orbit_r,
                    crown.start_angle,
                    crown.end_angle,
                );
                self.path(
                    &arc.path(),
                    1.45,
                    format_args!(
                        "stroke=\"currentColor\" stroke-dasharray=\"6 6\" opacity=\"0.72\""
                    ),
                );
            }
        }
        for orbit in &scene.orbit_rings {
            let dash = if orbit.dashed {
                "stroke-dasharray=\"4 6\""
            } else {
                ""
            };
            self.ring(
                center,
                orbit.r,
                orbit.stroke_width,
                format_args!("opacity=\"{}\" {dash}", orbit.opacity),
            );
        }
        for edge in &scene.polygon_edges {
            let from = (edge.x1, edge.y1);
            let to = (edge.x2, edge.y2);
            let normal = normal(from, to);
            let (w, width, opacity) = if edge.is_thick {
                (7.5, 1.85, 0.88)
            } else {
                (3.2, 1.0, 0.56)
            };
            for side in [w, -w] {
                self.line(
                    offset(from, normal, side),
                    offset(to, normal, side),
                    width,
                    format_args!("opacity=\"{opacity}\""),
                );
            }
            if edge.is_thick {
                self.line(
                    from,
                    to,
                    0.7,
                    format_args!("stroke-dasharray=\"3 5\" opacity=\"0.45\""),
                );
            }
        }
        for link in &scene.links {
            self.link(link);
        }
        for orb in &scene.aux_orbs {
            let center = (orb.cx, orb.cy);
            let large = orb.r > 20.0;
            self.ring(
                center,
                orb.r,
                if large { 2.2 } else { 1.4 },
                format_args!("fill=\"{grand_band}\""),
            );
            self.group(format_args!("color=\"{DISC_INK}\""));
            if large {
                self.ring(center, orb.r - 5.5, 0.9, format_args!("opacity=\"0.8\""));
            }
            self.inline_tokens(
                center,
                &orb.tokens,
                orb.r * 1.45,
                if large { 11.0 } else { 9.0 },
                1.5,
            );
            self.end_group();
        }
        for node in &scene.nodes {
            let (x, y) = (node.cx, node.cy);
            self.ring(
                (x, y),
                node.radius,
                if node.is_entry { 2.6 } else { 1.6 },
                format_args!("fill=\"{surface}\""),
            );
            self.group(format_args!(
                "transform=\"translate({x:.3} {y:.3}) scale({:.6}) translate({:.3} {:.3})\"",
                node.scale, -node.scene.center_x, -node.scene.center_y
            ));
            self.transform.translate((x, y));
            self.transform.scale *= node.scale;
            self.transform
                .translate((-node.scene.center_x, -node.scene.center_y));
            self.class(&node.scene);
            self.end_group();
        }
    }

    fn grand_ring(&mut self, scene: &DeploymentScene, center: Point) {
        let (inner, outer) = (scene.grand_r_inner, scene.grand_r_outer);
        let mid = (inner + outer) / 2.0;
        let grand_band = self.grand_band;
        self.hatches(
            center,
            outer + 14.0,
            180,
            1.05,
            format_args!("stroke=\"currentColor\" opacity=\"0.7\""),
        );
        self.ring(center, outer + 22.0, 1.1, format_args!("opacity=\"0.62\""));
        self.circle(
            center,
            mid,
            outer - inner,
            format_args!("stroke=\"{grand_band}\""),
        );
        self.ring(center, outer, 3.2, format_args!(""));
        self.ring(center, inner, 2.4, format_args!(""));
        self.ring(
            center,
            inner - 9.0,
            0.95,
            format_args!("stroke-dasharray=\"3 5\" opacity=\"0.72\""),
        );

        if !scene.grand_banner_tokens.is_empty() {
            let mut unit = vec![GlyphToken {
                key: "sep.section".into(),
                kind: GlyphKind::Keyword,
                plain: "❖".into(),
                uppercase: false,
            }];
            unit.extend(encode_word(" "));
            unit.extend_from_slice(&scene.grand_banner_tokens);
            unit.extend(encode_word(" "));
            let reps = (TAU * mid / (unit.len() as f64 * 16.5).max(200.0))
                .round()
                .clamp(2.0, 6.0) as usize;
            let count = unit.len() * reps;
            self.group(format_args!("color=\"{DISC_INK}\""));
            for (i, token) in unit.iter().cycle().take(count).enumerate() {
                if token.kind != GlyphKind::Space {
                    let angle = -PI / 2.0 + i as f64 / count as f64 * TAU;
                    let (size, width) = if token.key == "sep.section" {
                        (22.0, 1.7)
                    } else {
                        (14.5, 1.5)
                    };
                    self.token(
                        token,
                        polar(center, mid, angle),
                        angle.to_degrees() + 90.0,
                        size,
                        width,
                    );
                }
            }
            self.end_group();
        }

        let surface = self.surface;
        for &angle in &scene.grand_rim_angles {
            let seal = polar(center, mid, angle);
            let points: Vec<_> = (0..16)
                .map(|i| {
                    let radius = if i % 2 == 0 { 18.0 } else { 7.0 };
                    polar(seal, radius, i as f64 / 16.0 * TAU - PI / 2.0)
                })
                .collect();
            self.ring(seal, 25.0, 2.0, format_args!("fill=\"{surface}\""));
            self.ring(seal, 21.0, 0.9, format_args!(""));
            self.polygon(
                &points,
                1.1,
                format_args!("fill=\"currentColor\" fill-opacity=\"0.18\" stroke=\"currentColor\""),
            );
            self.circle(seal, 4.0, 0.0, format_args!("fill=\"currentColor\""));
        }
    }

    fn link(&mut self, link: &DeployLink) {
        let from = (link.x1, link.y1);
        let to = (link.x2, link.y2);
        let control = (link.ctrl_x, link.ctrl_y);
        let surface = self.surface;
        let extends = link.kind == "extends";
        let opacity = if extends { 1.0 } else { 0.72 };
        self.group(format_args!("opacity=\"{opacity}\""));
        if extends {
            let normal = normal(from, to);
            let points = [
                offset(from, normal, 8.5),
                offset(to, normal, 8.5),
                offset(to, normal, -8.5),
                offset(from, normal, -8.5),
            ];
            self.polygon(
                &points,
                0.0,
                format_args!("fill=\"{surface}\" fill-opacity=\"0.9\""),
            );
            self.line(points[0], points[1], 2.0, format_args!(""));
            self.line(points[3], points[2], 2.0, format_args!(""));
        } else {
            let path = format!(
                "M {:.3} {:.3} Q {:.3} {:.3} {:.3} {:.3}",
                from.0, from.1, control.0, control.1, to.0, to.1
            );
            self.path(
                &path,
                14.0,
                format_args!("stroke=\"{surface}\" stroke-opacity=\"0.78\""),
            );
            self.path(&path, 1.4, format_args!("stroke=\"currentColor\""));
            self.path(
                &path,
                0.85,
                format_args!("stroke=\"currentColor\" stroke-dasharray=\"3 4\" opacity=\"0.75\""),
            );
        }
        let visible = link.tokens.iter().filter(|t| t.kind != GlyphKind::Space);
        let count = visible.clone().count();
        for (i, token) in visible.enumerate() {
            let t = 0.22 + centered_index(i, count) * 0.56;
            let (a, b) = (lerp(from, control, t), lerp(control, to, t));
            let angle = (b.1 - a.1).atan2(b.0 - a.0).to_degrees();
            let upright = if angle.abs() > 90.0 {
                angle + 180.0
            } else {
                angle
            };
            self.token(token, lerp(a, b, t), upright, 9.5, 1.45);
        }
        self.end_group();
    }
}

fn weight(token: &GlyphToken) -> f64 {
    match token.kind {
        GlyphKind::Space => 0.46,
        GlyphKind::Operator | GlyphKind::Keyword => 1.72,
        GlyphKind::Punct => 0.82,
        _ => 0.96,
    }
}

fn centered_index(index: usize, count: usize) -> f64 {
    if count == 1 {
        0.5
    } else {
        index as f64 / (count - 1) as f64
    }
}

fn append_tick(path: &mut String, center: Point, r: f64, half: f64, angle: f64) {
    let (x1, y1) = polar(center, r - half, angle);
    let (x2, y2) = polar(center, r + half, angle);
    write!(path, "M{x1:.3} {y1:.3}L{x2:.3} {y2:.3} ").unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deploy::build_deployment_scene;
    use crate::layout::build_class_scene;
    use crate::presets::builtin_project_presets;

    fn showcase() -> GrimoireProject {
        builtin_project_presets()
            .into_iter()
            .find(|preset| preset.id == "v03_showcase")
            .unwrap()
            .project
    }

    fn assert_svg(svg: &str, palette: &[&str]) {
        assert!(svg.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" "));
        assert!(svg.ends_with("</svg>\n"));
        assert!(svg.contains("<path d=\"M8 21V3 M8 5L17 9.5 M8 11L17 15.5\""));
        for color in palette {
            assert!(svg.contains(color), "missing palette color {color}");
        }

        // Check the nesting of the elements emitted by the SVG writer.
        let mut elements = Vec::new();
        for fragment in svg.split('<').skip(2) {
            let (tag, _) = fragment.split_once('>').expect("unterminated SVG tag");
            if let Some(name) = tag.strip_prefix('/') {
                assert_eq!(elements.pop(), Some(name));
            } else if !tag.ends_with('/') {
                elements.push(tag.split_ascii_whitespace().next().unwrap());
            }
        }
        assert!(elements.is_empty());
    }

    fn assert_tight_viewport(svg: &str, bounds: Bounds) {
        let (header, body) = svg
            .split_once(">\n<svg ")
            .unwrap()
            .1
            .split_once(">\n")
            .unwrap();
        let view_box = header
            .split_once("viewBox=\"")
            .unwrap()
            .1
            .split_once('"')
            .unwrap()
            .0;
        let (x, y, width, height) = parse_view_box(view_box).unwrap();
        assert!(header.contains(&format!("width=\"{width}\" height=\"{height}\"")));
        assert!(body.contains(&format!(
            "<rect x=\"{x}\" y=\"{y}\" width=\"{width}\" height=\"{height}\""
        )));
        for gap in [
            bounds.min.0 - x,
            bounds.min.1 - y,
            x + width - bounds.max.0,
            y + height - bounds.max.1,
        ] {
            assert!((19.99..=24.0).contains(&gap), "viewport margin is {gap}");
        }
    }

    fn include_medallions(bounds: &mut Bounds, scene: &ClassScene, transform: Transform) {
        let mut found = false;
        for cmd in &scene.commands {
            if let DrawCmd::RimMedallion { cx, cy, r, .. } = *cmd {
                bounds.include(transform.point((cx, cy)), (r + 0.8) * transform.scale);
                found = true;
            }
        }
        assert!(found);
    }

    #[test]
    fn renders_showcase_class_in_both_palettes() {
        let scene = build_class_scene(&showcase(), "showcase/Student.magie");
        let mut bounds = Bounds::default();
        for cmd in &scene.commands {
            if let DrawCmd::Ring {
                cx,
                cy,
                r,
                style: RingStyle::HatchedScale,
                ..
            } = *cmd
            {
                bounds.include((cx, cy), r + 4.4);
            }
        }
        include_medallions(&mut bounds, &scene, Transform::default());
        for (light, colors) in [
            (false, ["#05070b", "#f2f6ff", "#060911"]),
            (true, ["#f7f6f2", "#101218", "#141720"]),
        ] {
            let svg = render_class_scene_svg(&scene, light, None).unwrap();
            assert_svg(&svg, &colors);
            assert_tight_viewport(&svg, bounds);
            assert!(svg.contains(DISC_INK));
            assert!(svg.contains("<title>Student</title>"));
        }
    }

    #[test]
    fn renders_showcase_deployment_in_both_palettes() {
        let scene = build_deployment_scene(&showcase());
        let mut bounds = Bounds::default();
        bounds.include(
            (scene.center_x, scene.center_y),
            scene.grand_r_outer + 22.55,
        );
        let child = scene.nodes.iter().find(|node| node.depth >= 2).unwrap();
        assert!((child.cx - scene.center_x).hypot(child.cy - scene.center_y) > scene.grand_r_outer);
        for node in &scene.nodes {
            bounds.include(
                (node.cx, node.cy),
                node.radius + if node.is_entry { 1.3 } else { 0.8 },
            );
        }
        let mut transform = Transform {
            origin: (child.cx, child.cy),
            scale: child.scale,
            ..Transform::default()
        };
        transform.translate((-child.scene.center_x, -child.scene.center_y));
        include_medallions(&mut bounds, &child.scene, transform);
        for (light, colors) in [
            (false, ["#05070b", "#f2f6ff", "#060911"]),
            (true, ["#f7f6f2", "#101218", "#141720"]),
        ] {
            let svg = render_deployment_scene_svg(&scene, light, None).unwrap();
            assert_svg(&svg, &colors);
            assert_tight_viewport(&svg, bounds);
            assert!(svg.contains(DISC_INK));
            assert_eq!(svg.matches(") scale(").count(), scene.nodes.len());
            for node in &scene.nodes {
                assert!(svg.contains(&format!("<title>{}</title>", node.class_name)));
            }
        }
    }

    #[test]
    fn round_trips_project_payload() {
        let mut project = showcase();
        project.name = "学校の術式「<List<People>>」".into();
        let scene = build_deployment_scene(&project);
        let svg = render_deployment_scene_svg_with_payload(&scene, &project, false, None).unwrap();
        assert!(svg.lines().nth(2).unwrap().starts_with(
            "<metadata id=\"magie-payload\" data-magie-version=\"1\" data-magie-scope=\"project\">"
        ));
        assert_eq!(
            extract_svg_payload(&svg).unwrap(),
            SvgPayload::Project { project }
        );
    }

    #[test]
    fn round_trips_class_payload_with_reformatted_metadata() {
        let project = showcase();
        let class_file = project
            .files
            .iter()
            .find(|file| file.class_name == "Student")
            .unwrap();
        let scene = build_class_scene(&project, &class_file.id);
        let svg = render_class_scene_svg_with_payload(&scene, class_file, true, None).unwrap();
        let metadata = svg.lines().nth(2).unwrap();
        let body = metadata
            .strip_prefix("<metadata id=\"magie-payload\" data-magie-version=\"1\" data-magie-scope=\"class\">")
            .unwrap()
            .strip_suffix("</metadata>")
            .unwrap();
        let (first, rest) = body.split_at(12);
        let reformatted = format!(
            "<metadata data-id='magie-payload'>ignored</metadata>\n\
             <!-- <metadata id='magie-payload'>ignored</metadata> -->\n\
             <metadata other='x>y' data-magie-scope='class'\n id = \"magie-payload\" >\n\t{first}\r\n {rest}\n</metadata >"
        );
        let expected = SvgPayload::Class {
            class_file: class_file.clone(),
        };
        assert_eq!(extract_svg_payload(&svg).unwrap(), expected);
        assert_eq!(
            extract_svg_payload(&svg.replace(metadata, &reformatted)).unwrap(),
            expected
        );
    }

    #[test]
    fn rejects_missing_and_invalid_payloads() {
        assert!(
            extract_svg_payload("<svg><metadata id='other'>example</metadata></svg>")
                .unwrap_err()
                .contains("埋め込まれていません")
        );
        for (version, body, message) in [
            ("1", "AA?=", "Base64"),
            ("1", "Zh==", "Base64"),
            ("1", "//8=", "UTF-8"),
            ("1", "bm90IGpzb24=", "JSON"),
            ("2", "e30=", "バージョン（2）"),
        ] {
            let svg = format!(
                "<svg><metadata data-magie-version='{version}' id='magie-payload'>{body}</metadata></svg>"
            );
            assert!(extract_svg_payload(&svg).unwrap_err().contains(message));
        }
        assert!(
            extract_svg_payload("<svg><metadata id='magie-payload'>e30=</svg>")
                .unwrap_err()
                .contains("metadata の形式が不正")
        );
    }

    #[test]
    fn base64_matches_rfc_4648_vectors() {
        for (plain, encoded) in [(b"f".as_slice(), "Zg=="), (b"fo", "Zm8="), (b"foo", "Zm9v")] {
            assert_eq!(encode_base64(plain), encoded);
            assert_eq!(decode_base64(encoded).unwrap(), plain);
        }
    }

    #[test]
    fn custom_glyphs_and_fallback_text_are_xml_escaped() {
        let mut scene = build_class_scene(&showcase(), "showcase/Student.magie");
        for cmd in &mut scene.commands {
            if let DrawCmd::CoreEmblem { name_tokens, .. } = cmd {
                name_tokens.push(GlyphToken {
                    key: "missing".into(),
                    kind: GlyphKind::Rune,
                    plain: "<&>\"'".into(),
                    uppercase: false,
                });
            }
        }
        let pack = r#"{
            "defaultViewBox": "1 2 30 30",
            "glyphs": {"rune.s": {"path": "M0 0L10 10", "scale": 1.25}}
        }"#;
        let svg = render_class_scene_svg(&scene, false, Some(pack)).unwrap();
        assert!(svg.contains("<path d=\"M0 0L10 10\""));
        assert!(svg.contains("viewBox=\"1 2 30 30\""));
        assert!(svg.contains("&lt;&amp;&gt;&quot;&apos;"));
        assert!(render_class_scene_svg(&scene, false, Some("{")).is_err());
    }
}
