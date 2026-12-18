//! CobBox2 引擎核心：工程模型、IR、场景实体与固定帧步进。
//!
//! 本 crate 保持引擎 / 渲染 / 物理无关：物理与渲染通过 [`runtime::BackendHook`] 注入，
//! 同一套 core 可编译为原生二进制，也可经 `bindings-wasm` 编为 WASM 供 Web 前端调用。

pub mod ir;
pub mod model;
pub mod scene;
pub mod runtime;

#[cfg(test)]
mod tests {
  use super::*;
  use crate::ir::CompiledProject;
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
}
