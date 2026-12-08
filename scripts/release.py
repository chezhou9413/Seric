"""核对六个发行包，并将已核对的附件发布到对应源码提交。"""
import argparse
import hashlib
import json
import os
import re
import subprocess
import tarfile
import tomllib
import zipfile
from pathlib import PurePosixPath

from package_files import ROOT, file_sha256

DIST = ROOT / "dist"


def checked_contents(path, version, shared):
    """检查归档路径、许可证、公共头文件和各平台原生库架构。"""
    archive = zipfile.ZipFile(path) if path.suffix == ".zip" else tarfile.open(path, "r:gz")
    with archive:
        if isinstance(archive, zipfile.ZipFile):
            names = [item.filename for item in archive.infolist() if not item.is_dir()]
            read = archive.read
        else:
            members = archive.getmembers()
            if any(not (item.isfile() or item.isdir()) for item in members):
                raise ValueError(f"{path.name} 含有非常规归档条目")
            names = [item.name for item in members if item.isfile()]
            read = lambda name: archive.extractfile(name).read()
        root = "package" if path.suffix == ".tgz" else path.name.removesuffix(".tar.gz").removesuffix(".zip")
        files = {}
        for name in names:
            parts = PurePosixPath(name).parts
            if not parts or parts[0] != root or len(parts) < 2 or ".." in parts or "\\" in name:
                raise ValueError(f"无效归档路径 {name}")
            private = {"samples", "backups", "target", "node_modules", "__pycache__", "seric_config.json",
                       "agents.md", "claude.md", ".env", "credentials.json"}
            if any(p.startswith(".") or p.lower() in private or p.lower().endswith(
                    (".sericproj", ".sericbackup", ".seric", ".lnk", ".pem", ".pfx", ".key")) for p in parts):
                raise ValueError(f"{path.name} 含本地文件 {name}")
            rel = "/".join(parts[1:])
            if rel in files:
                raise ValueError(f"{path.name} 含重复条目 {rel}")
            files[rel] = name
        if not {"LICENSE.txt", "licenses/dependencies.tsv"} <= files.keys():
            raise ValueError(f"{path.name} 缺少许可文件")
        if any(name in files for name in ("seric-editor.exe", "seric-editor", "Seric.app/Contents/MacOS/seric-editor")):
            for name in ("README.md", "README.en.md"):
                if name not in files:
                    raise ValueError(f"{path.name} 缺少 {name}")
                markdown = read(files[name]).decode("utf-8")
                links = re.findall(r'(?:src="|href="|\]\()([^":#()\s]+)(?:["\)])', markdown)
                for link in links:
                    if link not in files:
                        raise ValueError(f"{path.name} 的 {name} 引用了缺失的文件 {link}")
        header = (ROOT / "crates/seric-ffi/include/seric.h").read_bytes().replace(b"\r\n", b"\n")
        for rel, member in files.items():
            if rel.endswith("/seric.h") and read(member).replace(b"\r\n", b"\n") != header:
                raise ValueError(f"{path.name} 中的 {rel} 和 C ABI 头文件不一致")
            if PurePosixPath(rel).name in {"seric_ffi.wasm", "seric-runtime.mjs"}:
                key = PurePosixPath(rel).name
                digest = hashlib.sha256(read(member)).digest()
                if shared.setdefault(key, digest) != digest:
                    raise ValueError(f"{key} 在各发行包中不一致")
        if path.suffix == ".tgz":
            if json.loads(read(files["package.json"]))["version"] != version:
                raise ValueError(f"{path.name} 的包版本不匹配")
        sdk = path.name.endswith("-Runtime-SDK.zip")
        formats = {}
        if sdk:
            formats = {"native/windows-x64/seric_ffi.dll": ("PE32+", "x86-64"),
                       "native/linux-x86_64/libseric_ffi.so": ("ELF 64-bit", "x86-64"),
                       "native/linux-arm64/libseric_ffi.so": ("ELF 64-bit", "aarch64"),
                       "native/macos-universal/libseric_ffi.dylib": ("universal binary", "arm64", "x86_64"),
                       "seric-godot/bin/seric_godot.dll": ("PE32+", "x86-64"),
                       "seric-godot/bin/linux-x86_64/libseric_godot.so": ("ELF 64-bit", "x86-64"),
                       "seric-godot/bin/linux-arm64/libseric_godot.so": ("ELF 64-bit", "aarch64")}
        elif path.name.endswith("-windows-x64.zip"):
            formats["seric-editor.exe"] = ("PE32+", "x86-64")
        elif path.name.endswith("-linux-x86_64.tar.gz"):
            formats["seric-editor"] = ("ELF 64-bit", "x86-64")
        elif path.name.startswith("com.seric.runtime-"):
            formats = {"Runtime/Plugins/x86_64/seric_unity.dll": ("PE32+", "x86-64"),
                       "Runtime/Plugins/x86_64/libseric_ffi.so": ("ELF 64-bit", "x86-64")}
        for name, markers in formats.items():
            desc = subprocess.check_output(["file", "-b", "-"], input=read(files[name])).decode()
            if not all(marker.casefold() in desc.casefold() for marker in markers):
                raise ValueError(f"{name} 架构不符：{desc}")


def publish(tag, hashes):
    """仅更新本次提交的草稿，附件的远端摘要全部匹配后再公开。"""
    sha = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
    ref = subprocess.run(["git", "rev-parse", "--verify", "--quiet", f"refs/tags/{tag}^{{commit}}"],
                         cwd=ROOT, capture_output=True, text=True)
    if ref.returncode == 0 and ref.stdout.strip() != sha:
        raise ValueError(f"{tag} 已指向其他提交")
    if os.environ.get("GITHUB_REF_TYPE") == "tag" and os.environ["GITHUB_REF_NAME"] != tag:
        raise ValueError("触发标签与工作区版本不符")
    repo = os.environ["GITHUB_REPOSITORY"]
    endpoint = f"repos/{repo}/releases"
    query = f'.[] | select(.tag_name == "{tag}") | {{id,draft,target_commitish}}'
    result = subprocess.check_output(["gh", "api", "--paginate", endpoint + "?per_page=100", "--jq", query], text=True).strip()
    release = json.loads(result) if result else None
    gh = ["gh", "release"]
    if release is None:
        subprocess.run([*gh, "create", tag, "--draft", "--target", sha, "--title", "Seric " + tag,
                        "--notes-file", ROOT / "docs/releases" / (tag + ".md")], check=True)
    elif release["draft"] and release["target_commitish"] != sha:
        raise ValueError("已有草稿指向其他提交")
    if release is None or release["draft"]:
        subprocess.run([*gh, "upload", tag, "--clobber", *[DIST / name for name in hashes]], check=True)
    uploaded = json.loads(subprocess.check_output([*gh, "view", tag, "--json", "assets"]))
    if {a["name"]: a["digest"] for a in uploaded["assets"]} != hashes:
        raise ValueError("远端附件名称或 SHA-256 与本次构建不符")
    if release is None or release["draft"]:
        subprocess.run([*gh, "edit", tag, "--draft=false", "--latest"], check=True)


def main():
    """逐个核对正式附件，并在指定发布选项时创建公开版本。"""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--publish", action="store_true")
    args = parser.parse_args()
    version = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["workspace"]["package"]["version"]
    tag = "v" + version
    names = [f"Seric-{version}-windows-x64.zip", f"Seric-{version}-linux-x86_64.tar.gz",
             f"Seric-{version}-Runtime-SDK.zip", f"com.seric.runtime-{version}.tgz",
             f"seric-web-runtime-{version}.tgz", f"Seric-{version}-Cocos-Creator-3.8.zip"]
    hashes, shared = {}, {}
    for name in names:
        package = DIST / name
        checksum = DIST / (name + ".sha256")
        digest = file_sha256(package)
        if checksum.read_text(encoding="ascii").split() != [digest, name]:
            raise ValueError(f"{name} 的校验文件不匹配")
        checked_contents(package, version, shared)
        hashes[name] = "sha256:" + digest
        hashes[checksum.name] = "sha256:" + hashlib.sha256(checksum.read_bytes()).hexdigest()
        print(name, digest, flush=True)
    if args.publish:
        publish(tag, hashes)


if __name__ == "__main__":
    main()
