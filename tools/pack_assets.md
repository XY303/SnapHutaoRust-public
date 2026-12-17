# 静态资源打包

使用 Python 3.10 或更高版本，无需安装第三方包。在脚本所在目录运行

```powershell
python .\pack_assets.py .\assets --version 7.3.0.1 --output .\releases
```

只将可公开的文件放入 assets。所有普通文件（含隐藏文件）会递归加入，空目录忽略，链接与重解析点会被拒绝。输入示例为 assets/AvatarIcon/UI_AvatarIcon_Furina.png，索引键为 AvatarIcon/UI_AvatarIcon_Furina.png。输出必须在输入目录外。默认输出到输入目录旁的 releases。

将 releases/GenshinAssets-7.3.0.1 里的 ZIP 和 JSON 一起发布，先上传 ZIP，再上传 JSON。版本同时写入两个文件的名称、JSON 的 version 和 ZIP 注释。重复版本目录会被拒绝，更新时换新版本号。ZIP 支持 ZIP64，压缩时按文件预试 Deflate 9，不能缩小时原样存储。脚本按索引逐文件还原并校验后才发布。

## 客户端

1. 从可信 HTTPS 地址获取 JSON，检查 schemaVersion 为 1，version 与需要的版本一致。archive.file 为同目录 ZIP 文件名，archive.size 是完整包字节数，archive.sha256 用于整包下载校验。
2. 根据 files 中区分大小写的路径查找记录。所有位置从 ZIP 第 0 字节起算，offset 指向数据首字节，endExclusive 等于 offset + compressedSize。大小和偏移用 64 位整数。compressedSize 为 0 的空文件不发请求。
3. 请求头使用 Range: bytes={offset}-{endExclusive 减 1} 和 Accept-Encoding: identity。服务器应返回 206，核对 Content-Range 的起止及总长、响应字节数。关闭服务端对 ZIP 的动态压缩。若响应为 200，不按分段处理。
4. method 为 0 时直接使用字节。method 为 8 时用裸 Deflate 解压，Python 使用 zlib.decompress(payload, wbits=-15)，Rust 使用 flate2::read::DeflateDecoder。无需再解析 ZIP 头或中央目录。
5. 以 size 限制解压输出，核对解压后的长度、crc32 和 sha256。更新时可按原文件 sha256 复用缓存，必须使用新版索引定位新版 ZIP。

示例包中 角色/芙宁娜.json 的 offset 为 12126，compressedSize 为 304。请求 Range: bytes=12126-12429，解压后得到 105000 字节。
