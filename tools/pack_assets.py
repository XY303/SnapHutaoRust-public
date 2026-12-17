#!/usr/bin/env python3
"""将目录打包为可逐文件 Range 读取的 ZIP 和同版本 JSON。Python 3.10+。"""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import struct
import sys
import tempfile
import unicodedata
import zipfile
import zlib

BLOCK = 1024 * 1024
LOCAL = struct.Struct("<4s5H3I2H")
LEVEL = 9


def require(ok, message):
    if not ok:
        raise ValueError(message)


def digest(path):
    h = hashlib.sha256()
    with path.open("rb") as f:
        while block := f.read(BLOCK):
            h.update(block)
    return h.hexdigest()


def inventory(root):
    files = {}
    seen = set()

    def visit(folder):
        for path in folder.iterdir():
            info = path.lstat()
            require(not stat.S_ISLNK(info.st_mode) and
                    not (getattr(info, "st_file_attributes", 0) & 0x400),
                    f"不支持符号链接或重解析点 {path}")
            name = path.relative_to(root).as_posix()
            key = unicodedata.normalize("NFC", name).casefold()
            require(key not in seen and "\\" not in name and ":" not in name,
                    f"资源名冲突或路径无效 {name}")
            seen.add(key)
            if stat.S_ISDIR(info.st_mode):
                visit(path)
            else:
                require(stat.S_ISREG(info.st_mode), f"不支持特殊文件 {path}")
                files[name] = path

    visit(root)
    require(files, "资源目录为空")
    return dict(sorted(files.items()))


def measure(path):
    # 预压缩只保留字节计数，既不整文件读入内存，也不把已压缩图片越压越大。
    enc = zlib.compressobj(LEVEL, zlib.DEFLATED, -15)
    h = hashlib.sha256()
    size = packed = 0
    with path.open("rb") as f:
        while block := f.read(BLOCK):
            size += len(block)
            h.update(block)
            packed += len(enc.compress(block))
    packed += len(enc.flush())
    method = zipfile.ZIP_DEFLATED if packed < size else zipfile.ZIP_STORED
    return size, method, h.hexdigest()


def write_archive(path, version, files):
    hashes = {}
    with zipfile.ZipFile(path, "x", allowZip64=True) as archive:
        archive.comment = version.encode("ascii")
        for name, src in files.items():
            size, method, hashes[name] = measure(src)
            info = zipfile.ZipInfo(name)  # 固定日期，避免本机文件时间改变包内容
            info.create_system = 3
            info.external_attr = 0o100644 << 16
            info.file_size = size
            info.compress_type = method
            if hasattr(info, "compress_level"):
                info.compress_level = LEVEL
            else:  # Python 3.10–3.12
                info._compresslevel = LEVEL
            with src.open("rb") as inp, archive.open(info, "w") as out:
                while block := inp.read(BLOCK):
                    out.write(block)
    return hashes


def read_entry(raw, info, boundary):
    # 中央目录与本地头的扩展字段长度可能不同，特别是 ZIP64。
    raw.seek(info.header_offset)
    sig, _, flags, method, _, _, _, _, _, nlen, xlen = LOCAL.unpack(raw.read(LOCAL.size))
    require(sig == b"PK\x03\x04" and method == info.compress_type
            and flags == info.flag_bits and not flags & 1, "本地文件头无效")
    require(raw.read(nlen) == info.filename.encode("utf-8"), "文件名不一致")
    offset = raw.seek(xlen, os.SEEK_CUR)
    end = offset + info.compress_size
    require(end <= boundary, f"数据越界 {info.filename}")
    require(method in (0, 8), f"不支持的压缩方法 {method}")
    return {
        "offset": offset, "compressedSize": info.compress_size,
        "endExclusive": end, "size": info.file_size,
        "method": method, "codec": "deflate-raw" if method == 8 else "store",
        "windowBits": -15 if method == 8 else None,
        "crc32": f"{info.CRC:08x}",
    }


def inspect_archive(path, version, hashes):
    entries = {}
    with zipfile.ZipFile(path) as archive, path.open("rb") as raw:
        require(archive.comment == version.encode("ascii"), "ZIP 版本不匹配")
        infos = archive.infolist()
        require([i.filename for i in infos] == list(hashes), "ZIP 文件列表不一致")
        for i, info in enumerate(infos):
            boundary = infos[i + 1].header_offset if i + 1 < len(infos) else archive.start_dir
            data = read_entry(raw, info, boundary)
            data["sha256"] = hashes[info.filename]
            entries[info.filename] = data
    return entries


def verify_range(raw, item, name):
    raw.seek(item["offset"])
    remaining = item["compressedSize"]
    decoder = zlib.decompressobj(-15) if item["method"] == 8 else None
    h = hashlib.sha256()
    size = crc = 0
    while remaining:
        block = raw.read(min(remaining, 65536))
        require(block, f"数据截断 {name}")
        remaining -= len(block)
        while block:
            data = decoder.decompress(block, BLOCK) if decoder else block
            block = decoder.unconsumed_tail if decoder else b""
            h.update(data)
            size += len(data)
            crc = zlib.crc32(data, crc)
    if decoder:
        require(decoder.eof and not decoder.unused_data, f"压缩流不完整 {name}")
    require(size == item["size"] and h.hexdigest() == item["sha256"]
            and f"{crc:08x}" == item["crc32"], f"文件校验失败或打包过程中源文件变化 {name}")


def build(source, output, version):
    require(re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._-]{0,79}", version)
            and not version.endswith("."), "版本号请使用字母、数字、点、下划线或短横线")
    require(source.is_dir(), f"找不到资源目录 {source}")
    require(not output.is_relative_to(source), "输出目录不能放在资源目录内")
    stem = f"GenshinAssets-{version}"
    final = output / stem
    require(not final.exists(), f"该版本已存在，请换用新版本号 {final}")
    files = inventory(source)
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output, prefix=".packing-") as temp:
        stage = Path(temp) / stem
        stage.mkdir()
        package = stage / (stem + ".zip")
        index = stage / (stem + ".json")
        hashes = write_archive(package, version, files)
        entries = inspect_archive(package, version, hashes)
        manifest = {
            "schemaVersion": 1, "version": version,
            "archive": {"file": package.name, "size": package.stat().st_size,
                        "sha256": digest(package)},
            "fileCount": len(entries), "files": entries,
        }
        index.write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        # 按最终落盘索引逐条解码，不借助 ZIP 读取器定位或解压。
        saved = json.loads(index.read_text(encoding="utf-8"))
        require(saved == manifest, "索引写入校验失败")
        with package.open("rb") as raw:
            for name, item in saved["files"].items():
                verify_range(raw, item, name)
        require(inventory(source) == files, "打包过程中资源清单发生变化")
        stage.rename(final)
    total = sum(item["size"] for item in entries.values())
    print(f"版本 {version}，已验证 {len(entries)} 个文件，原始 {total} B，ZIP {manifest['archive']['size']} B")
    print(final / package.name)
    print(final / index.name)
    print("SHA-256", manifest["archive"]["sha256"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, help="只包含待发布资源的目录")
    parser.add_argument("-v", "--version", required=True, help="资源版本，例如 7.3.0.1")
    parser.add_argument("-o", "--output", type=Path, help="默认输出到资源目录旁的 releases")
    args = parser.parse_args()
    source = args.source.resolve()
    output = (args.output or source.parent / "releases").resolve()
    try:
        build(source, output, args.version)
    except (ValueError, OSError, zipfile.BadZipFile, zlib.error, struct.error) as exc:
        print(f"打包失败：{exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
