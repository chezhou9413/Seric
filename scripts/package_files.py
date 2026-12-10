"""桌面、引擎 SDK 和网页发行包共用的文件清单及校验。"""
import hashlib
import json
import os
import shutil
import subprocess
from functools import lru_cache
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
HEADER = ROOT / "crates/seric-ffi/include/seric.h"
RUNTIME_SOURCES = {
    "seric-dotnet": ("README.md", "Seric.Runtime.csproj", "*.cs"),
    "seric-web": ("README.md", "package.json", "seric_ffi.wasm", "src/*.js", "src/*.d.ts"),
    "seric-cocos": ("README.md", "Binaryen-LICENSE.txt", "assets/seric/*.ts", "assets/seric/*.d.mts",
                    "assets/seric/seric-runtime.mjs", "assets/seric/Seric.effect",
                    "extensions/seric-character/*.cjs", "extensions/seric-character/package.json",
                    "extensions/seric-character/parts.svg"),
    "seric-godot": ("README.md", "GODOT-CPP-LICENSE.txt", "build_profile.json", "build_unix.py",
                    "plugin.cfg", "seric.gdextension", "*.gd", "src/*.cpp", "src/*.h"),
    "seric-unreal": ("README.md", "SericRuntime.uplugin", "Source/*/*.Build.cs",
                     "Source/*/Public/*.h", "Source/*/Private/*.h", "Source/*/Private/*.cpp"),
    "seric-unity": ("README.md", "package.json", "Documentation~/*.md", "*.meta",
                    "Editor/*.cs", "Editor/*.asmdef", "Editor/*.shader", "Editor/*.meta",
                    "Runtime/**/*.cs", "Runtime/**/*.asmdef", "Runtime/**/*.cginc", "Runtime/**/*.shader",
                    "Runtime/**/*.mat", "Runtime/**/*.meta", "Samples~/URP2D.meta",
                    "Samples~/URP2D/*.shader", "Samples~/URP2D/*.mat", "Samples~/URP2D/*.meta"),
}


def copy(src, dst):
    """复制必需文件，缺少构建产物时报告原路径。"""
    dst.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(src, dst)


@lru_cache(maxsize=1)
def workspace_sources():
    """本地打包收录 Git 管理和可提交的发行源码，继续排除忽略的本机文件。"""
    if not (ROOT / ".git").exists():
        return None
    listing = subprocess.check_output(
        ["git", "ls-files", "--cached", "--others", "--exclude-standard", "-z", "--", "runtimes", "locales", "plugins"], cwd=ROOT)
    return {os.fsdecode(name) for name in listing.split(b"\0") if name}


def copy_sources(src, dst, patterns):
    """只选取发行入口需要的文件，原生插件及其元数据由目标平台单独装配。"""
    sources = workspace_sources()
    for pattern in patterns:
        if not any(char in pattern for char in "*?["):
            copy(src / pattern, dst / pattern)
            continue
        for path in sorted(src.glob(pattern)):
            rel = path.relative_to(src)
            if "Plugins" in rel.parts or any(part.startswith(".") for part in rel.parts):
                continue
            if sources is not None and path.relative_to(ROOT).as_posix() not in sources:
                continue
            if path.is_file():
                copy(path, dst / rel)


def copy_runtime(name, dst):
    """各交付包从同一清单装配指定引擎的源码和资源。"""
    copy_sources(ROOT / "runtimes" / name, dst, RUNTIME_SOURCES[name])


def file_sha256(path):
    """分块计算大文件摘要，内存占用与发行包大小无关。"""
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def publish_archive(archive, dist):
    """把完整归档移入发行目录并写入相邻的摘要文件。"""
    digest = file_sha256(archive)
    result = dist / archive.name
    archive.replace(result)
    result.with_name(result.name + ".sha256").write_text(digest + "  " + result.name + "\n", encoding="ascii")
    print(result, digest)


def notices(metadata, dst):
    """从本次构建的依赖包收集许可证和版本清单。"""
    dst.mkdir()
    resolved = {n["id"] for n in metadata["resolve"]["nodes"]}
    lines = ["package\tversion\tlicense"]
    for pkg in sorted(metadata["packages"], key=lambda p: (p["name"], p["version"])):
        if not pkg["source"] or pkg["id"] not in resolved:
            continue
        lines.append("\t".join([pkg["name"], pkg["version"], pkg["license"] or "see license file"]))
        folder = Path(pkg["manifest_path"]).parent
        for parent, _, names in os.walk(folder):
            for name in names:
                upper = name.upper()
                path = Path(parent) / name
                if ("LICENSE" in upper or upper.startswith(("COPYING", "NOTICE", "COPYRIGHT"))
                        or (pkg["name"] == "epaint_default_fonts" and path.suffix == ".txt")
                        or str(path) == pkg.get("license_file")):
                    copy(path, dst / (pkg["name"] + "-" + pkg["version"]) / path.relative_to(folder))
    (dst / "dependencies.tsv").write_text("\n".join(lines) + "\n", encoding="utf-8")


def core_notices(dst):
    """只收集随骨架求解器实际分发的依赖清单和许可。"""
    metadata = json.loads(subprocess.check_output([
        "cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", "wasm32-unknown-unknown",
    ], cwd=ROOT))
    nodes = {n["id"]: n for n in metadata["resolve"]["nodes"]}
    pending = [next(p["id"] for p in metadata["packages"] if p["name"] == "seric-ffi")]
    used = set()
    while pending:
        pkg = pending.pop()
        if pkg not in used:
            used.add(pkg)
            pending.extend(nodes[pkg]["dependencies"])
    metadata["resolve"]["nodes"] = [nodes[pkg] for pkg in used]
    notices(metadata, dst)


def linux_permissions(info):
    """让解压后的工具可执行，并移除构建机挂载目录的用户和权限信息。"""
    executable = Path(info.name).name in ("seric-editor", "seric", "seric-plugin-host")
    info.mode = 0o755 if info.isdir() or executable else 0o644
    info.uid = info.gid = 0
    info.uname = info.gname = "root"
    return info
