/**
 * 设置：读取、修改与重置应用配置。
 * 对应 Rust 模块 `src/backend/features/settings`。
 */
import { invoke } from '../core.js';

/**
 * 获取当前配置。
 * @returns {Promise<object>}
 */
export const get = () => invoke('settings_get');

/**
 * 整体保存配置并返回保存后的结果。
 * @param {object} config
 * @returns {Promise<object>}
 */
export const update = (config) => invoke('settings_update', { config });

/**
 * 恢复默认配置。
 * @returns {Promise<object>}
 */
export const reset = () => invoke('settings_reset');
