/**
 * 启动游戏：游戏路径检测、启动参数、进程管理与多区服渠道转换。
 * 对应 Rust 模块 `src/backend/features/launch_game`。
 */
import { Channel } from '@tauri-apps/api/core';
import { invoke } from '../core.js';

export const detectInstallation = () => invoke('launch_game_detect_installation');

export const setGamePath = (path) => invoke('launch_game_set_game_path', { path });

export const pickGamePath = () => invoke('launch_game_pick_game_path');

export const getOptions = () => invoke('launch_game_get_options');

export const saveOptions = (options) => invoke('launch_game_save_options', { options });

export function launch(uid = null, onProgress = () => {}) {
  const progress = new Channel();
  progress.onmessage = onProgress;
  return invoke('launch_game_launch', { uid, onProgress: progress });
}

export const launchBetterGi = () => invoke('launch_game_launch_better_gi');

export const getStatus = () => invoke('launch_game_get_status');

export const getIslandError = () => invoke('launch_game_get_island_error');

/**
 * 轮询游戏进程状态直到原神主窗口可见（或超时 / 进程提前退出）。
 * @param {() => boolean} [isCancelled]
 * @param {number} [timeoutMs]
 */
export async function waitForGameWindow(isCancelled = () => false, timeoutMs = 60000) {
  const deadline = Date.now() + timeoutMs;
  let seenRunning = false;
  while (!isCancelled() && Date.now() < deadline) {
    await new Promise((resolve) => setTimeout(resolve, 500));
    if (isCancelled()) return;
    try {
      const status = await getStatus();
      if (status?.windowReady) return;
      if (status?.running) {
        seenRunning = true;
      } else if (seenRunning) {
        return;
      }
    } catch (_) {
      return;
    }
  }
}

export function convertChannel(target, onProgress = () => {}) {
  const progress = new Channel();
  progress.onmessage = onProgress;
  return invoke('launch_game_convert_channel', { target, onProgress: progress });
}

export const pickInstallDir = () => invoke('launch_game_pick_install_dir');

export const planPackage = (request) => invoke('launch_game_package_plan', { request });

export function runPackage(request, onProgress = () => {}) {
  const progress = new Channel();
  progress.onmessage = onProgress;
  return invoke('launch_game_package_run', { request, onProgress: progress });
}

export const cancelPackage = () => invoke('launch_game_package_cancel');
