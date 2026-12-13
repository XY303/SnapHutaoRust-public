/**
 * 后端事件订阅。事件名与 Rust `src/backend/core/events.rs` 中的 `names` 一一对应。
 */
import { listen } from '@tauri-apps/api/event';
import { isTauri } from './core.js';

export const EVENTS = Object.freeze({
  /** 后台任务状态变化，载荷：{ id, title, status, progress, message } */
  TASK_UPDATED: 'task://updated',
  /** 应用配置被修改，载荷：AppConfig */
  CONFIG_CHANGED: 'config://changed',
  /** 游戏进程状态变化 */
  GAME_STATUS_CHANGED: 'game://status-changed',
  /** Island 注入或运行期错误 */
  ISLAND_ERROR: 'game://island-error',
  /** Island 连接状态变化 */
  ISLAND_STATUS_CHANGED: 'game://island-status',
});

/**
 * 订阅事件，返回取消订阅函数。非 Tauri 环境下为空操作。
 * 在组件中使用时记得在 onUnmounted 里调用返回值。
 * @param {string} event
 * @param {(payload: any) => void} handler
 * @returns {Promise<() => void>}
 */
export async function onEvent(event, handler) {
  if (!isTauri()) return () => {};
  return listen(event, (e) => handler(e.payload));
}
