"""使用 LLVM-MinGW 编译 Win64 Godot 扩展和 C ABI 导入库。"""
import argparse
import os
import re
import shutil
import subprocess
from pathlib import Path


def main():
    """从当前 DLL 的导出表生成 MSVC 导入库，使用同次构建的 MinGW 库链接扩展。"""
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("godot-cpp", "artifacts", "out"):
        parser.add_argument("--" + arg, required=True, type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    godot = root / "runtimes/seric-godot"
    sdk, out = args.godot_cpp.resolve(), args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    for name in ("seric_ffi.dll", "libseric_ffi.dll.a"):
        shutil.copy2(args.artifacts / name, out / name)
    exports = subprocess.check_output(["llvm-readobj", "--coff-exports", out / "seric_ffi.dll"], text=True)
    symbols = re.findall(r"^\s*Name: (seric_\w+)\s*$", exports, re.MULTILINE)
    if not symbols:
        raise RuntimeError("Win64 原生库没有导出 Seric C 接口")
    definition = out / "seric_ffi.def"
    definition.write_text("LIBRARY seric_ffi.dll\nEXPORTS\n" + "\n".join(symbols) + "\n", encoding="ascii")
    subprocess.run(["llvm-dlltool", "-m", "i386:x86-64", "-d", definition, "-l", out / "seric_ffi.dll.lib"],
                   check=True)
    subprocess.run(["scons", "-j" + os.environ.get("SERIC_JOBS", "4"), "platform=windows", "arch=x86_64",
                    "target=template_release", "use_mingw=yes", "build_profile=" + str(godot / "build_profile.json")],
                   cwd=sdk, check=True)
    includes = [sdk / "include", sdk / "gen/include", sdk / "gdextension", root / "crates/seric-ffi/include"]
    subprocess.run(["x86_64-w64-mingw32-clang++", "-std=c++17", "-O2", "-DNDEBUG", "-shared", "-static",
                    "-s", *["-I" + str(p) for p in includes], *sorted((godot / "src").glob("*.cpp")),
                    sdk / "bin/libgodot-cpp.windows.template_release.x86_64.a", out / "libseric_ffi.dll.a",
                    "-o", out / "seric_godot.dll"], check=True)


if __name__ == "__main__":
    main()
