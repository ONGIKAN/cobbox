//! IR 脚本解释器支撑类型：输入快照、表达式求值值、协程式线程栈帧。
//!
//! 调度与积木执行由 [`crate::runtime::Runtime`] 组合调用；本模块保持引擎 / 物理 / 渲染无关。
//! 语义对齐旧版 `packages/runtime/src/runtime.ts`：hat 线程协作式调度、顺序 / 条件 / 重复 /
//! 永久 / 等待 / 等待直到 / 广播。

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::model::VariableValue;

/// 运行时输入快照（Scratch 坐标系）。对应旧版 `adapter.ts` 的 `InputState`。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InputState {
  /// 当前按住的按键 code 集合
  pub keys_down: HashSet<String>,
  /// 触屏控件当前按下的输入事件 id（摇杆 / 按钮）
  pub touch_bindings: HashSet<String>,
  pub mouse_down: bool,
  /// 本帧内按下（边沿），由适配器在每次读取后清除
  pub mouse_pressed: bool,
  pub mouse_x: f32,
  pub mouse_y: f32,
  /// 当前被拖动的角色 id（未拖动为 None）
  pub dragging_id: Option<String>,
}

/// 表达式求值结果：数值或文本。
#[derive(Debug, Clone, PartialEq)]
pub enum EvalValue {
  Number(f64),
  Text(String),
}

impl EvalValue {
  /// 转为数值；非法文本按旧版语义归一为 0。
  pub fn as_number(&self) -> f64 {
    match self {
      EvalValue::Number(n) => {
        if n.is_finite() {
          *n
        } else {
          0.0
        }
      }
      EvalValue::Text(s) => {
        let trimmed = s.trim();
        trimmed.parse::<f64>().unwrap_or(0.0)
      }
    }
  }

  /// 真值判定（对齐旧版 `truthy`）：非零数值为真；非空文本且不等于 "0" / "false" 为真。
  pub fn truthy(&self) -> bool {
    match self {
      EvalValue::Number(n) => *n != 0.0 && !n.is_nan(),
      EvalValue::Text(s) => {
        let lower = s.trim().to_lowercase();
        !s.trim().is_empty() && lower != "0" && lower != "false"
      }
    }
  }

  /// 落库到工程变量。
  pub fn into_variable(self) -> VariableValue {
    match self {
      EvalValue::Number(n) => VariableValue::Number(n),
      EvalValue::Text(s) => VariableValue::Text(s),
    }
  }
}

impl From<VariableValue> for EvalValue {
  fn from(v: VariableValue) -> Self {
    match v {
      VariableValue::Number(n) => EvalValue::Number(n),
      VariableValue::Text(s) => EvalValue::Text(s),
    }
  }
}

/// 角度归一到 0..360。
pub fn normalize_direction(deg: f32) -> f32 {
  ((deg % 360.0) + 360.0) % 360.0
}

/// 线程调用栈帧：一段待执行的 IR 节点序列。
pub(crate) struct Frame {
  pub(crate) nodes: Vec<crate::ir::IRNode>,
  pub(crate) index: usize,
  /// 剩余重复次数；0 表示普通顺序帧（不重复展开）。
  pub(crate) repeat_left: u32,
}

/// 跨帧滑行状态：记录起点、终点与剩余帧数，逐帧线性插值（对齐旧版 generator 滑行语义）。
pub(crate) struct GlideState {
  pub(crate) from_x: f32,
  pub(crate) from_y: f32,
  pub(crate) to_x: f32,
  pub(crate) to_y: f32,
  /// 总滑行帧数（按固定步长折算）。
  pub(crate) frames: u32,
  /// 已完成帧数。
  pub(crate) done: u32,
}

/// 一个 hat 触发出的协程式脚本线程。
pub(crate) struct Thread {
  pub(crate) sprite_id: String,
  /// 脚本原始节点序列（永久循环结束后重新压帧使用）。
  pub(crate) body: Vec<crate::ir::IRNode>,
  pub(crate) frames: Vec<Frame>,
  /// 线程暂停到该时间点之前不被调度（毫秒，运行时时间轴）。
  pub(crate) wait_until_ms: f32,
  pub(crate) done: bool,
  /// 永久循环：帧结束后重新压入 body 帧并让出一帧。
  pub(crate) forever: bool,
  /// 跨帧滑行协程上下文；存在即线程当前处于滑行分段中。
  pub(crate) glide: Option<GlideState>,
}

impl Thread {
  pub(crate) fn new(sprite_id: String, body: Vec<crate::ir::IRNode>, forever: bool) -> Self {
    let frames = vec![Frame {
      nodes: body.clone(),
      index: 0,
      repeat_left: 0,
    }];
    Self {
      sprite_id,
      body,
      frames,
      wait_until_ms: 0.0,
      done: false,
      forever,
      glide: None,
    }
  }
}
