/**
 * CobBox2 工程 / IR 桥接类型定义。
 *
 * 严格对齐 Rust 侧 `crates/core/src/ir.rs` 与 `crates/core/src/model.rs` 的 serde 序列化口径：
 * - TS 内部统一使用驼峰字段名；
 * - 序列化边界（`from_json` / `set_input_json` 等）按 Rust 侧 `#[serde(alias = "...")]` 接受的
 *   驼峰别名输出（spriteId / varId / bindingId / assetId / zIndex / rotationStyle / groupId /
 *   soundId / dataUrl 等）；
 * - 枚举标签与取值与 Rust 枚举一致（expr 用 `kind`，节点用 `op`）。
 *
 * 注意：本包为纯 TS 类型自包含，不依赖旧 `@cobbox/*` 包的类型。
 */

// ── 枚举（取值与 Rust serde rename 后一致） ────────────────────────────────

/** 旋转风格：全向旋转 / 左右翻转 / 不旋转（Rust kebab-case） */
export type RotationStyle = 'all-around' | 'left-right' | 'none';

/** 素材种类：图片 / 音频 */
export type AssetKind = 'image' | 'audio';

/** 刚体类型：静态 / 运动学 / 动态 */
export type BodyType = 'static' | 'kinematic' | 'dynamic';

/** 碰撞体形状 */
export type ColliderShape = 'rect' | 'circle';

/** 算术运算 */
export type ArithOp = 'add' | 'sub' | 'mul' | 'div';

/** 比较运算 */
export type CompareOp = 'gt' | 'lt' | 'eq' | 'le' | 'ge' | 'ne';

/** 逻辑运算 */
export type LogicOp = 'and' | 'or';

/** 脚本停止模式 */
export type StopMode = 'all' | 'this';

/** 常量值：数值或文本 */
export type ConstValue = number | string;

/** 变量值：数值或文本 */
export type VariableValue = number | string;

// ── 工程数据模型（对应 model.rs） ───────────────────────────────────────────

/** 舞台定义 */
export interface StageDef {
  width: number;
  height: number;
  background: string;
}

/** 素材定义 */
export interface AssetDef {
  id: string;
  name: string;
  kind: AssetKind;
  /** data URL；无头环境可留空，由预览层用占位图形绘制 */
  dataUrl?: string | null;
  path?: string | null;
}

/** 造型定义 */
export interface CostumeDef {
  name: string;
  assetId: string;
}

/** 声音定义 */
export interface SoundDef {
  id: string;
  name: string;
  assetId: string;
}

/** 角色物理属性（可选；缺省表示该角色不参与物理模拟） */
export interface PhysicsBodyDef {
  bodyType: BodyType;
  shape: ColliderShape;
  /** 密度（kg/m² 量级） */
  density: number;
  /** 摩擦系数 0..1 */
  friction: number;
  /** 弹性（恢复系数）0..1 */
  restitution: number;
  /** 重力缩放，0 = 不受重力影响 */
  gravityScale: number;
  /** 传感器碰撞体：只检测重叠 / 接触查询，不产生碰撞响应 */
  sensor: boolean;
  /** 连续碰撞检测（CCD） */
  ccd: boolean;
  /** 碰撞层归属位掩码（u32 各 bit 对应一层） */
  collisionMemberships: number;
  /** 可碰撞层过滤位掩码 */
  collisionFilter: number;
}

/** 角色定义（Scratch 坐标系：原点舞台中心，+y 向上） */
export interface SpriteDef {
  id: string;
  name: string;
  x: number;
  y: number;
  /** 方向 0..359，0 = 上，90 = 右 */
  rotation: number;
  /** 大小百分比 */
  size: number;
  visible: boolean;
  zIndex: number;
  rotationStyle: RotationStyle;
  groupId?: string | null;
  costumes: CostumeDef[];
  sounds: SoundDef[];
  physics?: PhysicsBodyDef | null;
}

/** 变量定义 */
export interface VariableDef {
  id: string;
  name: string;
  value: VariableValue;
}

/** 输入按键绑定（KeyboardEvent.code 列表） */
export interface InputBinding {
  id: string;
  name: string;
  keys: string[];
}

/** 输入事件配置 */
export interface InputConfig {
  bindings: InputBinding[];
}

// ── IR 表达式 / 节点（对应 ir.rs） ──────────────────────────────────────────

/** 接触判定目标（Rust 外部标签枚举，lowercase 变体） */
export type TouchingTarget =
  | { sprite: { spriteId: string } }
  | 'edge'
  | 'mouse';

/** IR 表达式（serde tag = "kind"） */
export type IRExpr =
  | { kind: 'const'; value: ConstValue }
  | { kind: 'var'; varId: string }
  | { kind: 'arith'; op: ArithOp; left: IRExpr; right: IRExpr }
  | { kind: 'compare'; op: CompareOp; left: IRExpr; right: IRExpr }
  | { kind: 'logic'; op: LogicOp; left: IRExpr; right: IRExpr }
  | { kind: 'not'; value: IRExpr }
  | { kind: 'random'; min: IRExpr; max: IRExpr }
  | { kind: 'round'; value: IRExpr }
  | { kind: 'touching'; target: TouchingTarget }
  | { kind: 'keydown'; key: string }
  | { kind: 'input'; bindingId: string }
  | { kind: 'mousedown' }
  | { kind: 'timer' }
  | { kind: 'xpos' }
  | { kind: 'ypos' }
  | { kind: 'direction' }
  | { kind: 'pointerx' }
  | { kind: 'pointery' }
  | { kind: 'dragging' };

/** 事件 Hat（serde tag = "kind"） */
export type Hat =
  | { kind: 'flag' }
  | { kind: 'key'; key: string }
  | { kind: 'input'; bindingId: string }
  | { kind: 'click' }
  | { kind: 'drag' }
  | { kind: 'message'; message: string };

/** IR 节点（serde tag = "op"） */
export type IRNode =
  | { op: 'move'; steps: IRExpr }
  | { op: 'turn'; degrees: IRExpr }
  | { op: 'point'; direction: IRExpr }
  | { op: 'goto'; x: IRExpr; y: IRExpr }
  | { op: 'gotoSprite'; spriteId: string }
  | { op: 'glide'; seconds: IRExpr; x: IRExpr; y: IRExpr }
  | { op: 'changeX'; value: IRExpr }
  | { op: 'changeY'; value: IRExpr }
  | { op: 'bounce' }
  | { op: 'setRotationStyle'; style: RotationStyle }
  | { op: 'say'; text: IRExpr; seconds: IRExpr }
  | { op: 'show' }
  | { op: 'hide' }
  | { op: 'nextCostume' }
  | { op: 'switchCostume'; costume: string }
  | { op: 'setSize'; percent: IRExpr }
  | { op: 'setLayer'; front: boolean }
  | { op: 'playSound'; soundId: string }
  | { op: 'stopSounds' }
  | { op: 'setVolume'; percent: IRExpr }
  | { op: 'wait'; seconds: IRExpr }
  | { op: 'waitUntil'; cond: IRExpr }
  | { op: 'repeat'; times: IRExpr; body: IRNode[] }
  | { op: 'forever'; body: IRNode[] }
  | { op: 'if'; cond: IRExpr; then: IRNode[] }
  | { op: 'ifElse'; cond: IRExpr; then: IRNode[]; else: IRNode[] }
  | { op: 'stop'; mode: StopMode }
  | { op: 'broadcast'; message: string }
  | { op: 'setVar'; varId: string; value: IRExpr }
  | { op: 'changeVar'; varId: string; value: IRExpr }
  | { op: 'setDraggable'; value: boolean }
  | { op: 'playerMove'; speed: IRExpr }
  | { op: 'setBodyType'; bodyType: BodyType }
  | { op: 'applyForce'; x: IRExpr; y: IRExpr }
  | { op: 'applyImpulse'; x: IRExpr; y: IRExpr }
  | { op: 'setVelocity'; vx: IRExpr; vy: IRExpr }
  | { op: 'setFriction'; value: IRExpr }
  | { op: 'setRestitution'; value: IRExpr }
  | { op: 'setGravityScale'; scale: IRExpr };

/** 编译后的脚本 */
export interface CompiledScript {
  spriteId: string;
  hat: Hat;
  body: IRNode[];
}

/** 编译后的工程：核心运行时消费对象 */
export interface CompiledProject {
  stage: StageDef;
  assets: AssetDef[];
  variables: VariableDef[];
  sprites: SpriteDef[];
  input?: InputConfig;
  scripts: CompiledScript[];
}

// ── 运行时对外快照视图 ──────────────────────────────────────────────────────

/** 一帧内待绘制的角色图元（Scratch 坐标系；坐标换算由 Phaser 预览层负责） */
export interface RenderItem {
  id: string;
  x: number;
  y: number;
  direction: number;
  size: number;
  visible: boolean;
  zIndex: number;
  rotationStyle: RotationStyle;
  costumeIndex: number;
  assetId: string | null;
}

/** 角色运行时状态快照（不含素材 id） */
export interface SpriteStateView {
  id: string;
  x: number;
  y: number;
  direction: number;
  size: number;
  visible: boolean;
  zIndex: number;
  rotationStyle: RotationStyle;
  costumeIndex: number;
}

/** 引擎整帧可视化快照（对应 Rust VisualSnapshot） */
export interface VisualSnapshot {
  items: RenderItem[];
  running: boolean;
  elapsedSeconds: number;
}

/** 变量对外视图（Rust 侧 JSON 键为 `type`） */
export interface VariableView {
  type: 'number' | 'text';
  value: VariableValue;
}

/** 变量列表条目对外视图（id + 名称 + 值），对齐旧版 `getVariables()` */
export interface VariableEntryView {
  id: string;
  name: string;
  type: 'number' | 'text';
  value: VariableValue;
}

/** 碰撞层对外视图 */
export interface CollisionGroupsView {
  memberships: number;
  filter: number;
}

/** 刚体速度对外视图：线速度（像素/秒）+ 角速度（弧度/秒） */
export interface VelocityView {
  vx: number;
  vy: number;
  angvel: number;
}

/**
 * Rust `InputState` 反序列化所消费的 JSON 形态。
 * 键名保持 Rust snake_case（Rust 侧该结构未配 camelCase 别名），边界对齐。
 */
export interface InputStateJson {
  keys_down: string[];
  touch_bindings: string[];
  mouse_down: boolean;
  mouse_pressed: boolean;
  mouse_x: number;
  mouse_y: number;
  dragging_id: string | null;
}
