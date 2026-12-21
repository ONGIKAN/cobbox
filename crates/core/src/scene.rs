//! 运行时场景实体状态与对外快照（对应旧版 `runtime/src/adapter.ts` 的 `SpriteState` / `SpriteVisual`）。

use serde::{Deserialize, Serialize};

use crate::model::RotationStyle;

/// 运行时角色状态（可变；坐标为 Scratch 坐标系）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpriteState {
  pub id: String,
  pub x: f32,
  pub y: f32,
  pub direction: f32,
  pub size: f32,
  pub visible: bool,
  pub z_index: i32,
  pub rotation_style: RotationStyle,
  pub costume_index: usize,
}

/// 每帧交给渲染后端的角色快照（只读视图）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpriteVisual {
  pub id: String,
  pub x: f32,
  pub y: f32,
  pub direction: f32,
  pub size: f32,
  pub visible: bool,
  pub z_index: i32,
  pub rotation_style: RotationStyle,
  pub costume_index: usize,
  /// 当前造型对应的素材 id（由运行时从工程资源表解析，后端据此取纹理）
  pub asset_id: Option<String>,
}

impl From<&SpriteState> for SpriteVisual {
  fn from(s: &SpriteState) -> Self {
    Self {
      id: s.id.clone(),
      x: s.x,
      y: s.y,
      direction: s.direction,
      size: s.size,
      visible: s.visible,
      z_index: s.z_index,
      rotation_style: s.rotation_style,
      costume_index: s.costume_index,
      asset_id: None,
    }
  }
}
