/**
 * 图鉴：角色、武器、怪物图鉴，数据来自 metadata 模块。
 * 对应 Rust 模块 `src/backend/features/wiki`。
 */
import { invoke } from '../core.js';

/**
 * 列出全部角色。
 * @returns {Promise<Array<object>>}
 */
export const listAvatars = () => invoke('wiki_list_avatars');

/**
 * 获取角色详情。
 * @param {number} avatarId
 * @returns {Promise<object>}
 */
export const getAvatar = (avatarId) => invoke('wiki_get_avatar', { avatarId });

/**
 * 列出全部武器。
 * @returns {Promise<Array<object>>}
 */
export const listWeapons = () => invoke('wiki_list_weapons');

/**
 * 获取武器详情。
 * @param {number} weaponId
 * @returns {Promise<object>}
 */
export const getWeapon = (weaponId) => invoke('wiki_get_weapon', { weaponId });

/**
 * 列出全部怪物。
 * @returns {Promise<Array<object>>}
 */
export const listMonsters = () => invoke('wiki_list_monsters');
