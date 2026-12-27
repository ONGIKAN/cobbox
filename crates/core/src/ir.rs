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
  Sprite {
    #[serde(alias = "spriteId")]
    sprite_id: String,
  },
  Edge,
  Mouse,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum IRExpr {
  #[serde(rename = "const")]
  Const { value: ConstValue },
  #[serde(rename = "var")]
  Var {
    #[serde(alias = "varId")]
    var_id: String,
  },
  #[serde(rename = "arith")]
  Arith {
    op: ArithOp,
    left: Box<IRExpr>,
    right: Box<IRExpr>,
  },
  #[serde(rename = "compare")]
  Compare {
    op: CompareOp,
    left: Box<IRExpr>,
    right: Box<IRExpr>,
  },
  #[serde(rename = "logic")]
  Logic {
    op: LogicOp,
    left: Box<IRExpr>,
    right: Box<IRExpr>,
  },
  #[serde(rename = "not")]
  Not {
    value: Box<IRExpr>,
  },
  #[serde(rename = "random")]
  Random {
    min: Box<IRExpr>,
    max: Box<IRExpr>,
  },
  #[serde(rename = "round")]
  Round {
    value: Box<IRExpr>,
  },
  #[serde(rename = "touching")]
  Touching {
    target: TouchingTarget,
  },
  #[serde(rename = "keydown")]
  Keydown {
    key: String,
  },
  #[serde(rename = "input")]
  Input {
    #[serde(alias = "bindingId")]
    binding_id: String,
  },
  #[serde(rename = "mousedown")]
  Mousedown,
  #[serde(rename = "timer")]
  Timer,
  #[serde(rename = "xpos")]
  Xpos,
  #[serde(rename = "ypos")]
  Ypos,
  #[serde(rename = "direction")]
  Direction,
  #[serde(rename = "pointerx")]
  PointerX,
  #[serde(rename = "pointery")]
  PointerY,
  #[serde(rename = "dragging")]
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
  #[serde(rename = "move")]
  Move { steps: IRExpr },
  #[serde(rename = "turn")]
  Turn { degrees: IRExpr },
  #[serde(rename = "point")]
  Point { direction: IRExpr },
  #[serde(rename = "goto")]
  Goto { x: IRExpr, y: IRExpr },
  #[serde(rename = "gotoSprite")]
  GotoSprite {
    #[serde(alias = "spriteId")]
    sprite_id: String,
  },
  #[serde(rename = "glide")]
  Glide {
    seconds: IRExpr,
    x: IRExpr,
    y: IRExpr,
  },
  #[serde(rename = "changeX")]
  ChangeX { value: IRExpr },
  #[serde(rename = "changeY")]
  ChangeY { value: IRExpr },
  #[serde(rename = "bounce")]
  Bounce,
  #[serde(rename = "setRotationStyle")]
  SetRotationStyle { style: crate::model::RotationStyle },
  #[serde(rename = "say")]
  Say { text: IRExpr, seconds: IRExpr },
  #[serde(rename = "show")]
  Show,
  #[serde(rename = "hide")]
  Hide,
  #[serde(rename = "nextCostume")]
  NextCostume,
  #[serde(rename = "switchCostume")]
  SwitchCostume { costume: String },
  #[serde(rename = "setSize")]
  SetSize { percent: IRExpr },
  #[serde(rename = "setLayer")]
  SetLayer { front: bool },
  #[serde(rename = "playSound")]
  PlaySound {
    #[serde(alias = "soundId")]
    sound_id: String,
  },
  #[serde(rename = "stopSounds")]
  StopSounds,
  #[serde(rename = "setVolume")]
  SetVolume { percent: IRExpr },
  #[serde(rename = "wait")]
  Wait { seconds: IRExpr },
  #[serde(rename = "waitUntil")]
  WaitUntil { cond: IRExpr },
  #[serde(rename = "repeat")]
  Repeat { times: IRExpr, body: Vec<IRNode> },
  #[serde(rename = "forever")]
  Forever { body: Vec<IRNode> },
  #[serde(rename = "if")]
  If { cond: IRExpr, then: Vec<IRNode> },
  #[serde(rename = "ifElse")]
  IfElse {
    cond: IRExpr,
    then: Vec<IRNode>,
    r#else: Vec<IRNode>,
  },
  #[serde(rename = "stop")]
  Stop { mode: StopMode },
  #[serde(rename = "broadcast")]
  Broadcast { message: String },
  #[serde(rename = "setVar")]
  SetVar {
    #[serde(alias = "varId")]
    var_id: String,
    value: IRExpr,
  },
  #[serde(rename = "changeVar")]
  ChangeVar {
    #[serde(alias = "varId")]
    var_id: String,
    value: IRExpr,
  },
  #[serde(rename = "setDraggable")]
  SetDraggable { value: bool },
  #[serde(rename = "playerMove")]
  PlayerMove { speed: IRExpr },
  // ── CobBox2 物理积木（M2 落地执行语义） ──
  #[serde(rename = "setBodyType")]
  SetBodyType {
    #[serde(alias = "bodyType")]
    body_type: crate::model::BodyType,
  },
  #[serde(rename = "applyForce")]
  ApplyForce { x: IRExpr, y: IRExpr },
  #[serde(rename = "applyImpulse")]
  ApplyImpulse { x: IRExpr, y: IRExpr },
  #[serde(rename = "setVelocity")]
  SetVelocity { vx: IRExpr, vy: IRExpr },
  #[serde(rename = "setFriction")]
  SetFriction { value: IRExpr },
  #[serde(rename = "setRestitution")]
  SetRestitution { value: IRExpr },
  #[serde(rename = "setGravityScale")]
  SetGravityScale { scale: IRExpr },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StopMode {
  All,
  This,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Hat {
  Flag,
  Key { key: String },
  Input {
    #[serde(alias = "bindingId")]
    binding_id: String,
  },
  Click,
  Drag,
  Message { message: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompiledScript {
  #[serde(alias = "spriteId")]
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
  #[serde(default)]
  pub input: Option<crate::model::InputConfig>,
  pub scripts: Vec<CompiledScript>,
}
