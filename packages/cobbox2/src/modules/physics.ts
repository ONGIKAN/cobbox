/**
 * 物理薄封装：刚体属性 / 碰撞层 / 五类关节操作统一转发引擎。
 */

import type { WasmEngine } from '../engine';
import type { BodyType, CollisionGroupsView, VelocityView } from '../types';

export class Physics {
  constructor(private readonly engine: WasmEngine) {}

  // ── 刚体属性 ──

  setBodyType(id: string, bodyType: BodyType): void {
    this.engine.setBodyType(id, bodyType);
  }

  setFriction(id: string, value: number): void {
    this.engine.setFriction(id, value);
  }

  setRestitution(id: string, value: number): void {
    this.engine.setRestitution(id, value);
  }

  setGravityScale(id: string, scale: number): void {
    this.engine.setGravityScale(id, scale);
  }

  removeBody(id: string): boolean {
    return this.engine.removeBody(id);
  }

  setSensor(id: string, sensor: boolean): void {
    this.engine.setSensor(id, sensor);
  }

  isSensor(id: string): boolean {
    return this.engine.isSensor(id);
  }

  setCcd(id: string, enabled: boolean): void {
    this.engine.setCcd(id, enabled);
  }

  isCcd(id: string): boolean {
    return this.engine.isCcd(id);
  }

  setCollisionGroups(id: string, memberships: number, filter: number): void {
    this.engine.setCollisionGroups(id, memberships, filter);
  }

  collisionGroups(id: string): CollisionGroupsView {
    return this.engine.collisionGroups(id);
  }

  /** 读取刚体速度（线速度像素/秒 + 角速度弧度/秒）；刚体不存在返回 null */
  velocity(id: string): VelocityView | null {
    return this.engine.velocity(id);
  }

  // ── 五类关节：创建 / 查询 / 移除 ──

  addRevoluteJoint(
    bodyA: string,
    bodyB: string,
    anchorAx: number,
    anchorAy: number,
    anchorBx: number,
    anchorBy: number,
  ): string | null {
    return this.engine.addRevoluteJoint(bodyA, bodyB, anchorAx, anchorAy, anchorBx, anchorBy);
  }

  addPrismaticJoint(
    bodyA: string,
    bodyB: string,
    anchorAx: number,
    anchorAy: number,
    anchorBx: number,
    anchorBy: number,
    axisX: number,
    axisY: number,
  ): string | null {
    return this.engine.addPrismaticJoint(
      bodyA,
      bodyB,
      anchorAx,
      anchorAy,
      anchorBx,
      anchorBy,
      axisX,
      axisY,
    );
  }

  addFixedJoint(
    bodyA: string,
    bodyB: string,
    anchorAx: number,
    anchorAy: number,
    anchorBx: number,
    anchorBy: number,
  ): string | null {
    return this.engine.addFixedJoint(bodyA, bodyB, anchorAx, anchorAy, anchorBx, anchorBy);
  }

  addRopeJoint(
    bodyA: string,
    bodyB: string,
    anchorAx: number,
    anchorAy: number,
    anchorBx: number,
    anchorBy: number,
    maxDist: number,
  ): string | null {
    return this.engine.addRopeJoint(bodyA, bodyB, anchorAx, anchorAy, anchorBx, anchorBy, maxDist);
  }

  addSpringJoint(
    bodyA: string,
    bodyB: string,
    anchorAx: number,
    anchorAy: number,
    anchorBx: number,
    anchorBy: number,
    restLength: number,
    stiffness: number,
    damping: number,
  ): string | null {
    return this.engine.addSpringJoint(
      bodyA,
      bodyB,
      anchorAx,
      anchorAy,
      anchorBx,
      anchorBy,
      restLength,
      stiffness,
      damping,
    );
  }

  removeJoint(id: string): boolean {
    return this.engine.removeJoint(id);
  }

  hasJoint(id: string): boolean {
    return this.engine.hasJoint(id);
  }
}
