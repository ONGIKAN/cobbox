//! CobBox2 核心对外桥接层。
//!
//! 编译为 WASM 时由 Web 前端经 wasm-bindgen 调用；同一套 core/physics/render 也可编原生二进制，
//! 对应混合双后端目标。M1 暴露工程加载、固定帧步进、快照读取与基础物理操作。

use cobbox_core::ir::CompiledProject;
use cobbox_core::model::{BodyType, VariableValue};
use cobbox_core::runtime::Runtime;
use cobbox_core::script::InputState;
use cobbox_physics::{PhysicsHook, PhysicsWorld};
use cobbox_render::RenderItem;
use serde::Serialize;
use wasm_bindgen::prelude::*;

/// 对外快照视图（序列化为 JSON 给前端 / 渲染后端）。
#[derive(Serialize)]
struct VisualSnapshot {
  items: Vec<RenderItem>,
  running: bool,
  elapsed_seconds: f32,
}

/// 变量对外视图：标注类型与值，便于前端按类型渲染。
#[derive(Serialize)]
struct VariableView {
  #[serde(rename = "type")]
  kind: &'static str,
  value: serde_json::Value,
}

/// 变量列表条目对外视图：在 [`VariableView`] 基础上附带 id 与名称。
#[derive(Serialize)]
struct VariableEntryView {
  id: String,
  name: String,
  #[serde(rename = "type")]
  kind: &'static str,
  value: serde_json::Value,
}

/// 碰撞组对外视图：碰撞层归属与可碰撞过滤位掩码。
#[derive(Serialize)]
struct CollisionGroupsView {
  memberships: u32,
  filter: u32,
}

/// 刚体速度对外视图：线速度（像素/秒）+ 角速度（弧度/秒）。
#[derive(Serialize)]
struct VelocityView {
  vx: f32,
  vy: f32,
  angvel: f32,
}

fn parse_body_type(raw: &str) -> Result<BodyType, String> {
  match raw {
    "static" => Ok(BodyType::Static),
    "kinematic" => Ok(BodyType::Kinematic),
    "dynamic" => Ok(BodyType::Dynamic),
    other => Err(format!("未知刚体类型: {other}")),
  }
}

/// 引擎会话：持有核心运行时；物理后端由运行时内的 Hook 承载。
#[wasm_bindgen]
pub struct CobBoxEngine {
  runtime: Runtime,
}

#[wasm_bindgen]
impl CobBoxEngine {
  /// 从工程 JSON（`.gproj` 内容）构建引擎。
  pub fn from_json(project_json: &str) -> Result<CobBoxEngine, String> {
    let project: CompiledProject =
      serde_json::from_str(project_json).map_err(|e| format!("工程解析失败: {e}"))?;
    let physics = PhysicsWorld::new(1.0);
    let hook = PhysicsHook::new(physics);
    let runtime = Runtime::with_hook(project, Box::new(hook));
    Ok(Self { runtime })
  }

  pub fn start(&mut self) {
    self.runtime.start();
  }

  pub fn stop(&mut self) {
    self.runtime.stop();
  }

  pub fn is_running(&self) -> bool {
    self.runtime.is_running()
  }

  /// 推进一个渲染帧；内部按 60Hz 固定步长拆分逻辑帧。
  pub fn advance(&mut self, dt_ms: f32) {
    self.runtime.advance(dt_ms);
  }

  /// 读取当前角色快照（JSON）。
  pub fn visuals_json(&self) -> Result<String, String> {
    let items = cobbox_render::items_from_visuals(&self.runtime.visuals());
    let snapshot = VisualSnapshot {
      items,
      running: self.runtime.is_running(),
      elapsed_seconds: self.runtime.elapsed_seconds(),
    };
    serde_json::to_string(&snapshot).map_err(|e| e.to_string())
  }

  // ── 基础物理操作（经运行时 Hook 转发到 rapier 世界） ──

  pub fn apply_force(&mut self, id: &str, fx: f32, fy: f32) {
    self.runtime.hook_mut().apply_force(id, fx, fy);
  }

  pub fn apply_impulse(&mut self, id: &str, ix: f32, iy: f32) {
    self.runtime.hook_mut().apply_impulse(id, ix, iy);
  }

  pub fn set_velocity(&mut self, id: &str, vx: f32, vy: f32) {
    self.runtime.hook_mut().set_velocity(id, vx, vy);
  }

  pub fn touching(&self, a: &str, b: &str) -> bool {
    self.runtime.hook().touching(a, b)
  }

  /// 读取刚体速度（线速度像素/秒 + 角速度弧度/秒）；刚体不存在返回 null。
  pub fn velocity_json(&self, id: &str) -> Result<String, String> {
    let Some((vx, vy, angvel)) = self.runtime.hook().velocity(id) else {
      return Ok("null".to_string());
    };
    let view = VelocityView { vx, vy, angvel };
    serde_json::to_string(&view).map_err(|e| e.to_string())
  }

  // ── 输入注入与状态读取 ──

  /// 从输入 JSON 注入当前帧输入快照（按键 / 触屏绑定 / 鼠标 / 拖动）。
  pub fn set_input_json(&mut self, input_json: &str) -> Result<(), String> {
    let input: InputState =
      serde_json::from_str(input_json).map_err(|e| format!("输入解析失败: {e}"))?;
    self.runtime.set_input(input);
    Ok(())
  }

  /// 读取工程变量；不存在返回空结果。
  pub fn variable_json(&self, id: &str) -> Result<String, String> {
    let Some(var) = self.runtime.variable(id) else {
      return Ok("null".to_string());
    };
    let view = match var {
      VariableValue::Number(n) => VariableView {
        kind: "number",
        value: serde_json::Value::from(*n),
      },
      VariableValue::Text(s) => VariableView {
        kind: "text",
        value: serde_json::Value::from(s.as_str()),
      },
    };
    serde_json::to_string(&view).map_err(|e| e.to_string())
  }

  /// 读取全部工程变量（id / 名称 / 当前值），对齐旧版 `getVariables()`。
  pub fn variables_json(&self) -> Result<String, String> {
    let entries: Vec<VariableEntryView> = self
      .runtime
      .variable_list()
      .into_iter()
      .map(|(id, name, value)| match value {
        VariableValue::Number(n) => VariableEntryView {
          id,
          name,
          kind: "number",
          value: serde_json::Value::from(n),
        },
        VariableValue::Text(s) => VariableEntryView {
          id,
          name,
          kind: "text",
          value: serde_json::Value::from(s.as_str()),
        },
      })
      .collect();
    serde_json::to_string(&entries).map_err(|e| e.to_string())
  }

  /// 直接触摸模式下把角色拖到舞台坐标（对齐旧版 `setSpritePosition`）。
  pub fn set_sprite_position(&mut self, id: &str, x: f32, y: f32) {
    self.runtime.set_sprite_position(id, x, y);
  }

  /// 读取角色运行时状态快照（JSON）；角色不存在返回空结果。
  pub fn sprite_state_json(&self, id: &str) -> Result<String, String> {
    let Some(state) = self.runtime.sprite_state(id) else {
      return Ok("null".to_string());
    };
    serde_json::to_string(state).map_err(|e| e.to_string())
  }

  // ── 物理属性操作（经运行时 Hook 转发到 rapier 世界） ──

  pub fn set_body_type(&mut self, id: &str, body_type: &str) -> Result<(), String> {
    let body_type = parse_body_type(body_type)?;
    self.runtime.hook_mut().set_body_type(id, body_type);
    Ok(())
  }

  pub fn set_friction(&mut self, id: &str, value: f32) {
    self.runtime.hook_mut().set_friction(id, value);
  }

  pub fn set_restitution(&mut self, id: &str, value: f32) {
    self.runtime.hook_mut().set_restitution(id, value);
  }

  pub fn set_gravity_scale(&mut self, id: &str, scale: f32) {
    self.runtime.hook_mut().set_gravity_scale(id, scale);
  }

  /// 从物理世界移除角色刚体；返回是否确实移除了已存在的刚体。
  pub fn remove_body(&mut self, id: &str) -> bool {
    self.runtime.hook_mut().remove_body(id)
  }

  /// 切换碰撞体为传感器（true）/ 实体（false）。
  pub fn set_sensor(&mut self, id: &str, sensor: bool) {
    self.runtime.hook_mut().set_sensor(id, sensor);
  }

  /// 碰撞体是否为传感器；刚体不存在返回 false。
  pub fn is_sensor(&self, id: &str) -> bool {
    self.runtime.hook().is_sensor(id)
  }

  /// 切换刚体连续碰撞检测 CCD（true）/ 关闭（false）。
  pub fn set_ccd(&mut self, id: &str, enabled: bool) {
    self.runtime.hook_mut().set_ccd(id, enabled);
  }

  /// 刚体 CCD 是否开启；角色不存在返回 false。
  pub fn is_ccd(&self, id: &str) -> bool {
    self.runtime.hook().is_ccd(id)
  }

  /// 设置碰撞层归属与可碰撞过滤位掩码（u32 各 bit 对应一层）。
  pub fn set_collision_groups(&mut self, id: &str, memberships: u32, filter: u32) {
    self
      .runtime
      .hook_mut()
      .set_collision_groups(id, memberships, filter);
  }

  /// 读取碰撞层归属与过滤位掩码；刚体不存在时后端返回默认全部层。
  pub fn collision_groups_json(&self, id: &str) -> Result<String, String> {
    let (memberships, filter) = self.runtime.hook().collision_groups(id);
    let view = CollisionGroupsView {
      memberships,
      filter,
    };
    serde_json::to_string(&view).map_err(|e| e.to_string())
  }

  /// 为两角色创建旋转关节；锚点为各自本地坐标（像素）。返回关节 id，失败返回 None。
  #[allow(clippy::too_many_arguments)]
  pub fn add_revolute_joint(
    &mut self,
    body_a: &str,
    body_b: &str,
    anchor_a_x: f32,
    anchor_a_y: f32,
    anchor_b_x: f32,
    anchor_b_y: f32,
  ) -> Option<String> {
    self.runtime.hook_mut().add_revolute_joint(
      body_a,
      body_b,
      (anchor_a_x, anchor_a_y),
      (anchor_b_x, anchor_b_y),
    )
  }

  /// 为两角色创建滑动关节；锚点为各自本地坐标（像素），`axis_x/axis_y` 为共用滑动方向。返回关节 id，失败返回 None。
  #[allow(clippy::too_many_arguments)]
  pub fn add_prismatic_joint(
    &mut self,
    body_a: &str,
    body_b: &str,
    anchor_a_x: f32,
    anchor_a_y: f32,
    anchor_b_x: f32,
    anchor_b_y: f32,
    axis_x: f32,
    axis_y: f32,
  ) -> Option<String> {
    self.runtime.hook_mut().add_prismatic_joint(
      body_a,
      body_b,
      (anchor_a_x, anchor_a_y),
      (anchor_b_x, anchor_b_y),
      (axis_x, axis_y),
    )
  }

  /// 为两角色创建固定关节（焊接）；锚点为各自本地坐标（像素）。返回关节 id，失败返回 None。
  #[allow(clippy::too_many_arguments)]
  pub fn add_fixed_joint(
    &mut self,
    body_a: &str,
    body_b: &str,
    anchor_a_x: f32,
    anchor_a_y: f32,
    anchor_b_x: f32,
    anchor_b_y: f32,
  ) -> Option<String> {
    self.runtime.hook_mut().add_fixed_joint(
      body_a,
      body_b,
      (anchor_a_x, anchor_a_y),
      (anchor_b_x, anchor_b_y),
    )
  }

  /// 为两角色创建绳索关节（缆绳）；锚点为各自本地坐标（像素），`max_dist` 为最大绳索长度（像素）。返回关节 id，失败返回 None。
  #[allow(clippy::too_many_arguments)]
  pub fn add_rope_joint(
    &mut self,
    body_a: &str,
    body_b: &str,
    anchor_a_x: f32,
    anchor_a_y: f32,
    anchor_b_x: f32,
    anchor_b_y: f32,
    max_dist: f32,
  ) -> Option<String> {
    self.runtime.hook_mut().add_rope_joint(
      body_a,
      body_b,
      (anchor_a_x, anchor_a_y),
      (anchor_b_x, anchor_b_y),
      max_dist,
    )
  }

  /// 为两角色创建弹簧关节（弹簧阻尼）；锚点为各自本地坐标（像素），`rest_length` 为静止长度（像素），
  /// `stiffness` 为刚度、`damping` 为阻尼。返回关节 id，失败返回 None。
  #[allow(clippy::too_many_arguments)]
  pub fn add_spring_joint(
    &mut self,
    body_a: &str,
    body_b: &str,
    anchor_a_x: f32,
    anchor_a_y: f32,
    anchor_b_x: f32,
    anchor_b_y: f32,
    rest_length: f32,
    stiffness: f32,
    damping: f32,
  ) -> Option<String> {
    self.runtime.hook_mut().add_spring_joint(
      body_a,
      body_b,
      (anchor_a_x, anchor_a_y),
      (anchor_b_x, anchor_b_y),
      rest_length,
      stiffness,
      damping,
    )
  }

  /// 移除指定关节；返回是否确实移除了已存在的关节。
  pub fn remove_joint(&mut self, id: &str) -> bool {
    self.runtime.hook_mut().remove_joint(id)
  }

  /// 关节是否存在。
  pub fn has_joint(&self, id: &str) -> bool {
    self.runtime.hook().has_joint(id)
  }
}
