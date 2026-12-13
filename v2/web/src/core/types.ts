export type Visibility = 'public' | 'private';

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

export interface MethodDef {
  id: string;
  name: string;
  return_type: string;
  params: ParamDef[];
  visibility: Visibility;
  is_static: boolean;
  body: string[];
}

export interface ClassFile {
  id: string;
  package: string;
  class_name: string;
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
      summary: string;
      seed: number;
      has_invariants: boolean;
    }
  | {
      cmd: 'hex_edge';
      id: string;
      zone_id: string;
      x1: number;
      y1: number;
      x2: number;
      y2: number;
      ribbon_half_width: number;
      is_thick_ribbon: boolean;
      tokens: GlyphToken[];
      plain_text: string;
      jump_class?: string | null;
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
  commands: DrawCmd[];
  zones: ZoneHitbox[];
}

export interface Diagnostic {
  file_id: string;
  zone_id: string;
  severity: string;
  message: string;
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
