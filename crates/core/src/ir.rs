//! 积木编译器输出：IR（运行时唯一执行对象）。
//! 与旧版 `packages/project/src/ir.ts` 对齐，前端 Blockly 编译后产出此结构。

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ArithOp {
  Add,
  Sub,
  Mul,
  Div,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CompareOp {
  Gt,
  Lt,
  Eq,
  Le,
  Ge,
  Ne,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TouchingTarget {
  Sprite { sprite_id: String },
  Edge,
  Mouse,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum IRExpr {
  #[serde(rename = "const")]
  Const { value: ConstValue },
  Var { var_id: String },
  Arith {
    op: ArithOp,
    left: Box<IRExpr>,
    right: Box<IRExpr>,
  },
  Compare {
    op: CompareOp,
    left: Box<IRExpr>,
    right: Box<IRExpr>,
  },
  Logic {
    op: LogicOp,
    left: Box<IRExpr>,
    right: Box<IRExpr>,
  },
  Not {
    value: Box<IRExpr>,
  },
  Random {
    min: Box<IRExpr>,
    max: Box<IRExpr>,
  },
  Round {
    value: Box<IRExpr>,
  },
  Touching {
    target: TouchingTarget,
  },
  Keydown {
    key: String,
  },
  Input {
    binding_id: String,
  },
  Mousedown,
  Timer,
  Xpos,
  Ypos,
  Direction,
  PointerX,
  PointerY,
  Dragging,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ConstValue {
  Number(f64),
  Text(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogicOp {
  And,
  Or,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op")]
pub enum IRNode {
  Move { steps: IRExpr },
  Turn { degrees: IRExpr },
  Point { direction: IRExpr },
  Goto { x: IRExpr, y: IRExpr },
  GotoSprite { sprite_id: String },
  Glide {
    seconds: IRExpr,
    x: IRExpr,
    y: IRExpr,
  },
  ChangeX { value: IRExpr },
  ChangeY { value: IRExpr },
  Bounce,
  SetRotationStyle { style: crate::model::RotationStyle },
  Say { text: IRExpr, seconds: IRExpr },
  Show,
  Hide,
  NextCostume,
  SwitchCostume { costume: String },
  SetSize { percent: IRExpr },
  SetLayer { front: bool },
  PlaySound { sound_id: String },
  StopSounds,
  SetVolume { percent: IRExpr },
  Wait { seconds: IRExpr },
  WaitUntil { cond: IRExpr },
  Repeat { times: IRExpr, body: Vec<IRNode> },
  Forever { body: Vec<IRNode> },
  If { cond: IRExpr, then: Vec<IRNode> },
  IfElse {
    cond: IRExpr,
    then: Vec<IRNode>,
    r#else: Vec<IRNode>,
  },
  Stop { mode: StopMode },
  Broadcast { message: String },
  SetVar { var_id: String, value: IRExpr },
  ChangeVar { var_id: String, value: IRExpr },
  SetDraggable { value: bool },
  PlayerMove { speed: IRExpr },
  // ── CobBox2 物理积木（M2 落地执行语义） ──
  SetBodyType { body_type: crate::model::BodyType },
  ApplyForce { x: IRExpr, y: IRExpr },
  ApplyImpulse { x: IRExpr, y: IRExpr },
  SetVelocity { vx: IRExpr, vy: IRExpr },
  SetFriction { value: IRExpr },
  SetRestitution { value: IRExpr },
  SetGravityScale { scale: IRExpr },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StopMode {
  All,
  This,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Hat {
  Flag,
  Key { key: String },
  Input { binding_id: String },
  Click,
  Drag,
  Message { message: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompiledScript {
  pub sprite_id: String,
  pub hat: Hat,
  pub body: Vec<IRNode>,
}

/// 编译后的工程：核心运行时消费对象。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledProject {
  pub stage: crate::model::StageDef,
  pub assets: Vec<crate::model::AssetDef>,
  pub variables: Vec<crate::model::VariableDef>,
  pub sprites: Vec<crate::model::SpriteDef>,
  pub scripts: Vec<CompiledScript>,
}
