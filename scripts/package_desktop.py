"""从同一目标的 Release 产物制作桌面分发包。"""
import argparse
import json
import plistlib
import re
import subprocess
import sys
import tarfile
import tempfile
import zipfile
from pathlib import Path

from package_files import (
    HEADER, ROOT, RUNTIME_SOURCES, copy, copy_runtime, copy_sources, linux_permissions, notices, publish_archive,
)

TARGETS = {
    "x86_64-pc-windows-gnullvm": ("windows", "x64"),
    "x86_64-unknown-linux-gnu": ("linux", "x86_64"),
    "aarch64-unknown-linux-gnu": ("linux", "arm64"),
    "x86_64-apple-darwin": ("macos", "x86_64"),
    "aarch64-apple-darwin": ("macos", "arm64"),
}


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
    for runtime in RUNTIME_SOURCES:
        copy_runtime(runtime, dest / runtime)
    managed = Path("bin/Release/net8.0")
    for name in ("Seric.Runtime.dll", "Seric.Runtime.deps.json"):
        copy(source / "seric-dotnet" / managed / name, dest / "seric-dotnet" / managed / name)
    copy(native, dest / "seric-dotnet" / managed / lib)
    unity_folder = "macOS" if system == "macos" else ("x86_64" if win or arch == "x86_64" else "ARM64")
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
    copy_sources(ROOT / "locales", resources / "locales", ("README.md", "??-??.json"))
    tutorials = ROOT / "tutorials"
    for name in ["README.md", "official.txt", *(tutorials / "official.txt").read_text(encoding="utf-8").splitlines()]:
        copy(tutorials / name, resources / "tutorials" / name)
    for plugin, entry in (("js_bounce_anim", "main.js"), ("lua_pose_tools", "main.lua")):
        copy_sources(ROOT / "plugins" / plugin, resources / "plugins" / plugin, ("plugin.json", entry))
    plugin = "seric_plugin_sample.dll" if win else "libseric_plugin_sample." + ("dylib" if mac else "so")
    copy(args.artifacts / plugin, resources / "plugins" / plugin)
    for doc in ("plugin-dev-guide.md", "ai-mcp-guide.md"):
        copy(ROOT / "docs" / doc, base / "docs" / doc)
    images = set()
    for name in ("README.md", "README.en.md"):
        readme = ROOT / name
        copy(readme, base / name)
        images.update(re.findall(r'<img\s+src="((?:site/assets|docs/screenshots)/[^"]+)"', readme.read_text(encoding="utf-8")))
    for image in sorted(images):
        copy(ROOT / image, base / image)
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
        publish_archive(archive, args.out)


if __name__ == "__main__":
    main()
