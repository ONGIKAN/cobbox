/**
 * 引擎生命周期封装：持有 WASM 引擎实例，驱动 rAF 帧循环，转发输入与快照到预览层。
 *
 * 无头环境限制：WASM 胶水产物尚未生成，`createEngineFromProject` 的运行时链路未实跑；
 * 本类按 cobbox2 公开接口编写，胶水 reject / 缺失时捕获错误写入回调状态，不抛崩溃。
 */

import {
  createEngineFromProject,
  InputStateBuilder,
  type CompiledProject,
  type WasmEngine,
} from '@cobbox/cobbox2';
import type { StagePreview } from './preview';

/** 固定帧步长（ms），对齐 60Hz 帧循环 */
const FRAME_DT_MS = 16.7;
/** 工程内计分项变量 id（对齐 makeExampleProject） */
const SCORE_VAR_ID = 'score';

export interface EngineHostCallbacks {
  /** 引擎运行态变化 */
  onRunningChange: (running: boolean) => void;
  /** 分数变量刷新 */
  onScore: (score: number | string) => void;
  /** 引擎启动 / 运行错误信息（空串表示无错误） */
  onError: (message: string) => void;
}

/** 判断事件目标是否落在 CodeMirror 编辑器 DOM 内（编辑器聚焦时不截获按键）。 */
function isCodeMirrorTarget(target: EventTarget | null): boolean {
  return target instanceof HTMLElement && target.closest('.cm-editor') !== null;
}

export class EngineHost {
  private engine: WasmEngine | null = null;
  private readonly preview: StagePreview;
  private readonly callbacks: EngineHostCallbacks;
  private builder = new InputStateBuilder();
  private rafId: number | null = null;
  private disposed = false;

  constructor(preview: StagePreview, callbacks: EngineHostCallbacks) {
    this.preview = preview;
    this.callbacks = callbacks;
  }

  /** 启动引擎：构建 WASM 引擎实例 → start() → 帧循环；胶水 reject 时经回调上报错误。 */
  start(project: CompiledProject): void {
    this.stop();
    if (this.disposed) return;
    void this.launch(project);
  }

  /** 停止帧循环、解绑输入、停止引擎并释放实例引用。 */
  stop(): void {
    if (this.rafId !== null) {
      cancelAnimationFrame(this.rafId);
      this.rafId = null;
    }
    this.detachKeys();
    this.engine?.stop();
    this.engine = null;
    this.builder = new InputStateBuilder();
    this.callbacks.onRunningChange(false);
  }

  /** 销毁：不再接受后续启动，并清理全部资源。 */
  destroy(): void {
    this.disposed = true;
    this.stop();
  }

  private async launch(project: CompiledProject): Promise<void> {
    try {
      const engine = await createEngineFromProject(project);
      if (this.disposed) {
        engine.stop();
        return;
      }
      this.engine = engine;
      engine.start();
      this.attachKeys();
      this.callbacks.onRunningChange(true);
      this.callbacks.onError('');
      this.tick();
    } catch (err) {
      this.callbacks.onError(err instanceof Error ? err.message : String(err));
      this.callbacks.onRunningChange(false);
    }
  }

  private tick = (): void => {
    const engine = this.engine;
    if (!engine || this.disposed) return;

    engine.advance(FRAME_DT_MS);
    engine.setInput(this.builder.toJson());
    this.preview.renderItems(engine.visuals());

    const score = engine.variable(SCORE_VAR_ID);
    if (score) this.callbacks.onScore(score.value);

    this.rafId = requestAnimationFrame(this.tick);
  };

  private onKeyDown = (event: KeyboardEvent): void => {
    if (isCodeMirrorTarget(event.target)) return;
    this.builder.keyDown(event.code);
  };

  private onKeyUp = (event: KeyboardEvent): void => {
    if (isCodeMirrorTarget(event.target)) return;
    this.builder.keyUp(event.code);
  };

  private attachKeys(): void {
    window.addEventListener('keydown', this.onKeyDown);
    window.addEventListener('keyup', this.onKeyUp);
  }

  private detachKeys(): void {
    window.removeEventListener('keydown', this.onKeyDown);
    window.removeEventListener('keyup', this.onKeyUp);
  }
}
