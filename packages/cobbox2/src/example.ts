/**
 * 最小可玩示例工程：舞台 480×360，玩家角色 + 金币角色（传感器），方向键 / WASD 移动，
 * 碰到金币计分（变量 score 初始 0）。
 *
 * 造型素材使用占位 assetId（`player` / `coin`），dataUrl 留空；
 * 无头环境未验证实绘，Phaser 预览层需用占位图形绘制。
 */

import type { CompiledProject, InputConfig, PhysicsBodyDef } from './types';
import { expr, hat, makeProject, makeScript, makeSprite, node } from './project-builder';

const ALL_GROUPS = 4294967295;

const inputConfig: InputConfig = {
  bindings: [
    { id: 'left', name: 'left', keys: ['ArrowLeft', 'KeyA'] },
    { id: 'right', name: 'right', keys: ['ArrowRight', 'KeyD'] },
    { id: 'up', name: 'up', keys: ['ArrowUp', 'KeyW'] },
    { id: 'down', name: 'down', keys: ['ArrowDown', 'KeyS'] },
  ],
};

const playerPhysics: PhysicsBodyDef = {
  bodyType: 'dynamic',
  shape: 'rect',
  density: 1,
  friction: 0.2,
  restitution: 0,
  gravityScale: 0,
  sensor: false,
  ccd: false,
  collisionMemberships: ALL_GROUPS,
  collisionFilter: ALL_GROUPS,
};

const coinPhysics: PhysicsBodyDef = {
  bodyType: 'static',
  shape: 'circle',
  density: 1,
  friction: 0.2,
  restitution: 0,
  gravityScale: 1,
  sensor: true,
  ccd: false,
  collisionMemberships: ALL_GROUPS,
  collisionFilter: ALL_GROUPS,
};

export function makeExampleProject(): CompiledProject {
  return makeProject({
    stage: { width: 480, height: 360, background: '#87ceeb' },
    assets: [
      { id: 'player', name: 'player', kind: 'image', dataUrl: null },
      { id: 'coin', name: 'coin', kind: 'image', dataUrl: null },
    ],
    variables: [{ id: 'score', name: 'score', value: 0 }],
    sprites: [
      makeSprite({
        id: 'player',
        name: 'Player',
        x: -120,
        y: 0,
        rotation: 90,
        size: 100,
        zIndex: 1,
        costumes: [{ name: 'player', assetId: 'player' }],
        physics: playerPhysics,
      }),
      makeSprite({
        id: 'coin',
        name: 'Coin',
        x: 120,
        y: 60,
        size: 60,
        zIndex: 2,
        costumes: [{ name: 'coin', assetId: 'coin' }],
        physics: coinPhysics,
      }),
    ],
    input: inputConfig,
    scripts: [
      makeScript('player', hat.flag(), [
        node.forever([
          node.playerMove(expr.const(3)),
          node.if(expr.touchingSprite('coin'), [node.changeVar('score', expr.const(1))]),
        ]),
      ]),
    ],
  });
}
