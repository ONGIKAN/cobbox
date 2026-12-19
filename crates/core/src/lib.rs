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
    CompareOp, CompiledProject, CompiledScript, ConstValue, Hat, IRExpr, IRNode,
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
    }
  }

  fn num(n: f64) -> IRExpr {
    IRExpr::Const {
      value: ConstValue::Number(n),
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
}
