/**
 * 角色薄封装：位置 / 方向 / 大小 / 可见性读自引擎快照，物理操作转发引擎。
 */

import type { WasmEngine } from '../engine';
import type { BodyType, RenderItem, VelocityView } from '../types';

export class Sprite {
  constructor(
    readonly id: string,
    private readonly engine: WasmEngine,
  ) {}

  private current(): RenderItem | undefined {
    return this.engine.visuals().find((item) => item.id === this.id);
  }

  get x(): number {
    return this.current()?.x ?? 0;
  }

  get y(): number {
    return this.current()?.y ?? 0;
  }

  get direction(): number {
    return this.current()?.direction ?? 0;
  }

  get size(): number {
    return this.current()?.size ?? 100;
  }

  get visible(): boolean {
    return this.current()?.visible ?? false;
  }

  /** 直接触摸模式下把角色拖到舞台坐标 */
  setPosition(x: number, y: number): void {
    this.engine.setSpritePosition(this.id, x, y);
  }

  /** 与另一角色是否接触（目标可传角色 id 或 Sprite 实例） */
  touching(other: Sprite | string): boolean {
    const otherId = typeof other === 'string' ? other : other.id;
    return this.engine.touching(this.id, otherId);
  }

  /** 刚体速度（线速度像素/秒 + 角速度弧度/秒）；刚体不存在返回 null */
  velocity(): VelocityView | null {
    return this.engine.velocity(this.id);
  }

  // ── 物理操作转发 ──

  applyForce(fx: number, fy: number): void {
    this.engine.applyForce(this.id, fx, fy);
  }

  applyImpulse(ix: number, iy: number): void {
    this.engine.applyImpulse(this.id, ix, iy);
  }

  setVelocity(vx: number, vy: number): void {
    this.engine.setVelocity(this.id, vx, vy);
  }

  setBodyType(bodyType: BodyType): void {
    this.engine.setBodyType(this.id, bodyType);
  }

  setFriction(value: number): void {
    this.engine.setFriction(this.id, value);
  }

  setRestitution(value: number): void {
    this.engine.setRestitution(this.id, value);
  }

  setGravityScale(scale: number): void {
    this.engine.setGravityScale(this.id, scale);
  }

  setSensor(sensor: boolean): void {
    this.engine.setSensor(this.id, sensor);
  }

  isSensor(): boolean {
    return this.engine.isSensor(this.id);
  }

  setCcd(enabled: boolean): void {
    this.engine.setCcd(this.id, enabled);
  }

  isCcd(): boolean {
    return this.engine.isCcd(this.id);
  }

  setCollisionGroups(memberships: number, filter: number): void {
    this.engine.setCollisionGroups(this.id, memberships, filter);
  }
}
