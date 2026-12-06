"""从同一目标的 Release 产物制作桌面分发包。"""
import argparse
import hashlib
import json
import os
import plistlib
import shutil
import subprocess
import sys
import tarfile
import tempfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
HEADER = ROOT / "crates/seric-ffi/include/seric.h"
TARGETS = {
    "x86_64-pc-windows-gnullvm": ("windows", "x64"),
    "x86_64-unknown-linux-gnu": ("linux", "x86_64"),
    "aarch64-unknown-linux-gnu": ("linux", "arm64"),
    "x86_64-apple-darwin": ("macos", "x86_64"),
    "aarch64-apple-darwin": ("macos", "arm64"),
}


def copy(src, dst):
    """复制必需文件，缺少构建产物时直接报告原路径。"""
    dst.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(src, dst)


def sources(src, dst):
    """复制运行时源码，过滤宿主机曾经生成的目标文件。"""
    shutil.copytree(src, dst, dirs_exist_ok=True, ignore=shutil.ignore_patterns(
        "bin", "lib", "obj", "Plugins", "*.dll", "*.so", "*.dylib", "*.lib", "*.a", "__pycache__"))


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


def runtime_files(args, base, system, arch):
    """为各个引擎放入同一套目标平台的 C ABI 与绑定。"""
    win = system == "windows"
    lib = "seric_ffi.dll" if win else "libseric_ffi." + ("so" if system == "linux" else "dylib")
    native = args.artifacts / lib if win else args.godot / lib
    copy(native, base / lib)
    copy(HEADER, base / "include/seric.h")
    source = ROOT / "runtimes"
    dest = base / "runtimes"
    copy(source / "README.md", dest / "README.md")
    copy(source / "C-API.md", dest / "C-API.md")
    for runtime in ("seric-unity", "seric-unreal", "seric-dotnet", "seric-godot", "seric-web"):
        sources(source / runtime, dest / runtime)
    shutil.copytree(source / "seric-cocos/assets", dest / "seric-cocos/assets")
    shutil.copytree(source / "seric-cocos/extensions", dest / "seric-cocos/extensions")
    copy(source / "seric-cocos/README.md", dest / "seric-cocos/README.md")
    copy(source / "seric-cocos/Binaryen-LICENSE.txt", dest / "seric-cocos/Binaryen-LICENSE.txt")
    managed = Path("bin/Release/net8.0")
    for name in ("Seric.Runtime.dll", "Seric.Runtime.deps.json"):
        copy(source / "seric-dotnet" / managed / name, dest / "seric-dotnet" / managed / name)
    copy(native, dest / "seric-dotnet" / managed / lib)
    unity_folder = "x86_64" if win or arch == "x86_64" else "ARM64"
    unity_plugins = Path("seric-unity/Runtime/Plugins")
    unity_lib = unity_plugins / unity_folder / ("seric_unity.dll" if win else lib)
    copy(native, dest / unity_lib)
    for meta in (unity_plugins / (unity_folder + ".meta"), unity_lib.with_name(unity_lib.name + ".meta")):
        if (source / meta).is_file():
            copy(source / meta, dest / meta)
    third = Path("seric-unreal/Source/SericRuntime/ThirdParty/Seric")
    copy(HEADER, dest / third / "include/seric.h")
    ue_platform = "Win64" if win else ("Mac" if system == "macos" else ("Linux" if arch == "x86_64" else "LinuxArm64"))
    copy(native, dest / third / "bin" / ue_platform / lib)
    gdir = dest / "seric-godot/bin"
    if win:
        implib = args.godot / "seric_ffi.dll.lib"
        copy(implib, dest / third / "lib/Win64/seric_ffi.dll.lib")
        copy(implib, base / "lib/Win64/seric_ffi.dll.lib")
        copy(args.artifacts / "libseric_ffi.dll.a", base / "lib/Win64/libseric_ffi.dll.a")
        copy(args.godot / "seric_godot.dll", gdir / "seric_godot.dll")
    else:
        gdir /= system + "-" + arch
        extension = "libseric_godot." + ("so" if system == "linux" else "dylib")
        copy(args.godot / extension, gdir / extension)
    copy(native, gdir / lib)


def mac_icon(resources):
    """从工程图标生成 Finder 所需的各尺寸图像。"""
    with tempfile.TemporaryDirectory() as temp:
        iconset = Path(temp) / "Seric.iconset"
        iconset.mkdir()
        for size in (16, 32, 128, 256, 512):
            for scale, suffix in ((1, ""), (2, "@2x")):
                pixels = str(size * scale)
                icon = iconset / f"icon_{size}x{size}{suffix}.png"
                subprocess.run(["sips", "-z", pixels, pixels, ROOT / "assets/seric_icon.png",
                                "--out", icon], check=True, stdout=subprocess.DEVNULL)
        subprocess.run(["iconutil", "-c", "icns", "-o", resources / "Seric.icns", iconset], check=True)


def stage(args, base, system, arch, version, metadata):
    """组装应用、资源、工具和 SDK，避免把用户的工程和配置带入发行包。"""
    mac = system == "macos"
    win = system == "windows"
    bindir = base / "Seric.app/Contents/MacOS" if mac else base
    resources = base / "Seric.app/Contents/Resources" if mac else base
    suffix = ".exe" if win else ""
    for name in ("seric-editor", "seric", "seric-plugin-host"):
        file = bindir / (name + suffix)
        copy(args.artifacts / file.name, file)
        file.chmod(0o755)
    for folder in ("locales", "tutorials"):
        shutil.copytree(ROOT / folder, resources / folder)
    for plugin in ("js_bounce_anim", "lua_pose_tools", "py_rig_helper"):
        shutil.copytree(ROOT / "plugins" / plugin, resources / "plugins" / plugin)
    plugin = "seric_plugin_sample.dll" if win else "libseric_plugin_sample." + ("dylib" if mac else "so")
    copy(args.artifacts / plugin, resources / "plugins" / plugin)
    for doc in ("plugin-dev-guide.md", "ai-mcp-guide.md"):
        copy(ROOT / "docs" / doc, base / "docs" / doc)
    copy(ROOT / "README.md", base / "README.md")
    copy(ROOT / "LICENSE.txt", base / "LICENSE.txt")
    notices(metadata, base / "licenses")
    runtime_files(args, base, system, arch)
    if mac:
        mac_icon(resources)
        info = {"CFBundleIdentifier": "org.seric.editor", "CFBundleName": "Seric",
                "CFBundleExecutable": "seric-editor", "CFBundlePackageType": "APPL",
                "CFBundleIconFile": "Seric.icns",
                "CFBundleShortVersionString": version, "CFBundleVersion": version,
                "LSMinimumSystemVersion": "11.0", "NSHighResolutionCapable": True}
        (base / "Seric.app/Contents/Info.plist").write_bytes(plistlib.dumps(info))
        for path in [resources / "plugins" / plugin, bindir / "seric", bindir / "seric-plugin-host", base / "Seric.app"]:
            subprocess.run(["codesign", "--force", "--sign", "-", path], check=True)
        subprocess.run(["codesign", "--verify", "--deep", "--strict", base / "Seric.app"], check=True)


def linux_permissions(info):
    """让解压后的工具可执行，并移除构建机挂载目录的用户和权限信息。"""
    executable = Path(info.name).name in ("seric-editor", "seric", "seric-plugin-host")
    info.mode = 0o755 if info.isdir() or executable else 0o644
    info.uid = info.gid = 0
    info.uname = info.gname = "root"
    return info


def main():
    """按实际目标架构命名压缩包，生成可独立核对的哈希。"""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target", required=True, choices=TARGETS)
    parser.add_argument("--artifacts", required=True, type=Path)
    parser.add_argument("--godot", required=True, type=Path, help="本次目标架构的扩展和原生库目录")
    parser.add_argument("--out", type=Path, default=ROOT / "dist")
    args = parser.parse_args()
    system, arch = TARGETS[args.target]
    if system == "macos" and sys.platform != "darwin":
        parser.error("macOS 应用包需要在带 codesign 的 macOS 构建机签名")
    meta = json.loads(subprocess.check_output(["cargo", "metadata", "--locked", "--format-version", "1",
                      "--filter-platform", args.target], cwd=ROOT))
    version = next(p["version"] for p in meta["packages"] if p["name"] == "seric-editor")
    name = f"Seric-{version}-{system}-{arch}"
    args.out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=args.out) as temp:
        base = Path(temp) / name
        stage(args, base, system, arch, version, meta)
        archive = base.with_name(name + (".tar.gz" if system == "linux" else ".zip"))
        if system == "linux":
            with tarfile.open(archive, "w:gz") as output:
                output.add(base, arcname=name, filter=linux_permissions)
        elif system == "macos":
            subprocess.run(["ditto", "-c", "-k", "--keepParent", base, archive], check=True)
        else:
            with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED, strict_timestamps=False) as output:
                for item in sorted(base.rglob("*")):
                    if item.is_file():
                        output.write(item, name + "/" + item.relative_to(base).as_posix())
        result = args.out / archive.name
        archive.replace(result)
    digest = hashlib.sha256(result.read_bytes()).hexdigest()
    result.with_name(result.name + ".sha256").write_text(digest + "  " + result.name + "\n", encoding="ascii")
    print(result, digest)


if __name__ == "__main__":
    main()
