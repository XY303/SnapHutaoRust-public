/**
 * 后端 API 统一入口。
 *
 * 用法：
 *   import { api } from '@/api';  // 或相对路径 '../api/index.js'
 *   const archives = await api.gachaLog.listArchives();
 */
import * as app from './modules/app.js';
import * as settings from './modules/settings.js';
import * as metadata from './modules/metadata.js';
import * as home from './modules/home.js';
import * as account from './modules/account.js';
import * as feedback from './modules/feedback.js';
import * as launchGame from './modules/launchGame.js';
import * as gachaLog from './modules/gachaLog.js';
import * as dailyNote from './modules/dailyNote.js';
import * as avatarProperty from './modules/avatarProperty.js';
import * as wiki from './modules/wiki.js';

export const api = {
  app,
  settings,
  metadata,
  home,
  account,
  feedback,
  launchGame,
  gachaLog,
  dailyNote,
  avatarProperty,
  wiki,
};

export { BackendError, invoke, isTauri } from './core.js';
export { EVENTS, onEvent } from './events.js';
