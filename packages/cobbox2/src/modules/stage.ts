/**
 * 舞台薄封装：只读访问舞台尺寸与背景色，快照透传。
 */

import type { StageDef } from '../types';

export class Stage {
  constructor(private readonly def: StageDef) {}

  get width(): number {
    return this.def.width;
  }

  get height(): number {
    return this.def.height;
  }

  get background(): string {
    return this.def.background;
  }

  /** 快照透传（返回副本，外部修改不影响封装内定义） */
  snapshot(): StageDef {
    return { ...this.def };
  }
}
