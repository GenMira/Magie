export type Visibility = 'public' | 'private';
export type PlaneKind = 'class' | 'interface' | 'enum';

export interface ImportEntry {
  id: string;
  target: string;
  is_stdlib: boolean;
}

export interface InvariantDef {
  id: string;
  expr: string;
  message: string;
}

export interface FieldDef {
  id: string;
  name: string;
  ty: string;
  visibility: Visibility;
  default_expr?: string | null;
}

export interface StructMember {
  name: string;
  ty: string;
  default_expr?: string | null;
}

export interface StructDef {
  id: string;
  name: string;
  members: StructMember[];
}

export interface ParamDef {
  name: string;
  ty: string;
}

export interface ConstructorDef {
  id: string;
  params: ParamDef[];
  body: string[];
}

export interface MethodLineError {
  line: number;
  body_index: number;
  zone_id: string;
  text: string;
  message: string;
}

export interface MethodDef {
  id: string;
  name: string;
  return_type: string;
  params: ParamDef[];
  visibility: Visibility;
  is_static: boolean;
  receiver_name?: string | null;
  annotations?: string[];
  is_expr_body?: boolean;
  return_types?: string[];
  source_start_line?: number;
  line_map?: number[];
  parse_errors?: MethodLineError[];
  body: string[];
}

export interface MethodsBufferParseResult {
  methods: MethodDef[];
  errors: MethodLineError[];
}

export interface ClassFile {
  id: string;
  package: string;
  class_name: string;
  kind?: PlaneKind;
  enum_variants?: string[];
  methods_source?: string | null;
  is_entry: boolean;
  summary: string;
  imports: ImportEntry[];
  extends?: string | null;
  implements: string[];
  invariants: InvariantDef[];
  fields: FieldDef[];
  structs: StructDef[];
  constructor?: ConstructorDef | null;
  methods: MethodDef[];
}

export interface GrimoireProject {
  name: string;
  entry_class: string;
  files: ClassFile[];
}

export interface LoadedProject {
  project: GrimoireProject;
  diagnostics: Diagnostic[];
}

export interface ExamplePresetMeta {
  id: string;
  title: string;
  description: string;
  projectName: string;
  dir: string;
  files: string[];
}

export type SvgPayload =
  | { scope: 'project'; project: GrimoireProject }
  | { scope: 'class'; class_file: ClassFile };

export interface ProjectPreset {
  id: string;
  title: string;
  description: string;
  project: GrimoireProject;
}

export interface GlyphToken {
  key: string;
  kind: 'rune' | 'digit' | 'operator' | 'keyword' | 'punct' | 'string_body' | 'space';
  plain: string;
  uppercase?: boolean;
}

export type ZoneKind =
  | 'core_class'
  | 'invariant'
  | 'field'
  | 'moon_struct'
  | 'hex_import'
  | 'hex_package'
  | 'hex_extends'
  | 'constructor'
  | 'method'
  | 'method_line';

export interface ZoneHitbox {
  zone_id: string;
  kind: ZoneKind;
  label: string;
  plain_code: string;
  jump_class?: string | null;
}

export type RingStyle = 'solid' | 'double' | 'thick_band' | 'dotted' | 'hatched_scale';

export type DrawCmd =
  | {
      cmd: 'ring';
      id: string;
      zone_id: string;
      cx: number;
      cy: number;
      r: number;
      stroke_width: number;
      style: RingStyle;
      opacity: number;
      fill_core?: boolean;
    }
  | {
      cmd: 'core_emblem';
      id: string;
      zone_id: string;
      cx: number;
      cy: number;
      r: number;
      class_name: string;
      name_tokens: GlyphToken[];
      summary: string;
      seed: number;
      has_invariants: boolean;
      plane_kind?: PlaneKind;
    }
  | {
      cmd: 'hex_edge';
      id: string;
      zone_id: string;
      x1: number;
      y1: number;
      x2: number;
      y2: number;
      outer_x1: number;
      outer_y1: number;
      outer_x2: number;
      outer_y2: number;
      inner_x1: number;
      inner_y1: number;
      inner_x2: number;
      inner_y2: number;
      ribbon_half_width: number;
      is_thick_ribbon: boolean;
      tokens: GlyphToken[];
      plain_text: string;
      jump_class?: string | null;
      text_t_start?: number;
      text_t_end?: number;
    }
  | {
      cmd: 'dot_node';
      id: string;
      zone_id: string;
      cx: number;
      cy: number;
      r: number;
      filled: boolean;
      label: string;
    }
  | {
      cmd: 'arc_sector';
      id: string;
      zone_id: string;
      cx: number;
      cy: number;
      r_inner: number;
      r_outer: number;
      start_angle: number;
      end_angle: number;
      tokens: GlyphToken[];
      plain_text: string;
      badge: string;
      font_size?: number;
      is_section_header?: boolean;
      draw_start_divider?: boolean;
      is_error?: boolean;
      source_line?: number | null;
    }
  | {
      cmd: 'delimiter_glyph';
      id: string;
      zone_id: string;
      cx: number;
      cy: number;
      r_inner: number;
      r_outer: number;
      angle: number;
      glyph_key: string;
      is_major: boolean;
      size: number;
    }
  | {
      cmd: 'tail_arc';
      id: string;
      zone_id: string;
      cx: number;
      cy: number;
      r_inner: number;
      r_outer: number;
      start_angle: number;
      end_angle: number;
    }
  | {
      cmd: 'moon_struct';
      id: string;
      zone_id: string;
      cx: number;
      cy: number;
      r: number;
      name: string;
      title_tokens: GlyphToken[];
      member_lines: GlyphToken[][];
      plain_summary: string;
    }
  | {
      cmd: 'constructor_circle';
      id: string;
      zone_id: string;
      cx: number;
      cy: number;
      r: number;
      seal_tokens: GlyphToken[];
      header_tokens: GlyphToken[];
      line_arcs: Array<[string, GlyphToken[], string]>;
      plain_sig: string;
    }
  | {
      cmd: 'rim_medallion';
      id: string;
      zone_id: string;
      cx: number;
      cy: number;
      r: number;
      tokens: GlyphToken[];
      plain_label: string;
      is_public: boolean;
    }
  | {
      cmd: 'arc_runes';
      id: string;
      zone_id: string;
      cx: number;
      cy: number;
      r: number;
      start_angle: number;
      end_angle: number;
      tokens: GlyphToken[];
      plain_text: string;
    };

export interface ClassScene {
  width: number;
  height: number;
  center_x: number;
  center_y: number;
  class_name: string;
  package: string;
  plane_kind?: PlaneKind;
  commands: DrawCmd[];
  zones: ZoneHitbox[];
}

export interface Diagnostic {
  file_id: string;
  zone_id: string;
  severity: string;
  message: string;
  line?: number | null;
}

export interface TraceStep {
  step: number;
  file_id: string;
  zone_id: string;
  note: string;
}

export interface ExecResult {
  stdout: string;
  exit_code: number;
  mana_used: number;
  trace: TraceStep[];
  invariant_violation: string | null;
  error: string | null;
  backend?: string;
}

export interface LinePreview {
  ok: boolean;
  tokens: GlyphToken[];
  error: string | null;
}

export interface DeployClassNode {
  file_id: string;
  class_name: string;
  package: string;
  is_entry: boolean;
  depth: number;
  cx: number;
  cy: number;
  radius: number;
  scale: number;
  angle: number;
  scene: ClassScene;
}

export interface DeployAuxOrb {
  id: string;
  label: string;
  tokens: GlyphToken[];
  cx: number;
  cy: number;
  r: number;
  filled: boolean;
}

export interface DeployPolygonEdge {
  id: string;
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  is_star_backbone: boolean;
  is_thick: boolean;
}

export interface DeployLink {
  id: string;
  from_file_id: string;
  to_file_id: string;
  kind: 'extends' | 'uses' | string;
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  ctrl_x: number;
  ctrl_y: number;
  tokens: GlyphToken[];
  plain_label: string;
}

export interface DeployOrbitRing {
  id: string;
  r: number;
  stroke_width: number;
  dashed: boolean;
  opacity: number;
}

export interface DeployCrownArc {
  id: string;
  cx: number;
  cy: number;
  orbit_r: number;
  outer_r: number;
  anchor_r: number;
  start_angle: number;
  end_angle: number;
}

export interface DeploymentScene {
  width: number;
  height: number;
  center_x: number;
  center_y: number;
  project_name: string;
  grand_r_inner: number;
  grand_r_outer: number;
  grand_banner_tokens: GlyphToken[];
  grand_banner_plain: string;
  grand_rim_angles: number[];
  orbit_rings: DeployOrbitRing[];
  crown_arcs: DeployCrownArc[];
  polygon_edges: DeployPolygonEdge[];
  links: DeployLink[];
  nodes: DeployClassNode[];
  aux_orbs: DeployAuxOrb[];
}
