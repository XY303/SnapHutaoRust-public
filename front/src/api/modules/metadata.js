/**
 * 元数据：静态元数据（角色、武器、材料、成就等）的下载、校验与读取，图鉴和养成等模块依赖它。
 * 对应 Rust 模块 `src/backend/features/metadata`。
 */
import { invoke } from '../core.js';

/**
 * 获取本地元数据状态。
 * @returns {Promise<object>}
 */
export const getStatus = () => invoke('metadata_get_status');

/**
 * 在后台同步元数据，返回后台任务 ID。
 * @returns {Promise<number>}
 */
export const sync = () => invoke('metadata_sync');
