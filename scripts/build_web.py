"""重建桌面导出器、Web 和 Creator 共用的求解器。"""
import json
import os
import shutil
import subprocess
from pathlib import Path


def main():
    """将调试位置映射到公共路径，再生成同一份 WASM 的 Creator 模块。"""
    root = Path(__file__).resolve().parents[1]
    cargo_home = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")).resolve()
    env = os.environ.copy()
    flags = [f"--remap-path-prefix={root}=/seric", f"--remap-path-prefix={cargo_home}=/cargo"]
    env["CARGO_ENCODED_RUSTFLAGS"] = chr(31).join(flags)
    target = "wasm32-unknown-unknown"
    subprocess.run(["cargo", "build", "--locked", "--release", "-p", "seric-ffi", "--target", target],
                   cwd=root, env=env, check=True)
    meta = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"], cwd=root))
    wasm = Path(meta["target_directory"]) / target / "release/seric_ffi.wasm"
    shutil.copyfile(wasm, root / "runtimes/seric-web/seric_ffi.wasm")
    npm = "npm.cmd" if os.name == "nt" else "npm"
    cocos = root / "runtimes/seric-cocos"
    for task in ("build", "check"):
        subprocess.run([npm, "run", task], cwd=cocos, check=True)
    #官网可直接作为静态目录部署，播放器脚本和原生模块必须成套更新。
    for name in ("seric_ffi.wasm", "src/index.js", "src/player.js"):
        shutil.copyfile(root / "runtimes/seric-web" / name, root / "site/vendor/seric-web" / name)


if __name__ == "__main__":
    main()
