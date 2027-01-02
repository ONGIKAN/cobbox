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

/// 归一化滑动关节方向向量；零向量兜底为水平 +X 轴。
fn normalized_axis(axis: (f32, f32)) -> Vector {
  let len = (axis.0 * axis.0 + axis.1 * axis.1).sqrt();
  if len <= f32::EPSILON {
    Vector::new(1.0, 0.0)
  } else {
    Vector::new(axis.0 / len, axis.1 / len)
  }
}

/// 角色刚体 + 碰撞体句柄
#[derive(Clone, Copy)]
struct BodyHandles {
  body: RigidBodyHandle,
  collider: ColliderHandle,
}

/// 关节句柄 + 附着刚体记录（用于刚体移除时同步清理映射）
#[derive(Clone)]
struct JointHandles {
  handle: ImpulseJointHandle,
  body_a: String,
  body_b: String,
}

/// 物理世界：包装 rapier [`PhysicsWorld`]，维护角色 id → 句柄映射。
pub struct PhysicsWorld {
  world: rapier2d::prelude::PhysicsWorld,
  bodies: HashMap<String, BodyHandles>,
  joints: HashMap<String, JointHandles>,
  joint_counter: u64,
}

impl PhysicsWorld {
  /// 创建世界。`gravity_scale` 为全局重力缩放（0 = 无重力）。
  pub fn new(gravity_scale: f32) -> Self {
    let mut world = rapier2d::prelude::PhysicsWorld::new();
    world.gravity = Vector::new(0.0, -9.81 * gravity_scale);
    Self {
      world,
      bodies: HashMap::new(),
      joints: HashMap::new(),
      joint_counter: 0,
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
    let builder = builder
      .translation(Vector::new(px_to_meter(x), px_to_meter(y)))
      .ccd_enabled(def.ccd);

    let groups = InteractionGroups::new(
      Group::from(def.collision_memberships),
      Group::from(def.collision_filter),
      InteractionTestMode::And,
    );
    let half_w = px_to_meter(pixel_w.max(1.0)) / 2.0;
    let half_h = px_to_meter(pixel_h.max(1.0)) / 2.0;
    let collider = match def.shape {
      ColliderShape::Rect => ColliderBuilder::cuboid(half_w, half_h),
      ColliderShape::Circle => ColliderBuilder::ball(half_w.min(half_h)),
    };
    let collider = collider
      .density(def.density)
      .friction(def.friction)
      .restitution(def.restitution)
      .sensor(def.sensor)
      .collision_groups(groups);

    let (body, collider) = self.world.insert(builder, collider);
    if let Some(rb) = self.world.bodies.get_mut(body) {
      rb.set_gravity_scale(def.gravity_scale, true);
    }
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

  /// 读取刚体速度：返回 (vx, vy) 像素/秒与角速度 angvel 弧度/秒；刚体不存在返回 None。
  pub fn velocity(&self, id: &str) -> Option<(f32, f32, f32)> {
    let handles = self.bodies.get(id)?;
    let body = self.world.bodies.get(handles.body)?;
    let linvel = body.linvel();
    Some((linvel.x * PPM, linvel.y * PPM, body.angvel()))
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

  /// 两角色当前是否处于接触（刚体碰撞 / 传感器重叠）。
  ///
  /// 判定 = 接触图活跃接触 ∪ 交集图重叠：rapier 0.36 中传感器碰撞体只进入交集图、
  /// 不进接触图，因此接触图未命中时再查交集图；`intersection_pair` 对非传感器对同样安全，
  /// 无需先读 `is_sensor` 标记。任一句柄不存在返回 false。
  pub fn touching(&self, a: &str, b: &str) -> bool {
    let (Some(ha), Some(hb)) = (self.bodies.get(a), self.bodies.get(b)) else {
      return false;
    };
    if self
      .world
      .contact_pair(ha.collider, hb.collider)
      .map(|pair| pair.has_any_active_contact())
      .unwrap_or(false)
    {
      return true;
    }
    self.world
      .intersection_pair(ha.collider, hb.collider)
      .is_some_and(|intersecting| intersecting)
  }

  /// 角色是否已在物理世界中创建刚体。
  pub fn has_body(&self, id: &str) -> bool {
    self.bodies.contains_key(id)
  }

  /// 从物理世界移除角色刚体及其附着碰撞体。返回是否确实移除了已存在的刚体。
  pub fn remove_body(&mut self, id: &str) -> bool {
    let Some(handles) = self.bodies.remove(id) else {
      return false;
    };
    // 同步清理附着在该刚体上的关节映射（rapier 内部已随刚体移除对应关节）。
    self.joints.retain(|_, j| j.body_a != id && j.body_b != id);
    self.world.bodies.remove(
      handles.body,
      &mut self.world.islands,
      &mut self.world.colliders,
      &mut self.world.impulse_joints,
      &mut self.world.multibody_joints,
      &mut self.world.soft_bodies,
      true,
    );
    true
  }

  /// 为两角色创建旋转关节（revolute impulse joint），锚点为各自本地坐标（像素）。
  /// 两刚体任一不存在则返回 None；成功返回关节 id。
  pub fn add_revolute_joint(
    &mut self,
    body_a: &str,
    body_b: &str,
    anchor_a: (f32, f32),
    anchor_b: (f32, f32),
  ) -> Option<String> {
    let (Some(ha), Some(hb)) = (self.bodies.get(body_a).copied(), self.bodies.get(body_b).copied()) else {
      return None;
    };
    let anchor1 = Vector::new(px_to_meter(anchor_a.0), px_to_meter(anchor_a.1));
    let anchor2 = Vector::new(px_to_meter(anchor_b.0), px_to_meter(anchor_b.1));
    let mut joint = RevoluteJoint::new();
    joint.set_local_anchor1(anchor1);
    joint.set_local_anchor2(anchor2);
    let handle = self.world.impulse_joints.insert(ha.body, hb.body, joint, true);
    self.joint_counter += 1;
    let id = format!("joint-{:04}", self.joint_counter);
    self.joints.insert(
      id.clone(),
      JointHandles {
        handle,
        body_a: body_a.to_string(),
        body_b: body_b.to_string(),
      },
    );
    Some(id)
  }

  /// 为两角色创建滑动关节（prismatic impulse joint），锚点为各自本地坐标（像素），
  /// `axis` 为两刚体本地空间共用的滑动方向（后端归一化，零向量兜底水平 +X）。
  /// 两刚体任一不存在则返回 None；成功返回关节 id。
  pub fn add_prismatic_joint(
    &mut self,
    body_a: &str,
    body_b: &str,
    anchor_a: (f32, f32),
    anchor_b: (f32, f32),
    axis: (f32, f32),
  ) -> Option<String> {
    let (Some(ha), Some(hb)) = (self.bodies.get(body_a).copied(), self.bodies.get(body_b).copied()) else {
      return None;
    };
    let anchor1 = Vector::new(px_to_meter(anchor_a.0), px_to_meter(anchor_a.1));
    let anchor2 = Vector::new(px_to_meter(anchor_b.0), px_to_meter(anchor_b.1));
    let axis = normalized_axis(axis);
    let mut joint = PrismaticJoint::new(axis);
    joint.set_local_anchor1(anchor1);
    joint.set_local_anchor2(anchor2);
    let handle = self.world.impulse_joints.insert(ha.body, hb.body, joint, true);
    self.joint_counter += 1;
    let id = format!("joint-{:04}", self.joint_counter);
    self.joints.insert(
      id.clone(),
      JointHandles {
        handle,
        body_a: body_a.to_string(),
        body_b: body_b.to_string(),
      },
    );
    Some(id)
  }

  /// 为两角色创建固定关节（fixed / 焊接），刚性锁定全部相对运动；锚点为各自本地坐标（像素）。
  /// 两刚体任一不存在则返回 None；成功返回关节 id。
  pub fn add_fixed_joint(
    &mut self,
    body_a: &str,
    body_b: &str,
    anchor_a: (f32, f32),
    anchor_b: (f32, f32),
  ) -> Option<String> {
    let (Some(ha), Some(hb)) = (self.bodies.get(body_a).copied(), self.bodies.get(body_b).copied()) else {
      return None;
    };
    let anchor1 = Vector::new(px_to_meter(anchor_a.0), px_to_meter(anchor_a.1));
    let anchor2 = Vector::new(px_to_meter(anchor_b.0), px_to_meter(anchor_b.1));
    let mut joint = FixedJoint::new();
    joint.set_local_anchor1(anchor1);
    joint.set_local_anchor2(anchor2);
    let handle = self.world.impulse_joints.insert(ha.body, hb.body, joint, true);
    self.joint_counter += 1;
    let id = format!("joint-{:04}", self.joint_counter);
    self.joints.insert(
      id.clone(),
      JointHandles {
        handle,
        body_a: body_a.to_string(),
        body_b: body_b.to_string(),
      },
    );
    Some(id)
  }

  /// 为两角色创建绳索关节（rope / 缆绳），限定锚点间最大距离（可近不可远，非弹性硬约束）；
  /// 锚点为各自本地坐标（像素），`max_dist` 为最大绳索长度（像素）。
  /// 两刚体任一不存在则返回 None；成功返回关节 id。
  pub fn add_rope_joint(
    &mut self,
    body_a: &str,
    body_b: &str,
    anchor_a: (f32, f32),
    anchor_b: (f32, f32),
    max_dist: f32,
  ) -> Option<String> {
    let (Some(ha), Some(hb)) = (self.bodies.get(body_a).copied(), self.bodies.get(body_b).copied()) else {
      return None;
    };
    let anchor1 = Vector::new(px_to_meter(anchor_a.0), px_to_meter(anchor_a.1));
    let anchor2 = Vector::new(px_to_meter(anchor_b.0), px_to_meter(anchor_b.1));
    // rapier 要求最大距离严格大于 0；非正值兜底为极小正值，避免负/零约束进入求解。
    let max_dist_m = px_to_meter(max_dist).max(f32::EPSILON);
    let mut joint = RopeJoint::new(max_dist_m);
    joint.set_local_anchor1(anchor1);
    joint.set_local_anchor2(anchor2);
    let handle = self.world.impulse_joints.insert(ha.body, hb.body, joint, true);
    self.joint_counter += 1;
    let id = format!("joint-{:04}", self.joint_counter);
    self.joints.insert(
      id.clone(),
      JointHandles {
        handle,
        body_a: body_a.to_string(),
        body_b: body_b.to_string(),
      },
    );
    Some(id)
  }

  /// 为两角色创建弹簧关节（spring / 弹簧阻尼），按锚点间距相对静止长度产生拉/推回复力；
  /// 锚点为各自本地坐标（像素），`rest_length` 为静止长度（像素），`stiffness` 为刚度、
  /// `damping` 为阻尼（rapier 电机量纲，直接透传）。两刚体任一不存在则返回 None；成功返回关节 id。
  pub fn add_spring_joint(
    &mut self,
    body_a: &str,
    body_b: &str,
    anchor_a: (f32, f32),
    anchor_b: (f32, f32),
    rest_length: f32,
    stiffness: f32,
    damping: f32,
  ) -> Option<String> {
    let (Some(ha), Some(hb)) = (self.bodies.get(body_a).copied(), self.bodies.get(body_b).copied()) else {
      return None;
    };
    let anchor1 = Vector::new(px_to_meter(anchor_a.0), px_to_meter(anchor_a.1));
    let anchor2 = Vector::new(px_to_meter(anchor_b.0), px_to_meter(anchor_b.1));
    // 静止长度为距离，像素→米，负值兜底 0；刚度/阻尼非负，负值兜底 0。
    let rest_length_m = px_to_meter(rest_length.max(0.0));
    let stiffness = stiffness.max(0.0);
    let damping = damping.max(0.0);
    let mut joint = SpringJoint::new(rest_length_m, stiffness, damping);
    joint.set_local_anchor1(anchor1);
    joint.set_local_anchor2(anchor2);
    let handle = self.world.impulse_joints.insert(ha.body, hb.body, joint, true);
    self.joint_counter += 1;
    let id = format!("joint-{:04}", self.joint_counter);
    self.joints.insert(
      id.clone(),
      JointHandles {
        handle,
        body_a: body_a.to_string(),
        body_b: body_b.to_string(),
      },
    );
    Some(id)
  }

  /// 移除指定关节；返回是否确实移除了已存在的关节。
  pub fn remove_joint(&mut self, id: &str) -> bool {
    let Some(entry) = self.joints.remove(id) else {
      return false;
    };
    self.world.impulse_joints.remove(entry.handle, true);
    true
  }

  /// 关节是否存在。
  pub fn has_joint(&self, id: &str) -> bool {
    self.joints.contains_key(id)
  }

  /// 运行时切换碰撞体为传感器（true）或实体（false）。
  pub fn set_sensor(&mut self, id: &str, sensor: bool) {
    let Some(handles) = self.bodies.get(id).copied() else {
      return;
    };
    if let Some(collider) = self.world.colliders.get_mut(handles.collider) {
      collider.set_sensor(sensor);
    }
  }

  /// 角色碰撞体当前是否为传感器。刚体不存在时返回 false。
  pub fn is_sensor(&self, id: &str) -> bool {
    let Some(handles) = self.bodies.get(id).copied() else {
      return false;
    };
    self.world
      .colliders
      .get(handles.collider)
      .map(|c| c.is_sensor())
      .unwrap_or(false)
  }

  /// 运行时切换刚体连续碰撞检测（CCD）。
  pub fn set_ccd(&mut self, id: &str, enabled: bool) {
    let Some(handles) = self.bodies.get(id).copied() else {
      return;
    };
    if let Some(body) = self.world.bodies.get_mut(handles.body) {
      body.enable_ccd(enabled);
    }
  }

  /// 刚体 CCD 是否开启。刚体不存在时返回 false。
  pub fn is_ccd(&self, id: &str) -> bool {
    let Some(handles) = self.bodies.get(id).copied() else {
      return false;
    };
    self.world
      .bodies
      .get(handles.body)
      .map(|b| b.is_ccd_enabled())
      .unwrap_or(false)
  }

  /// 运行时设置碰撞层归属与可碰撞过滤位掩码。
  pub fn set_collision_groups(&mut self, id: &str, memberships: u32, filter: u32) {
    let Some(handles) = self.bodies.get(id).copied() else {
      return;
    };
    let groups = InteractionGroups::new(
      Group::from(memberships),
      Group::from(filter),
      InteractionTestMode::And,
    );
    if let Some(collider) = self.world.colliders.get_mut(handles.collider) {
      collider.set_collision_groups(groups);
    }
  }

  /// 读取碰撞层归属与过滤位掩码。刚体不存在时返回 (all, all)。
  pub fn collision_groups(&self, id: &str) -> (u32, u32) {
    let Some(handles) = self.bodies.get(id) else {
      return (u32::MAX, u32::MAX);
    };
    match self.world.colliders.get(handles.collider) {
      Some(collider) => {
        let g = collider.collision_groups();
        (g.memberships.bits(), g.filter.bits())
      }
      None => (u32::MAX, u32::MAX),
    }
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

  fn add_body(
    &mut self,
    id: &str,
    def: &PhysicsBodyDef,
    x: f32,
    y: f32,
    pixel_w: f32,
    pixel_h: f32,
  ) {
    self.physics.add_body(id, def, x, y, pixel_w, pixel_h);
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

  fn has_body(&self, id: &str) -> bool {
    self.physics.has_body(id)
  }

  fn velocity(&self, id: &str) -> Option<(f32, f32, f32)> {
    self.physics.velocity(id)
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

  fn remove_body(&mut self, id: &str) -> bool {
    self.physics.remove_body(id)
  }

  fn set_sensor(&mut self, id: &str, sensor: bool) {
    self.physics.set_sensor(id, sensor);
  }

  fn is_sensor(&self, id: &str) -> bool {
    self.physics.is_sensor(id)
  }

  fn set_ccd(&mut self, id: &str, enabled: bool) {
    self.physics.set_ccd(id, enabled);
  }

  fn is_ccd(&self, id: &str) -> bool {
    self.physics.is_ccd(id)
  }

  fn set_collision_groups(&mut self, id: &str, memberships: u32, filter: u32) {
    self.physics.set_collision_groups(id, memberships, filter);
  }

  fn collision_groups(&self, id: &str) -> (u32, u32) {
    self.physics.collision_groups(id)
  }

  fn add_revolute_joint(
    &mut self,
    body_a: &str,
    body_b: &str,
    anchor_a: (f32, f32),
    anchor_b: (f32, f32),
  ) -> Option<String> {
    self.physics.add_revolute_joint(body_a, body_b, anchor_a, anchor_b)
  }

  fn add_prismatic_joint(
    &mut self,
    body_a: &str,
    body_b: &str,
    anchor_a: (f32, f32),
    anchor_b: (f32, f32),
    axis: (f32, f32),
  ) -> Option<String> {
    self.physics.add_prismatic_joint(body_a, body_b, anchor_a, anchor_b, axis)
  }

  fn add_fixed_joint(
    &mut self,
    body_a: &str,
    body_b: &str,
    anchor_a: (f32, f32),
    anchor_b: (f32, f32),
  ) -> Option<String> {
    self.physics.add_fixed_joint(body_a, body_b, anchor_a, anchor_b)
  }

  fn add_rope_joint(
    &mut self,
    body_a: &str,
    body_b: &str,
    anchor_a: (f32, f32),
    anchor_b: (f32, f32),
    max_dist: f32,
  ) -> Option<String> {
    self.physics.add_rope_joint(body_a, body_b, anchor_a, anchor_b, max_dist)
  }

  fn add_spring_joint(
    &mut self,
    body_a: &str,
    body_b: &str,
    anchor_a: (f32, f32),
    anchor_b: (f32, f32),
    rest_length: f32,
    stiffness: f32,
    damping: f32,
  ) -> Option<String> {
    self.physics.add_spring_joint(
      body_a, body_b, anchor_a, anchor_b, rest_length, stiffness, damping,
    )
  }

  fn remove_joint(&mut self, id: &str) -> bool {
    self.physics.remove_joint(id)
  }

  fn has_joint(&self, id: &str) -> bool {
    self.physics.has_joint(id)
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
      sensor: false,
      ccd: false,
      collision_memberships: u32::MAX,
      collision_filter: u32::MAX,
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

  #[test]
  fn remove_body_detaches_from_world() {
    let mut physics = PhysicsWorld::new(1.0);
    physics.add_body("a", &sample_def(BodyType::Dynamic), 0.0, 100.0, 40.0, 40.0);
    assert!(physics.has_body("a"));
    assert!(physics.position("a").is_some());

    assert!(physics.remove_body("a"), "首次移除应返回 true");
    assert!(!physics.has_body("a"));
    assert!(physics.position("a").is_none());
    assert!(!physics.touching("a", "a"));
    // 重复移除返回 false，不 panic。
    assert!(!physics.remove_body("a"));

    // 移除后继续步进不应报错。
    for _ in 0..10 {
      physics.step(1000.0 / 60.0);
    }
  }

  #[test]
  fn sensor_flag_survives_add_and_runtime_toggle() {
    let mut def = sample_def(BodyType::Static);
    def.sensor = true;
    let mut physics = PhysicsWorld::new(1.0);
    physics.add_body("trigger", &def, 0.0, 0.0, 60.0, 20.0);
    assert!(physics.is_sensor("trigger"), "创建时 sensor=true 应标记为传感器");

    physics.set_sensor("trigger", false);
    assert!(!physics.is_sensor("trigger"), "运行时切换为实体后不应再是传感器");

    physics.set_sensor("trigger", true);
    assert!(physics.is_sensor("trigger"));

    // 不存在的角色：is_sensor 返回 false，set_sensor 不报错。
    assert!(!physics.is_sensor("missing"));
    physics.set_sensor("missing", true);
    assert!(!physics.is_sensor("missing"));
  }

  #[test]
  fn ccd_flag_survives_add_and_runtime_toggle() {
    let mut def = sample_def(BodyType::Dynamic);
    def.ccd = true;
    let mut physics = PhysicsWorld::new(1.0);
    physics.add_body("fast", &def, 0.0, 100.0, 40.0, 40.0);
    assert!(physics.is_ccd("fast"), "创建时 ccd=true 应开启 CCD");

    physics.set_ccd("fast", false);
    assert!(!physics.is_ccd("fast"), "运行时关闭后不应再开启 CCD");

    physics.set_ccd("fast", true);
    assert!(physics.is_ccd("fast"));

    // 不存在的角色：is_ccd 返回 false，set_ccd 不报错。
    assert!(!physics.is_ccd("missing"));
    physics.set_ccd("missing", true);
    assert!(!physics.is_ccd("missing"));
  }

  #[test]
  fn velocity_readback_after_set_velocity() {
    let mut physics = PhysicsWorld::new(0.0); // 零重力，避免速度被重力污染
    physics.add_body("a", &sample_def(BodyType::Dynamic), 0.0, 0.0, 40.0, 40.0);
    physics.set_velocity("a", 120.0, -60.0);
    let (vx, vy, angvel) = physics.velocity("a").expect("刚体存在");
    assert!((vx - 120.0).abs() < 1e-2, "vx 回读应接近 120：{vx}");
    assert!((vy + 60.0).abs() < 1e-2, "vy 回读应接近 -60：{vy}");
    assert!(angvel.abs() < 1e-3, "无扭矩冲量下角速度应≈0：{angvel}");
    // 不存在的刚体返回 None，不报错。
    assert!(physics.velocity("missing").is_none());
  }

  #[test]
  fn collision_groups_default_is_all_and_runtime_toggle() {
    let mut physics = PhysicsWorld::new(1.0);
    physics.add_body("a", &sample_def(BodyType::Dynamic), 0.0, 100.0, 40.0, 40.0);

    // 缺省：归属与过滤都是全部层。
    assert_eq!(physics.collision_groups("a"), (u32::MAX, u32::MAX));

    // 运行时设置：层 1 归属，只与层 2 碰撞，回读位掩码一致。
    physics.set_collision_groups("a", 1, 2);
    assert_eq!(physics.collision_groups("a"), (1, 2));

    // 重新放开为全部层。
    physics.set_collision_groups("a", u32::MAX, u32::MAX);
    assert_eq!(physics.collision_groups("a"), (u32::MAX, u32::MAX));

    // 不存在的角色：返回 all，set 不报错。
    assert_eq!(physics.collision_groups("missing"), (u32::MAX, u32::MAX));
    physics.set_collision_groups("missing", 1, 1);
    assert_eq!(physics.collision_groups("missing"), (u32::MAX, u32::MAX));
  }

  #[test]
  fn isolated_collision_groups_do_not_contact() {
    // 层 1 刚体只与层 1 碰撞；层 2 刚体只与层 2 碰撞，两组互不产生接触。
    let mut a = sample_def(BodyType::Dynamic);
    a.collision_memberships = 1;
    a.collision_filter = 1;
    let mut b = sample_def(BodyType::Dynamic);
    b.collision_memberships = 2;
    b.collision_filter = 2;

    let mut physics = PhysicsWorld::new(1.0);
    // 两刚体初始即重叠在同一位置。
    physics.add_body("a", &a, 0.0, 0.0, 40.0, 40.0);
    physics.add_body("b", &b, 0.0, 0.0, 40.0, 40.0);
    for _ in 0..30 {
      physics.step(1000.0 / 60.0);
    }
    assert!(!physics.touching("a", "b"), "隔离碰撞层不应产生接触");
  }

  #[test]
  fn revolute_joint_add_query_remove() {
    let mut physics = PhysicsWorld::new(1.0);
    physics.add_body("a", &sample_def(BodyType::Dynamic), 0.0, 100.0, 40.0, 40.0);
    physics.add_body("b", &sample_def(BodyType::Dynamic), 0.0, 100.0, 40.0, 40.0);

    // 两刚体存在：创建关节并可回读。
    let id = physics
      .add_revolute_joint("a", "b", (0.0, 0.0), (0.0, 0.0))
      .expect("两刚体存在应能创建旋转关节");
    assert!(physics.has_joint(&id), "创建后关节应存在");

    // 任一刚体不存在：返回 None，不报错。
    assert!(physics.add_revolute_joint("a", "missing", (0.0, 0.0), (0.0, 0.0)).is_none());
    assert!(physics.add_revolute_joint("missing", "b", (0.0, 0.0), (0.0, 0.0)).is_none());
    assert!(!physics.has_joint("joint-9999"));

    // 移除关节：首次 true，重复移除 false。
    assert!(physics.remove_joint(&id), "首次移除应返回 true");
    assert!(!physics.has_joint(&id), "移除后关节不应存在");
    assert!(!physics.remove_joint(&id), "重复移除应返回 false");

    // 继续步进不 panic。
    for _ in 0..10 {
      physics.step(1000.0 / 60.0);
    }
  }

  #[test]
  fn remove_body_clears_attached_joint_mapping() {
    let mut physics = PhysicsWorld::new(1.0);
    physics.add_body("a", &sample_def(BodyType::Dynamic), 0.0, 100.0, 40.0, 40.0);
    physics.add_body("b", &sample_def(BodyType::Dynamic), 0.0, 100.0, 40.0, 40.0);

    let id = physics
      .add_revolute_joint("a", "b", (0.0, 0.0), (0.0, 0.0))
      .expect("应能创建旋转关节");
    assert!(physics.has_joint(&id));

    // 移除刚体 a：附着关节映射一并清理。
    assert!(physics.remove_body("a"));
    assert!(!physics.has_joint(&id), "刚体移除后附着关节映射应清理");
    // 重复移除刚体 a 返回 false。
    assert!(!physics.remove_body("a"));
  }

  #[test]
  fn prismatic_joint_add_query_remove() {
    let mut physics = PhysicsWorld::new(1.0);
    physics.add_body("a", &sample_def(BodyType::Dynamic), 0.0, 100.0, 40.0, 40.0);
    physics.add_body("b", &sample_def(BodyType::Dynamic), 60.0, 100.0, 40.0, 40.0);

    // 两刚体存在：创建水平滑动关节并可回读。
    let id = physics
      .add_prismatic_joint("a", "b", (0.0, 0.0), (0.0, 0.0), (1.0, 0.0))
      .expect("两刚体存在应能创建滑动关节");
    assert!(physics.has_joint(&id), "创建后关节应存在");

    // 任一刚体不存在：返回 None，不报错；零向量轴由后端兜底，不报错。
    assert!(physics
      .add_prismatic_joint("a", "missing", (0.0, 0.0), (0.0, 0.0), (0.0, 0.0))
      .is_none());
    assert!(physics
      .add_prismatic_joint("missing", "b", (0.0, 0.0), (0.0, 0.0), (0.0, 0.0))
      .is_none());
    assert!(!physics.has_joint("joint-9999"));

    // 移除关节：首次 true，重复移除 false。
    assert!(physics.remove_joint(&id), "首次移除应返回 true");
    assert!(!physics.has_joint(&id), "移除后关节不应存在");
    assert!(!physics.remove_joint(&id), "重复移除应返回 false");

    // 继续步进不 panic。
    for _ in 0..10 {
      physics.step(1000.0 / 60.0);
    }
  }

  #[test]
  fn fixed_joint_add_query_remove() {
    let mut physics = PhysicsWorld::new(1.0);
    physics.add_body("a", &sample_def(BodyType::Dynamic), 0.0, 100.0, 40.0, 40.0);
    physics.add_body("b", &sample_def(BodyType::Dynamic), 60.0, 100.0, 40.0, 40.0);

    // 两刚体存在：创建固定关节并可回读。
    let id = physics
      .add_fixed_joint("a", "b", (0.0, 0.0), (0.0, 0.0))
      .expect("两刚体存在应能创建固定关节");
    assert!(physics.has_joint(&id), "创建后关节应存在");

    // 任一刚体不存在：返回 None，不报错。
    assert!(physics.add_fixed_joint("a", "missing", (0.0, 0.0), (0.0, 0.0)).is_none());
    assert!(physics.add_fixed_joint("missing", "b", (0.0, 0.0), (0.0, 0.0)).is_none());
    assert!(!physics.has_joint("joint-9999"));

    // 移除关节：首次 true，重复移除 false。
    assert!(physics.remove_joint(&id), "首次移除应返回 true");
    assert!(!physics.has_joint(&id), "移除后关节不应存在");
    assert!(!physics.remove_joint(&id), "重复移除应返回 false");

    // 继续步进不 panic。
    for _ in 0..10 {
      physics.step(1000.0 / 60.0);
    }
  }

  #[test]
  fn rope_joint_add_query_remove() {
    let mut physics = PhysicsWorld::new(1.0);
    physics.add_body("a", &sample_def(BodyType::Dynamic), 0.0, 100.0, 40.0, 40.0);
    physics.add_body("b", &sample_def(BodyType::Dynamic), 60.0, 100.0, 40.0, 40.0);

    // 两刚体存在：创建绳索关节（最大长度 120 像素）并可回读。
    let id = physics
      .add_rope_joint("a", "b", (0.0, 0.0), (0.0, 0.0), 120.0)
      .expect("两刚体存在应能创建绳索关节");
    assert!(physics.has_joint(&id), "创建后关节应存在");

    // 任一刚体不存在：返回 None，不报错；非正最大距离由后端兜底，不报错。
    assert!(physics
      .add_rope_joint("a", "missing", (0.0, 0.0), (0.0, 0.0), 120.0)
      .is_none());
    assert!(physics
      .add_rope_joint("missing", "b", (0.0, 0.0), (0.0, 0.0), 120.0)
      .is_none());
    assert!(physics
      .add_rope_joint("a", "b", (0.0, 0.0), (0.0, 0.0), 0.0)
      .is_some());
    assert!(!physics.has_joint("joint-9999"));

    // 移除关节：首次 true，重复移除 false。
    assert!(physics.remove_joint(&id), "首次移除应返回 true");
    assert!(!physics.has_joint(&id), "移除后关节不应存在");
    assert!(!physics.remove_joint(&id), "重复移除应返回 false");

    // 继续步进不 panic。
    for _ in 0..10 {
      physics.step(1000.0 / 60.0);
    }
  }

  #[test]
  fn spring_joint_add_query_remove() {
    let mut physics = PhysicsWorld::new(1.0);
    physics.add_body("a", &sample_def(BodyType::Dynamic), 0.0, 100.0, 40.0, 40.0);
    physics.add_body("b", &sample_def(BodyType::Dynamic), 60.0, 100.0, 40.0, 40.0);

    // 两刚体存在：创建弹簧关节（静止长度 80 像素、刚度 50、阻尼 5）并可回读。
    let id = physics
      .add_spring_joint("a", "b", (0.0, 0.0), (0.0, 0.0), 80.0, 50.0, 5.0)
      .expect("两刚体存在应能创建弹簧关节");
    assert!(physics.has_joint(&id), "创建后关节应存在");

    // 任一刚体不存在：返回 None，不报错；负刚度/负阻尼与负静止长度由后端兜底，不报错。
    assert!(physics
      .add_spring_joint("a", "missing", (0.0, 0.0), (0.0, 0.0), 80.0, 50.0, 5.0)
      .is_none());
    assert!(physics
      .add_spring_joint("missing", "b", (0.0, 0.0), (0.0, 0.0), 80.0, 50.0, 5.0)
      .is_none());
    assert!(physics
      .add_spring_joint("a", "b", (0.0, 0.0), (0.0, 0.0), -10.0, -1.0, -1.0)
      .is_some());
    assert!(!physics.has_joint("joint-9999"));

    // 移除关节：首次 true，重复移除 false。
    assert!(physics.remove_joint(&id), "首次移除应返回 true");
    assert!(!physics.has_joint(&id), "移除后关节不应存在");
    assert!(!physics.remove_joint(&id), "重复移除应返回 false");

    // 继续步进不 panic。
    for _ in 0..10 {
      physics.step(1000.0 / 60.0);
    }
  }

  #[test]
  fn hook_registered_overlapping_bodies_contact_after_step() {
    // 测试世界重力置 0，避免动态刚体受重力掉落分离后宽阶段不再命中。
    let mut hook = PhysicsHook::new(PhysicsWorld::new(0.0));
    let dynamic_def = sample_def(BodyType::Dynamic);
    let static_def = sample_def(BodyType::Static);
    hook.add_body("a", &dynamic_def, 0.0, 0.0, 40.0, 40.0);
    hook.add_body("b", &static_def, 0.0, 0.0, 60.0, 20.0);

    // 未注册刚体：接触查询安全返回 false，不 panic。
    assert!(!hook.touching("a", "missing"));
    assert!(!hook.touching("missing", "b"));

    // 步进若干步后，同位置重叠的注册刚体应产生接触。
    for _ in 0..30 {
      hook.step_physics(1000.0 / 60.0);
    }
    assert!(hook.touching("a", "b"), "重叠的注册刚体步进后应接触");
  }

  #[test]
  fn add_body_applies_gravity_scale_from_def() {
    let mut world = PhysicsWorld::new(1.0);
    let mut def = sample_def(BodyType::Dynamic);
    def.gravity_scale = 0.5;
    world.add_body("a", &def, 0.0, 0.0, 40.0, 40.0);
    let handles = world.bodies.get("a").expect("刚体已注册");
    let rb = world.world.bodies.get(handles.body).expect("刚体句柄有效");
    assert!((rb.gravity_scale() - 0.5).abs() < 1e-6);
  }

  #[test]
  fn sensor_body_reports_overlap_via_intersection_graph() {
    // 测试世界重力置 0，避免动态刚体受重力掉落分离后宽阶段不再命中。
    let mut hook = PhysicsHook::new(PhysicsWorld::new(0.0));
    let mut sensor_def = sample_def(BodyType::Static);
    sensor_def.sensor = true;
    let dynamic_def = sample_def(BodyType::Dynamic);
    hook.add_body("coin", &sensor_def, 0.0, 0.0, 60.0, 20.0);
    hook.add_body("player", &dynamic_def, 0.0, 0.0, 40.0, 40.0);

    for _ in 0..30 {
      hook.step_physics(1000.0 / 60.0);
    }
    assert!(
      hook.touching("coin", "player"),
      "传感器重叠应经交集图判定为接触"
    );

    // 分离位置：交集图不命中，不应判定接触。
    hook.remove_body("player");
    hook.add_body("far", &dynamic_def, 500.0, 0.0, 40.0, 40.0);
    for _ in 0..10 {
      hook.step_physics(1000.0 / 60.0);
    }
    assert!(!hook.touching("coin", "far"), "分离刚体不应判定接触");
  }
}
