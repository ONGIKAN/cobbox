/**
 * WASM 引擎桥接层：封装 wasm-bindgen 胶水实例，对外暴露 camelCase 的 TS 薄封装。
 *
 * 坐标沿用 Scratch 约定（原点舞台中心、+y 向上）；本层不做坐标系换算，换算由 Phaser 预览层负责。
 *
 * 胶水产物由 `tools/build-wasm-glue.mjs` 生成到 `packages/cobbox2/wasm/`；
 * 运行时实例化 / 首帧快照在无头浏览器环境尚未验证。
 * `visuals_json` / `variable_json` / `sprite_state_json` / `collision_groups_json`
 * 返回的 JSON 字段名以真实胶水产物为准，下方归一化同时容忍 snake_case 与 camelCase。
 */

import type {
  BodyType,
  CollisionGroupsView,
  CompiledProject,
  InputStateJson,
  RenderItem,
  RotationStyle,
  SpriteStateView,
  VariableEntryView,
  VariableView,
  VelocityView,
  VisualSnapshot,
} from './types';

/** 与胶水类同构的引擎接口（与 `@cobbox2/wasm-glue` 导出的 `CobBoxEngine` 方法签名一致），便于测试与隔离。 */
export interface CobBoxEngineLike {
  start(): void;
  stop(): void;
  is_running(): boolean;
  advance(dt_ms: number): void;
  visuals_json(): string;
  set_input_json(input_json: string): void;
  variable_json(id: string): string;
  variables_json(): string;
  sprite_state_json(id: string): string;
  set_sprite_position(id: string, x: number, y: number): void;

  apply_force(id: string, fx: number, fy: number): void;
  apply_impulse(id: string, ix: number, iy: number): void;
  set_velocity(id: string, vx: number, vy: number): void;
  touching(a: string, b: string): boolean;

  set_body_type(id: string, body_type: string): void;
  set_friction(id: string, value: number): void;
  set_restitution(id: string, value: number): void;
  set_gravity_scale(id: string, scale: number): void;
  remove_body(id: string): boolean;
  set_sensor(id: string, sensor: boolean): void;
  is_sensor(id: string): boolean;
  set_ccd(id: string, enabled: boolean): void;
  is_ccd(id: string): boolean;
  set_collision_groups(id: string, memberships: number, filter: number): void;
  collision_groups_json(id: string): string;
  velocity_json(id: string): string;

  add_revolute_joint(
    body_a: string,
    body_b: string,
    anchor_a_x: number,
    anchor_a_y: number,
    anchor_b_x: number,
    anchor_b_y: number,
  ): string | null;
  add_prismatic_joint(
    body_a: string,
    body_b: string,
    anchor_a_x: number,
    anchor_a_y: number,
    anchor_b_x: number,
    anchor_b_y: number,
    axis_x: number,
    axis_y: number,
  ): string | null;
  add_fixed_joint(
    body_a: string,
    body_b: string,
    anchor_a_x: number,
    anchor_a_y: number,
    anchor_b_x: number,
    anchor_b_y: number,
  ): string | null;
  add_rope_joint(
    body_a: string,
    body_b: string,
    anchor_a_x: number,
    anchor_a_y: number,
    anchor_b_x: number,
    anchor_b_y: number,
    max_dist: number,
  ): string | null;
  add_spring_joint(
    body_a: string,
    body_b: string,
    anchor_a_x: number,
    anchor_a_y: number,
    anchor_b_x: number,
    anchor_b_y: number,
    rest_length: number,
    stiffness: number,
    damping: number,
  ): string | null;
  remove_joint(id: string): boolean;
  has_joint(id: string): boolean;
}

// ── JSON 归一化辅助 ─────────────────────────────────────────────────────────

function num(value: unknown): number {
  return typeof value === 'number' ? value : Number(value ?? 0);
}

function asRecord(raw: string): Record<string, unknown> {
  if (raw === '' || raw === 'null') return {};
  return JSON.parse(raw) as Record<string, unknown>;
}

function normalizeItem(raw: Record<string, unknown>): RenderItem {
  return {
    id: String(raw.id ?? ''),
    x: num(raw.x),
    y: num(raw.y),
    direction: num(raw.direction),
    size: num(raw.size),
    visible: Boolean(raw.visible),
    zIndex: num(raw.zIndex ?? raw.z_index),
    rotationStyle: (raw.rotationStyle ?? raw.rotation_style ?? 'all-around') as RotationStyle,
    costumeIndex: num(raw.costumeIndex ?? raw.costume_index),
    assetId: (raw.assetId ?? raw.asset_id ?? null) as string | null,
  };
}

function normalizeState(raw: Record<string, unknown>): SpriteStateView {
  return {
    id: String(raw.id ?? ''),
    x: num(raw.x),
    y: num(raw.y),
    direction: num(raw.direction),
    size: num(raw.size),
    visible: Boolean(raw.visible),
    zIndex: num(raw.zIndex ?? raw.z_index),
    rotationStyle: (raw.rotationStyle ?? raw.rotation_style ?? 'all-around') as RotationStyle,
    costumeIndex: num(raw.costumeIndex ?? raw.costume_index),
  };
}

// ── 胶水模块加载 ─────────────────────────────────────────────────────────────

let gluePromise: Promise<typeof import('@cobbox2/wasm-glue')> | null = null;

/**
 * 加载 wasm-bindgen 胶水模块（单例缓存）。
 * 产物由 `tools/build-wasm-glue.mjs` 生成到 `packages/cobbox2/wasm/`；
 * 真实产物默认导出即异步初始化函数（无命名 `init`）。
 */
export async function loadGlue(): Promise<typeof import('@cobbox2/wasm-glue')> {
  if (!gluePromise) {
    gluePromise = import('@cobbox2/wasm-glue');
  }
  return gluePromise;
}

// ── 引擎薄封装 ──────────────────────────────────────────────────────────────

/** WASM 引擎会话：转发胶水调用，内部完成 JSON 解析与字段归一化。 */
export class WasmEngine {
  constructor(private readonly glue: CobBoxEngineLike) {}

  start(): void {
    this.glue.start();
  }

  stop(): void {
    this.glue.stop();
  }

  isRunning(): boolean {
    return this.glue.is_running();
  }

  advance(dtMs: number): void {
    this.glue.advance(dtMs);
  }

  /** 当前帧角色快照列表（归一化为 TS 驼峰形态） */
  visuals(): RenderItem[] {
    const snapshot = asRecord(this.glue.visuals_json());
    const items = Array.isArray(snapshot.items) ? (snapshot.items as Record<string, unknown>[]) : [];
    return items.map(normalizeItem);
  }

  /** 整帧可视化快照（运行态 / 已 elapsed 秒数一并透传） */
  visualSnapshot(): VisualSnapshot {
    const snapshot = asRecord(this.glue.visuals_json());
    const items = Array.isArray(snapshot.items) ? (snapshot.items as Record<string, unknown>[]) : [];
    return {
      items: items.map(normalizeItem),
      running: Boolean(snapshot.running),
      elapsedSeconds: num(snapshot.elapsedSeconds ?? snapshot.elapsed_seconds),
    };
  }

  setInput(state: InputStateJson): void {
    this.glue.set_input_json(JSON.stringify(state));
  }

  /** 读取变量；不存在返回 null */
  variable(id: string): VariableView | null {
    const raw = this.glue.variable_json(id);
    if (raw === '' || raw === 'null') return null;
    const parsed = JSON.parse(raw) as { type?: string; value?: VariableView['value'] };
    return { type: parsed.type === 'text' ? 'text' : 'number', value: parsed.value ?? 0 };
  }

  /** 读取全部工程变量（id / 名称 / 当前值），对齐旧版 `getVariables()` */
  variables(): VariableEntryView[] {
    const parsed = asRecord(this.glue.variables_json());
    const list = Array.isArray(parsed) ? (parsed as Record<string, unknown>[]) : [];
    return list.map((entry) => ({
      id: String(entry.id ?? ''),
      name: String(entry.name ?? ''),
      type: entry.type === 'text' ? 'text' : 'number',
      value: (entry.value as VariableEntryView['value']) ?? 0,
    }));
  }

  /** 直接触摸模式下把角色拖到舞台坐标 */
  setSpritePosition(id: string, x: number, y: number): void {
    this.glue.set_sprite_position(id, x, y);
  }

  /** 读取角色运行时状态快照；不存在返回 null */
  spriteState(id: string): SpriteStateView | null {
    const raw = this.glue.sprite_state_json(id);
    if (raw === '' || raw === 'null') return null;
    return normalizeState(JSON.parse(raw) as Record<string, unknown>);
  }

  // ── 基础物理操作 ──

  touching(a: string, b: string): boolean {
    return this.glue.touching(a, b);
  }

  /** 读取刚体速度（线速度像素/秒 + 角速度弧度/秒）；刚体不存在返回 null */
  velocity(id: string): VelocityView | null {
    const raw = this.glue.velocity_json(id);
    if (raw === '' || raw === 'null') return null;
    const parsed = JSON.parse(raw) as Record<string, unknown>;
    return {
      vx: num(parsed.vx),
      vy: num(parsed.vy),
      angvel: num(parsed.angvel),
    };
  }

  applyForce(id: string, fx: number, fy: number): void {
    this.glue.apply_force(id, fx, fy);
  }

  applyImpulse(id: string, ix: number, iy: number): void {
    this.glue.apply_impulse(id, ix, iy);
  }

  setVelocity(id: string, vx: number, vy: number): void {
    this.glue.set_velocity(id, vx, vy);
  }

  // ── 物理属性操作 ──

  setBodyType(id: string, bodyType: BodyType): void {
    this.glue.set_body_type(id, bodyType);
  }

  setFriction(id: string, value: number): void {
    this.glue.set_friction(id, value);
  }

  setRestitution(id: string, value: number): void {
    this.glue.set_restitution(id, value);
  }

  setGravityScale(id: string, scale: number): void {
    this.glue.set_gravity_scale(id, scale);
  }

  removeBody(id: string): boolean {
    return this.glue.remove_body(id);
  }

  setSensor(id: string, sensor: boolean): void {
    this.glue.set_sensor(id, sensor);
  }

  isSensor(id: string): boolean {
    return this.glue.is_sensor(id);
  }

  setCcd(id: string, enabled: boolean): void {
    this.glue.set_ccd(id, enabled);
  }

  isCcd(id: string): boolean {
    return this.glue.is_ccd(id);
  }

  setCollisionGroups(id: string, memberships: number, filter: number): void {
    this.glue.set_collision_groups(id, memberships, filter);
  }

  collisionGroups(id: string): CollisionGroupsView {
    const parsed = asRecord(this.glue.collision_groups_json(id));
    return { memberships: num(parsed.memberships), filter: num(parsed.filter) };
  }

  // ── 关节操作（五类） ──

  addRevoluteJoint(
    bodyA: string,
    bodyB: string,
    anchorAx: number,
    anchorAy: number,
    anchorBx: number,
    anchorBy: number,
  ): string | null {
    return this.glue.add_revolute_joint(bodyA, bodyB, anchorAx, anchorAy, anchorBx, anchorBy);
  }

  addPrismaticJoint(
    bodyA: string,
    bodyB: string,
    anchorAx: number,
    anchorAy: number,
    anchorBx: number,
    anchorBy: number,
    axisX: number,
    axisY: number,
  ): string | null {
    return this.glue.add_prismatic_joint(
      bodyA,
      bodyB,
      anchorAx,
      anchorAy,
      anchorBx,
      anchorBy,
      axisX,
      axisY,
    );
  }

  addFixedJoint(
    bodyA: string,
    bodyB: string,
    anchorAx: number,
    anchorAy: number,
    anchorBx: number,
    anchorBy: number,
  ): string | null {
    return this.glue.add_fixed_joint(bodyA, bodyB, anchorAx, anchorAy, anchorBx, anchorBy);
  }

  addRopeJoint(
    bodyA: string,
    bodyB: string,
    anchorAx: number,
    anchorAy: number,
    anchorBx: number,
    anchorBy: number,
    maxDist: number,
  ): string | null {
    return this.glue.add_rope_joint(bodyA, bodyB, anchorAx, anchorAy, anchorBx, anchorBy, maxDist);
  }

  addSpringJoint(
    bodyA: string,
    bodyB: string,
    anchorAx: number,
    anchorAy: number,
    anchorBx: number,
    anchorBy: number,
    restLength: number,
    stiffness: number,
    damping: number,
  ): string | null {
    return this.glue.add_spring_joint(
      bodyA,
      bodyB,
      anchorAx,
      anchorAy,
      anchorBx,
      anchorBy,
      restLength,
      stiffness,
      damping,
    );
  }

  removeJoint(id: string): boolean {
    return this.glue.remove_joint(id);
  }

  hasJoint(id: string): boolean {
    return this.glue.has_joint(id);
  }
}

/**
 * 工厂：从编译后工程创建 WASM 引擎。
 * 经胶水默认导出完成异步初始化，再由 `CobBoxEngine.from_json(JSON.stringify(project))` 构建；
 * 胶水加载 / 初始化逻辑封装在 `loadGlue()` 中。
 */
export async function createEngineFromProject(project: CompiledProject): Promise<WasmEngine> {
  const glue = await loadGlue();
  await glue.default();
  const engine = glue.CobBoxEngine.from_json(JSON.stringify(project));
  return new WasmEngine(engine);
}
