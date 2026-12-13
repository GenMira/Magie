use crate::rune::GlyphToken;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ZoneKind {
    CoreClass,
    Invariant,
    Field,
    MoonStruct,
    HexImport,
    HexPackage,
    HexExtends,
    Constructor,
    Method,
    MethodLine,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ZoneHitbox {
    pub zone_id: String,
    pub kind: ZoneKind,
    pub label: String,
    pub plain_code: String,
    /// When clicking an `import` or `extends` hexagram edge, jumps straight to that class file tab!
    #[serde(default)]
    pub jump_class: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassScene {
    pub width: f64,
    pub height: f64,
    pub center_x: f64,
    pub center_y: f64,
    pub class_name: String,
    pub package: String,
    pub commands: Vec<DrawCmd>,
    pub zones: Vec<ZoneHitbox>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RingStyle {
    Solid,
    Double,
    ThickBand,
    Dotted,
    HatchedScale,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum DrawCmd {
    /// Concentric structural circle
    Ring {
        id: String,
        zone_id: String,
        cx: f64,
        cy: f64,
        r: f64,
        stroke_width: f64,
        style: RingStyle,
        opacity: f64,
        #[serde(default)]
        fill_core: bool,
    },
    /// Central class identity emblem (deterministic sacred geometry generated from class signature)
    CoreEmblem {
        id: String,
        zone_id: String,
        cx: f64,
        cy: f64,
        r: f64,
        class_name: String,
        summary: String,
        seed: u32,
        has_invariants: bool,
    },
    /// Straight ribbon edge of the circumscribed/inscribed Hexagram (package / import / extends)
    HexEdge {
        id: String,
        zone_id: String,
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        ribbon_half_width: f64,
        is_thick_ribbon: bool,
        tokens: Vec<GlyphToken>,
        plain_text: String,
        #[serde(default)]
        jump_class: Option<String>,
    },
    /// Small solid/ring dot at hexagram vertices or intersections
    DotNode {
        id: String,
        zone_id: String,
        cx: f64,
        cy: f64,
        r: f64,
        filled: bool,
        #[serde(default)]
        label: String,
    },
    /// Clickable ruled arc sector (used on Intermediate Ring for fields & Outermost Ring for methods)
    ArcSector {
        id: String,
        zone_id: String,
        cx: f64,
        cy: f64,
        r_inner: f64,
        r_outer: f64,
        start_angle: f64,
        end_angle: f64,
        tokens: Vec<GlyphToken>,
        plain_text: String,
        badge: String,
    },
    /// Moon medallion sitting on the Intermediate Ring ("副円の月") representing a nested struct
    MoonStruct {
        id: String,
        zone_id: String,
        cx: f64,
        cy: f64,
        r: f64,
        name: String,
        title_tokens: Vec<GlyphToken>,
        member_lines: Vec<Vec<GlyphToken>>,
        plain_summary: String,
    },
    /// Large off-center spanning circle ("小円") bridging from the Main/Intermediate zone to the Outermost Ring for Constructor
    ConstructorCircle {
        id: String,
        zone_id: String,
        cx: f64,
        cy: f64,
        r: f64,
        header_tokens: Vec<GlyphToken>,
        line_arcs: Vec<(String, Vec<GlyphToken>, String)>,
        plain_sig: String,
    },
    /// Small decorative/API medallion attached to the outer rim of the Outermost Ring (SKIMA signature detail)
    RimMedallion {
        id: String,
        zone_id: String,
        cx: f64,
        cy: f64,
        r: f64,
        tokens: Vec<GlyphToken>,
        plain_label: String,
        is_public: bool,
    },
    /// Circular rune band (e.g., invariants around the central core or method header arc)
    ArcRunes {
        id: String,
        zone_id: String,
        cx: f64,
        cy: f64,
        r: f64,
        start_angle: f64,
        end_angle: f64,
        tokens: Vec<GlyphToken>,
        plain_text: String,
    },
}
