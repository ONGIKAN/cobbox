/**
 * 静默安全 localStorage 读写：
 * 私密模式 / 存储被禁用 / 配额满时，浏览器会在 getItem / setItem / removeItem 上
 * 抛 SecurityError、QuotaExceededError 等。这里统一兜底——读失败回退 null，
 * 写 / 删失败静默忽略，均不向外抛错；键名与已有数据格式保持不变。
 */

/** 读取：存储不可用或读取异常时回退 null（不抛错） */
export function safeGetItem(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

/** 写入：存储不可用或配额满时静默忽略（不抛错） */
export function safeSetItem(key: string, value: string): void {
  try {
    localStorage.setItem(key, value);
  } catch {
    // 无痕模式 / 配额满等场景下忽略
  }
}

/** 删除：存储不可用时静默忽略（不抛错） */
export function safeRemoveItem(key: string): void {
  try {
    localStorage.removeItem(key);
  } catch {
    // 无痕模式 / 配额满等场景下忽略
  }
}
