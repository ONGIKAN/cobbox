import { t } from '@cobbox/i18n';
import { readSettings } from './settings';
import { useEditorStore } from './store';

/**
 * 统一的角色删除入口：快捷键删除、画布右键删除、检查器删除三处复用，
 * 统一读取「删除前确认」设置，避免不同入口绕过确认开关、行为不一致。
 */
export function confirmRemoveSprite(spriteId: string): void {
  const store = useEditorStore.getState();
  if (store.project.sprites.length <= 1) return;
  const settings = readSettings();
  if (!settings.confirmDelete || window.confirm(t('sprites.confirmDelete'))) {
    store.removeSprite(spriteId);
  }
}
