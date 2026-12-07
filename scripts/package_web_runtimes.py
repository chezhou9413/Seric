"""打包可用本地 npm 安装的网页播放器和可复制到 Creator 的运行时。"""
import json
import os
import shutil
import subprocess
import tempfile
import zipfile
from pathlib import Path

from package_files import ROOT, copy, copy_runtime, core_notices, publish_archive


def main():
    """两个运行时都使用仓库中的正式资源并附上各自的接入说明。"""
    dist = ROOT / "dist"
    dist.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=dist) as temp:
        work = Path(temp)
        web = work / "web"
        copy_runtime("seric-web", web)
        copy(ROOT / "LICENSE.txt", web / "LICENSE.txt")
        core_notices(web / "licenses")
        packed = subprocess.check_output(
            ["npm.cmd" if os.name == "nt" else "npm", "pack", "--ignore-scripts", "--json", "--pack-destination", str(work)],
            cwd=web, text=True, encoding="utf-8",
        )
        publish_archive(work / json.loads(packed)[0]["filename"], dist)

        src = ROOT / "runtimes/seric-cocos"
        version = json.loads((src / "package.json").read_text(encoding="utf-8"))["version"]
        name = f"Seric-{version}-Cocos-Creator-3.8"
        stage = work / name
        copy_runtime("seric-cocos", stage)
        copy(ROOT / "LICENSE.txt", stage / "LICENSE.txt")
        shutil.copytree(web / "licenses", stage / "licenses")
        archive = work / (name + ".zip")
        with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED, strict_timestamps=False) as output:
            for file in sorted(stage.rglob("*")):
                if file.is_file():
                    output.write(file, name + "/" + file.relative_to(stage).as_posix())
        publish_archive(archive, dist)


if __name__ == "__main__":
    main()
