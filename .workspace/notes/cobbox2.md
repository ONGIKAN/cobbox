# CobBox2 进展笔记

> 目标：融合上游 Corona Engine（C++/Vulkan 原生栈）与自有 CobBox（TS/React/Blockly/Phaser），
> 用 Rust 重写 Corona 核心并结合 CobBox 重构为 CobBox2。混合双后端：同一套核心可编 WASM 与原生，渲染后端可替换。
> 版本起步 `0.2.0-dev`（版本管控，不超前命名 v1.0）。主仓 `ONGIKAN/cobbox`，分支 `v2/box2d`。

## 环境事实（2026-12-18，云端 Linux）

- Rust / cargo / rustc 1.100.1（rustup stable）；已装 target：`wasm32-unknown-unknown`、若干 android/windows 目标。
- crates.io 直连 403，已配置 rsproxy 稀疏镜像（`~/.cargo/config.toml`，`net.git-fetch-with-cli=true`）。
- Node v22.23.4 / npm 10.9.9 / git 2.34.1。
- 无头环境：无显示器，图形/渲染截图类结论未验证（见“限制”）。

## 架构（M1 已落地）

Cargo workspace 四个 crate：

| crate | 职责 | 依赖 |
| --- | --- | --- |
| `crates/core` | 工程模型、IR、场景实体、60Hz 固定帧调度；物理/渲染经 `BackendHook` 注入，不依赖具体后端 | serde, serde_json |
| `crates/physics` | rapier2d 封装：刚体/碰撞体、步进、力/冲量/速度/摩擦/弹性/接触查询 | cobbox-core, rapier2d 0.36.1 |
| `crates/render` | `RenderItem` 图元与 `RenderBackend` trait；wgpu 后端 M3 接入预留 | cobbox-core, serde |
| `crates/bindings-wasm` | wasm-bindgen 桥接：工程加载、固定帧步进、快照 JSON、物理操作转发 | core/physics/render, wasm-bindgen 0.2 |

### 关键约定

- 坐标对外沿用 Scratch 约定：原点舞台中心，+y 向上；physics 内部按 `PPM=100` 换算到 rapier 米制世界。
- 固定步长 `FIXED_DT_MS = 1000/60`；`advance` 内累加器拆分逻辑帧，单帧最多补跑 5 步，累加器上限 250ms。
- 物理后端通过 `BackendHook` trait 注入 core；`Runtime::hook()` / `hook_mut()` 暴露给桥接层转发物理操作。

## rapier2d 0.36 API 适配记录（与旧版假设不同，勿凭记忆）

- 总入口：`rapier2d::prelude::PhysicsWorld`（字段 `gravity: Vector`、`bodies: RigidBodySet`、`colliders: ColliderSet`）。
- 插入：`world.insert(RigidBodyBuilder::dynamic()/fixed()/kinematic_position_based(), ColliderBuilder::cuboid(hx,hy)/ball(r))`，返回 `(RigidBodyHandle, ColliderHandle)`。
- 刚体类型变体：`Dynamic`、`Fixed`（旧名 Static）、`KinematicPositionBased`、`KinematicVelocityBased`、`SoftFrame`。
- 接触查询：`world.contact_pair(c1, c2) -> Option<&ContactPair>`，`pair.has_any_active_contact()` 判断活跃接触。
- 0.36 未暴露持续 `apply_force`：本 crate 用单步冲量等效施加（`apply_force` 内部转发 `apply_impulse`），已在代码注释标明。

## 验证状态（本次）

- `cargo build --workspace`：通过。
- `cargo test --workspace`：6 个单测全绿（core 3：工程快照/校验拒绝非正舞台/IR JSON 往返；physics 2：动态刚体下落/静态刚体不动；render 1：快照转图元）。
- `cargo build --target wasm32-unknown-unknown -p cobbox-bindings-wasm`：通过。
- `npm run typecheck`（TS 侧）：通过；顺带修复既有错误 `blockly-theme.ts` 非法 `override makeConstants_`（父类无该成员，去掉 override）。

## 限制 / 未验证（如实标注）

- 云端无头环境：未做图形渲染截图、未跑 WebGPU/wgpu 实际绘制；wgpu 后端代码尚未接入（M3）。
- IR 解释器未实现：hat 线程调度、广播、等待直到、积木语义仍为 TODO（M2 从旧版 TS runtime 迁移）。
- 物理刚体删除（`remove_body`）未实现：0.36 `bodies.remove` 需传 islands/colliders/joints 等一组参数，留待后续迭代。
- bindings-wasm 仅校验编译，未接 wasm-bindgen 前端胶水与打包产物。

## 下一步迭代清单（按优先级）

1. M2：迁移旧版 TS 运行时积木语义到 core IR 解释器（hat 调度、消息广播、变量/列表、等待直到）。
2. M2：把旧版 Blockly 积木编译链（`packages/blocks`）产出对齐新 IR；工程加载兼容旧 `.gproj`。
3. M3：接入 wgpu 后端（原生/WebGPU），补 WASM canvas 2D 后端；渲染图元 z 排序与纹理绑定。
4. M3：物理删除/刚体组、关节、传感器（sensor collider）、CCD 配置。
5. 桥接层：TS 侧调用 WASM 引擎替换现有 Phaser adapter；Tauri/Capacitor 双端打包。

## 关联任务

- Corona 上游 fork：`ONGIKAN/CoronaEngine`（C++/Vulkan），已建每日 10:40 云端定时任务自主推进；边界：仅在 fork 上开发，不向上游提 Issue/PR/push。
