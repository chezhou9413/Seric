"""打包可用本地 npm 安装的网页播放器和可复制到 Creator 的运行时。"""
import hashlib
import json
import os
import shutil
import subprocess
import tempfile
import zipfile
from pathlib import Path

from package_desktop import ROOT, copy, notices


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


def publish(path, dist):
    """把完整压缩包移到发行目录并写出对应摘要。"""
    result = dist / path.name
    path.replace(result)
    digest = hashlib.sha256(result.read_bytes()).hexdigest()
    result.with_name(result.name + ".sha256").write_text(digest + "  " + result.name + "\n", encoding="ascii")
    print(result)


def main():
    """两个运行时都使用仓库中的正式资源并附上各自的接入说明。"""
    dist = ROOT / "dist"
    dist.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=dist) as temp:
        work = Path(temp)
        web = work / "web"
        shutil.copytree(ROOT / "runtimes/seric-web", web, ignore=shutil.ignore_patterns("node_modules"))
        copy(ROOT / "LICENSE.txt", web / "LICENSE.txt")
        core_notices(web / "licenses")
        packed = subprocess.check_output(
            ["npm.cmd" if os.name == "nt" else "npm", "pack", "--ignore-scripts", "--json", "--pack-destination", str(work)],
            cwd=web, text=True, encoding="utf-8",
        )
        publish(work / json.loads(packed)[0]["filename"], dist)

        src = ROOT / "runtimes/seric-cocos"
        version = json.loads((src / "package.json").read_text(encoding="utf-8"))["version"]
        name = f"Seric-{version}-Cocos-Creator-3.8"
        stage = work / name
        shutil.copytree(src / "assets", stage / "assets")
        shutil.copytree(src / "extensions", stage / "extensions")
        for file in ("README.md", "Binaryen-LICENSE.txt"):
            copy(src / file, stage / file)
        copy(ROOT / "LICENSE.txt", stage / "LICENSE.txt")
        shutil.copytree(web / "licenses", stage / "licenses")
        archive = work / (name + ".zip")
        with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED, strict_timestamps=False) as output:
            for file in sorted(stage.rglob("*")):
                if file.is_file():
                    output.write(file, name + "/" + file.relative_to(stage).as_posix())
        publish(archive, dist)


if __name__ == "__main__":
    main()
