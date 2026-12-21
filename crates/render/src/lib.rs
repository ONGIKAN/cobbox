//! 渲染抽象层。
//!
//! 核心运行时只产出 [`RenderItem`] 快照，具体绘制由后端实现 [`RenderBackend`]：
//! - WASM 2D canvas 后端（Web / Tauri / Capacitor）
//! - wgpu 后端（原生 / WebGPU，M3 接入）
//!
//! 这样同一套 core 可在不同后端渲染，对应 CobBox2 混合双后端目标。

use cobbox_core::model::RotationStyle;
use cobbox_core::scene::SpriteVisual;
use serde::{Deserialize, Serialize};

/// 一帧内待绘制的角色图元（Scratch 坐标系）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenderItem {
  pub id: String,
  pub x: f32,
  pub y: f32,
  pub direction: f32,
  pub size: f32,
  pub visible: bool,
  pub z_index: i32,
  pub rotation_style: RotationStyle,
  pub costume_index: usize,
  /// 造型对应的素材 id（由工程资源表解析，后端据此取纹理）
  pub asset_id: Option<String>,
}

impl From<&SpriteVisual> for RenderItem {
  fn from(v: &SpriteVisual) -> Self {
    Self {
      id: v.id.clone(),
      x: v.x,
      y: v.y,
      direction: v.direction,
      size: v.size,
      visible: v.visible,
      z_index: v.z_index,
      rotation_style: v.rotation_style,
      costume_index: v.costume_index,
      asset_id: v.asset_id.clone(),
    }
  }
}

/// 渲染后端接口。
pub trait RenderBackend {
  /// 绘制一帧图元（按 z_index 升序传入）。
  fn render(&mut self, items: &[RenderItem]);
  /// 调整画布尺寸（舞台宽高，像素）。
  fn resize(&mut self, _width: f32, _height: f32) {}
  /// 释放后端资源。
  fn destroy(&mut self) {}
}

/// 从核心快照批量生成渲染图元。
///
/// 不可见角色不产出图元；剩余图元按 `z_index` 稳定升序排列，保证后端按从底到顶绘制。
pub fn items_from_visuals(visuals: &[SpriteVisual]) -> Vec<RenderItem> {
  let mut items: Vec<RenderItem> = visuals
    .iter()
    .filter(|v| v.visible)
    .map(RenderItem::from)
    .collect();
  items.sort_by_key(|i| i.z_index);
  items
}

#[cfg(test)]
mod tests {
  use super::*;

  fn visual(
    id: &str,
    z_index: i32,
    visible: bool,
    asset_id: Option<&str>,
  ) -> SpriteVisual {
    SpriteVisual {
      id: id.to_string(),
      x: 10.0,
      y: -20.0,
      direction: 90.0,
      size: 100.0,
      visible,
      z_index,
      rotation_style: RotationStyle::LeftRight,
      costume_index: 0,
      asset_id: asset_id.map(|s| s.to_string()),
    }
  }

  #[test]
  fn converts_visuals_to_items() {
    let visual = visual("a", 1, true, Some("ac1"));
    let items = items_from_visuals(&[visual]);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].x, 10.0);
    assert_eq!(items[0].y, -20.0);
    assert_eq!(items[0].asset_id, Some("ac1".to_string()));
  }

  #[test]
  fn sorts_by_z_index_and_drops_invisible() {
    // 输入顺序打乱，且混入不可见角色；输出应按 z_index 升序并剔除不可见项。
    let visuals = vec![
      visual("back", 5, true, None),
      visual("hidden", 2, false, None),
      visual("front", 1, true, None),
      visual("mid", 3, true, None),
    ];
    let items = items_from_visuals(&visuals);
    let order: Vec<&str> = items.iter().map(|i| i.id.as_str()).collect();
    assert_eq!(order, vec!["front", "mid", "back"]);
    assert!(items.iter().all(|i| i.visible));
  }

  #[test]
  fn asset_id_is_passed_through_to_item() {
    let visuals = vec![visual("a", 1, true, Some("tex-9"))];
    let items = items_from_visuals(&visuals);
    assert_eq!(items[0].asset_id, Some("tex-9".to_string()));
  }
}
