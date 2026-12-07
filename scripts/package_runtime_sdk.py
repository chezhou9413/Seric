"""将同一次发行构建的原生库和绑定组装为跨平台 SDK 和 Unity 包。"""
import argparse
import json
import shutil
import tarfile
import tempfile
import zipfile
from pathlib import Path

from package_desktop import HEADER, ROOT, copy, linux_permissions, sources
from package_web_runtimes import core_notices, publish


def main():
    """按约定的架构目录读取原生产物，两个下载包共享同一套 Unity 资源。"""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--native", type=Path, default=ROOT / "target/native")
    native = parser.parse_args().native
    src = ROOT / "runtimes"
    dist = ROOT / "dist"
    dist.mkdir(exist_ok=True)
    version = json.loads((src / "seric-web/package.json").read_text(encoding="utf-8"))["version"]
    name = f"Seric-{version}-Runtime-SDK"
    with tempfile.TemporaryDirectory(dir=dist) as temp:
        stage = Path(temp) / name
        for file in ("README.md", "C-API.md"):
            copy(src / file, stage / file)
        copy(ROOT / "LICENSE.txt", stage / "LICENSE.txt")
        copy(HEADER, stage / "include/seric.h")
        core_notices(stage / "licenses")
        for runtime in ("seric-dotnet", "seric-godot", "seric-unreal", "seric-unity", "seric-web"):
            sources(src / runtime, stage / runtime)
        cocos = Path("seric-cocos")
        for folder in ("assets", "extensions"):
            shutil.copytree(src / cocos / folder, stage / cocos / folder)
        for file in ("README.md", "Binaryen-LICENSE.txt"):
            copy(src / cocos / file, stage / cocos / file)
        for file in ("Seric.Runtime.dll", "Seric.Runtime.deps.json"):
            path = Path("seric-dotnet/bin/Release/net8.0") / file
            copy(src / path, stage / path)
        unity = Path("seric-unity/Runtime/Plugins")
        for folder in ("x86_64.meta", "macOS.meta"):
            copy(src / unity / folder, stage / unity / folder)
        godot = Path("seric-godot/bin")
        ue = Path("seric-unreal/Source/SericRuntime/ThirdParty/Seric")
        copy(HEADER, stage / ue / "include/seric.h")
        for platform, engine, library, ext in [
            ("windows-x64", "Win64", "seric_ffi.dll", "seric_godot.dll"),
            ("linux-x86_64", "Linux", "libseric_ffi.so", "libseric_godot.so"),
            ("linux-arm64", "LinuxArm64", "libseric_ffi.so", "libseric_godot.so"),
            ("macos-universal", "Mac", "libseric_ffi.dylib", None),
        ]:
            lib = native / platform / library
            copy(lib, stage / ue / "bin" / engine / library)
            copy(lib, stage / "native" / platform / library)
            if engine in ("Win64", "Linux", "Mac"):
                folder = "macOS" if engine == "Mac" else "x86_64"
                plugin = unity / folder / ("seric_unity.dll" if engine == "Win64" else library)
                copy(lib, stage / plugin)
                metadata = plugin.with_name(plugin.name + ".meta")
                copy(src / metadata, stage / metadata)
            if ext:
                where = godot if engine == "Win64" else godot / platform
                copy(native / platform / ext, stage / where / ext)
                copy(lib, stage / where / library)
        implib = ue / "lib/Win64/seric_ffi.dll.lib"
        copy(native / "windows-x64" / implib.name, stage / implib)
        for file in (implib.name, "libseric_ffi.dll.a"):
            copy(native / "windows-x64" / file, stage / "native/windows-x64" / file)
        archive = stage.parent / (name + ".zip")
        with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as output:
            for file in sorted(stage.rglob("*")):
                if file.is_file():
                    output.write(file, name + "/" + file.relative_to(stage).as_posix())
        publish(archive, dist)
        package = stage / "seric-unity"
        copy(ROOT / "LICENSE.txt", package / "LICENSE.txt")
        shutil.copytree(stage / "licenses", package / "licenses")
        archive = stage.parent / f"com.seric.runtime-{version}.tgz"
        with tarfile.open(archive, "w:gz") as output:
            output.add(package, arcname="package", filter=linux_permissions)
        publish(archive, dist)


if __name__ == "__main__":
    main()
