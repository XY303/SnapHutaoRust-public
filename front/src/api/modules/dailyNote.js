/**
 * 实时便笺：树脂、委托等实时便笺数据与提醒设置。
 * 对应 Rust 模块 `src/backend/features/daily_note`。
 */
import { invoke } from '../core.js';

/**
 * 列出已添加的便笺。
 * @returns {Promise<Array<object>>}
 */
export const list = () => invoke('daily_note_list');

/**
 * 添加角色便笺。
 * @param {string} uid
 * @returns {Promise<object>}
 */
export const add = (uid) => invoke('daily_note_add', { uid });

/**
 * 移除角色便笺。
 * @param {string} uid
 * @returns {Promise<void>}
 */
export const remove = (uid) => invoke('daily_note_remove', { uid });

/**
 * 刷新便笺，uid 为空时刷新全部。
 * @param {string | null} [uid]
 * @returns {Promise<Array<object>>}
 */
export const refresh = (uid = null) => invoke('daily_note_refresh', { uid });

/**
 * 读取提醒设置。
 * @returns {Promise<object>}
 */
export const getNotifyOptions = () => invoke('daily_note_get_notify_options');

/**
 * 保存提醒设置。
 * @param {object} options
 * @returns {Promise<void>}
 */
export const saveNotifyOptions = (options) => invoke('daily_note_save_notify_options', { options });
