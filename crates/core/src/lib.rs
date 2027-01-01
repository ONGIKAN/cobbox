//! CobBox2 引擎核心：工程模型、IR、场景实体与固定帧步进。
//!
//! 本 crate 保持引擎 / 渲染 / 物理无关：物理与渲染通过 [`runtime::BackendHook`] 注入，
//! 同一套 core 可编译为原生二进制，也可经 `bindings-wasm` 编为 WASM 供 Web 前端调用。

pub mod ir;
pub mod model;
pub mod scene;
pub mod script;
pub mod runtime;

#[cfg(test)]
mod tests {
  use super::*;
  use crate::ir::{
    ArithOp, CompareOp, CompiledProject, CompiledScript, ConstValue, Hat, IRExpr, IRNode, LogicOp,
  };
  use model::*;

  fn sample_project() -> CompiledProject {
    CompiledProject {
      stage: StageDef {
        width: 960.0,
        height: 540.0,
        background: "#8fd3ff".to_string(),
      },
      assets: vec![],
      variables: vec![VariableDef {
        id: "var_score".to_string(),
        name: "分数".to_string(),
        value: VariableValue::Number(0.0),
      }],
      sprites: vec![SpriteDef {
        id: "sprite_cat".to_string(),
        name: "小猫".to_string(),
        x: -180.0,
        y: -60.0,
        rotation: 90.0,
        size: 100.0,
        visible: true,
        z_index: 2,
        rotation_style: RotationStyle::LeftRight,
        group_id: None,
        costumes: vec![],
        sounds: vec![],
        physics: None,
      }],
      scripts: vec![],
      input: None,
    }
  }

  fn num(n: f64) -> IRExpr {
    IRExpr::Const {
      value: ConstValue::Number(n),
    }
  }

  fn text(s: &str) -> IRExpr {
    IRExpr::Const {
      value: ConstValue::Text(s.to_string()),
    }
  }

  #[test]
  fn loads_project_and_emits_visuals() {
    let project = sample_project();
    let mut runtime = runtime::Runtime::new(project);
    runtime.start();
    assert!(runtime.is_running());

    // 推进若干固定帧
    for _ in 0..10 {
      runtime.advance(runtime::FIXED_DT_MS);
    }

    let visuals = runtime.visuals();
    assert_eq!(visuals.len(), 1);
    assert_eq!(visuals[0].id, "sprite_cat");
    assert_eq!(visuals[0].x, -180.0);
    assert_eq!(runtime.stage().width, 960.0);
    assert_eq!(runtime.variable("var_score"), Some(&VariableValue::Number(0.0)));
  }

  #[test]
  fn validate_rejects_non_positive_stage() {
    let mut project = sample_project();
    project.stage.width = 0.0;
    assert!(model::validate(&project).is_err());
  }

  #[test]
  fn ir_roundtrips_through_json() {
    let project = sample_project();
    let json = serde_json::to_string(&project).expect("序列化");
    let back: CompiledProject = serde_json::from_str(&json).expect("反序列化");
    assert_eq!(back.sprites.len(), project.sprites.len());
  }

  // ── M2 解释器语义单测 ──

  #[test]
  fn flag_script_sets_variable() {
    let mut project = sample_project();
    project.scripts = vec![CompiledScript {
      sprite_id: "sprite_cat".to_string(),
      hat: Hat::Flag,
      body: vec![IRNode::ChangeVar {
        var_id: "var_score".to_string(),
        value: num(5.0),
      }],
    }];
    let mut runtime = runtime::Runtime::new(project);
    runtime.start();
    for _ in 0..5 {
      runtime.advance(runtime::FIXED_DT_MS);
    }
    assert_eq!(
      runtime.variable("var_score"),
      Some(&VariableValue::Number(5.0))
    );
  }

  #[test]
  fn repeat_loop_accumulates_times() {
    let mut project = sample_project();
    project.scripts = vec![CompiledScript {
      sprite_id: "sprite_cat".to_string(),
      hat: Hat::Flag,
      body: vec![IRNode::Repeat {
        times: num(3.0),
        body: vec![IRNode::ChangeVar {
          var_id: "var_score".to_string(),
          value: num(1.0),
        }],
      }],
    }];
    let mut runtime = runtime::Runtime::new(project);
    runtime.start();
    for _ in 0..5 {
      runtime.advance(runtime::FIXED_DT_MS);
    }
    assert_eq!(
      runtime.variable("var_score"),
      Some(&VariableValue::Number(3.0))
    );
  }

  #[test]
  fn if_branch_runs_only_when_condition_true() {
    let mut project = sample_project();
    project.variables.push(VariableDef {
      id: "var_done".to_string(),
      name: "完成".to_string(),
      value: VariableValue::Number(0.0),
    });
    let cond = IRExpr::Compare {
      op: CompareOp::Gt,
      left: Box::new(IRExpr::Var {
        var_id: "var_score".to_string(),
      }),
      right: Box::new(num(0.0)),
    };
    project.scripts = vec![CompiledScript {
      sprite_id: "sprite_cat".to_string(),
      hat: Hat::Flag,
      body: vec![IRNode::If {
        cond,
        then: vec![IRNode::SetVar {
          var_id: "var_done".to_string(),
          value: num(99.0),
        }],
      }],
    }];
    let mut runtime = runtime::Runtime::new(project);
    runtime.start();
    for _ in 0..5 {
      runtime.advance(runtime::FIXED_DT_MS);
    }
    // var_score 初始 0，不大于 0，分支不应执行
    assert_eq!(
      runtime.variable("var_done"),
      Some(&VariableValue::Number(0.0))
    );
  }

  #[test]
  fn broadcast_starts_message_script() {
    let mut project = sample_project();
    project.scripts = vec![
      CompiledScript {
        sprite_id: "sprite_cat".to_string(),
        hat: Hat::Flag,
        body: vec![IRNode::Broadcast {
          message: "go".to_string(),
        }],
      },
      CompiledScript {
        sprite_id: "sprite_cat".to_string(),
        hat: Hat::Message {
          message: "go".to_string(),
        },
        body: vec![IRNode::ChangeVar {
          var_id: "var_score".to_string(),
          value: num(7.0),
        }],
      },
    ];
    let mut runtime = runtime::Runtime::new(project);
    runtime.start();
    for _ in 0..5 {
      runtime.advance(runtime::FIXED_DT_MS);
    }
    assert_eq!(
      runtime.variable("var_score"),
      Some(&VariableValue::Number(7.0))
    );
  }

  #[test]
  fn move_along_direction_90_moves_right() {
    let mut project = sample_project();
    project.sprites[0].x = 0.0;
    project.sprites[0].y = 0.0;
    project.sprites[0].rotation = 90.0; // 朝右
    project.scripts = vec![CompiledScript {
      sprite_id: "sprite_cat".to_string(),
      hat: Hat::Flag,
      body: vec![IRNode::Move { steps: num(10.0) }],
    }];
    let mut runtime = runtime::Runtime::new(project);
    runtime.start();
    for _ in 0..5 {
      runtime.advance(runtime::FIXED_DT_MS);
    }
    let state = runtime.sprite_state("sprite_cat").expect("角色存在");
    assert!((state.x - 10.0).abs() < 1e-3, "x 应约为 10：{}", state.x);
    assert!(state.y.abs() < 1e-3, "y 应基本不变：{}", state.y);
  }

  #[test]
  fn waituntil_yields_until_timer_passes() {
    let mut project = sample_project();
    project.variables.push(VariableDef {
      id: "var_done".to_string(),
      name: "完成".to_string(),
      value: VariableValue::Number(0.0),
    });
    // 等待计时超过 0.05s 后再置完成标记
    let cond = IRExpr::Compare {
      op: CompareOp::Gt,
      left: Box::new(IRExpr::Timer),
      right: Box::new(num(0.05)),
    };
    project.scripts = vec![CompiledScript {
      sprite_id: "sprite_cat".to_string(),
      hat: Hat::Flag,
      body: vec![
        IRNode::WaitUntil { cond },
        IRNode::SetVar {
          var_id: "var_done".to_string(),
          value: num(1.0),
        },
      ],
    }];
    let mut runtime = runtime::Runtime::new(project);
    runtime.start();
    // 第一帧条件尚不成立，标记不应置位
    runtime.advance(runtime::FIXED_DT_MS);
    assert_eq!(
      runtime.variable("var_done"),
      Some(&VariableValue::Number(0.0))
    );
    // 推进超过 0.05s
    for _ in 0..10 {
      runtime.advance(runtime::FIXED_DT_MS);
    }
    assert_eq!(
      runtime.variable("var_done"),
      Some(&VariableValue::Number(1.0))
    );
  }

  /// 记录型 Hook：验证物理积木经后端转发被调用。
  #[derive(Default)]
  struct Recorder {
    forces: Vec<(f32, f32)>,
    velocities: Vec<(f32, f32)>,
  }
  struct RecordingHook {
    rec: std::rc::Rc<std::cell::RefCell<Recorder>>,
  }
  impl runtime::BackendHook for RecordingHook {
    fn apply_force(&mut self, _id: &str, fx: f32, fy: f32) {
      self.rec.borrow_mut().forces.push((fx, fy));
    }
    fn set_velocity(&mut self, _id: &str, vx: f32, vy: f32) {
      self.rec.borrow_mut().velocities.push((vx, vy));
    }
  }

  /// 接触判定记录 Hook：由后端报告两角色是否接触。
  #[derive(Default)]
  struct TouchingRecorder {
    contacted: bool,
  }
  impl runtime::BackendHook for TouchingRecorder {
    fn touching(&self, _a: &str, _b: &str) -> bool {
      self.contacted
    }
  }

  /// 刚体注册记录 Hook：标记角色是否已注册刚体，接触结果由后端报告。
  struct BodyContactRecorder {
    has_body: bool,
    contacted: bool,
  }
  impl runtime::BackendHook for BodyContactRecorder {
    fn has_body(&self, _id: &str) -> bool {
      self.has_body
    }
    fn touching(&self, _a: &str, _b: &str) -> bool {
      self.contacted
    }
  }

  #[test]
  fn physics_nodes_forward_to_backend_hook() {
    let mut project = sample_project();
    project.scripts = vec![CompiledScript {
      sprite_id: "sprite_cat".to_string(),
      hat: Hat::Flag,
      body: vec![
        IRNode::ApplyForce {
          x: num(10.0),
          y: num(0.0),
        },
        IRNode::SetVelocity {
          vx: num(5.0),
          vy: num(2.0),
        },
      ],
    }];
    let rec = std::rc::Rc::new(std::cell::RefCell::new(Recorder::default()));
    let hook = Box::new(RecordingHook { rec: rec.clone() });
    let mut runtime = runtime::Runtime::with_hook(project, hook);
    runtime.start();
    for _ in 0..5 {
      runtime.advance(runtime::FIXED_DT_MS);
    }
    let recorder = rec.borrow();
    assert_eq!(recorder.forces.len(), 1);
    assert_eq!(recorder.forces[0], (10.0, 0.0));
    assert_eq!(recorder.velocities.len(), 1);
    assert_eq!(recorder.velocities[0], (5.0, 2.0));
  }

  /// 适配器类积木记录 Hook：记录 say / 音效 / 音量 / 可拖动转发。
  #[derive(Default)]
  struct AdapterRecorder {
    says: Vec<(String, String, f32)>,
    sounds: Vec<String>,
    stop_sounds: u32,
    volumes: Vec<f32>,
    draggable: Vec<(String, bool)>,
  }
  struct AdapterRecordingHook {
    rec: std::rc::Rc<std::cell::RefCell<AdapterRecorder>>,
  }
  impl runtime::BackendHook for AdapterRecordingHook {
    fn say(&mut self, sprite_id: &str, text: &str, seconds: f32) {
      self.rec
        .borrow_mut()
        .says
        .push((sprite_id.to_string(), text.to_string(), seconds));
    }
    fn play_sound(&mut self, sound_id: &str) {
      self.rec.borrow_mut().sounds.push(sound_id.to_string());
    }
    fn stop_sounds(&mut self) {
      self.rec.borrow_mut().stop_sounds += 1;
    }
    fn set_volume(&mut self, percent: f32) {
      self.rec.borrow_mut().volumes.push(percent);
    }
    fn set_draggable(&mut self, sprite_id: &str, value: bool) {
      self.rec
        .borrow_mut()
        .draggable
        .push((sprite_id.to_string(), value));
    }
  }

  #[test]
  fn adapter_nodes_forward_to_backend_hook() {
    let mut project = sample_project();
    project.scripts = vec![CompiledScript {
      sprite_id: "sprite_cat".to_string(),
      hat: Hat::Flag,
      body: vec![
        IRNode::Say {
          text: IRExpr::Const {
            value: ConstValue::Text("你好".to_string()),
          },
          seconds: num(2.0),
        },
        IRNode::PlaySound {
          sound_id: "snd_coin".to_string(),
        },
        IRNode::StopSounds,
        IRNode::SetVolume { percent: num(80.0) },
        IRNode::SetDraggable { value: true },
      ],
    }];
    let rec = std::rc::Rc::new(std::cell::RefCell::new(AdapterRecorder::default()));
    let hook = Box::new(AdapterRecordingHook { rec: rec.clone() });
    let mut runtime = runtime::Runtime::with_hook(project, hook);
    runtime.start();
    for _ in 0..5 {
      runtime.advance(runtime::FIXED_DT_MS);
    }
    let recorder = rec.borrow();
    assert_eq!(recorder.says.len(), 1);
    assert_eq!(recorder.says[0], ("sprite_cat".to_string(), "你好".to_string(), 2.0));
    assert_eq!(recorder.sounds, vec!["snd_coin".to_string()]);
    assert_eq!(recorder.stop_sounds, 1);
    assert_eq!(recorder.volumes, vec![80.0]);
    assert_eq!(recorder.draggable, vec![("sprite_cat".to_string(), true)]);
  }

  /// 刚体注册 + 物理步进记录 Hook：记录 add_body 入参与 step_physics 步长。
  #[derive(Default)]
  struct BodyRecorder {
    added: Vec<(String, PhysicsBodyDef, f32, f32, f32, f32)>,
    physics_steps: Vec<f32>,
  }
  struct BodyRecordingHook {
    rec: std::rc::Rc<std::cell::RefCell<BodyRecorder>>,
  }
  impl runtime::BackendHook for BodyRecordingHook {
    fn add_body(
      &mut self,
      id: &str,
      def: &PhysicsBodyDef,
      x: f32,
      y: f32,
      pixel_w: f32,
      pixel_h: f32,
    ) {
      self.rec.borrow_mut().added.push((
        id.to_string(),
        def.clone(),
        x,
        y,
        pixel_w,
        pixel_h,
      ));
    }
    fn step_physics(&mut self, dt_ms: f32) {
      self.rec.borrow_mut().physics_steps.push(dt_ms);
    }
  }

  #[test]
  fn hook_registers_body_at_construction_and_steps_physics() {
    let mut project = sample_project();
    let def = PhysicsBodyDef {
      body_type: BodyType::Dynamic,
      ..Default::default()
    };
    project.sprites[0].physics = Some(def);

    let rec = std::rc::Rc::new(std::cell::RefCell::new(BodyRecorder::default()));
    let hook = Box::new(BodyRecordingHook { rec: rec.clone() });
    let mut runtime = runtime::Runtime::with_hook(project, hook);

    // 构造时：带物理定义的角色应被注册刚体；尺寸按 size 100% → 40×40 近似。
    {
      let recorder = rec.borrow();
      assert_eq!(recorder.added.len(), 1);
      let (id, def, x, y, w, h) = &recorder.added[0];
      assert_eq!(id, "sprite_cat");
      assert_eq!(def.body_type, BodyType::Dynamic);
      assert_eq!(*x, -180.0);
      assert_eq!(*y, -60.0);
      assert_eq!(*w, 40.0);
      assert_eq!(*h, 40.0);
      assert!(recorder.physics_steps.is_empty(), "构造阶段不应步进物理");
    }

    // 启动并推进一个固定帧：step_physics 应以固定步长被调用一次。
    runtime.start();
    runtime.advance(runtime::FIXED_DT_MS);
    let recorder = rec.borrow();
    assert!(!recorder.physics_steps.is_empty());
    assert!(
      (recorder.physics_steps[0] - runtime::FIXED_DT_MS).abs() < 1e-6,
      "首帧步长应等于固定步长: {}",
      recorder.physics_steps[0]
    );
  }

  #[test]
  fn physics_def_and_set_body_type_camel_case_aliases() {
    // TS 新桥接包序列化驼峰字段：bodyType / gravityScale / collisionMemberships / collisionFilter。
    let json = r##"{
      "bodyType": "dynamic",
      "shape": "rect",
      "density": 1.0,
      "friction": 0.3,
      "restitution": 0.2,
      "gravityScale": 0.5,
      "sensor": false,
      "ccd": false,
      "collisionMemberships": 3,
      "collisionFilter": 5
    }"##;
    let def: PhysicsBodyDef = serde_json::from_str(json).expect("camelCase 物理定义反序列化");
    assert_eq!(def.body_type, BodyType::Dynamic);
    assert_eq!(def.gravity_scale, 0.5);
    assert_eq!(def.collision_memberships, 3);
    assert_eq!(def.collision_filter, 5);

    // snake_case 既有兼容不能破坏。
    let snake = r##"{
      "body_type": "kinematic",
      "gravity_scale": 0.0,
      "collision_memberships": 1,
      "collision_filter": 2
    }"##;
    let def2: PhysicsBodyDef = serde_json::from_str(snake).expect("snake_case 物理定义反序列化");
    assert_eq!(def2.body_type, BodyType::Kinematic);
    assert_eq!(def2.gravity_scale, 0.0);
    assert_eq!(def2.collision_memberships, 1);
    assert_eq!(def2.collision_filter, 2);

    // IR 节点 setBodyType 的 bodyType 别名。
    let node_json = r##"{ "op": "setBodyType", "bodyType": "static" }"##;
    let node: IRNode = serde_json::from_str(node_json).expect("setBodyType camelCase 反序列化");
    match node {
      IRNode::SetBodyType { body_type } => assert_eq!(body_type, BodyType::Static),
      other => panic!("应为 SetBodyType，实际 {other:?}"),
    }
  }

  // ── M2：旧 .gproj / 旧编译链 camelCase 兼容加载 ──

  #[test]
  fn loads_camel_case_project_json() {
    // 旧版 Blockly 编译链与 .gproj 使用 camelCase（zIndex / rotationStyle / assetId ...），
    // Rust 核心需同时接受 snake_case 与 camelCase 反序列化。
    let json = r##"{
      "stage": { "width": 960, "height": 540, "background": "#8fd3ff" },
      "assets": [
        { "id": "a1", "name": "图", "kind": "image", "dataUrl": "data:image/svg+xml,x" }
      ],
      "variables": [ { "id": "v1", "name": "分数", "value": 0 } ],
      "sprites": [
        {
          "id": "s1", "name": "小猫", "x": 0, "y": 0, "rotation": 90, "size": 100,
          "visible": true, "zIndex": 2, "rotationStyle": "left-right", "groupId": "g1",
          "costumes": [ { "name": "c1", "assetId": "ac1" } ],
          "sounds": []
        }
      ],
      "scripts": [
        {
          "spriteId": "s1",
          "hat": { "kind": "flag" },
          "body": [
            { "op": "gotoSprite", "spriteId": "s1" },
            { "op": "glide", "seconds": { "kind": "const", "value": 1 }, "x": { "kind": "const", "value": 100 }, "y": { "kind": "const", "value": 0 } },
            { "op": "ifElse", "cond": { "kind": "const", "value": 1 }, "then": [ { "op": "nextCostume" } ], "else": [] },
            { "op": "setVar", "varId": "v1", "value": { "kind": "const", "value": 5 } }
          ]
        }
      ]
    }"##;
    let project: CompiledProject = serde_json::from_str(json).expect("camelCase 反序列化");

    let sprite = &project.sprites[0];
    assert_eq!(sprite.z_index, 2);
    assert_eq!(sprite.rotation_style, RotationStyle::LeftRight);
    assert_eq!(sprite.group_id, Some("g1".to_string()));
    assert_eq!(sprite.costumes[0].asset_id, "ac1");
    assert!(project.assets[0].data_url.is_some());
    let script = &project.scripts[0];
    assert_eq!(script.sprite_id, "s1");

    // 驼峰变体标签对齐旧编译链产出。
    match &script.body[0] {
      IRNode::GotoSprite { sprite_id } => assert_eq!(sprite_id, "s1"),
      other => panic!("应为 gotoSprite，实际 {other:?}"),
    }
    assert!(matches!(&script.body[1], IRNode::Glide { .. }));
    match &script.body[2] {
      IRNode::IfElse { then, .. } => {
        assert!(matches!(&then[0], IRNode::NextCostume));
      }
      other => panic!("应为 ifElse，实际 {other:?}"),
    }
    match &script.body[3] {
      IRNode::SetVar { var_id, value } => {
        assert_eq!(var_id, "v1");
        assert_eq!(value, &num(5.0));
      }
      other => panic!("应为 setVar，实际 {other:?}"),
    }
  }

  // ── M2：Glide 跨帧滑行协程 ──

  #[test]
  fn glide_interpolates_over_frames() {
    let mut project = sample_project();
    project.sprites[0].x = 0.0;
    project.sprites[0].y = 0.0;
    project.scripts = vec![CompiledScript {
      sprite_id: "sprite_cat".to_string(),
      hat: Hat::Flag,
      body: vec![IRNode::Glide {
        seconds: num(1.0),
        x: num(100.0),
        y: num(0.0),
      }],
    }];
    let mut runtime = runtime::Runtime::new(project);
    runtime.start();

    // 中途帧：尚未到达目标，x 应落在 0..100 之间。
    for _ in 0..10 {
      runtime.advance(runtime::FIXED_DT_MS);
    }
    let mid = runtime.sprite_state("sprite_cat").expect("角色存在");
    assert!(mid.x > 0.0 && mid.x < 100.0, "中途 x 应在区间内：{}", mid.x);
    assert!(mid.y.abs() < 1e-3, "y 应基本不变：{}", mid.y);

    // 推进满 60 帧：应滑行到目标位置。
    for _ in 0..50 {
      runtime.advance(runtime::FIXED_DT_MS);
    }
    let end = runtime.sprite_state("sprite_cat").expect("角色存在");
    assert!((end.x - 100.0).abs() < 1e-3, "x 应收敛到 100：{}", end.x);
    assert!(end.y.abs() < 1e-3, "y 应收敛到 0：{}", end.y);
  }

  // ── M2：输入绑定映射 + 确定性 PRNG ──

  #[test]
  fn input_binding_fires_on_bound_key() {
    let mut project = sample_project();
    project.input = Some(model::InputConfig {
      bindings: vec![model::InputBinding {
        id: "jump".to_string(),
        name: "跳跃".to_string(),
        keys: vec!["Space".to_string(), "ArrowUp".to_string()],
      }],
    });
    project.scripts = vec![CompiledScript {
      sprite_id: "sprite_cat".to_string(),
      hat: Hat::Input {
        binding_id: "jump".to_string(),
      },
      body: vec![IRNode::SetVar {
        var_id: "var_score".to_string(),
        value: num(1.0),
      }],
    }];
    let mut runtime = runtime::Runtime::new(project);
    runtime.start();

    let mut input = crate::script::InputState::default();
    input.keys_down.insert("Space".to_string());
    runtime.set_input(input);
    for _ in 0..5 {
      runtime.advance(runtime::FIXED_DT_MS);
    }
    assert_eq!(
      runtime.variable("var_score"),
      Some(&VariableValue::Number(1.0))
    );
  }

  #[test]
  fn random_is_deterministic_and_in_range() {
    let mut project = sample_project();
    project.scripts = vec![CompiledScript {
      sprite_id: "sprite_cat".to_string(),
      hat: Hat::Flag,
      body: vec![IRNode::SetVar {
        var_id: "var_score".to_string(),
        value: IRExpr::Random {
          min: Box::new(num(1.0)),
          max: Box::new(num(6.0)),
        },
      }],
    }];

    let mut r1 = runtime::Runtime::new(project.clone());
    r1.start();
    for _ in 0..5 {
      r1.advance(runtime::FIXED_DT_MS);
    }
    let v1 = r1.variable("var_score").cloned();

    let mut r2 = runtime::Runtime::new(project.clone());
    r2.start();
    for _ in 0..5 {
      r2.advance(runtime::FIXED_DT_MS);
    }
    let v2 = r2.variable("var_score").cloned();

    assert_eq!(v1, v2, "相同种子下随机序列应可复现");
    match v1 {
      Some(VariableValue::Number(n)) => assert!((1.0..=6.0).contains(&n), "随机值应落在区间内：{n}"),
      other => panic!("应为数值变量：{other:?}"),
    }
  }

  // ── M2：输入快照 JSON 往返 + 文本变量回读 ──

  #[test]
  fn input_state_roundtrips_through_json() {
    let mut input = crate::script::InputState::default();
    input.keys_down.insert("Space".to_string());
    input.mouse_x = 12.0;
    input.dragging_id = Some("sprite_cat".to_string());
    let json = serde_json::to_string(&input).expect("序列化");
    let back: crate::script::InputState = serde_json::from_str(&json).expect("反序列化");
    assert!(back.keys_down.contains("Space"));
    assert_eq!(back.mouse_x, 12.0);
    assert_eq!(back.dragging_id, Some("sprite_cat".to_string()));
  }

  #[test]
  fn text_variable_stored_and_read_back() {
    let mut project = sample_project();
    project.scripts = vec![CompiledScript {
      sprite_id: "sprite_cat".to_string(),
      hat: Hat::Flag,
      body: vec![IRNode::SetVar {
        var_id: "var_score".to_string(),
        value: IRExpr::Const {
          value: ConstValue::Text("hello".to_string()),
        },
      }],
    }];
    let mut runtime = runtime::Runtime::new(project);
    runtime.start();
    for _ in 0..5 {
      runtime.advance(runtime::FIXED_DT_MS);
    }
    assert_eq!(
      runtime.variable("var_score"),
      Some(&VariableValue::Text("hello".to_string()))
    );
  }

  // ── M2：对齐旧版运行时公开 API：setSpritePosition / getVariables ──

  #[test]
  fn set_sprite_position_updates_state() {
    let runtime = runtime::Runtime::new(sample_project());
    let mut runtime = runtime;
    runtime.set_sprite_position("sprite_cat", 120.0, -40.0);
    let state = runtime.sprite_state("sprite_cat").expect("角色存在");
    assert_eq!(state.x, 120.0);
    assert_eq!(state.y, -40.0);

    // 不存在的角色：静默忽略，不报错。
    runtime.set_sprite_position("missing", 999.0, 999.0);
    assert!(runtime.sprite_state("missing").is_none());
  }

  #[test]
  fn variable_list_reads_back_current_values() {
    let mut project = sample_project();
    project.variables.push(VariableDef {
      id: "var_named".to_string(),
      name: "命名变量".to_string(),
      value: VariableValue::Text("init".to_string()),
    });
    project.scripts = vec![CompiledScript {
      sprite_id: "sprite_cat".to_string(),
      hat: Hat::Flag,
      body: vec![IRNode::ChangeVar {
        var_id: "var_score".to_string(),
        value: num(8.0),
      }],
    }];
    let mut runtime = runtime::Runtime::new(project);
    runtime.start();
    for _ in 0..5 {
      runtime.advance(runtime::FIXED_DT_MS);
    }

    let list = runtime.variable_list();
    assert_eq!(list.len(), 2);
    let score = list
      .iter()
      .find(|(id, _, _)| id == "var_score")
      .expect("变量在列表中");
    assert_eq!(score.1, "分数");
    assert_eq!(score.2, VariableValue::Number(8.0));
    let named = list
      .iter()
      .find(|(id, _, _)| id == "var_named")
      .expect("命名变量在列表中");
    assert_eq!(named.1, "命名变量");
    assert_eq!(named.2, VariableValue::Text("init".to_string()));
  }

  // ── M2：Touching Edge 按包围盒跨边判定（对齐旧版） ──

  #[test]
  fn touching_edge_uses_sprite_bounding_box() {
    // 舞台 960×540（半宽 480 / 半高 270），精灵 size 100（半尺寸 50）。
    let mut project = sample_project();
    project.sprites[0].size = 100.0;

    let edge_expr = IRExpr::Touching {
      target: crate::ir::TouchingTarget::Edge,
    };
    let script = CompiledScript {
      sprite_id: "sprite_cat".to_string(),
      hat: Hat::Flag,
      body: vec![IRNode::SetVar {
        var_id: "var_score".to_string(),
        value: edge_expr.clone(),
      }],
    };

    // 中心距边缘 10px，但包围盒右缘 520 已越过 480：应判为碰到边缘。
    project.sprites[0].x = 470.0;
    project.sprites[0].y = 0.0;
    project.scripts = vec![script.clone()];
    let mut near = runtime::Runtime::new(project.clone());
    near.start();
    for _ in 0..5 {
      near.advance(runtime::FIXED_DT_MS);
    }
    assert_eq!(
      near.variable("var_score"),
      Some(&VariableValue::Number(1.0)),
      "包围盒跨边应判为碰到舞台边缘"
    );

    // 包围盒完全在舞台内：不应判为碰边。
    project.sprites[0].x = 400.0;
    project.sprites[0].y = 0.0;
    project.scripts = vec![script];
    let mut inside = runtime::Runtime::new(project);
    inside.start();
    for _ in 0..5 {
      inside.advance(runtime::FIXED_DT_MS);
    }
    assert_eq!(
      inside.variable("var_score"),
      Some(&VariableValue::Number(0.0)),
      "包围盒未跨边不应判为碰到边缘"
    );
  }

  // ── M3：快照造型素材解析 + 不可见角色剔除 ──

  #[test]
  fn visuals_expose_costume_asset_id_and_drop_invisible() {
    let mut project = sample_project();
    project.sprites[0].costumes = vec![CostumeDef {
      name: "c1".to_string(),
      asset_id: "ac1".to_string(),
    }];
    project.sprites.push(SpriteDef {
      id: "ghost".to_string(),
      name: "幽灵".to_string(),
      x: 0.0,
      y: 0.0,
      rotation: 90.0,
      size: 100.0,
      visible: false,
      z_index: 0,
      rotation_style: RotationStyle::AllAround,
      group_id: None,
      costumes: vec![],
      sounds: vec![],
      physics: None,
    });
    let runtime = runtime::Runtime::new(project);
    let visuals = runtime.visuals();
    assert_eq!(visuals.len(), 1, "不可见角色不应进入快照");
    assert_eq!(visuals[0].id, "sprite_cat");
    assert_eq!(visuals[0].asset_id, Some("ac1".to_string()));
  }

  // ── M2：repeat 轮次间让帧（对齐旧版 generator 每轮 body 后 yield FRAME） ──

  #[test]
  fn repeat_yields_between_rounds() {
    let mut project = sample_project();
    project.scripts = vec![CompiledScript {
      sprite_id: "sprite_cat".to_string(),
      hat: Hat::Flag,
      body: vec![IRNode::Repeat {
        times: num(3.0),
        body: vec![IRNode::ChangeVar {
          var_id: "var_score".to_string(),
          value: num(1.0),
        }],
      }],
    }];
    let mut runtime = runtime::Runtime::new(project);
    runtime.start();

    // 第 1 帧：跑完第一轮，轮次间让帧，变量 = 1。
    runtime.advance(runtime::FIXED_DT_MS);
    assert_eq!(
      runtime.variable("var_score"),
      Some(&VariableValue::Number(1.0))
    );
    // 第 2 帧：第二轮，变量 = 2。
    runtime.advance(runtime::FIXED_DT_MS);
    assert_eq!(
      runtime.variable("var_score"),
      Some(&VariableValue::Number(2.0))
    );
    // 第 3 帧：第三轮，变量 = 3。
    runtime.advance(runtime::FIXED_DT_MS);
    assert_eq!(
      runtime.variable("var_score"),
      Some(&VariableValue::Number(3.0))
    );
  }

  // ── M2：Touching 目标不存在 / 不可见时 core 短路 false ──

  #[test]
  fn touching_invisible_target_short_circuits() {
    let mut other = SpriteDef {
      id: "other".to_string(),
      name: "对方".to_string(),
      x: 0.0,
      y: 0.0,
      rotation: 90.0,
      size: 100.0,
      visible: true,
      z_index: 0,
      rotation_style: RotationStyle::AllAround,
      group_id: None,
      costumes: vec![],
      sounds: vec![],
      physics: None,
    };
    let touching_expr = IRExpr::Touching {
      target: crate::ir::TouchingTarget::Sprite {
        sprite_id: "other".to_string(),
      },
    };

    // 目标可见：后端判定接触，表达式为真。
    let mut project = sample_project();
    project.sprites.push(other.clone());
    project.scripts = vec![CompiledScript {
      sprite_id: "sprite_cat".to_string(),
      hat: Hat::Flag,
      body: vec![IRNode::SetVar {
        var_id: "var_score".to_string(),
        value: touching_expr.clone(),
      }],
    }];
    let hook = Box::new(BodyContactRecorder {
      has_body: true,
      contacted: true,
    });
    let mut runtime = runtime::Runtime::with_hook(project, hook);
    runtime.start();
    for _ in 0..5 {
      runtime.advance(runtime::FIXED_DT_MS);
    }
    assert_eq!(
      runtime.variable("var_score"),
      Some(&VariableValue::Number(1.0))
    );

    // 目标隐藏：core 短路，不查后端，表达式为假。
    other.visible = false;
    let mut project2 = sample_project();
    project2.sprites.push(other);
    project2.scripts = vec![CompiledScript {
      sprite_id: "sprite_cat".to_string(),
      hat: Hat::Flag,
      body: vec![IRNode::SetVar {
        var_id: "var_score".to_string(),
        value: touching_expr,
      }],
    }];
    let hook2 = Box::new(TouchingRecorder { contacted: true });
    let mut runtime2 = runtime::Runtime::with_hook(project2, hook2);
    runtime2.start();
    for _ in 0..5 {
      runtime2.advance(runtime::FIXED_DT_MS);
    }
    assert_eq!(
      runtime2.variable("var_score"),
      Some(&VariableValue::Number(0.0))
    );
  }

  // ── M2：无刚体角色走 core AABB 兜底接触判定（对齐旧版） ──

  fn other_sprite(id: &str, x: f32, y: f32) -> SpriteDef {
    SpriteDef {
      id: id.to_string(),
      name: "对方".to_string(),
      x,
      y,
      rotation: 90.0,
      size: 100.0,
      visible: true,
      z_index: 0,
      rotation_style: RotationStyle::AllAround,
      group_id: None,
      costumes: vec![],
      sounds: vec![],
      physics: None,
    }
  }

  #[test]
  fn aabb_fallback_overlapping_sprites_contact() {
    let mut project = sample_project();
    project.sprites.push(other_sprite("other", -180.0, -60.0));
    let touching_expr = IRExpr::Touching {
      target: crate::ir::TouchingTarget::Sprite {
        sprite_id: "other".to_string(),
      },
    };
    project.scripts = vec![CompiledScript {
      sprite_id: "sprite_cat".to_string(),
      hat: Hat::Flag,
      body: vec![IRNode::SetVar {
        var_id: "var_score".to_string(),
        value: touching_expr,
      }],
    }];
    // NullHook：两角色均无刚体，走 core AABB 兜底；同位置重叠应判接触。
    let mut runtime = runtime::Runtime::new(project);
    runtime.start();
    for _ in 0..5 {
      runtime.advance(runtime::FIXED_DT_MS);
    }
    assert_eq!(
      runtime.variable("var_score"),
      Some(&VariableValue::Number(1.0))
    );
  }

  #[test]
  fn aabb_fallback_separated_sprites_do_not_contact() {
    let mut project = sample_project();
    project.sprites.push(other_sprite("other", 320.0, 200.0));
    let touching_expr = IRExpr::Touching {
      target: crate::ir::TouchingTarget::Sprite {
        sprite_id: "other".to_string(),
      },
    };
    project.scripts = vec![CompiledScript {
      sprite_id: "sprite_cat".to_string(),
      hat: Hat::Flag,
      body: vec![IRNode::SetVar {
        var_id: "var_score".to_string(),
        value: touching_expr,
      }],
    }];
    let mut runtime = runtime::Runtime::new(project);
    runtime.start();
    for _ in 0..5 {
      runtime.advance(runtime::FIXED_DT_MS);
    }
    assert_eq!(
      runtime.variable("var_score"),
      Some(&VariableValue::Number(0.0))
    );
  }

  #[test]
  fn registered_bodies_delegate_contact_to_hook() {
    let mut project = sample_project();
    // 两角色相距很远（AABB 不重叠），但后端报告接触：已注册刚体时以后端为准。
    project.sprites.push(other_sprite("other", 320.0, 200.0));
    let touching_expr = IRExpr::Touching {
      target: crate::ir::TouchingTarget::Sprite {
        sprite_id: "other".to_string(),
      },
    };
    project.scripts = vec![CompiledScript {
      sprite_id: "sprite_cat".to_string(),
      hat: Hat::Flag,
      body: vec![IRNode::SetVar {
        var_id: "var_score".to_string(),
        value: touching_expr,
      }],
    }];

    let hook = Box::new(BodyContactRecorder {
      has_body: true,
      contacted: true,
    });
    let mut runtime = runtime::Runtime::with_hook(project.clone(), hook);
    runtime.start();
    for _ in 0..5 {
      runtime.advance(runtime::FIXED_DT_MS);
    }
    assert_eq!(
      runtime.variable("var_score"),
      Some(&VariableValue::Number(1.0)),
      "已注册刚体：后端报告接触应判接触（不被 AABB 兜底覆盖）"
    );

    let hook2 = Box::new(BodyContactRecorder {
      has_body: true,
      contacted: false,
    });
    let mut runtime2 = runtime::Runtime::with_hook(project, hook2);
    runtime2.start();
    for _ in 0..5 {
      runtime2.advance(runtime::FIXED_DT_MS);
    }
    assert_eq!(
      runtime2.variable("var_score"),
      Some(&VariableValue::Number(0.0)),
      "已注册刚体：后端报告未接触应判未接触"
    );
  }

  // ── M2：表达式与角色积木语义刻画（对齐旧版 runtime.ts，纯 core 单测） ──

  fn push_var(project: &mut CompiledProject, id: &str, value: VariableValue) {
    project
      .variables
      .push(VariableDef { id: id.to_string(), name: id.to_string(), value });
  }

  /// 构造工程、启动 flag 线程并推进指定帧数后返回运行时。
  fn runtime_for(project: CompiledProject, frames: u32) -> runtime::Runtime {
    let mut runtime = runtime::Runtime::new(project);
    runtime.start();
    for _ in 0..frames {
      runtime.advance(runtime::FIXED_DT_MS);
    }
    runtime
  }

  fn compare(op: CompareOp, left: f64, right: f64) -> IRExpr {
    IRExpr::Compare {
      op,
      left: Box::new(num(left)),
      right: Box::new(num(right)),
    }
  }

  #[test]
  fn arith_div_zero_yields_zero_and_round_rounds() {
    let mut project = sample_project();
    push_var(&mut project, "v_div", VariableValue::Number(0.0));
    push_var(&mut project, "v_round", VariableValue::Number(0.0));
    project.scripts = vec![CompiledScript {
      sprite_id: "sprite_cat".to_string(),
      hat: Hat::Flag,
      body: vec![
        IRNode::SetVar {
          var_id: "v_div".to_string(),
          value: IRExpr::Arith {
            op: ArithOp::Div,
            left: Box::new(num(9.0)),
            right: Box::new(num(0.0)),
          },
        },
        IRNode::SetVar {
          var_id: "v_round".to_string(),
          value: IRExpr::Round {
            value: Box::new(num(7.6)),
          },
        },
      ],
    }];
    let runtime = runtime_for(project, 5);
    assert_eq!(runtime.variable("v_div"), Some(&VariableValue::Number(0.0)));
    assert_eq!(runtime.variable("v_round"), Some(&VariableValue::Number(8.0)));
  }

  #[test]
  fn compare_expressions_evaluate_to_boolean() {
    let mut project = sample_project();
    push_var(&mut project, "v_gt", VariableValue::Number(0.0));
    push_var(&mut project, "v_lt", VariableValue::Number(0.0));
    push_var(&mut project, "v_eq", VariableValue::Number(0.0));
    push_var(&mut project, "v_ne", VariableValue::Number(0.0));
    project.scripts = vec![CompiledScript {
      sprite_id: "sprite_cat".to_string(),
      hat: Hat::Flag,
      body: vec![
        IRNode::SetVar {
          var_id: "v_gt".to_string(),
          value: compare(CompareOp::Gt, 5.0, 3.0),
        },
        IRNode::SetVar {
          var_id: "v_lt".to_string(),
          value: compare(CompareOp::Lt, 3.0, 5.0),
        },
        IRNode::SetVar {
          var_id: "v_eq".to_string(),
          value: compare(CompareOp::Eq, 3.0, 3.0),
        },
        IRNode::SetVar {
          var_id: "v_ne".to_string(),
          value: compare(CompareOp::Ne, 3.0, 5.0),
        },
      ],
    }];
    let runtime = runtime_for(project, 5);
    assert_eq!(runtime.variable("v_gt"), Some(&VariableValue::Number(1.0)));
    assert_eq!(runtime.variable("v_lt"), Some(&VariableValue::Number(1.0)));
    assert_eq!(runtime.variable("v_eq"), Some(&VariableValue::Number(1.0)));
    assert_eq!(runtime.variable("v_ne"), Some(&VariableValue::Number(1.0)));
  }

  #[test]
  fn logic_and_or_not_expressions() {
    let mut project = sample_project();
    push_var(&mut project, "v_and", VariableValue::Number(0.0));
    push_var(&mut project, "v_or", VariableValue::Number(0.0));
    push_var(&mut project, "v_not", VariableValue::Number(0.0));
    project.scripts = vec![CompiledScript {
      sprite_id: "sprite_cat".to_string(),
      hat: Hat::Flag,
      body: vec![
        IRNode::SetVar {
          var_id: "v_and".to_string(),
          value: IRExpr::Logic {
            op: LogicOp::And,
            left: Box::new(compare(CompareOp::Gt, 5.0, 3.0)),
            right: Box::new(compare(CompareOp::Gt, 2.0, 1.0)),
          },
        },
        IRNode::SetVar {
          var_id: "v_or".to_string(),
          value: IRExpr::Logic {
            op: LogicOp::Or,
            left: Box::new(compare(CompareOp::Gt, 3.0, 5.0)),
            right: Box::new(compare(CompareOp::Gt, 1.0, 2.0)),
          },
        },
        IRNode::SetVar {
          var_id: "v_not".to_string(),
          value: IRExpr::Not {
            value: Box::new(compare(CompareOp::Gt, 1.0, 5.0)),
          },
        },
      ],
    }];
    let runtime = runtime_for(project, 5);
    assert_eq!(runtime.variable("v_and"), Some(&VariableValue::Number(1.0)));
    assert_eq!(runtime.variable("v_or"), Some(&VariableValue::Number(0.0)));
    assert_eq!(runtime.variable("v_not"), Some(&VariableValue::Number(1.0)));
  }

  #[test]
  fn change_var_accumulates_number() {
    let mut project = sample_project();
    project.scripts = vec![CompiledScript {
      sprite_id: "sprite_cat".to_string(),
      hat: Hat::Flag,
      body: vec![
        IRNode::ChangeVar {
          var_id: "var_score".to_string(),
          value: num(2.0),
        },
        IRNode::ChangeVar {
          var_id: "var_score".to_string(),
          value: num(3.0),
        },
      ],
    }];
    let runtime = runtime_for(project, 5);
    assert_eq!(runtime.variable("var_score"), Some(&VariableValue::Number(5.0)));
  }

  #[test]
  fn change_var_parses_text_existing_variable() {
    let mut project = sample_project();
    project.scripts = vec![CompiledScript {
      sprite_id: "sprite_cat".to_string(),
      hat: Hat::Flag,
      body: vec![
        IRNode::SetVar {
          var_id: "var_score".to_string(),
          value: text("4"),
        },
        IRNode::ChangeVar {
          var_id: "var_score".to_string(),
          value: num(1.0),
        },
      ],
    }];
    let runtime = runtime_for(project, 5);
    assert_eq!(runtime.variable("var_score"), Some(&VariableValue::Number(5.0)));
  }

  #[test]
  fn change_x_change_y_adjust_position() {
    let mut project = sample_project();
    project.scripts = vec![CompiledScript {
      sprite_id: "sprite_cat".to_string(),
      hat: Hat::Flag,
      body: vec![
        IRNode::ChangeX { value: num(20.0) },
        IRNode::ChangeY { value: num(-10.0) },
      ],
    }];
    let runtime = runtime_for(project, 5);
    let state = runtime.sprite_state("sprite_cat").expect("角色存在");
    assert_eq!(state.x, -160.0);
    assert_eq!(state.y, -70.0);
  }

  #[test]
  fn turn_and_point_update_direction() {
    let mut project = sample_project();
    project.scripts = vec![CompiledScript {
      sprite_id: "sprite_cat".to_string(),
      hat: Hat::Flag,
      body: vec![
        IRNode::Turn { degrees: num(90.0) },
        IRNode::Point { direction: num(0.0) },
      ],
    }];
    let runtime = runtime_for(project, 5);
    let state = runtime.sprite_state("sprite_cat").expect("角色存在");
    assert_eq!(state.direction, 0.0);
  }

  #[test]
  fn set_layer_moves_sprite_to_front_and_back() {
    let mut project = sample_project();
    project.scripts = vec![CompiledScript {
      sprite_id: "sprite_cat".to_string(),
      hat: Hat::Flag,
      body: vec![
        IRNode::SetLayer { front: true },
        IRNode::SetLayer { front: false },
      ],
    }];
    let runtime = runtime_for(project, 5);
    let state = runtime.sprite_state("sprite_cat").expect("角色存在");
    // 单角色：z 初始 2，前置 → 3；后置时 min/max 重算均为 3，后置 → 2
    assert_eq!(state.z_index, 2);
  }

  #[test]
  fn next_costume_cycles_through_costumes() {
    let mut project = sample_project();
    project.sprites[0].costumes = vec![
      model::CostumeDef {
        name: "a".to_string(),
        asset_id: "a".to_string(),
      },
      model::CostumeDef {
        name: "b".to_string(),
        asset_id: "b".to_string(),
      },
    ];
    project.scripts = vec![CompiledScript {
      sprite_id: "sprite_cat".to_string(),
      hat: Hat::Flag,
      body: vec![
        IRNode::NextCostume,
        IRNode::NextCostume,
      ],
    }];
    let runtime = runtime_for(project, 5);
    let state = runtime.sprite_state("sprite_cat").expect("角色存在");
    // 0 → 1 → 0 循环
    assert_eq!(state.costume_index, 0);
  }
}
