/**
 * wasm-bindgen 生成胶水产物的 ambient 类型声明。
 *
 * 待构建产物接入，无头环境未验证：
 * 当前仓库尚未编译 WASM 胶水 JS，本文件仅保证 `tsc` 在无胶水产物时也能通过类型检查；
 * 真实接入时以 `crates/bindings-wasm/src/lib.rs` 导出方法为准，若签名漂移需同步修订本声明。
 */

declare module '@cobbox2/wasm-glue' {
  /** wasm-bindgen 初始化入口；传入模块路径或内联字节时按胶水约定解析。 */
  export function init(input?: { module_or_path?: string | Uint8Array }): Promise<void>;

  /**
   * 引擎会话：持有核心运行时；方法名与 Rust `#[wasm_bindgen]` 导出一一对应。
   * Rust 侧返回 `Result<_, String>` 的方法在胶水层错误时抛异常；
   * 返回 `Option<String>` 的方法在失败时为 `null`。
   */
  export class CobBoxEngine {
    /** 从工程 JSON 构建引擎（Rust: `from_json(project_json: &str)`） */
    static from_json(project_json: string): CobBoxEngine;

    start(): void;
    stop(): void;
    is_running(): boolean;

    /** 推进一个渲染帧；内部按 60Hz 固定步长拆分逻辑帧（dt_ms 毫秒） */
    advance(dt_ms: number): void;

    /** 读取当前角色快照 JSON（VisualSnapshot 序列化字符串） */
    visuals_json(): string;

    /** 注入当前帧输入快照（InputState JSON 字符串） */
    set_input_json(input_json: string): void;

    /** 读取工程变量；不存在时胶水返回 `"null"` 字符串 */
    variable_json(id: string): string;

    /** 读取角色运行时状态快照；不存在时胶水返回 `"null"` 字符串 */
    sprite_state_json(id: string): string;

    // ── 基础物理操作 ──
    apply_force(id: string, fx: number, fy: number): void;
    apply_impulse(id: string, ix: number, iy: number): void;
    set_velocity(id: string, vx: number, vy: number): void;
    touching(a: string, b: string): boolean;

    // ── 物理属性操作 ──
    set_body_type(id: string, body_type: string): void;
    set_friction(id: string, value: number): void;
    set_restitution(id: string, value: number): void;
    set_gravity_scale(id: string, scale: number): void;
    /** 移除角色刚体；返回是否确实移除了已存在的刚体 */
    remove_body(id: string): boolean;
    set_sensor(id: string, sensor: boolean): void;
    set_ccd(id: string, enabled: boolean): void;
    is_ccd(id: string): boolean;
    set_collision_groups(id: string, memberships: number, filter: number): void;
    /** 读取碰撞层归属与过滤位掩码 JSON（CollisionGroupsView 序列化字符串） */
    collision_groups_json(id: string): string;

    // ── 关节操作（五类） ──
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
}
