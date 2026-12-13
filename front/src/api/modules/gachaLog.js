/**
 * 祈愿记录：祈愿记录获取、统计与 UIGF 导入导出。
 * 对应 Rust 模块 `src/backend/features/gacha_log`。
 */
import { Channel } from '@tauri-apps/api/core';
import { invoke } from '../core.js';

/**
 * 列出祈愿档案。
 * @returns {Promise<Array<object>>}
 */
export const listArchives = () => invoke('gacha_log_list_archives');

/**
 * 获取档案统计。
 * @param {string} uid
 * @returns {Promise<object>}
 */
export const getStatistics = (uid) => invoke('gacha_log_get_statistics', { uid });

/**
 * 列出祈愿记录，gachaType 为空时返回全部。
 * @param {string} uid
 * @param {number | null} [gachaType]
 * @returns {Promise<Array<object>>}
 */
export const listItems = (uid, gachaType = null) => invoke('gacha_log_list_items', { uid, gachaType });

/**
 * 刷新祈愿记录，url 仅在手动模式下使用，onProgress 接收实时抓取进度。
 * @param {'webCache' | 'sToken' | 'manualUrl'} mode
 * @param {string | null} [url]
 * @param {(progress: object) => void} [onProgress]
 * @param {boolean} [full]
 * @returns {Promise<object>}
 */
export function refresh(mode, url = null, onProgress = () => {}, full = false) {
  const progress = new Channel();
  progress.onmessage = onProgress;
  return invoke('gacha_log_refresh', { mode, url, full, onProgress: progress });
}

/**
 * 从 UIGF 文件导入。
 * @param {string} path
 * @returns {Promise<Array<object>>}
 */
export const importUigf = (path) => invoke('gacha_log_import_uigf', { path });

/**
 * 导出为 UIGF 文件。
 * @param {Array<string>} uids
 * @param {string} path
 * @returns {Promise<void>}
 */
export const exportUigf = (uids, path) => invoke('gacha_log_export_uigf', { uids, path });

/**
 * 删除档案。
 * @param {string} uid
 * @returns {Promise<void>}
 */
export const removeArchive = (uid) => invoke('gacha_log_remove_archive', { uid });
