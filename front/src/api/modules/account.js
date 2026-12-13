/**
 * 账号：米游社 / HoYoLAB 账号与多种登录方式管理。
 * 对应 Rust 模块 `src/backend/features/account`。
 */
import { invoke } from '../core.js';

export const listUsers = () => invoke('account_list_users');

export const addUserByCookie = (cookie, isOversea = false) =>
  invoke('account_add_user_by_cookie', { cookie, isOversea });

export const createQrLogin = () => invoke('account_create_qr_login');

export const queryQrLogin = (ticket) => invoke('account_query_qr_login', { ticket });

export const createLoginCaptcha = (mobile, aigis = null) =>
  invoke('account_create_login_captcha', { mobile, aigis });

export const loginByMobileCaptcha = (actionType, mobile, captcha, aigis = null) =>
  invoke('account_login_by_mobile_captcha', { actionType, mobile, captcha, aigis });

export const loginByPasswordOversea = (account, password, aigis = null, verify = null) =>
  invoke('account_login_by_password_oversea', { account, password, aigis, verify });

export const openThirdPartyWebview = (kind) =>
  invoke('account_open_third_party_webview', { kind });

export const loginByThirdPartyOversea = (thirdpartyType, token, verify = null) =>
  invoke('account_login_by_third_party_oversea', { thirdpartyType, token, verify });

export const parseOverseaVerify = (verify) =>
  invoke('account_parse_oversea_verify', { verify });

export const sendOverseaEmailCaptcha = (actionTicket, aigis = null) =>
  invoke('account_send_oversea_email_captcha', { actionTicket, aigis });

export const submitOverseaEmailCaptcha = (actionTicket, captcha, riskTicket) =>
  invoke('account_submit_oversea_email_captcha', { actionTicket, captcha, riskTicket });

export const openLoginWebview = (url, title = null) =>
  invoke('account_open_login_webview', { url, title });

export const openGeetestWebview = (aigis, isOversea = false) =>
  invoke('account_open_geetest_webview', { aigis, isOversea });

export const removeUser = (aid) => invoke('account_remove_user', { aid });

export const refreshUser = (aid) => invoke('account_refresh_user', { aid });

export const getActiveGameAccount = () => invoke('account_get_active_game_account');

export const setActiveGameAccount = (uid) => invoke('account_set_active_game_account', { uid });
