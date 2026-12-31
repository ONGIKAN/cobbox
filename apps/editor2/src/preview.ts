/**
 * Phaser 4 舞台预览封装：消费 WASM 引擎输出的图元快照，用占位图形绘制。
 *
 * 无头环境限制：无纹理素材，player 用蓝色矩形、coin 用黄色圆形（按 assetId / id 区分）；
 * 占位图形的位置 / 角度 / 可见性 / 层级尚未在浏览器实绘核对。
 *
 * 坐标换算沿用 Scratch 约定：原点舞台中心、+y 向上；
 * Phaser 画布坐标 x = width/2 + item.x，y = height/2 - item.y。
 */

import * as Phaser from 'phaser';
import type { RenderItem, RotationStyle, StageDef } from '@cobbox/cobbox2';

// Phaser 4 中 Circle Shape 由 GameObjects.Arc 承载（scene.add.circle 返回 Arc）
type PreviewObject = Phaser.GameObjects.Rectangle | Phaser.GameObjects.Arc;

/** 基准尺寸：item.size = 100 时占位图形边长 / 直径（px）；命中测试半尺寸口径与预览绘制保持一致 */
export const PREVIEW_BASE_SIZE = 40;
const PLAYER_COLOR = 0x2f7ed8;
const COIN_COLOR = 0xffd23f;
const SCENE_KEY = 'editor2-stage';

/** 按 assetId / id 判定是否为金币类角色（圆形占位）；其余角色默认矩形占位。 */
function isCoin(item: RenderItem): boolean {
  const label = `${item.assetId ?? ''} ${item.id}`.toLowerCase();
  return label.includes('coin');
}

export class StagePreview {
  private game: Phaser.Game | null = null;
  private scene: Phaser.Scene | null = null;
  private stage: StageDef | null = null;
  private readonly objects = new Map<string, PreviewObject>();

  /** 创建（或重建）舞台游戏实例；重复调用会先销毁旧实例。 */
  init(container: HTMLElement, stage: StageDef): void {
    this.destroy();
    this.stage = stage;

    const scene = new Phaser.Scene({ key: SCENE_KEY });
    (scene as unknown as { create: () => void }).create = () => {
      this.scene = scene;
    };

    this.game = new Phaser.Game({
      type: Phaser.AUTO,
      parent: container,
      width: stage.width,
      height: stage.height,
      backgroundColor: stage.background,
      scale: {
        mode: Phaser.Scale.FIT,
        autoCenter: Phaser.Scale.CENTER_BOTH,
        width: stage.width,
        height: stage.height,
      },
      scene,
      banner: false,
      audio: { noAudio: true },
    });
  }

  /** 按快照更新全部图元：位置 / 角度 / 可见性 / 层级；快照中消失的图元销毁。 */
  renderItems(items: RenderItem[]): void {
    const scene = this.scene;
    const stage = this.stage;
    if (!scene || !stage) return;

    const seen = new Set<string>();
    for (const item of items) {
      seen.add(item.id);
      let obj = this.objects.get(item.id);
      if (!obj) {
        obj = this.createObject(scene, stage, item);
        this.objects.set(item.id, obj);
      }

      const factor = Math.max(0, item.size / 100);
      obj.setPosition(stage.width / 2 + item.x, stage.height / 2 - item.y);
      obj.setVisible(item.visible);
      obj.setDepth(item.zIndex);

      if (obj instanceof Phaser.GameObjects.Rectangle) {
        obj.setSize(PREVIEW_BASE_SIZE * factor, PREVIEW_BASE_SIZE * factor);
      } else {
        obj.setRadius((PREVIEW_BASE_SIZE / 2) * factor);
      }
      this.applyDirection(obj, item.direction, item.rotationStyle);
    }

    for (const [id, obj] of this.objects) {
      if (!seen.has(id)) {
        obj.destroy();
        this.objects.delete(id);
      }
    }
  }

  /** 销毁游戏实例与全部对象引用。 */
  destroy(): void {
    this.objects.clear();
    this.scene = null;
    if (this.game) {
      this.game.destroy(true);
      this.game = null;
    }
    this.stage = null;
  }

  private createObject(scene: Phaser.Scene, stage: StageDef, item: RenderItem): PreviewObject {
    const factor = Math.max(0, item.size / 100);
    const x = stage.width / 2 + item.x;
    const y = stage.height / 2 - item.y;
    if (isCoin(item)) {
      return scene.add.circle(x, y, (PREVIEW_BASE_SIZE / 2) * factor, COIN_COLOR);
    }
    return scene.add.rectangle(x, y, PREVIEW_BASE_SIZE * factor, PREVIEW_BASE_SIZE * factor, PLAYER_COLOR);
  }

  /**
   * 方向换算对齐旧 Phaser 适配层：0 = 上，90 = 右；Phaser 角度 0 = 右。
   * 占位 Shape（Rectangle / Arc）不实现 Flip 组件，left-right / none 风格仅保持角度归零，
   * 水平翻转待接入真实纹理素材后再按旧适配层口径处理。
   */
  private applyDirection(obj: PreviewObject, direction: number, style: RotationStyle): void {
    if (style === 'all-around') {
      obj.setAngle(direction - 90);
    } else {
      obj.setAngle(0);
    }
  }
}
