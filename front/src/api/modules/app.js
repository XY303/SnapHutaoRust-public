/**
 * 应用：应用信息与后台任务查询。
 * 对应 Rust 模块 `src/backend/features/app`。
 */
import { invoke } from '../core.js';

/**
 * 获取应用名称、版本与数据目录。
 * @returns {Promise<object>}
 */
export const getInfo = () => invoke('app_get_info');

/**
 * 获取最近的后台任务。
 * @returns {Promise<Array<object>>}
 */
export const listTasks = () => invoke('app_list_tasks');

/**
 * 新建 WebView 窗口打开外部网址。
 * @param {string} url
 * @param {string} [title]
 * @param {string} [label]
 * @returns {Promise<void>}
 */
export const openExternalWebview = (url, title, label) =>
  invoke('app_open_external_webview', { url, title, label });

/**
 * 获取本地缓存图像的 Data URL（未命中时下载并落盘）。
 * @param {string} url
 * @returns {Promise<string>}
 */
export const getCachedImage = (url) => invoke('app_get_cached_image', { url });

/**
 * 统计本地图像与元数据缓存大小。
 * @returns {Promise<{imageBytes: number, metadataBytes: number, totalBytes: number}>}
 */
export const getCacheStats = () => invoke('app_get_cache_stats');

/**
 * 清理所有本地图像与元数据缓存。
 * @returns {Promise<{imageBytes: number, metadataBytes: number, totalBytes: number}>}
 */
export const clearCache = () => invoke('app_clear_cache');
