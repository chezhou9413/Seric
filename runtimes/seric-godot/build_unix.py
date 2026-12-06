"""用匹配的 Godot 4.3 C++ SDK 和 Seric C ABI 构建桌面扩展。"""
import argparse
import os
import platform
import shutil
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent


def main():
    """编译指定架构的绑定，并让扩展在自身旁边寻找运行时库。"""
    parser = argparse.ArgumentParser()
    parser.add_argument("--godot-cpp", required=True, type=Path)
    parser.add_argument("--ffi", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    parser.add_argument("--arch", choices=("x86_64", "arm64"), required=True)
    args = parser.parse_args()
    mac = platform.system() == "Darwin"
    if not mac and platform.system() != "Linux":
        parser.error("此入口需要 Linux 或 macOS 编译工具链")
    system, suffix = ("macos", "dylib") if mac else ("linux", "so")
    headers = (HERE.parent / "include", HERE.parents[1] / "include", HERE.parents[1] / "crates/seric-ffi/include")
    native_headers = next((p for p in headers if (p / "seric.h").is_file()), None)
    if native_headers is None:
        parser.error("找不到 seric.h，请从完整源码、运行时 SDK 或桌面包目录构建")
    sdk, out = args.godot_cpp.resolve(), args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    ffi = out / ("libseric_ffi." + suffix)
    shutil.copy2(args.ffi, ffi)
    if mac:
        subprocess.run(["install_name_tool", "-id", "@rpath/" + ffi.name, ffi], check=True)
        subprocess.run(["codesign", "--force", "--sign", "-", ffi], check=True)
    subprocess.run(["scons", "-j" + os.environ.get("SERIC_JOBS", "4"), "platform=" + system,
                    "arch=" + args.arch, "target=template_release",
                    "build_profile=" + str(HERE / "build_profile.json")], cwd=sdk, check=True)
    library = sdk / "bin" / f"libgodot-cpp.{system}.template_release.{args.arch}.a"
    flags = (["-dynamiclib", "-arch", args.arch, "-Wl,-rpath,@loader_path", "-Wl,-rpath,@executable_path/../Frameworks",
              "-Wl,-install_name,@rpath/libseric_godot.dylib"] if mac else
             ["-shared", "-Wl,-rpath,$ORIGIN", "-Wl,-z,defs"])
    includes = [sdk / "include", sdk / "gen/include", sdk / "gdextension", native_headers]
    extension = out / ("libseric_godot." + suffix)
    subprocess.run([os.environ.get("CXX", "c++"), "-std=c++17", "-O2", "-DNDEBUG", "-fPIC",
                    "-fvisibility=hidden", *flags, *["-I" + str(p) for p in includes],
                    *sorted((HERE / "src").glob("*.cpp")), library, "-L" + str(out),
                    "-lseric_ffi", "-o", extension], check=True)
    if mac:
        subprocess.run(["codesign", "--force", "--sign", "-", extension], check=True)


if __name__ == "__main__":
    main()
