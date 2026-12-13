export interface ManualOffset {
  dx: number;
  dy: number;
}

export interface LinkEdge {
  id: string;
  from: string;
  to: string;
  kind: 'DataRef' | 'DataWrite' | 'Call' | 'MethodCall' | 'TypeRef';
  label: string;
}

export interface Program {
  name: string;
  includes: string[];
  notes: string[];
  classes: Array<{
    id: string;
    name: string;
    fields: Array<{ id: string; name: string; ty: unknown }>;
    methods: Array<{ id: string; name: string; body: unknown[] }>;
  }>;
  functions: Array<{
    id: string;
    name: string;
    body: unknown[];
  }>;
  links: LinkEdge[];
  placements: Record<string, ManualOffset>;
}

export interface PresetInfo {
  id: string;
  title: string;
  description: string;
  program: Program;
}

export interface GlyphToken {
  key: string;
  kind: 'rune' | 'digit' | 'operator' | 'keyword' | 'punct' | 'string_body' | 'space';
  plain: string;
  uppercase?: boolean;
}

export type MedallionKind =
  | 'main_function'
  | 'satellite_function'
  | 'class_circle'
  | 'method_circle'
  | 'control_if'
  | 'control_while'
  | 'control_for'
  | 'variable_core'
  | 'field_core'
  | 'statement_node'
  | 'empty_slot';

export type RingStyle =
  | 'solid'
  | 'double'
  | 'dashed'
  | 'hatched_scale'
  | 'glow_track'
  | 'empty_row'
  | 'code_row';

export type LinkStyle = 'tangent_v' | 'double_beam' | 'hatched_strut';
export type BridgeStyle = 'false_jump' | 'true_nest' | 'loop_return';
export type ArcDecorStyle = 'hatched_arc' | 'double_track_rails' | 'beaded_arc';

export type DrawCmd =
  | {
      cmd: 'ring';
      id: string;
      owner_id: string;
      cx: number;
      cy: number;
      r: number;
      stroke_width: number;
      style: RingStyle;
      opacity: number;
      clickable?: boolean;
      line_number?: number | null;
    }
  | {
      cmd: 'medallion';
      id: string;
      owner_id: string;
      cx: number;
      cy: number;
      r: number;
      kind: MedallionKind;
      title_tokens: GlyphToken[];
      plain_title: string;
      plain_code: string;
    }
  | {
      cmd: 'arc_band';
      id: string;
      owner_id: string;
      cx: number;
      cy: number;
      r: number;
      start_angle: number;
      end_angle: number;
      tokens: GlyphToken[];
      plain_text: string;
    }
  | {
      cmd: 'glyph';
      id: string;
      owner_id: string;
      key: string;
      x: number;
      y: number;
      size: number;
      angle: number;
      plain_label: string;
    }
  | {
      cmd: 'radial_bridge';
      id: string;
      owner_id: string;
      cx: number;
      cy: number;
      r_outer: number;
      r_inner: number;
      angle: number;
      style: BridgeStyle;
      label: string;
    }
  | {
      cmd: 'line_link';
      id: string;
      from_id: string;
      to_id: string;
      x1: number;
      y1: number;
      x2: number;
      y2: number;
      r_from: number;
      r_to: number;
      style: LinkStyle;
      kind: LinkEdge['kind'];
      label: string;
    }
  | {
      cmd: 'arc_decor';
      id: string;
      owner_id: string;
      cx: number;
      cy: number;
      r: number;
      start_angle: number;
      end_angle: number;
      style: ArcDecorStyle;
      opacity: number;
    }
  | {
      cmd: 'arc_slot';
      id: string;
      owner_id: string;
      cx: number;
      cy: number;
      r: number;
      band_half: number;
      start_angle: number;
      end_angle: number;
      slot_number?: number | null;
      is_empty: boolean;
      is_tail_spare: boolean;
      append_anchor_id?: string | null;
    }
  | {
      cmd: 'margin_note';
      id: string;
      x: number;
      y: number;
      lines: GlyphToken[][];
      plain_lines: string[];
    };

export interface NodeHitbox {
  place_id: string;
  kind: MedallionKind;
  cx: number;
  cy: number;
  r: number;
  ring_cx?: number | null;
  ring_cy?: number | null;
  ring_r?: number | null;
  line_index: number;
  parent_fn_id: string;
  is_empty: boolean;
  role_badge: string;
  label: string;
  plain_code: string;
  draggable: boolean;
}

export interface Scene {
  width: number;
  height: number;
  center_x: number;
  center_y: number;
  commands: DrawCmd[];
  hitboxes: NodeHitbox[];
}

export interface Diagnostic {
  place_id: string;
  severity: string;
  message: string;
}

export interface TraceStep {
  step: number;
  place_id: string;
  active_links: string[];
  note: string;
}

export interface ExecResult {
  stdout: string;
  exit_code: number;
  mana_used: number;
  trace: TraceStep[];
  error: string | null;
  backend?: string;
  timing_ms?: number;
}

export interface ChantPreview {
  ok: boolean;
  tokens: GlyphToken[];
  error: string | null;
}

export interface RingEditResult {
  program: Program;
  place_id: string;
}
