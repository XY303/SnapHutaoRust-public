---
name: hoyolab-region-differences
description: >-
  Enforce strict region-aware handling for all miHoYo / HoYoLAB / HoYoPlay HTTP
  requests, Cookie/Token formatting, DS signing, headers, endpoints, and game
  launch logic across CN Official (cn_gf01), CN Bilibili (cn_qd01), and Oversea
  (os_usa / os_euro / os_asia / os_cht). Activate before implementing, editing,
  or debugging any backend API request or account/game feature in SnapHutaoRust.
---

# 米哈游 / HoYoLAB 多区服请求差异规范

本项目同时支持 **国服官服 (`cn_gf01`)**、**国服 B 服 (`cn_qd01`)** 与 **国际服 (`os_usa` / `os_euro` / `os_asia` / `os_cht`)**。在编写、修改或排查任何网络请求、鉴权、签到、便笺、祈愿、公告、启动器或游戏启动代码前，**必须逐项核对三个区服的协议差异**，禁止假设国服与国际服共用相同的域名、路径、Cookie 键名、DS 盐值或请求头。

## 强制检查流程

1. **先查 C# 参考实现**：若存在对应 C# 参考仓库（`Snap.Hutao.Remastered`），必须同时对照国服客户端（`*Client.cs`）、国际服客户端（`*ClientOversea.cs`）与 `ApiEndpoints.csv`，确认两套端点、请求头与 `CookieType` 是否不同。
2. **明确区分 3 类区服**：
   - `Region::CnGf01`（UID 首位 `1`–`4`，`hk4e_cn`，官服）
   - `Region::CnQd01`（UID 首位 `5`，`hk4e_cn`，B 服/渠道服）
   - `Region::Os*`（UID 首位 `6`/`7`/`8`/`9`，`hk4e_global`，国际服）
3. **写完必须核对 Cookie v1 / v2、DS 盐值、路径前缀与错误码**，并对国服/国际服分支分别覆盖测试或核验。

---

## 核心差异对照表

### 1. Cookie 与 Token（高频踩坑点）

- **严格区分 v1 与 v2 Token 键名**（切勿把 v1 Token 填进 `*_v2` 键名，否则国际服直接返回 `10001: Please login`）：
  - **v1 Token**（无 `v2_` 前缀，如 `getLTokenBySToken` / `getCookieAccountInfoBySToken` 返回值）：
    - `ltuid={aid}; ltoken={ltoken}`
    - `account_id={aid}; cookie_token={cookie_token}`
  - **v2 Token**（`v2_` 开头，或来自 `cookie_token_v2` 字段）：
    - `ltuid_v2={aid}; ltoken_v2={ltoken}; ltmid_v2={mid}`
    - `account_id_v2={aid}; cookie_token_v2={cookie_token}; account_mid_v2={mid}`
- **按接口要求携带正确的凭据组合**：
  - 战绩 / 实时便笺：`CookieToken + LToken`
  - 每日签到：`CookieToken`（国服需附加 `x-rpc-signgame: hk4e` 与 DS）
  - 账号换票 / 绑定查询：`SToken`（国服与国际服换票接口不同）

### 2. 域名与路径差异

| 业务模块 | 国服 (`cn_gf01` / `cn_qd01`) | 国际服 (`os_*`) | 易错点 |
| :--- | :--- | :--- | :--- |
| **GameRecord（便笺/战绩）** | `api-takumi-record.mihoyo.com/game_record/app/genshin/api/...` | `bbs-api-os.hoyolab.com/game_record/genshin/api/...` | 国服路径带 `/app/`，国际服**不带 `/app/`** |
| **每日签到** | `api-takumi.mihoyo.com/event/luna/...` (`CN_LUNA_ACT_ID`) | `sg-hk4e-api.hoyoverse.com/event/sol/...` (`OS_SOL_ACT_ID`) | 路径 `luna` vs `sol`；国服需 `x-rpc-signgame: hk4e` + DS，国际服不带 |
| **游戏公告** | `hk4e-ann-api.mihoyo.com/common/hk4e_cn/announcement/api/...` | `sg-hk4e-api.hoyoverse.com/common/hk4e_global/announcement/api/...` | `game_biz` 与 `bundle_id` 为 `hk4e_cn` vs `hk4e_global` |
| **HoYoPlay 启动器** | `hyp-api.mihoyo.com` (`launcher_id=jGHBHlcOq1`, `game_id=1Z8W5NHUQb`) | `sg-hyp-api.hoyoverse.com` (`launcher_id=VYTpXlbWo8`, `game_id=gopR6Cufr3`) | `launcher_id`、`game_id`、`biz` 全不同 |
| **通行证 / 换票** | `passport-api.mihoyo.com` | `sg-public-api.hoyoverse.com` / `api-account-os.hoyoverse.com` | 国际服换取 `ltoken` / `cookie_token` 走独立接口 |

### 3. 请求头与 DS 签名差异

- **国服 GameRecord（对齐 C# `XRpc`）**：
  - `DS`: `ds_gen2(SaltType::X4, false, body, query)`
  - `User-Agent`: `mobile_user_agent(false)`
  - `Referer`: `https://webstatic.mihoyo.com/`
  - `x-rpc-app_version`: `CN_VERSION`，`x-rpc-client_type`: `5`
  - `dailyNote` 需附带 `x-rpc-tool_verison: v5.0.1-ys`（注意官方拼写就是 `verison`）
  - 有设备指纹时附带 `x-rpc-device_fp`
- **国际服 GameRecord（对齐 C# `XRpc3`）**：
  - `DS`: `ds_gen2(SaltType::OsX4, false, body, query)`
  - `User-Agent`: `user_agent(true)`
  - `x-rpc-app_version`: `OS_VERSION`，`x-rpc-client_type`: `5`，`x-rpc-language`: `zh-cn`，`x-rpc-device_id`
  - 有设备指纹时附带 `x-rpc-device_fp`

### 4. 游戏启动与渠道差异

- **国服官服 (`cn_gf01`)**：`YuanShen.exe`，支持米哈游通行证免密票据启动（`login_auth_ticket`）。
- **国服 B 服 (`cn_qd01`)**：`YuanShen.exe` + Bilibili 渠道 SDK（`channel=14`, `sub_channel=0`），**不支持**米哈游通行证免密票据启动。
- **国际服 (`os_*`)**：`GenshinImpact.exe`，支持 HoYoPlay 国际服免密票据启动。

### 5. 常见区服错误码排查

- `10001` (`Please login` / 登录失效)：优先检查 Cookie v1/v2 键名是否错配、是否漏传 `ltoken` 或 `cookie_token`、`cookie_token_v2` 是否过期。
- `1034`：国服人机风控验证（Geetest），不可静默忽略，需提示用户完成验证。
- `10102`：角色未开启战绩/实时便笺公开权限。
- `-5003`：今日已签到（视为幂等成功）。
