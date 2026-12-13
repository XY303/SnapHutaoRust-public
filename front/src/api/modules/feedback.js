/**
 * 反馈中心：运行环境诊断与服务器状态检测。
 * 对应 Rust 模块 `src/backend/features/feedback`。
 */
import { invoke } from '../core.js';

/**
 * 获取诊断信息。
 * @returns {Promise<object>}
 */
export const getDiagnostics = () => invoke('feedback_get_diagnostics');

/**
 * 检测各服务连通性。
 * @returns {Promise<Array<object>>}
 */
export const checkServers = () => invoke('feedback_check_servers');
