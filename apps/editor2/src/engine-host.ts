/**
 * 引擎生命周期封装：持有 WASM 引擎实例，驱动 rAF 帧循环，转发键盘 / 指针输入与快照到预览层。
 *
 * 无头环境限制：WASM 胶水产物尚未生成，`createEngineFromProject` 的运行时链路未实跑；
 * 本类按 cobbox2 公开接口编写，胶水 reject / 缺失时捕获错误写入回调状态，不抛崩溃。
 * 指针坐标换算、命中测试与拖动跟随对齐旧版 Phaser adapter 口径；浏览器实绘 / 交互未在本机核对。
 */

import {
  createEngineFromProject,
  InputStateBuilder,
  type CompiledProject,
  type WasmEngine,
} from '@cobbox/cobbox2';
import { PREVIEW_BASE_SIZE, type StagePreview } from './preview';

/** 固定帧步长（ms），对齐 60Hz 帧循环 */
const FRAME_DT_MS = 16.7;
/** 工程内计分项变量 id（对齐 makeExampleProject） */
const SCORE_VAR_ID = 'score';

/** 指针瞬时状态：舞台坐标系（原点舞台中心、+y 向上） */
interface PointerState {
  x: number;
  y: number;
  down: boolean;
  /** 本帧边沿按下（读取后清除） */
  pressed: boolean;
}

/** 直接拖动状态：记录按下点相对角色中心的偏移与是否发生过移动 */
interface DragState {
  id: string;
  dx: number;
  dy: number;
  moved: boolean;
}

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
  private readonly container: HTMLElement | null;
  private builder = new InputStateBuilder();
  private rafId: number | null = null;
  private disposed = false;
  private stageWidth = 480;
  private stageHeight = 360;
  private readonly pointer: PointerState = { x: 0, y: 0, down: false, pressed: false };
  private drag: DragState | null = null;

  constructor(preview: StagePreview, container: HTMLElement | null, callbacks: EngineHostCallbacks) {
    this.preview = preview;
    this.container = container;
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
    this.detachPointer();
    this.drag = null;
    this.pointer.down = false;
    this.pointer.pressed = false;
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
      this.stageWidth = project.stage.width;
      this.stageHeight = project.stage.height;
      engine.start();
      this.attachKeys();
      this.attachPointer();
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
    this.builder.setMouse(this.pointer.x, this.pointer.y, this.pointer.down, this.pointer.pressed);
    this.builder.setDragging(this.drag?.id ?? null);
    engine.setInput(this.builder.toJson());
    // 边沿按下标志每帧消费后清除，对齐旧 adapter getInput 后清 mousePressed
    this.pointer.pressed = false;
    this.builder.consumePressed();
    this.preview.renderItems(engine.visuals());

    const score = engine.variable(SCORE_VAR_ID);
    if (score) this.callbacks.onScore(score.value);

    this.rafId = requestAnimationFrame(this.tick);
  };

  // ── 键盘输入 ──────────────────────────────────────────────────────────────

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

  // ── 指针输入（鼠标 / 触摸） ─────────────────────────────────────────────────

  private onPointerDown = (event: PointerEvent): void => {
    const point = this.toStage(event.clientX, event.clientY);
    this.pointer.x = point.x;
    this.pointer.y = point.y;
    this.pointer.down = true;
    this.pointer.pressed = true;

    const hit = this.hitSprite(point.x, point.y);
    if (hit) {
      this.drag = { id: hit.id, dx: point.x - hit.x, dy: point.y - hit.y, moved: false };
      // 拖动开始时不触发「点击」边沿；轻点（未移动）抬起时再补发，对齐旧 adapter 口径
      this.pointer.pressed = false;
    }
  };

  private onPointerMove = (event: PointerEvent): void => {
    const point = this.toStage(event.clientX, event.clientY);
    this.pointer.x = point.x;
    this.pointer.y = point.y;

    const drag = this.drag;
    if (!drag) return;
    drag.moved = true;
    this.engine?.setSpritePosition(drag.id, point.x - drag.dx, point.y - drag.dy);
  };

  private onPointerUp = (): void => {
    this.pointer.down = false;
    if (this.drag && !this.drag.moved) this.pointer.pressed = true;
    this.drag = null;
  };

  private attachPointer(): void {
    const el = this.container;
    if (!el) return;
    el.addEventListener('pointerdown', this.onPointerDown);
    el.addEventListener('pointermove', this.onPointerMove);
    window.addEventListener('pointerup', this.onPointerUp);
    window.addEventListener('pointercancel', this.onPointerUp);
  }

  private detachPointer(): void {
    const el = this.container;
    el?.removeEventListener('pointerdown', this.onPointerDown);
    el?.removeEventListener('pointermove', this.onPointerMove);
    window.removeEventListener('pointerup', this.onPointerUp);
    window.removeEventListener('pointercancel', this.onPointerUp);
  }

  /** 客户端坐标 → 舞台坐标系（原点中心、+y 向上），按容器矩形比例换算，对齐旧 adapter `toStage`。 */
  private toStage(clientX: number, clientY: number): { x: number; y: number } {
    const el = this.container;
    if (!el) return { x: 0, y: 0 };
    const rect = el.getBoundingClientRect();
    const scaleX = rect.width > 0 ? this.stageWidth / rect.width : 1;
    const scaleY = rect.height > 0 ? this.stageHeight / rect.height : 1;
    return {
      x: (clientX - rect.left) * scaleX - this.stageWidth / 2,
      y: this.stageHeight / 2 - (clientY - rect.top) * scaleY,
    };
  }

  /** 命中测试：按层级从高到低、可见角色，用与预览绘制一致的正方形近似包围盒；未命中返回 null。 */
  private hitSprite(x: number, y: number): { id: string; x: number; y: number } | null {
    const engine = this.engine;
    if (!engine) return null;
    const ordered = [...engine.visuals()].sort((a, b) => b.zIndex - a.zIndex);
    for (const visual of ordered) {
      if (!visual.visible) continue;
      const half = (PREVIEW_BASE_SIZE * Math.max(0, visual.size / 100)) / 2;
      if (Math.abs(x - visual.x) <= half && Math.abs(y - visual.y) <= half) {
        return { id: visual.id, x: visual.x, y: visual.y };
      }
    }
    return null;
  }
}
