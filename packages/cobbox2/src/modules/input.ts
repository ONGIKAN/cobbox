/**
 * 输入状态构建器：收集按键 / 绑定 / 鼠标 / 拖动状态，序列化为 Rust `InputState` JSON 形态。
 */

import type { InputStateJson } from '../types';

/** 每帧输入状态累积器；`toJson()` 产出可直接传给引擎 `setInput()` 的 JSON 对象。 */
export class InputStateBuilder {
  private readonly keys = new Set<string>();
  private readonly touchBindings = new Set<string>();
  private mouseDown = false;
  private mousePressed = false;
  private mouseX = 0;
  private mouseY = 0;
  private draggingId: string | null = null;

  keyDown(code: string): this {
    this.keys.add(code);
    return this;
  }

  keyUp(code: string): void {
    this.keys.delete(code);
  }

  isKeyDown(code: string): boolean {
    return this.keys.has(code);
  }

  bindingDown(id: string): this {
    this.touchBindings.add(id);
    return this;
  }

  bindingUp(id: string): void {
    this.touchBindings.delete(id);
  }

  /** 设置鼠标位置与按下状态；`pressed` 为本帧边沿按下（读取后由适配器清除） */
  setMouse(x: number, y: number, down: boolean, pressed = false): this {
    this.mouseX = x;
    this.mouseY = y;
    this.mouseDown = down;
    this.mousePressed = pressed;
    return this;
  }

  setDragging(id: string | null): this {
    this.draggingId = id;
    return this;
  }

  /** 读取后清除本帧边沿按下标志（对齐旧 adapter `getInput()` 返回后清 `mousePressed` 的口径） */
  consumePressed(): void {
    this.mousePressed = false;
  }

  /** 序列化为 Rust `InputState` JSON 形态（snake_case 键名对齐后端） */
  toJson(): InputStateJson {
    return {
      keys_down: [...this.keys],
      touch_bindings: [...this.touchBindings],
      mouse_down: this.mouseDown,
      mouse_pressed: this.mousePressed,
      mouse_x: this.mouseX,
      mouse_y: this.mouseY,
      dragging_id: this.draggingId,
    };
  }
}
