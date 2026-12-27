//! 工程数据模型（对应 CobBox 旧版 `packages/project/src/types.ts`）。
//!
//! 坐标沿用 Scratch 约定：原点在舞台中心，+y 向上。序列化格式与 `.gproj` JSON 对齐，
//! 保证旧工程文件可被 Rust 核心读取。

use serde::{Deserialize, Serialize};

/// 旋转风格：全向旋转 / 左右翻转 / 不旋转
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RotationStyle {
  AllAround,
  LeftRight,
  None,
}

impl Default for RotationStyle {
  fn default() -> Self {
    RotationStyle::AllAround
  }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AssetKind {
  Image,
  Audio,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetDef {
  pub id: String,
  pub name: String,
  pub kind: AssetKind,
  #[serde(skip_serializing_if = "Option::is_none", alias = "dataUrl")]
  pub data_url: Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CostumeDef {
  pub name: String,
  #[serde(alias = "assetId")]
  pub asset_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoundDef {
  pub id: String,
  pub name: String,
  #[serde(alias = "assetId")]
  pub asset_id: String,
}

/// 刚体类型：静态 / 运动学 / 动态（物理 crate 消费）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum BodyType {
  #[default]
  Static,
  Kinematic,
  Dynamic,
}

/// 碰撞体形状
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ColliderShape {
  #[default]
  Rect,
  Circle,
}

/// 角色物理属性（可选；缺省表示该角色不参与物理模拟）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhysicsBodyDef {
  #[serde(default, alias = "bodyType")]
  pub body_type: BodyType,
  #[serde(default)]
  pub shape: ColliderShape,
  /// 密度（kg/m² 量级），动态刚体质量依据密度与碰撞体尺寸计算
  #[serde(default = "default_density")]
  pub density: f32,
  /// 摩擦系数 0..1
  #[serde(default = "default_friction")]
  pub friction: f32,
  /// 弹性（恢复系数）0..1
  #[serde(default = "default_restitution")]
  pub restitution: f32,
  /// 重力缩放，0 = 不受重力影响
  #[serde(default = "default_gravity_scale", alias = "gravityScale")]
  pub gravity_scale: f32,
  /// 传感器碰撞体：只检测重叠 / 接触查询，不产生物理接触力与碰撞响应
  #[serde(default)]
  pub sensor: bool,
  /// 连续碰撞检测（CCD）：高速刚体逐扫掠防隧穿，默认关闭
  #[serde(default)]
  pub ccd: bool,
  /// 碰撞层归属位掩码（u32 各 bit 对应一层）；默认全部层
  #[serde(default = "default_all_groups", alias = "collisionMemberships")]
  pub collision_memberships: u32,
  /// 可碰撞层过滤位掩码；默认与全部层碰撞
  #[serde(default = "default_all_groups", alias = "collisionFilter")]
  pub collision_filter: u32,
}

fn default_density() -> f32 {
  1.0
}
fn default_friction() -> f32 {
  0.2
}
fn default_restitution() -> f32 {
  0.0
}
fn default_gravity_scale() -> f32 {
  1.0
}
fn default_all_groups() -> u32 {
  u32::MAX
}

impl Default for PhysicsBodyDef {
  fn default() -> Self {
    Self {
      body_type: BodyType::default(),
      shape: ColliderShape::default(),
      density: default_density(),
      friction: default_friction(),
      restitution: default_restitution(),
      gravity_scale: default_gravity_scale(),
      sensor: false,
      ccd: false,
      collision_memberships: u32::MAX,
      collision_filter: u32::MAX,
    }
  }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpriteDef {
  pub id: String,
  pub name: String,
  /// Scratch 坐标系 x
  pub x: f32,
  /// Scratch 坐标系 y
  pub y: f32,
  /// 方向 0..359，0 = 上，90 = 右
  pub rotation: f32,
  /// 大小百分比
  pub size: f32,
  pub visible: bool,
  #[serde(alias = "zIndex")]
  pub z_index: i32,
  #[serde(default, alias = "rotationStyle")]
  pub rotation_style: RotationStyle,
  #[serde(skip_serializing_if = "Option::is_none", alias = "groupId")]
  pub group_id: Option<String>,
  pub costumes: Vec<CostumeDef>,
  pub sounds: Vec<SoundDef>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub physics: Option<PhysicsBodyDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpriteGroupDef {
  pub id: String,
  pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StageDef {
  pub width: f32,
  pub height: f32,
  pub background: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VariableDef {
  pub id: String,
  pub name: String,
  pub value: VariableValue,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum VariableValue {
  Number(f64),
  Text(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InputBinding {
  pub id: String,
  pub name: String,
  /// KeyboardEvent.code 列表
  pub keys: Vec<String>,
}

/// 输入事件配置：core 仅消费按键绑定；触屏控件布局字段由编辑器 / 前端处理，反序列化时忽略。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InputConfig {
  #[serde(default)]
  pub bindings: Vec<InputBinding>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectMeta {
  pub id: String,
  pub name: String,
  #[serde(alias = "updatedAt")]
  pub updated_at: String,
}

/// 工程文件根结构（`.gproj`）。`scripts` 保留前端 Blockly 序列化状态，核心按需编译为 IR。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectDoc {
  #[serde(default = "default_schema_version", alias = "schemaVersion")]
  pub schema_version: u8,
  pub meta: ProjectMeta,
  pub stage: StageDef,
  pub assets: Vec<AssetDef>,
  pub variables: Vec<VariableDef>,
  pub sprites: Vec<SpriteDef>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub groups: Option<Vec<SpriteGroupDef>>,
  #[serde(skip_serializing_if = "Option::is_none", default)]
  pub input: Option<InputConfig>,
  /// spriteId -> Blockly 序列化工作区状态
  pub scripts: std::collections::HashMap<String, serde_json::Value>,
}

fn default_schema_version() -> u8 {
  1
}

/// 工程校验：返回首个非法问题，合法返回 Ok(())。
pub fn validate(doc: &crate::ir::CompiledProject) -> Result<(), String> {
  if doc.stage.width <= 0.0 {
    return Err("stage.width 必须为正数".to_string());
  }
  if doc.stage.height <= 0.0 {
    return Err("stage.height 必须为正数".to_string());
  }
  if doc.sprites.is_empty() {
    return Err("工程至少需要一个角色".to_string());
  }
  for sprite in &doc.sprites {
    if sprite.id.is_empty() {
      return Err("存在 id 为空的角色".to_string());
    }
    if sprite.size <= 0.0 {
      return Err(format!("角色 {} 的大小必须为正数", sprite.name));
    }
  }
  Ok(())
}
