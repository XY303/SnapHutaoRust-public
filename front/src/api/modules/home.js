/**
 * 主页：游戏公告、米游社签到等主页卡片数据。
 * 对应 Rust 模块 `src/backend/features/home`。
 */
import { invoke } from '../core.js';

/**
 * 获取国服米哈游启动器《原神》背景列表。
 * @returns {Promise<Array<object>>}
 */
export const listLauncherBackgrounds = () => invoke('home_list_launcher_backgrounds');

/**
 * 拉取官方背景图 Data URL（用于无 CORS 限制采样全局主题色）。
 * @param {string} url
 * @returns {Promise<string>}
 */
export const fetchBackgroundDataUrl = (url) => invoke('home_fetch_background_data_url', { url });

export const cacheBackgroundVideo = (url) => invoke('home_cache_background_video', { url });

/**
 * 获取公告列表，kind 为空时返回全部。
 * @param {'event' | 'game' | 'news' | null} [kind]
 * @returns {Promise<Array<object>>}
 */
export const listAnnouncements = (kind = null) => invoke('home_list_announcements', { kind });

/**
 * 获取指定角色本月签到状态。
 * @param {string} uid
 * @param {boolean} [automatic] 自动签到时按请求限速
 * @returns {Promise<object>}
 */
export const getSignInStatus = (uid, automatic = false) => invoke('home_get_sign_in_status', { uid, automatic });

/**
 * 执行今日签到。
 * @param {string} uid
 * @param {boolean} [automatic] 自动签到时按请求限速
 * @returns {Promise<object>}
 */
export const signIn = (uid, automatic = false) => invoke('home_sign_in', { uid, automatic });

/**
 * 补签。
 * @param {string} uid
 * @returns {Promise<object>}
 */
export const resign = (uid) => invoke('home_resign', { uid });
