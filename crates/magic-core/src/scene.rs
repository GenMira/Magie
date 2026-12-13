use crate::ir::LinkKind;
use crate::rune::GlyphToken;
use serde::{Deserialize, Serialize};

/// Renderer-agnostic 2D scene graph produced by `magic-core`.
/// Any backend (SVG, Canvas2D, WebGPU, Skia, PDF) can render this verbatim.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Scene {
    pub width: f64,
    pub height: f64,
    pub center_x: f64,
    pub center_y: f64,
    pub commands: Vec<DrawCmd>,
    pub hitboxes: Vec<NodeHitbox>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeHitbox {
    pub place_id: String,
    pub kind: MedallionKind,
    pub cx: f64,
    pub cy: f64,
    pub r: f64,
    /// When this hitbox corresponds to a concentric ring-line row, stores the ring geometry
    /// so clicking anywhere on the ring selects this line like a text editor row.
    #[serde(default)]
    pub ring_cx: Option<f64>,
    #[serde(default)]
    pub ring_cy: Option<f64>,
    #[serde(default)]
    pub ring_r: Option<f64>,
    #[serde(default)]
    pub line_index: usize,
    #[serde(default)]
    pub parent_fn_id: String,
    #[serde(default)]
    pub is_empty: bool,
    #[serde(default)]
    pub role_badge: String,
    pub label: String,
    pub plain_code: String,
    pub draggable: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RingStyle {
    Solid,
    Double,
    Dashed,
    HatchedScale,
    GlowTrack,
    /// Blank concentric ring created by pressing Enter
    EmptyRow,
    /// Active code row ring (clickable full circumference)
    CodeRow,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MedallionKind {
    MainFunction,
    SatelliteFunction,
    ClassCircle,
    MethodCircle,
    ControlIf,
    ControlWhile,
    ControlFor,
    VariableCore,
    FieldCore,
    StatementNode,
    EmptySlot,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LinkStyle {
    /// Two narrow converging lines creating a celestial V-tangent ray (`魔法円２` signature look)
    TangentV,
    /// Parallel double-lined beam linking nodes across circles
    DoubleBeam,
    /// Hatched technical strut connecting concentric bands
    HatchedStrut,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BridgeStyle {
    /// Hatched radial jump strut connecting `if` -> `else if` -> `else` on adjacent concentric layers
    FalseJump,
    /// Double solid radial strut stepping inward into a multi-statement nested block
    TrueNest,
    /// Curved return arc looping back from the last ring of a loop to its loop gate circle
    LoopReturn,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ArcDecorStyle {
    /// Fine astrolabe degree-scale ticks filling unused arc space on a concentric ring
    HatchedArc,
    /// Delicate double parallel framing rails enclosing a rune spell band
    DoubleTrackRails,
    /// Dotted celestial constellation beads along a spare arc
    BeadedArc,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum DrawCmd {
    /// Concentric or eccentric structural circle / clickable line-row orbit
    Ring {
        id: String,
        owner_id: String,
        cx: f64,
        cy: f64,
        r: f64,
        stroke_width: f64,
        style: RingStyle,
        #[serde(default)]
        opacity: f64,
        #[serde(default)]
        clickable: bool,
        #[serde(default)]
        line_number: Option<usize>,
    },
    /// Medallion (filled dark disk + intricate rim) representing a place node or on-orbit loop gate
    Medallion {
        id: String,
        owner_id: String,
        cx: f64,
        cy: f64,
        r: f64,
        kind: MedallionKind,
        title_tokens: Vec<GlyphToken>,
        plain_title: String,
        plain_code: String,
    },
    /// Runes and oversized operator glyphs inscribed along a circular arc track
    ArcBand {
        id: String,
        owner_id: String,
        cx: f64,
        cy: f64,
        r: f64,
        start_angle: f64,
        end_angle: f64,
        tokens: Vec<GlyphToken>,
        plain_text: String,
    },
    /// Standalone abstract glyph (operator sigil, crest ornament, planetary emblem)
    Glyph {
        id: String,
        owner_id: String,
        key: String,
        x: f64,
        y: f64,
        size: f64,
        angle: f64,
        plain_label: String,
    },
    /// Radial jump bridge or loop-return connector between concentric layers
    RadialBridge {
        id: String,
        owner_id: String,
        cx: f64,
        cy: f64,
        r_outer: f64,
        r_inner: f64,
        angle: f64,
        style: BridgeStyle,
        label: String,
    },
    /// Boundary-crossing Bigraph link edge rendered as V-tangent, double beam, or hatched strut
    LineLink {
        id: String,
        from_id: String,
        to_id: String,
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        r_from: f64,
        r_to: f64,
        style: LinkStyle,
        kind: LinkKind,
        label: String,
    },
    /// Decorative geometric arc fill (hatched degree scale, double track rails, beaded arc)
    /// used in Approach 2 (dense layout) to give every concentric ring rich `魔法円２` density.
    ArcDecor {
        id: String,
        owner_id: String,
        cx: f64,
        cy: f64,
        r: f64,
        start_angle: f64,
        end_angle: f64,
        style: ArcDecorStyle,
        opacity: f64,
    },
    /// A single ruled-notebook slot occupying an angular sector of a concentric ring (V3 layout).
    /// Supports per-slot click selection, translucent lane highlight, radial dividers, and empty outer slots.
    ArcSlot {
        id: String,
        owner_id: String,
        cx: f64,
        cy: f64,
        r: f64,
        band_half: f64,
        start_angle: f64,
        end_angle: f64,
        slot_number: Option<usize>,
        is_empty: bool,
        /// True for unoccupied tail slots on the outermost ring (clicking appends a new line at end).
        is_tail_spare: bool,
        /// Anchor PlaceId to append after when clicking a tail spare slot.
        append_anchor_id: Option<String>,
    },
    /// Free-floating marginalia runes outside the main perimeter (includes & comments)
    MarginNote {
        id: String,
        x: f64,
        y: f64,
        lines: Vec<Vec<GlyphToken>>,
        plain_lines: Vec<String>,
    },
}
