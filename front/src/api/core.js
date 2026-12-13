/**
 * 前端调用 Rust 后端的底层封装。
 *
 * - 所有命令都经过 `invoke`，失败时统一抛出 `BackendError`（含稳定的 `code`）。
 * - 在浏览器里直接 `npm run dev` 预览时没有 Tauri 运行时，会抛出 `NOT_IN_TAURI`，
 *   页面可据此回退到演示数据。
 */
import { invoke as tauriInvoke, isTauri } from '@tauri-apps/api/core';

export { isTauri };

/** 与 Rust `AppError::code()` 对应的错误码。 */
export const ERROR_CODES = Object.freeze({
  NOT_IN_TAURI: 'NOT_IN_TAURI',
  NOT_IMPLEMENTED: 'NOT_IMPLEMENTED',
  INVALID_ARGUMENT: 'INVALID_ARGUMENT',
  NOT_FOUND: 'NOT_FOUND',
  UNAUTHORIZED: 'UNAUTHORIZED',
  API_ERROR: 'API_ERROR',
  HTTP_ERROR: 'HTTP_ERROR',
  IO_ERROR: 'IO_ERROR',
  JSON_ERROR: 'JSON_ERROR',
  RUNTIME_ERROR: 'RUNTIME_ERROR',
  INTERNAL_ERROR: 'INTERNAL_ERROR',
  UNKNOWN: 'UNKNOWN',
});

export class BackendError extends Error {
  /**
   * @param {string} code 错误码，见 ERROR_CODES
   * @param {string} message 面向用户的中文描述
   * @param {string} command 触发错误的命令名
   */
  constructor(code, message, command) {
    super(message);
    this.name = 'BackendError';
    this.code = code;
    this.command = command;
  }

  get isNotImplemented() {
    return this.code === ERROR_CODES.NOT_IMPLEMENTED;
  }
}

function normalizeError(raw, command) {
  if (raw && typeof raw === 'object' && 'code' in raw && 'message' in raw) {
    return new BackendError(raw.code, raw.message, command);
  }
  return new BackendError(ERROR_CODES.UNKNOWN, String(raw), command);
}

/**
 * 调用后端命令。参数对象的键使用 camelCase，Tauri 会自动映射到 Rust 的 snake_case 参数。
 * @template T
 * @param {string} command
 * @param {Record<string, unknown>} [args]
 * @returns {Promise<T>}
 */
export async function invoke(command, args) {
  if (!isTauri()) {
    throw new BackendError(ERROR_CODES.NOT_IN_TAURI, '当前不在 Tauri 环境中运行', command);
  }
  try {
    return await tauriInvoke(command, args);
  } catch (raw) {
    const error = normalizeError(raw, command);
    if (import.meta.env.DEV) {
      console.warn(`[api] ${command} 失败：`, error.code, error.message);
    }
    throw error;
  }
}
