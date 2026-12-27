/**
 * 工程 / IR 工厂构造器：纯 TS 拼装合法的 CompiledProject JSON 结构。
 *
 * 产出对象可直接经 `JSON.stringify` 交给 WASM 引擎 `from_json`；字段名对齐 Rust serde 别名。
 */

import type {
  ArithOp,
  AssetDef,
  BodyType,
  CompareOp,
  CompiledProject,
  CompiledScript,
  ConstValue,
  CostumeDef,
  Hat,
  IRExpr,
  IRNode,
  InputConfig,
  LogicOp,
  PhysicsBodyDef,
  RotationStyle,
  SoundDef,
  SpriteDef,
  StageDef,
  StopMode,
  VariableDef,
} from './types';

// ── 工程部件工厂 ─────────────────────────────────────────────────────────────

export function makeStage(width: number, height: number, background: string): StageDef {
  return { width, height, background };
}

export interface SpriteDefInput {
  id: string;
  name: string;
  x?: number;
  y?: number;
  rotation?: number;
  size?: number;
  visible?: boolean;
  zIndex?: number;
  rotationStyle?: RotationStyle;
  groupId?: string | null;
  costumes?: CostumeDef[];
  sounds?: SoundDef[];
  physics?: PhysicsBodyDef | null;
}

export function makeSprite(input: SpriteDefInput): SpriteDef {
  return {
    id: input.id,
    name: input.name,
    x: input.x ?? 0,
    y: input.y ?? 0,
    rotation: input.rotation ?? 90,
    size: input.size ?? 100,
    visible: input.visible ?? true,
    zIndex: input.zIndex ?? 0,
    rotationStyle: input.rotationStyle ?? 'all-around',
    ...(input.groupId !== undefined ? { groupId: input.groupId } : {}),
    costumes: input.costumes ?? [],
    sounds: input.sounds ?? [],
    ...(input.physics !== undefined ? { physics: input.physics } : {}),
  };
}

export function makeScript(spriteId: string, hat: Hat, body: IRNode[]): CompiledScript {
  return { spriteId, hat, body };
}

export interface ProjectInput {
  stage?: StageDef;
  assets?: AssetDef[];
  variables?: VariableDef[];
  sprites?: SpriteDef[];
  input?: InputConfig;
  scripts?: CompiledScript[];
}

export function makeProject(partial: ProjectInput = {}): CompiledProject {
  return {
    stage: partial.stage ?? makeStage(480, 360, '#87ceeb'),
    assets: partial.assets ?? [],
    variables: partial.variables ?? [],
    sprites: partial.sprites ?? [],
    ...(partial.input !== undefined ? { input: partial.input } : {}),
    scripts: partial.scripts ?? [],
  };
}

// ── Hat 工厂 ─────────────────────────────────────────────────────────────────

export const hat = {
  flag: (): Hat => ({ kind: 'flag' }),
  key: (key: string): Hat => ({ kind: 'key', key }),
  input: (bindingId: string): Hat => ({ kind: 'input', bindingId }),
  click: (): Hat => ({ kind: 'click' }),
  drag: (): Hat => ({ kind: 'drag' }),
  message: (message: string): Hat => ({ kind: 'message', message }),
};

// ── IR 表达式工厂 ────────────────────────────────────────────────────────────

export const expr = {
  const: (value: ConstValue): IRExpr => ({ kind: 'const', value }),
  var: (varId: string): IRExpr => ({ kind: 'var', varId }),
  arith: (op: ArithOp, left: IRExpr, right: IRExpr): IRExpr => ({
    kind: 'arith',
    op,
    left,
    right,
  }),
  compare: (op: CompareOp, left: IRExpr, right: IRExpr): IRExpr => ({
    kind: 'compare',
    op,
    left,
    right,
  }),
  logic: (op: LogicOp, left: IRExpr, right: IRExpr): IRExpr => ({
    kind: 'logic',
    op,
    left,
    right,
  }),
  not: (value: IRExpr): IRExpr => ({ kind: 'not', value }),
  random: (min: IRExpr, max: IRExpr): IRExpr => ({ kind: 'random', min, max }),
  round: (value: IRExpr): IRExpr => ({ kind: 'round', value }),
  touchingSprite: (spriteId: string): IRExpr => ({
    kind: 'touching',
    target: { sprite: { spriteId } },
  }),
  touchingEdge: (): IRExpr => ({ kind: 'touching', target: 'edge' }),
  touchingMouse: (): IRExpr => ({ kind: 'touching', target: 'mouse' }),
  keydown: (key: string): IRExpr => ({ kind: 'keydown', key }),
  input: (bindingId: string): IRExpr => ({ kind: 'input', bindingId }),
  mousedown: (): IRExpr => ({ kind: 'mousedown' }),
  timer: (): IRExpr => ({ kind: 'timer' }),
  xpos: (): IRExpr => ({ kind: 'xpos' }),
  ypos: (): IRExpr => ({ kind: 'ypos' }),
  direction: (): IRExpr => ({ kind: 'direction' }),
  pointerX: (): IRExpr => ({ kind: 'pointerx' }),
  pointerY: (): IRExpr => ({ kind: 'pointery' }),
  dragging: (): IRExpr => ({ kind: 'dragging' }),
};

// ── IR 节点工厂 ─────────────────────────────────────────────────────────────

export const node = {
  move: (steps: IRExpr): IRNode => ({ op: 'move', steps }),
  turn: (degrees: IRExpr): IRNode => ({ op: 'turn', degrees }),
  point: (direction: IRExpr): IRNode => ({ op: 'point', direction }),
  goto: (x: IRExpr, y: IRExpr): IRNode => ({ op: 'goto', x, y }),
  gotoSprite: (spriteId: string): IRNode => ({ op: 'gotoSprite', spriteId }),
  glide: (seconds: IRExpr, x: IRExpr, y: IRExpr): IRNode => ({
    op: 'glide',
    seconds,
    x,
    y,
  }),
  changeX: (value: IRExpr): IRNode => ({ op: 'changeX', value }),
  changeY: (value: IRExpr): IRNode => ({ op: 'changeY', value }),
  bounce: (): IRNode => ({ op: 'bounce' }),
  setRotationStyle: (style: RotationStyle): IRNode => ({ op: 'setRotationStyle', style }),
  say: (text: IRExpr, seconds: IRExpr): IRNode => ({ op: 'say', text, seconds }),
  show: (): IRNode => ({ op: 'show' }),
  hide: (): IRNode => ({ op: 'hide' }),
  nextCostume: (): IRNode => ({ op: 'nextCostume' }),
  switchCostume: (costume: string): IRNode => ({ op: 'switchCostume', costume }),
  setSize: (percent: IRExpr): IRNode => ({ op: 'setSize', percent }),
  setLayer: (front: boolean): IRNode => ({ op: 'setLayer', front }),
  playSound: (soundId: string): IRNode => ({ op: 'playSound', soundId }),
  stopSounds: (): IRNode => ({ op: 'stopSounds' }),
  setVolume: (percent: IRExpr): IRNode => ({ op: 'setVolume', percent }),
  wait: (seconds: IRExpr): IRNode => ({ op: 'wait', seconds }),
  waitUntil: (cond: IRExpr): IRNode => ({ op: 'waitUntil', cond }),
  repeat: (times: IRExpr, body: IRNode[]): IRNode => ({ op: 'repeat', times, body }),
  forever: (body: IRNode[]): IRNode => ({ op: 'forever', body }),
  if: (cond: IRExpr, then: IRNode[]): IRNode => ({ op: 'if', cond, then }),
  ifElse: (cond: IRExpr, then: IRNode[], elseBranch: IRNode[]): IRNode => ({
    op: 'ifElse',
    cond,
    then,
    else: elseBranch,
  }),
  stop: (mode: StopMode): IRNode => ({ op: 'stop', mode }),
  broadcast: (message: string): IRNode => ({ op: 'broadcast', message }),
  setVar: (varId: string, value: IRExpr): IRNode => ({ op: 'setVar', varId, value }),
  changeVar: (varId: string, value: IRExpr): IRNode => ({ op: 'changeVar', varId, value }),
  setDraggable: (value: boolean): IRNode => ({ op: 'setDraggable', value }),
  playerMove: (speed: IRExpr): IRNode => ({ op: 'playerMove', speed }),
  setBodyType: (bodyType: BodyType): IRNode => ({ op: 'setBodyType', bodyType }),
  applyForce: (x: IRExpr, y: IRExpr): IRNode => ({ op: 'applyForce', x, y }),
  applyImpulse: (x: IRExpr, y: IRExpr): IRNode => ({ op: 'applyImpulse', x, y }),
  setVelocity: (vx: IRExpr, vy: IRExpr): IRNode => ({ op: 'setVelocity', vx, vy }),
  setFriction: (value: IRExpr): IRNode => ({ op: 'setFriction', value }),
  setRestitution: (value: IRExpr): IRNode => ({ op: 'setRestitution', value }),
  setGravityScale: (scale: IRExpr): IRNode => ({ op: 'setGravityScale', scale }),
};
