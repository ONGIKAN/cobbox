//! 调度器骨架：固定 60Hz 逻辑帧步进，与显示器刷新率无关。
//!
//! M1 阶段打通「工程加载 → 场景实体 → 固定帧步进 → 角色快照 → 后端 hook」链路；
//! 完整 IR 解释器（hat 线程调度、广播、等待直到、积木语义）在后续迭代自旧版 TS 运行时迁移。

use std::collections::HashMap;

use crate::ir::CompiledProject;
use crate::model::{RotationStyle, VariableValue};
pub use crate::scene::{SpriteState, SpriteVisual};

/// 固定逻辑帧步长（毫秒）：1000 / 60
pub const FIXED_DT_MS: f32 = 1000.0 / 60.0;

/// 单帧累加器上限：避免长时间卡顿后追帧过多
const MAX_ACCUMULATOR_MS: f32 = 250.0;
/// 每帧最多补跑的逻辑步数
const MAX_STEPS: u32 = 5;

/// 后端注入点：物理步进与渲染同步由具体后端（原生 / WASM）实现，core 不直接依赖。
pub trait BackendHook {
  /// 推进物理世界一个固定步长（dt_ms 为毫秒）
  fn step_physics(&mut self, _dt_ms: f32) {}
  /// 把物理世界算完的角色位置回写到场景实体
  fn sync_sprites(&mut self, _sprites: &mut [SpriteState]) {}

  /// 施加力（默认空实现，物理后端覆盖）
  fn apply_force(&mut self, _id: &str, _fx: f32, _fy: f32) {}
  /// 施加冲量（默认空实现）
  fn apply_impulse(&mut self, _id: &str, _ix: f32, _iy: f32) {}
  /// 设置线速度（默认空实现）
  fn set_velocity(&mut self, _id: &str, _vx: f32, _vy: f32) {}
  /// 两角色是否接触（默认 false）
  fn touching(&self, _a: &str, _b: &str) -> bool {
    false
  }
}

/// 空后端（M1 默认；不做物理与渲染）
pub struct NullHook;
impl BackendHook for NullHook {}

pub struct Runtime {
  project: CompiledProject,
  sprites: HashMap<String, SpriteState>,
  variables: HashMap<String, VariableValue>,
  hook: Box<dyn BackendHook>,
  accumulator: f32,
  started: bool,
  running: bool,
  elapsed_ms: f32,
}

impl Runtime {
  pub fn new(project: CompiledProject) -> Self {
    Self::with_hook(project, Box::new(NullHook))
  }

  pub fn with_hook(project: CompiledProject, hook: Box<dyn BackendHook>) -> Self {
    let mut sprites = HashMap::new();
    for sprite in &project.sprites {
      sprites.insert(
        sprite.id.clone(),
        SpriteState {
          id: sprite.id.clone(),
          x: sprite.x,
          y: sprite.y,
          direction: sprite.rotation,
          size: sprite.size,
          visible: sprite.visible,
          z_index: sprite.z_index,
          rotation_style: sprite.rotation_style,
          costume_index: 0,
        },
      );
    }
    let variables = project
      .variables
      .iter()
      .map(|v| (v.id.clone(), v.value.clone()))
      .collect();
    Self {
      project,
      sprites,
      variables,
      hook,
      accumulator: 0.0,
      started: false,
      running: false,
      elapsed_ms: 0.0,
    }
  }

  pub fn start(&mut self) {
    if self.started {
      return;
    }
    self.started = true;
    self.running = true;
    // TODO(M2): 启动 flag hat 对应的脚本线程（迁移自 TS runtime.start）
  }

  pub fn stop(&mut self) {
    self.running = false;
  }

  pub fn is_running(&self) -> bool {
    self.running
  }

  /// 由渲染帧回调驱动；内部按固定步长拆分逻辑帧。
  pub fn advance(&mut self, dt_ms: f32) {
    if !self.running {
      return;
    }
    self.accumulator += dt_ms.clamp(0.0, MAX_ACCUMULATOR_MS);
    let mut steps = 0;
    while self.accumulator >= FIXED_DT_MS && steps < MAX_STEPS {
      self.accumulator -= FIXED_DT_MS;
      self.step(FIXED_DT_MS);
      steps += 1;
    }
    if steps == MAX_STEPS {
      self.accumulator = 0.0;
    }
  }

  fn step(&mut self, dt_ms: f32) {
    self.elapsed_ms += dt_ms;
    // 1) 物理步进
    self.hook.step_physics(dt_ms);
    // 2) 脚本解释（M2 迁移；M1 预留）
    self.exec_pending_scripts();
    // 3) 物理结果回写场景
    let mut states: Vec<SpriteState> = self.sprites.values().cloned().collect();
    self.hook.sync_sprites(&mut states);
    for state in states {
      self.sprites.insert(state.id.clone(), state);
    }
  }

  fn exec_pending_scripts(&mut self) {
    // TODO(M2): 迁移旧版 hat 线程调度：key/input/click/drag/message 边沿触发、waitUntil、广播。
  }

  /// 当前角色快照（按 z_index 升序输出，供渲染后端绘制）
  pub fn visuals(&self) -> Vec<SpriteVisual> {
    let mut visuals: Vec<SpriteVisual> = self.sprites.values().map(SpriteVisual::from).collect();
    visuals.sort_by_key(|v| v.z_index);
    visuals
  }

  pub fn sprite_state(&self, id: &str) -> Option<&SpriteState> {
    self.sprites.get(id)
  }

  pub fn variable(&self, id: &str) -> Option<&VariableValue> {
    self.variables.get(id)
  }

  pub fn stage(&self) -> &crate::model::StageDef {
    &self.project.stage
  }

  /// 不可变访问后端 Hook（供只读物理查询转发到具体后端）。
  pub fn hook(&self) -> &dyn BackendHook {
    self.hook.as_ref()
  }

  /// 可变访问后端 Hook（供物理操作转发到具体后端）。
  pub fn hook_mut(&mut self) -> &mut dyn BackendHook {
    self.hook.as_mut()
  }

  pub fn elapsed_seconds(&self) -> f32 {
    self.elapsed_ms / 1000.0
  }

  pub fn rotation_style_default() -> RotationStyle {
    RotationStyle::AllAround
  }
}
