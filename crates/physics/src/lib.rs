//! CobBox2 2D 物理后端（rapier2d 0.36 封装）。
//!
//! 坐标系：对外沿用 Scratch 约定（原点舞台中心，+y 向上）；内部按 [`PPM`] 换算到 rapier 米制世界。
//! 本 crate 实现 [`cobbox_core::runtime::BackendHook`]，可直接注入 Rust 核心运行时。

use std::collections::HashMap;

use cobbox_core::model::{BodyType, ColliderShape, PhysicsBodyDef};
use cobbox_core::runtime::{BackendHook, SpriteState};
use rapier2d::prelude::*;

/// 像素 / 米 换算比例：1 米 = 100 像素
pub const PPM: f32 = 100.0;

fn px_to_meter(px: f32) -> f32 {
  px / PPM
}

/// 角色刚体 + 碰撞体句柄
#[derive(Clone, Copy)]
struct BodyHandles {
  body: RigidBodyHandle,
  collider: ColliderHandle,
}

/// 物理世界：包装 rapier [`PhysicsWorld`]，维护角色 id → 句柄映射。
pub struct PhysicsWorld {
  world: rapier2d::prelude::PhysicsWorld,
  bodies: HashMap<String, BodyHandles>,
}

impl PhysicsWorld {
  /// 创建世界。`gravity_scale` 为全局重力缩放（0 = 无重力）。
  pub fn new(gravity_scale: f32) -> Self {
    let mut world = rapier2d::prelude::PhysicsWorld::new();
    world.gravity = Vector::new(0.0, -9.81 * gravity_scale);
    Self {
      world,
      bodies: HashMap::new(),
    }
  }

  /// 为角色创建刚体与碰撞体。`pixel_w` / `pixel_h` 为角色显示尺寸（像素）。
  pub fn add_body(
    &mut self,
    id: &str,
    def: &PhysicsBodyDef,
    x: f32,
    y: f32,
    pixel_w: f32,
    pixel_h: f32,
  ) {
    let builder = match def.body_type {
      BodyType::Static => RigidBodyBuilder::fixed(),
      BodyType::Kinematic => RigidBodyBuilder::kinematic_position_based(),
      BodyType::Dynamic => RigidBodyBuilder::dynamic(),
    };
    let builder = builder.translation(Vector::new(px_to_meter(x), px_to_meter(y)));

    let half_w = px_to_meter(pixel_w.max(1.0)) / 2.0;
    let half_h = px_to_meter(pixel_h.max(1.0)) / 2.0;
    let collider = match def.shape {
      ColliderShape::Rect => ColliderBuilder::cuboid(half_w, half_h),
      ColliderShape::Circle => ColliderBuilder::ball(half_w.min(half_h)),
    };
    let collider = collider
      .density(def.density)
      .friction(def.friction)
      .restitution(def.restitution);

    let (body, collider) = self.world.insert(builder, collider);
    self.bodies.insert(
      id.to_string(),
      BodyHandles {
        body,
        collider,
      },
    );
  }

  /// 推进物理模拟一个固定步长。
  pub fn step(&mut self, _dt_ms: f32) {
    self.world.step();
  }

  /// 读取角色当前 Scratch 坐标；刚体不存在时返回 None。
  pub fn position(&self, id: &str) -> Option<(f32, f32)> {
    let handles = self.bodies.get(id)?;
    let body = self.world.bodies.get(handles.body)?;
    let t = body.translation();
    Some((t.x * PPM, t.y * PPM))
  }

  /// 施加作用力。rapier 0.36 未暴露持续力 API，这里按单步冲量等效施加（Scratch 像素力）。
  pub fn apply_force(&mut self, id: &str, fx: f32, fy: f32) {
    self.apply_impulse(id, fx, fy);
  }

  /// 施加冲量（Scratch 像素冲量）。
  pub fn apply_impulse(&mut self, id: &str, ix: f32, iy: f32) {
    let Some(handles) = self.bodies.get(id).copied() else {
      return;
    };
    if let Some(body) = self.world.bodies.get_mut(handles.body) {
      body.apply_impulse(Vector::new(px_to_meter(ix), px_to_meter(iy)), true);
    }
  }

  /// 直接设置线速度（像素 / 秒）。
  pub fn set_velocity(&mut self, id: &str, vx: f32, vy: f32) {
    let Some(handles) = self.bodies.get(id).copied() else {
      return;
    };
    if let Some(body) = self.world.bodies.get_mut(handles.body) {
      body.set_linvel(Vector::new(px_to_meter(vx), px_to_meter(vy)), true);
    }
  }

  pub fn set_body_type(&mut self, id: &str, body_type: BodyType) {
    let Some(handles) = self.bodies.get(id).copied() else {
      return;
    };
    let rb_type = match body_type {
      BodyType::Static => RigidBodyType::Fixed,
      BodyType::Kinematic => RigidBodyType::KinematicPositionBased,
      BodyType::Dynamic => RigidBodyType::Dynamic,
    };
    if let Some(body) = self.world.bodies.get_mut(handles.body) {
      body.set_body_type(rb_type, true);
    }
  }

  pub fn set_friction(&mut self, id: &str, value: f32) {
    let Some(handles) = self.bodies.get(id).copied() else {
      return;
    };
    if let Some(collider) = self.world.colliders.get_mut(handles.collider) {
      collider.set_friction(value.clamp(0.0, 1.0));
    }
  }

  pub fn set_restitution(&mut self, id: &str, value: f32) {
    let Some(handles) = self.bodies.get(id).copied() else {
      return;
    };
    if let Some(collider) = self.world.colliders.get_mut(handles.collider) {
      collider.set_restitution(value.clamp(0.0, 1.0));
    }
  }

  /// 设置刚体重力缩放（0 = 不受重力影响）。
  pub fn set_gravity_scale(&mut self, id: &str, scale: f32) {
    let Some(handles) = self.bodies.get(id).copied() else {
      return;
    };
    if let Some(body) = self.world.bodies.get_mut(handles.body) {
      body.set_gravity_scale(scale, true);
    }
  }

  /// 两角色当前是否处于接触（刚体碰撞）。
  pub fn touching(&self, a: &str, b: &str) -> bool {
    let (Some(ha), Some(hb)) = (self.bodies.get(a), self.bodies.get(b)) else {
      return false;
    };
    self
      .world
      .contact_pair(ha.collider, hb.collider)
      .map(|pair| pair.has_any_active_contact())
      .unwrap_or(false)
  }

  /// 物理世界原始句柄访问（调试 / 高级查询）。
  pub fn world(&self) -> &rapier2d::prelude::PhysicsWorld {
    &self.world
  }
}

/// 适配核心运行时的物理 Hook：把物理步进与结果回写接到 [`BackendHook`]。
pub struct PhysicsHook {
  physics: PhysicsWorld,
}

impl PhysicsHook {
  pub fn new(physics: PhysicsWorld) -> Self {
    Self { physics }
  }

  pub fn physics(&self) -> &PhysicsWorld {
    &self.physics
  }

  pub fn physics_mut(&mut self) -> &mut PhysicsWorld {
    &mut self.physics
  }
}

impl BackendHook for PhysicsHook {
  fn step_physics(&mut self, dt_ms: f32) {
    self.physics.step(dt_ms);
  }

  fn sync_sprites(&mut self, sprites: &mut [SpriteState]) {
    for sprite in sprites.iter_mut() {
      if let Some((x, y)) = self.physics.position(&sprite.id) {
        sprite.x = x;
        sprite.y = y;
      }
    }
  }

  fn apply_force(&mut self, id: &str, fx: f32, fy: f32) {
    self.physics.apply_force(id, fx, fy);
  }

  fn apply_impulse(&mut self, id: &str, ix: f32, iy: f32) {
    self.physics.apply_impulse(id, ix, iy);
  }

  fn set_velocity(&mut self, id: &str, vx: f32, vy: f32) {
    self.physics.set_velocity(id, vx, vy);
  }

  fn touching(&self, a: &str, b: &str) -> bool {
    self.physics.touching(a, b)
  }

  fn set_body_type(&mut self, id: &str, body_type: BodyType) {
    self.physics.set_body_type(id, body_type);
  }

  fn set_friction(&mut self, id: &str, value: f32) {
    self.physics.set_friction(id, value);
  }

  fn set_restitution(&mut self, id: &str, value: f32) {
    self.physics.set_restitution(id, value);
  }

  fn set_gravity_scale(&mut self, id: &str, scale: f32) {
    self.physics.set_gravity_scale(id, scale);
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn sample_def(body_type: BodyType) -> PhysicsBodyDef {
    PhysicsBodyDef {
      body_type,
      shape: ColliderShape::Rect,
      density: 1.0,
      friction: 0.2,
      restitution: 0.0,
      gravity_scale: 1.0,
    }
  }

  #[test]
  fn dynamic_body_falls_under_gravity() {
    let mut physics = PhysicsWorld::new(1.0);
    physics.add_body("a", &sample_def(BodyType::Dynamic), 0.0, 100.0, 40.0, 40.0);
    let (_, y0) = physics.position("a").unwrap();
    for _ in 0..120 {
      physics.step(1000.0 / 60.0);
    }
    let (_, y1) = physics.position("a").unwrap();
    assert!(y1 < y0, "动态刚体应在重力下下落：y0={y0}, y1={y1}");
  }

  #[test]
  fn static_body_does_not_move() {
    let mut physics = PhysicsWorld::new(1.0);
    physics.add_body("g", &sample_def(BodyType::Static), 0.0, 0.0, 200.0, 20.0);
    let (x0, y0) = physics.position("g").unwrap();
    for _ in 0..120 {
      physics.step(1000.0 / 60.0);
    }
    let (x1, y1) = physics.position("g").unwrap();
    assert_eq!((x0, y0), (x1, y1));
  }

  #[test]
  fn zero_gravity_scale_keeps_dynamic_body_up() {
    let mut physics = PhysicsWorld::new(1.0);
    physics.add_body("b", &sample_def(BodyType::Dynamic), 0.0, 100.0, 40.0, 40.0);
    physics.set_gravity_scale("b", 0.0);
    let (_, y0) = physics.position("b").unwrap();
    for _ in 0..120 {
      physics.step(1000.0 / 60.0);
    }
    let (_, y1) = physics.position("b").unwrap();
    assert!((y1 - y0).abs() < 1.0, "gravity_scale=0 应基本不下落：y0={y0}, y1={y1}");
  }
}
