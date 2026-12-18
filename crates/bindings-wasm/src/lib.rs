//! CobBox2 核心对外桥接层。
//!
//! 编译为 WASM 时由 Web 前端经 wasm-bindgen 调用；同一套 core/physics/render 也可编原生二进制，
//! 对应混合双后端目标。M1 暴露工程加载、固定帧步进、快照读取与基础物理操作。

use cobbox_core::ir::CompiledProject;
use cobbox_core::runtime::Runtime;
use cobbox_physics::{PhysicsHook, PhysicsWorld};
use cobbox_render::RenderItem;
use serde::Serialize;
use wasm_bindgen::prelude::*;

/// 对外快照视图（序列化为 JSON 给前端 / 渲染后端）。
#[derive(Serialize)]
struct VisualSnapshot {
  items: Vec<RenderItem>,
  running: bool,
  elapsed_seconds: f32,
}

/// 引擎会话：持有核心运行时；物理后端由运行时内的 Hook 承载。
#[wasm_bindgen]
pub struct CobBoxEngine {
  runtime: Runtime,
}

#[wasm_bindgen]
impl CobBoxEngine {
  /// 从工程 JSON（`.gproj` 内容）构建引擎。
  pub fn from_json(project_json: &str) -> Result<CobBoxEngine, String> {
    let project: CompiledProject =
      serde_json::from_str(project_json).map_err(|e| format!("工程解析失败: {e}"))?;
    let physics = PhysicsWorld::new(1.0);
    let hook = PhysicsHook::new(physics);
    let runtime = Runtime::with_hook(project, Box::new(hook));
    Ok(Self { runtime })
  }

  pub fn start(&mut self) {
    self.runtime.start();
  }

  pub fn stop(&mut self) {
    self.runtime.stop();
  }

  pub fn is_running(&self) -> bool {
    self.runtime.is_running()
  }

  /// 推进一个渲染帧；内部按 60Hz 固定步长拆分逻辑帧。
  pub fn advance(&mut self, dt_ms: f32) {
    self.runtime.advance(dt_ms);
  }

  /// 读取当前角色快照（JSON）。
  pub fn visuals_json(&self) -> Result<String, String> {
    let items = cobbox_render::items_from_visuals(&self.runtime.visuals());
    let snapshot = VisualSnapshot {
      items,
      running: self.runtime.is_running(),
      elapsed_seconds: self.runtime.elapsed_seconds(),
    };
    serde_json::to_string(&snapshot).map_err(|e| e.to_string())
  }

  // ── 基础物理操作（经运行时 Hook 转发到 rapier 世界） ──

  pub fn apply_force(&mut self, id: &str, fx: f32, fy: f32) {
    self.runtime.hook_mut().apply_force(id, fx, fy);
  }

  pub fn apply_impulse(&mut self, id: &str, ix: f32, iy: f32) {
    self.runtime.hook_mut().apply_impulse(id, ix, iy);
  }

  pub fn set_velocity(&mut self, id: &str, vx: f32, vy: f32) {
    self.runtime.hook_mut().set_velocity(id, vx, vy);
  }

  pub fn touching(&self, a: &str, b: &str) -> bool {
    self.runtime.hook().touching(a, b)
  }
}
