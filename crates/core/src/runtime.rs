//! 调度器 + IR 解释器：固定 60Hz 逻辑帧步进，hat 线程协作式执行积木语义。
//!
//! 语义对齐旧版 `packages/runtime/src/runtime.ts`：flag / key / input / click / drag / message
//! hat 触发，顺序 / 条件 / 重复 / 永久 / 等待 / 等待直到 / 广播；变量读写与角色场景状态变更。
//! 物理与渲染仍经 [`BackendHook`] 注入，core 不直接依赖具体后端。

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use crate::ir::{CompiledProject, Hat, IRExpr, IRNode};
use crate::model::{BodyType, RotationStyle, VariableValue};
pub use crate::scene::{SpriteState, SpriteVisual};
use crate::script::{normalize_direction, EvalValue, Frame, GlideState, InputState, Thread};

/// 固定逻辑帧步长（毫秒）：1000 / 60
pub const FIXED_DT_MS: f32 = 1000.0 / 60.0;

/// 单帧累加器上限：避免长时间卡顿后追帧过多
const MAX_ACCUMULATOR_MS: f32 = 250.0;
/// 每帧最多补跑的逻辑步数
const MAX_STEPS: u32 = 5;
/// 单线程每帧最多执行的 IR 指令数，防止死循环卡死渲染帧
const INSTRUCTION_BUDGET: u32 = 2000;

/// 确定性 PRNG 初始种子（固定值：同工程多次运行序列可复现）。
const RNG_SEED: u64 = 0x9E37_79B9_7F4A_7C15;

/// xorshift64 状态推进；返回下一个伪随机 u64。
fn xorshift64(mut x: u64) -> u64 {
  x ^= x << 13;
  x ^= x >> 7;
  x ^= x << 17;
  x
}

/// 后端注入点：物理步进、结果回写与物理属性变更由具体后端（原生 / WASM）实现。
pub trait BackendHook {
  /// 推进物理世界一个固定步长（dt_ms 为毫秒）
  fn step_physics(&mut self, _dt_ms: f32) {}
  /// 为角色在物理世界注册刚体与碰撞体（默认空实现，物理后端覆盖）；
  /// `pixel_w` / `pixel_h` 为碰撞体显示尺寸（像素），无 adapter 精确精灵尺寸时由运行时按比例近似。
  fn add_body(
    &mut self,
    _id: &str,
    _def: &crate::model::PhysicsBodyDef,
    _x: f32,
    _y: f32,
    _pixel_w: f32,
    _pixel_h: f32,
  ) {
  }
  /// 把物理世界算完的角色位置回写到场景实体
  fn sync_sprites(&mut self, _sprites: &mut [SpriteState]) {}

  /// 施加力（默认空实现，物理后端覆盖）
  fn apply_force(&mut self, _id: &str, _fx: f32, _fy: f32) {}
  /// 施加冲量（默认空实现）
  fn apply_impulse(&mut self, _id: &str, _ix: f32, _iy: f32) {}
  /// 设置线速度（默认空实现）
  fn set_velocity(&mut self, _id: &str, _vx: f32, _vy: f32) {}
  /// 切换刚体类型（默认空实现）
  fn set_body_type(&mut self, _id: &str, _body_type: BodyType) {}
  /// 设置摩擦系数（默认空实现）
  fn set_friction(&mut self, _id: &str, _value: f32) {}
  /// 设置弹性系数（默认空实现）
  fn set_restitution(&mut self, _id: &str, _value: f32) {}
  /// 设置重力缩放（默认空实现）
  fn set_gravity_scale(&mut self, _id: &str, _scale: f32) {}
  /// 从物理世界移除角色刚体与碰撞体；返回是否确实移除了已存在的刚体（默认 false）
  fn remove_body(&mut self, _id: &str) -> bool {
    false
  }
  /// 切换碰撞体为传感器 / 实体（默认空实现）
  fn set_sensor(&mut self, _id: &str, _sensor: bool) {}
  /// 碰撞体是否为传感器；刚体不存在返回 false（默认 false）
  fn is_sensor(&self, _id: &str) -> bool {
    false
  }
  /// 切换刚体连续碰撞检测 CCD（默认空实现）
  fn set_ccd(&mut self, _id: &str, _enabled: bool) {}
  /// 刚体 CCD 是否开启（默认 false）
  fn is_ccd(&self, _id: &str) -> bool {
    false
  }
  /// 设置碰撞层归属与可碰撞过滤位掩码（默认空实现）
  fn set_collision_groups(&mut self, _id: &str, _memberships: u32, _filter: u32) {}
  /// 读取碰撞层归属与过滤位掩码；刚体不存在时默认全部层（默认 all）
  fn collision_groups(&self, _id: &str) -> (u32, u32) {
    (u32::MAX, u32::MAX)
  }
  /// 为两角色创建旋转关节（revolute），锚点为各自本地坐标（像素）；返回关节 id，失败返回 None（默认 None）
  fn add_revolute_joint(
    &mut self,
    _body_a: &str,
    _body_b: &str,
    _anchor_a: (f32, f32),
    _anchor_b: (f32, f32),
  ) -> Option<String> {
    None
  }
  /// 为两角色创建滑动关节（prismatic），锚点为各自本地坐标（像素），`axis` 为两刚体本地空间共用的滑动方向；返回关节 id，失败返回 None（默认 None）
  fn add_prismatic_joint(
    &mut self,
    _body_a: &str,
    _body_b: &str,
    _anchor_a: (f32, f32),
    _anchor_b: (f32, f32),
    _axis: (f32, f32),
  ) -> Option<String> {
    None
  }
  /// 为两角色创建固定关节（fixed / 焊接），刚性锁定全部相对运动；锚点为各自本地坐标（像素）；返回关节 id，失败返回 None（默认 None）
  fn add_fixed_joint(
    &mut self,
    _body_a: &str,
    _body_b: &str,
    _anchor_a: (f32, f32),
    _anchor_b: (f32, f32),
  ) -> Option<String> {
    None
  }
  /// 为两角色创建绳索关节（rope / 缆绳），限定锚点间最大距离（可近不可远，非弹性硬约束）；`max_dist` 为最大绳索长度（像素）；锚点为各自本地坐标（像素）；返回关节 id，失败返回 None（默认 None）
  fn add_rope_joint(
    &mut self,
    _body_a: &str,
    _body_b: &str,
    _anchor_a: (f32, f32),
    _anchor_b: (f32, f32),
    _max_dist: f32,
  ) -> Option<String> {
    None
  }
  /// 为两角色创建弹簧关节（spring / 弹簧阻尼）；`rest_length` 为静止长度（像素），`stiffness` 刚度、`damping` 阻尼；锚点为各自本地坐标（像素）；返回关节 id，失败返回 None（默认 None）
  fn add_spring_joint(
    &mut self,
    _body_a: &str,
    _body_b: &str,
    _anchor_a: (f32, f32),
    _anchor_b: (f32, f32),
    _rest_length: f32,
    _stiffness: f32,
    _damping: f32,
  ) -> Option<String> {
    None
  }
  /// 移除指定关节；返回是否确实移除了已存在的关节（默认 false）
  fn remove_joint(&mut self, _id: &str) -> bool {
    false
  }
  /// 关节是否存在（默认 false）
  fn has_joint(&self, _id: &str) -> bool {
    false
  }
  /// 两角色是否接触（默认 false）
  fn touching(&self, _a: &str, _b: &str) -> bool {
    false
  }
  /// 角色是否已在物理世界注册刚体（默认 false；物理后端覆盖）。
  /// 未注册刚体的角色走 core AABB 兜底接触判定，不进入 rapier 接触图路径。
  fn has_body(&self, _id: &str) -> bool {
    false
  }
  /// 读取刚体线速度（像素/秒）与角速度（弧度/秒）；刚体不存在返回 None（默认 None）
  fn velocity(&self, _id: &str) -> Option<(f32, f32, f32)> {
    None
  }
  /// 气泡 / 台词：通知适配器在角色上方展示文本（默认 no-op；前端适配器接入后覆盖）
  fn say(&mut self, _sprite_id: &str, _text: &str, _seconds: f32) {}
  /// 播放指定音效（默认 no-op；`sound_id` 为工程内音效定义 id）
  fn play_sound(&mut self, _sound_id: &str) {}
  /// 停止全部音效（默认 no-op）
  fn stop_sounds(&mut self) {}
  /// 设置音量百分比（0–100，默认 no-op）
  fn set_volume(&mut self, _percent: f32) {}
  /// 设置角色是否可被直接拖动（默认 no-op）
  fn set_draggable(&mut self, _sprite_id: &str, _value: bool) {}
}

/// 空后端（默认；不做物理与渲染）
pub struct NullHook;
impl BackendHook for NullHook {}

/// 单节点执行后向线程调度器回报的信号。
enum NodeSignal {
  /// 继续执行下一节点
  Continue,
  /// 让出一帧，下帧再续
  FrameYield,
  /// 暂停指定毫秒后续
  Sleep(f32),
  /// 结束当前线程
  StopThis,
  /// 结束所有线程
  StopAll,
  /// 压入一段子帧（条件 / 重复分支）
  PushFrame { body: Vec<IRNode>, repeat_left: u32 },
  /// 进入永久循环，压入给定 body 帧
  EnterForever(Vec<IRNode>),
  /// 进入跨帧滑行：已初始化线程滑行上下文，本帧让出，后续由滑行状态逐帧推进
  EnterGlide(GlideState),
}

/// 执行上下文：借用运行时的工程、角色、变量、输入与后端 Hook。
struct Ctx<'a> {
  project: &'a CompiledProject,
  sprites: &'a mut HashMap<String, SpriteState>,
  variables: &'a mut HashMap<String, VariableValue>,
  input: &'a InputState,
  binding_keys: &'a HashMap<String, Vec<String>>,
  rng: &'a RefCell<u64>,
  hook: &'a mut dyn BackendHook,
  pending_broadcasts: &'a mut Vec<String>,
  elapsed_ms: f32,
}

impl<'a> Ctx<'a> {
  fn eval(&self, sprite_id: &str, expr: &IRExpr) -> EvalValue {
    match expr {
      IRExpr::Const { value } => match value {
        crate::ir::ConstValue::Number(n) => EvalValue::Number(*n),
        crate::ir::ConstValue::Text(s) => EvalValue::Text(s.clone()),
      },
      IRExpr::Var { var_id } => match self.variables.get(var_id) {
        Some(v) => v.clone().into(),
        None => EvalValue::Number(0.0),
      },
      IRExpr::Arith { op, left, right } => {
        let a = self.eval(sprite_id, left).as_number();
        let b = self.eval(sprite_id, right).as_number();
        let r = match op {
          crate::ir::ArithOp::Add => a + b,
          crate::ir::ArithOp::Sub => a - b,
          crate::ir::ArithOp::Mul => a * b,
          crate::ir::ArithOp::Div => {
            if b == 0.0 {
              0.0
            } else {
              a / b
            }
          }
        };
        EvalValue::Number(r)
      }
      IRExpr::Compare { op, left, right } => {
        let a = self.eval(sprite_id, left).as_number();
        let b = self.eval(sprite_id, right).as_number();
        let r = match op {
          crate::ir::CompareOp::Gt => a > b,
          crate::ir::CompareOp::Lt => a < b,
          crate::ir::CompareOp::Eq => a == b,
          crate::ir::CompareOp::Le => a <= b,
          crate::ir::CompareOp::Ge => a >= b,
          crate::ir::CompareOp::Ne => a != b,
        };
        EvalValue::Number(if r { 1.0 } else { 0.0 })
      }
      IRExpr::Logic { op, left, right } => {
        let a = self.eval(sprite_id, left).truthy();
        let b = self.eval(sprite_id, right).truthy();
        let r = match op {
          crate::ir::LogicOp::And => a && b,
          crate::ir::LogicOp::Or => a || b,
        };
        EvalValue::Number(if r { 1.0 } else { 0.0 })
      }
      IRExpr::Not { value } => {
        let r = !self.eval(sprite_id, value).truthy();
        EvalValue::Number(if r { 1.0 } else { 0.0 })
      }
      IRExpr::Random { min, max } => {
        let lo = self.eval(sprite_id, min).as_number().round();
        let hi = self.eval(sprite_id, max).as_number().round();
        let (a, b) = if lo <= hi { (lo, hi) } else { (hi, lo) };
        let mut rng = self.rng.borrow_mut();
        *rng = xorshift64(*rng);
        let span = (b - a) as i64;
        let value = if span <= 0 {
          a
        } else {
          a + (*rng % (span as u64 + 1)) as f64
        };
        EvalValue::Number(value)
      }
      IRExpr::Round { value } => EvalValue::Number(self.eval(sprite_id, value).as_number().round()),
      IRExpr::Touching { target } => {
        EvalValue::Number(if self.touching(sprite_id, target) { 1.0 } else { 0.0 })
      }
      IRExpr::Keydown { key } => {
        EvalValue::Number(if self.input.keys_down.contains(key) { 1.0 } else { 0.0 })
      }
      IRExpr::Input { binding_id } => {
        EvalValue::Number(if self.binding_active(binding_id) { 1.0 } else { 0.0 })
      }
      IRExpr::Mousedown => EvalValue::Number(if self.input.mouse_down { 1.0 } else { 0.0 }),
      IRExpr::Timer => EvalValue::Number(self.elapsed_ms as f64 / 1000.0),
      IRExpr::Xpos => self
        .sprites
        .get(sprite_id)
        .map(|s| EvalValue::Number(s.x as f64))
        .unwrap_or(EvalValue::Number(0.0)),
      IRExpr::Ypos => self
        .sprites
        .get(sprite_id)
        .map(|s| EvalValue::Number(s.y as f64))
        .unwrap_or(EvalValue::Number(0.0)),
      IRExpr::Direction => self
        .sprites
        .get(sprite_id)
        .map(|s| EvalValue::Number(s.direction as f64))
        .unwrap_or(EvalValue::Number(90.0)),
      IRExpr::PointerX => EvalValue::Number(self.input.mouse_x as f64),
      IRExpr::PointerY => EvalValue::Number(self.input.mouse_y as f64),
      IRExpr::Dragging => EvalValue::Number(
        if self.input.dragging_id.as_deref() == Some(sprite_id) {
          1.0
        } else {
          0.0
        },
      ),
    }
  }

  fn num(&self, sprite_id: &str, expr: &IRExpr) -> f32 {
    self.eval(sprite_id, expr).as_number() as f32
  }

  fn binding_active(&self, id: &str) -> bool {
    if self.input.touch_bindings.contains(id) {
      return true;
    }
    if let Some(keys) = self.binding_keys.get(id) {
      if keys.iter().any(|k| self.input.keys_down.contains(k)) {
        return true;
      }
    }
    // 兼容旧版：未配置绑定的事件 id 可直接作为按键 code 命中。
    self.input.keys_down.contains(id)
  }

  fn touching(&self, sprite_id: &str, target: &crate::ir::TouchingTarget) -> bool {
    let Some(a) = self.sprites.get(sprite_id) else {
      return false;
    };
    match target {
      crate::ir::TouchingTarget::Edge => {
        // 对齐旧版：用精灵包围盒（半尺寸按 size 百分比近似）跨舞台边缘判定，
        // 而非只比中心坐标。
        let hw = a.size / 2.0;
        let hh = a.size / 2.0;
        let half_w = self.project.stage.width / 2.0;
        let half_h = self.project.stage.height / 2.0;
        let left = a.x - hw;
        let right = a.x + hw;
        let bottom = a.y - hh;
        let top = a.y + hh;
        left <= -half_w || right >= half_w || bottom <= -half_h || top >= half_h
      }
      crate::ir::TouchingTarget::Mouse => {
        // 近似包围盒：以精灵 size 百分比折算半尺寸。
        let hw = a.size / 2.0;
        let hh = a.size / 2.0;
        self.input.mouse_x >= a.x - hw
          && self.input.mouse_x <= a.x + hw
          && self.input.mouse_y >= a.y - hh
          && self.input.mouse_y <= a.y + hh
      }
      crate::ir::TouchingTarget::Sprite { sprite_id: other } => {
        // 对齐旧版：目标角色不存在或不可见时不参与接触判定，直接短路 false。
        let Some(target) = self.sprites.get(other) else {
          return false;
        };
        if !target.visible {
          return false;
        }
        // 双方都已注册物理刚体：接触判定交后端（rapier 接触图 ∪ 交集图）。
        // 任一方无刚体：旧版运行时用 adapter 尺寸做 AABB 重叠；core 以 size% 折算近似半尺寸兜底。
        if self.hook.has_body(sprite_id) && self.hook.has_body(other) {
          self.hook.touching(sprite_id, other)
        } else {
          Self::aabb_overlap(a, target)
        }
      }
    }
  }

  /// 近似 AABB 重叠判定：半尺寸按 size% 折算为正方形（无 adapter 精确精灵尺寸）。
  fn aabb_overlap(a: &SpriteState, b: &SpriteState) -> bool {
    let a_hw = a.size / 2.0;
    let a_hh = a.size / 2.0;
    let b_hw = b.size / 2.0;
    let b_hh = b.size / 2.0;
    !(a.x + a_hw < b.x - b_hw
      || a.x - a_hw > b.x + b_hw
      || a.y + a_hh < b.y - b_hh
      || a.y - a_hh > b.y + b_hh)
  }

  fn exec_node(&mut self, sprite_id: &str, node: &IRNode) -> NodeSignal {
    match node {
      IRNode::Move { steps } => {
        let steps = self.num(sprite_id, steps);
        if let Some(sprite) = self.sprites.get_mut(sprite_id) {
          let rad = normalize_direction(sprite.direction).to_radians();
          sprite.x += rad.sin() * steps;
          sprite.y += rad.cos() * steps;
        }
        NodeSignal::Continue
      }
      IRNode::Turn { degrees } => {
        let degrees = self.num(sprite_id, degrees);
        if let Some(sprite) = self.sprites.get_mut(sprite_id) {
          sprite.direction = normalize_direction(sprite.direction + degrees);
        }
        NodeSignal::Continue
      }
      IRNode::Point { direction } => {
        let direction = self.num(sprite_id, direction);
        if let Some(sprite) = self.sprites.get_mut(sprite_id) {
          sprite.direction = normalize_direction(direction);
        }
        NodeSignal::Continue
      }
      IRNode::Goto { x, y } => {
        let x = self.num(sprite_id, x);
        let y = self.num(sprite_id, y);
        if let Some(sprite) = self.sprites.get_mut(sprite_id) {
          sprite.x = x;
          sprite.y = y;
        }
        NodeSignal::Continue
      }
      IRNode::GotoSprite { sprite_id: target } => {
        let target = self.sprites.get(target).map(|t| (t.x, t.y));
        if let (Some((tx, ty)), Some(sprite)) = (target, self.sprites.get_mut(sprite_id)) {
          sprite.x = tx;
          sprite.y = ty;
        }
        NodeSignal::Continue
      }
      IRNode::Glide { seconds, x, y } => {
        let seconds = self.num(sprite_id, seconds);
        let to_x = self.num(sprite_id, x);
        let to_y = self.num(sprite_id, y);
        let Some((from_x, from_y)) = self.sprites.get(sprite_id).map(|s| (s.x, s.y)) else {
          return NodeSignal::Continue;
        };
        // 时长非正：直接就位，不进入跨帧滑行。
        if seconds <= 0.0 {
          if let Some(sprite) = self.sprites.get_mut(sprite_id) {
            sprite.x = to_x;
            sprite.y = to_y;
          }
          return NodeSignal::Continue;
        }
        let frames = ((seconds * 1000.0) / FIXED_DT_MS).round().max(1.0) as u32;
        NodeSignal::EnterGlide(GlideState {
          from_x,
          from_y,
          to_x,
          to_y,
          frames,
          done: 0,
        })
      }
      IRNode::ChangeX { value } => {
        let value = self.num(sprite_id, value);
        if let Some(sprite) = self.sprites.get_mut(sprite_id) {
          sprite.x += value;
        }
        NodeSignal::Continue
      }
      IRNode::ChangeY { value } => {
        let value = self.num(sprite_id, value);
        if let Some(sprite) = self.sprites.get_mut(sprite_id) {
          sprite.y += value;
        }
        NodeSignal::Continue
      }
      IRNode::Bounce => {
        // 近似反弹：按舞台边界夹取并翻转方向（精灵半尺寸以 size% 折算，未接 adapter 精确尺寸）。
        let half_w = self.project.stage.width / 2.0;
        let half_h = self.project.stage.height / 2.0;
        let Some(sprite) = self.sprites.get_mut(sprite_id) else {
          return NodeSignal::Continue;
        };
        let hw = sprite.size / 2.0;
        let hh = sprite.size / 2.0;
        let mut hit_x = false;
        let mut hit_y = false;
        if sprite.x - hw < -half_w || sprite.x + hw > half_w {
          sprite.direction = normalize_direction(180.0 - sprite.direction);
          hit_x = true;
        }
        if sprite.y - hh < -half_h || sprite.y + hh > half_h {
          sprite.direction = normalize_direction(-sprite.direction);
          hit_y = true;
        }
        if hit_x {
          sprite.x = (-half_w + hw).max((half_w - hw).min(sprite.x));
        }
        if hit_y {
          sprite.y = (-half_h + hh).max((half_h - hh).min(sprite.y));
        }
        NodeSignal::Continue
      }
      IRNode::SetRotationStyle { style } => {
        if let Some(sprite) = self.sprites.get_mut(sprite_id) {
          sprite.rotation_style = *style;
        }
        NodeSignal::Continue
      }
      IRNode::Show => {
        if let Some(sprite) = self.sprites.get_mut(sprite_id) {
          sprite.visible = true;
        }
        NodeSignal::Continue
      }
      IRNode::Hide => {
        if let Some(sprite) = self.sprites.get_mut(sprite_id) {
          sprite.visible = false;
        }
        NodeSignal::Continue
      }
      IRNode::NextCostume => {
        let count = self
          .project
          .sprites
          .iter()
          .find(|s| s.id == sprite_id)
          .map(|s| s.costumes.len())
          .unwrap_or(0);
        if count > 0 {
          if let Some(sprite) = self.sprites.get_mut(sprite_id) {
            sprite.costume_index = (sprite.costume_index + 1) % count;
          }
        }
        NodeSignal::Continue
      }
      IRNode::SwitchCostume { costume } => {
        let index = self
          .project
          .sprites
          .iter()
          .find(|s| s.id == sprite_id)
          .and_then(|s| s.costumes.iter().position(|c| &c.name == costume))
          .unwrap_or(usize::MAX);
        if index != usize::MAX {
          if let Some(sprite) = self.sprites.get_mut(sprite_id) {
            sprite.costume_index = index;
          }
        }
        NodeSignal::Continue
      }
      IRNode::SetSize { percent } => {
        let percent = self.num(sprite_id, percent);
        if let Some(sprite) = self.sprites.get_mut(sprite_id) {
          sprite.size = percent;
        }
        NodeSignal::Continue
      }
      IRNode::SetLayer { front } => {
        let z: Vec<i32> = self.sprites.values().map(|s| s.z_index).collect();
        let max = z.iter().copied().max().unwrap_or(0);
        let min = z.iter().copied().min().unwrap_or(0);
        if let Some(sprite) = self.sprites.get_mut(sprite_id) {
          sprite.z_index = if *front { max + 1 } else { min - 1 };
        }
        NodeSignal::Continue
      }
      IRNode::SetVar { var_id, value } => {
        let v = self.eval(sprite_id, value).into_variable();
        self.variables.insert(var_id.clone(), v);
        NodeSignal::Continue
      }
      IRNode::ChangeVar { var_id, value } => {
        let current = match self.variables.get(var_id) {
          Some(VariableValue::Number(n)) => *n,
          Some(VariableValue::Text(s)) => s.trim().parse::<f64>().unwrap_or(0.0),
          None => 0.0,
        };
        let next = current + self.eval(sprite_id, value).as_number();
        self.variables
          .insert(var_id.clone(), VariableValue::Number(next));
        NodeSignal::Continue
      }
      IRNode::If { cond, then } => {
        if self.eval(sprite_id, cond).truthy() {
          NodeSignal::PushFrame { body: then.clone(), repeat_left: 0 }
        } else {
          NodeSignal::Continue
        }
      }
      IRNode::IfElse { cond, then, r#else } => {
        let body = if self.eval(sprite_id, cond).truthy() {
          then.clone()
        } else {
          r#else.clone()
        };
        NodeSignal::PushFrame { body, repeat_left: 0 }
      }
      IRNode::Repeat { times, body } => {
        let n = (self.num(sprite_id, times).round() as i64).max(0) as u32;
        if n > 0 {
          NodeSignal::PushFrame { body: body.clone(), repeat_left: n }
        } else {
          NodeSignal::Continue
        }
      }
      IRNode::Forever { body } => NodeSignal::EnterForever(body.clone()),
      IRNode::Wait { seconds } => {
        let ms = (self.num(sprite_id, seconds) * 1000.0).max(0.0);
        if ms > 0.0 {
          NodeSignal::Sleep(ms)
        } else {
          NodeSignal::Continue
        }
      }
      IRNode::WaitUntil { cond } => {
        if self.eval(sprite_id, cond).truthy() {
          NodeSignal::Continue
        } else {
          NodeSignal::FrameYield
        }
      }
      IRNode::Stop { mode } => match mode {
        crate::ir::StopMode::All => NodeSignal::StopAll,
        crate::ir::StopMode::This => NodeSignal::StopThis,
      },
      IRNode::Broadcast { message } => {
        self.pending_broadcasts.push(message.clone());
        NodeSignal::Continue
      }
      IRNode::PlayerMove { speed } => {
        let speed = self.num(sprite_id, speed);
        let left = self.binding_active("left");
        let right = self.binding_active("right");
        let up = self.binding_active("up");
        let down = self.binding_active("down");
        let mut dx = 0.0;
        let mut dy = 0.0;
        if left {
          dx -= speed;
        }
        if right {
          dx += speed;
        }
        if up {
          dy += speed;
        }
        if down {
          dy -= speed;
        }
        if dx != 0.0 || dy != 0.0 {
          if let Some(sprite) = self.sprites.get_mut(sprite_id) {
            sprite.x += dx;
            sprite.y += dy;
            if dx != 0.0 && sprite.rotation_style == RotationStyle::LeftRight {
              sprite.direction = if dx > 0.0 { 90.0 } else { 270.0 };
            }
          }
        }
        NodeSignal::Continue
      }
      // ── 物理积木：经后端 Hook 转发 ──
      IRNode::SetBodyType { body_type } => {
        self.hook.set_body_type(sprite_id, *body_type);
        NodeSignal::Continue
      }
      IRNode::ApplyForce { x, y } => {
        let x = self.num(sprite_id, x);
        let y = self.num(sprite_id, y);
        self.hook.apply_force(sprite_id, x, y);
        NodeSignal::Continue
      }
      IRNode::ApplyImpulse { x, y } => {
        let x = self.num(sprite_id, x);
        let y = self.num(sprite_id, y);
        self.hook.apply_impulse(sprite_id, x, y);
        NodeSignal::Continue
      }
      IRNode::SetVelocity { vx, vy } => {
        let vx = self.num(sprite_id, vx);
        let vy = self.num(sprite_id, vy);
        self.hook.set_velocity(sprite_id, vx, vy);
        NodeSignal::Continue
      }
      IRNode::SetFriction { value } => {
        let value = self.num(sprite_id, value);
        self.hook.set_friction(sprite_id, value);
        NodeSignal::Continue
      }
      IRNode::SetRestitution { value } => {
        let value = self.num(sprite_id, value);
        self.hook.set_restitution(sprite_id, value);
        NodeSignal::Continue
      }
      IRNode::SetGravityScale { scale } => {
        let scale = self.num(sprite_id, scale);
        self.hook.set_gravity_scale(sprite_id, scale);
        NodeSignal::Continue
      }
      // ── 适配器 / 音频 / 气泡类：经后端 Hook 转发（默认 no-op，前端适配器接入后覆盖） ──
      IRNode::Say { text, seconds } => {
        let text = match self.eval(sprite_id, text) {
          EvalValue::Text(s) => s,
          EvalValue::Number(n) => format!("{n}"),
        };
        let seconds = self.num(sprite_id, seconds);
        self.hook.say(sprite_id, &text, seconds);
        NodeSignal::Continue
      }
      IRNode::PlaySound { sound_id } => {
        self.hook.play_sound(sound_id);
        NodeSignal::Continue
      }
      IRNode::StopSounds => {
        self.hook.stop_sounds();
        NodeSignal::Continue
      }
      IRNode::SetVolume { percent } => {
        let percent = self.num(sprite_id, percent);
        self.hook.set_volume(percent);
        NodeSignal::Continue
      }
      IRNode::SetDraggable { value } => {
        self.hook.set_draggable(sprite_id, *value);
        NodeSignal::Continue
      }
    }
  }
}

pub struct Runtime {
  project: CompiledProject,
  sprites: HashMap<String, SpriteState>,
  variables: HashMap<String, VariableValue>,
  binding_keys: HashMap<String, Vec<String>>,
  rng: RefCell<u64>,
  hook: Box<dyn BackendHook>,
  accumulator: f32,
  started: bool,
  running: bool,
  elapsed_ms: f32,
  input: InputState,
  threads: Vec<Thread>,
  pending_broadcasts: Vec<String>,
  prev_keys: HashSet<String>,
  prev_bindings: HashSet<String>,
  prev_dragging_id: Option<String>,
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
    let binding_keys: HashMap<String, Vec<String>> = project
      .input
      .as_ref()
      .map(|input| {
        input
          .bindings
          .iter()
          .map(|b| (b.id.clone(), b.keys.clone()))
          .collect()
      })
      .unwrap_or_default();
    let mut hook = hook;
    // 为带物理定义的角色注册刚体与碰撞体。碰撞体像素尺寸为近似值：基准 40×40，
    // 按角色 size% 缩放（无 adapter 精确精灵尺寸）；无物理定义的角色不进物理世界。
    for sprite in &project.sprites {
      if let Some(def) = &sprite.physics {
        let scale = sprite.size / 100.0;
        hook.add_body(
          &sprite.id,
          def,
          sprite.x,
          sprite.y,
          40.0 * scale,
          40.0 * scale,
        );
      }
    }
    Self {
      project,
      sprites,
      variables,
      binding_keys,
      rng: RefCell::new(RNG_SEED),
      hook,
      accumulator: 0.0,
      started: false,
      running: false,
      elapsed_ms: 0.0,
      input: InputState::default(),
      threads: Vec::new(),
      pending_broadcasts: Vec::new(),
      prev_keys: HashSet::new(),
      prev_bindings: HashSet::new(),
      prev_dragging_id: None,
    }
  }

  pub fn start(&mut self) {
    if self.started {
      return;
    }
    self.started = true;
    self.running = true;
    let to_start: Vec<_> = self
      .project
      .scripts
      .iter()
      .filter(|s| matches!(s.hat, Hat::Flag))
      .cloned()
      .collect();
    for script in to_start {
      self.start_thread(script.sprite_id, script.body);
    }
  }

  pub fn stop(&mut self) {
    self.running = false;
    self.threads.clear();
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
    self.handle_hats();
    self.run_threads();
    // 先推进物理世界，再把物理结果回写场景实体。
    self.hook.step_physics(dt_ms);
    let mut states: Vec<SpriteState> = self.sprites.values().cloned().collect();
    self.hook.sync_sprites(&mut states);
    for state in states {
      self.sprites.insert(state.id.clone(), state);
    }
    // 记录上一帧输入用于边沿触发
    self.prev_keys = self.input.keys_down.clone();
    self.prev_bindings = self.binding_ids_down();
    self.prev_dragging_id = self.input.dragging_id.clone();
  }

  fn binding_ids_down(&self) -> HashSet<String> {
    let mut out: HashSet<String> = self.input.touch_bindings.iter().cloned().collect();
    out.extend(self.input.keys_down.iter().cloned());
    for (id, keys) in &self.binding_keys {
      if keys.iter().any(|k| self.input.keys_down.contains(k)) {
        out.insert(id.clone());
      }
    }
    out
  }

  fn handle_hats(&mut self) {
    let scripts: Vec<_> = self.project.scripts.clone();
    for script in scripts {
      match &script.hat {
        Hat::Key { key } => {
          if self.input.keys_down.contains(key) && !self.prev_keys.contains(key) {
            self.start_thread(script.sprite_id, script.body);
          }
        }
        Hat::Input { binding_id } => {
          let active = self.binding_active(binding_id);
          if active && !self.prev_bindings.contains(binding_id) {
            self.start_thread(script.sprite_id, script.body);
          }
        }
        Hat::Click => {
          if self.input.mouse_pressed
            && self.contains_point(&script.sprite_id, self.input.mouse_x, self.input.mouse_y)
          {
            self.start_thread(script.sprite_id, script.body);
          }
        }
        Hat::Drag => {
          if let Some(dragging) = &self.input.dragging_id {
            if dragging != &self.prev_dragging_id.clone().unwrap_or_default()
              && dragging == &script.sprite_id
            {
              self.start_thread(script.sprite_id, script.body);
            }
          }
        }
        Hat::Message { .. } | Hat::Flag => {}
      }
    }
  }

  fn binding_active(&self, id: &str) -> bool {
    if self.input.touch_bindings.contains(id) {
      return true;
    }
    if let Some(keys) = self.binding_keys.get(id) {
      if keys.iter().any(|k| self.input.keys_down.contains(k)) {
        return true;
      }
    }
    // 兼容旧版：未配置绑定的事件 id 可直接作为按键 code 命中。
    self.input.keys_down.contains(id)
  }

  fn contains_point(&self, sprite_id: &str, x: f32, y: f32) -> bool {
    let Some(sprite) = self.sprites.get(sprite_id) else {
      return false;
    };
    if !sprite.visible {
      return false;
    }
    let hw = sprite.size / 2.0;
    let hh = sprite.size / 2.0;
    x >= sprite.x - hw && x <= sprite.x + hw && y >= sprite.y - hh && y <= sprite.y + hh
  }

  fn start_thread(&mut self, sprite_id: String, body: Vec<IRNode>) {
    self.threads.retain(|t| !t.done);
    self.threads.push(Thread::new(sprite_id, body, false));
  }

  fn broadcast(&mut self, message: &str) {
    let scripts: Vec<_> = self
      .project
      .scripts
      .clone()
      .into_iter()
      .filter(|s| matches!(&s.hat, Hat::Message { message: m } if m == message))
      .collect();
    for script in scripts {
      self.start_thread(script.sprite_id, script.body);
    }
  }

  fn run_threads(&mut self) {
    let elapsed = self.elapsed_ms;
    let mut stop_all = false;
    let n = self.threads.len();
    for i in 0..n {
      if stop_all {
        break;
      }
      if self.threads[i].done {
        continue;
      }
      if elapsed < self.threads[i].wait_until_ms {
        continue;
      }
      for _ in 0..INSTRUCTION_BUDGET {
        if self.threads[i].done || stop_all {
          break;
        }
        let signal = {
          let mut ctx = Ctx {
            project: &self.project,
            sprites: &mut self.sprites,
            variables: &mut self.variables,
            input: &self.input,
            binding_keys: &self.binding_keys,
            rng: &self.rng,
            hook: &mut *self.hook,
            pending_broadcasts: &mut self.pending_broadcasts,
            elapsed_ms: elapsed,
          };
          Self::step_thread(&mut self.threads[i], &mut ctx)
        };
        match signal {
          Yield::Frame => break,
          Yield::Sleep(ms) => {
            self.threads[i].wait_until_ms = elapsed + ms;
            break;
          }
          Yield::Done => {
            self.threads[i].done = true;
            break;
          }
          Yield::StopAll => {
            stop_all = true;
            break;
          }
        }
      }
    }
    if stop_all {
      for t in self.threads.iter_mut() {
        t.done = true;
      }
    }
    self.threads.retain(|t| !t.done);

    // 处理本轮广播，触发对应 message hat 线程
    let messages: Vec<String> = self.pending_broadcasts.drain(..).collect();
    for m in messages {
      self.broadcast(&m);
    }
  }

  /// 推进跨帧滑行一个插值分段；完成后清空线程滑行上下文。
  fn advance_glide(thread: &mut Thread, ctx: &mut Ctx<'_>) {
    let Some(glide) = thread.glide.as_mut() else {
      return;
    };
    glide.done += 1;
    let t = (glide.done as f32 / glide.frames as f32).min(1.0);
    let x = glide.from_x + (glide.to_x - glide.from_x) * t;
    let y = glide.from_y + (glide.to_y - glide.from_y) * t;
    if let Some(sprite) = ctx.sprites.get_mut(&thread.sprite_id) {
      sprite.x = x;
      sprite.y = y;
    }
    if glide.done >= glide.frames {
      thread.glide = None;
    }
  }

  /// 推进单个线程；返回调度信号。
  fn step_thread(thread: &mut Thread, ctx: &mut Ctx<'_>) -> Yield {
    let sprite_id = thread.sprite_id.clone();

    loop {
      // 跨帧滑行优先：未完成则推进一个插值分段并让出一帧，结束后再继续后续积木。
      if thread.glide.is_some() {
        Self::advance_glide(thread, ctx);
        return Yield::Frame;
      }

      let Some(frame) = thread.frames.last_mut() else {
        return Yield::Done;
      };

      if frame.index >= frame.nodes.len() {
        // 帧结束：重复展开或弹帧
        if frame.repeat_left > 1 {
          frame.repeat_left -= 1;
          frame.index = 0;
          // 对齐旧版：每轮 body 结束后让出一帧，下帧再执行下一轮。
          return Yield::Frame;
        } else {
          thread.frames.pop();
        }
        if thread.frames.is_empty() {
          if thread.forever {
            thread.frames.push(Frame {
              nodes: thread.body.clone(),
              index: 0,
              repeat_left: 0,
            });
            return Yield::Frame;
          }
          return Yield::Done;
        }
        continue;
      }

      let node = frame.nodes[frame.index].clone();
      frame.index += 1;

      let signal = ctx.exec_node(&sprite_id, &node);

      match signal {
        NodeSignal::Continue => {}
        NodeSignal::FrameYield => return Yield::Frame,
        NodeSignal::Sleep(ms) => return Yield::Sleep(ms),
        NodeSignal::StopThis => return Yield::Done,
        NodeSignal::StopAll => return Yield::StopAll,
        NodeSignal::PushFrame { body, repeat_left } => {
          thread.frames.push(Frame {
            nodes: body,
            index: 0,
            repeat_left,
          });
        }
        NodeSignal::EnterForever(body) => {
          thread.forever = true;
          thread.frames.push(Frame {
            nodes: body,
            index: 0,
            repeat_left: 0,
          });
        }
        NodeSignal::EnterGlide(state) => {
          thread.glide = Some(state);
          // 进入滑行当帧先就位第一分段，对齐旧版 generator 首帧插值。
          Self::advance_glide(thread, ctx);
          return Yield::Frame;
        }
      }
    }
  }

  /// 当前角色快照（跳过不可见角色，按 z_index 升序输出，供渲染后端绘制）。
  /// 造型素材 id 由工程资源表按当前造型索引解析，填充到快照供后端取纹理。
  pub fn visuals(&self) -> Vec<SpriteVisual> {
    let mut visuals: Vec<SpriteVisual> = self
      .sprites
      .values()
      .filter(|s| s.visible)
      .map(|s| {
        let mut visual = SpriteVisual::from(s);
        visual.asset_id = self
          .project
          .sprites
          .iter()
          .find(|p| p.id == s.id)
          .and_then(|p| p.costumes.get(s.costume_index))
          .map(|c| c.asset_id.clone());
        visual
      })
      .collect();
    visuals.sort_by_key(|v| v.z_index);
    visuals
  }

  pub fn sprite_state(&self, id: &str) -> Option<&SpriteState> {
    self.sprites.get(id)
  }

  pub fn variable(&self, id: &str) -> Option<&VariableValue> {
    self.variables.get(id)
  }

  /// 直接触摸模式下由引擎把角色拖到舞台坐标（对齐旧版 `setSpritePosition`）；
  /// 角色不存在时静默忽略。
  pub fn set_sprite_position(&mut self, id: &str, x: f32, y: f32) {
    if let Some(sprite) = self.sprites.get_mut(id) {
      sprite.x = x;
      sprite.y = y;
    }
  }

  /// 工程变量快照（id / 名称 / 当前值），对齐旧版 `getVariables()`；
  /// 运行时缺失的变量按旧版语义兜底为数值 0。
  pub fn variable_list(&self) -> Vec<(String, String, VariableValue)> {
    self.project
      .variables
      .iter()
      .map(|v| {
        let value = self
          .variables
          .get(&v.id)
          .cloned()
          .unwrap_or(VariableValue::Number(0.0));
        (v.id.clone(), v.name.clone(), value)
      })
      .collect()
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

  /// 注入本帧输入快照（由适配器在每帧读取后调用）。
  pub fn set_input(&mut self, input: InputState) {
    self.input = input;
  }

  /// 当前输入快照（只读）。
  pub fn input(&self) -> &InputState {
    &self.input
  }
}

/// 线程调度信号（内部）。
enum Yield {
  Frame,
  Sleep(f32),
  Done,
  StopAll,
}
