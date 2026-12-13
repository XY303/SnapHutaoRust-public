/**
 * 我的角色：账号角色列表与养成详情。
 * 对应 Rust 模块 `src/backend/features/avatar_property`。
 */
import { invoke } from '../core.js';

/**
 * 列出本地缓存的角色。
 * @param {string} uid
 * @returns {Promise<Array<object>>}
 */
export const list = (uid) => invoke('avatar_property_list', { uid });

/**
 * 从远端刷新角色数据。
 * @param {string} uid
 * @returns {Promise<Array<object>>}
 */
export const refresh = (uid) => invoke('avatar_property_refresh', { uid });

/**
 * 获取角色详情。
 * @param {string} uid
 * @param {number} avatarId
 * @returns {Promise<object>}
 */
export const getDetail = (uid, avatarId) => invoke('avatar_property_get_detail', { uid, avatarId });
