#!/usr/bin/env bash
#在当前平台生成桌面发行包，也可只构建 SDK 需要的原生库。
set -euo pipefail
cd "$(dirname "$0")/.."
host=$(rustc -vV | sed -n 's/^host: //p')
target=${1:-$host}
case "$target" in
  x86_64-pc-windows-gnullvm)
    [[ "$host" == *-windows-* ]] || { echo "Windows 打包需要 Git Bash 和 LLVM-MinGW" >&2; exit 1; }
    suffix=dll ;;
  x86_64-apple-darwin|aarch64-apple-darwin)
    [[ "$(uname -s)" == Darwin ]] || { echo "macOS 打包需要 Xcode 命令行工具和 codesign" >&2; exit 1; }
    export MACOSX_DEPLOYMENT_TARGET=11.0
    suffix=dylib ;;
  x86_64-unknown-linux-gnu|aarch64-unknown-linux-gnu)
    [[ "$host" == "$target" ]] || { echo "请在对应架构的 Linux 环境中构建" >&2; exit 1; }
    suffix=so ;;
  *) echo "不支持的桌面目标 $target" >&2; exit 1 ;;
esac
arch=${target%%-*}
[[ "$arch" != aarch64 ]] || arch=arm64
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
mkdir -p "$CARGO_TARGET_DIR"
CARGO_TARGET_DIR=$(cd "$CARGO_TARGET_DIR" && pwd)
work="$CARGO_TARGET_DIR/desktop/$target"
mkdir -p "$work"

#允许复用现有 SDK。自动下载时只使用锁定摘要的 Godot 4.3 源码。
if [[ -n "${GODOT_CPP:-}" ]]; then
  sdk=$GODOT_CPP
else
  sdk="$work/godot-cpp"
  if [[ ! -f "$sdk/.seric-sdk-ready" ]]; then
    curl --fail --location --silent --show-error \
      https://codeload.github.com/godotengine/godot-cpp/tar.gz/refs/tags/godot-4.3-stable -o "$work/godot-cpp.tgz"
    python3 -c 'import hashlib, pathlib, sys; sys.exit(0 if hashlib.sha256(pathlib.Path(sys.argv[1]).read_bytes()).hexdigest() == "e6dfe8ee1ab3eeaadc9dba2dcb5ef39c4a99635986148fa893ce5c414153743f" else "Godot SDK 摘要不符")' "$work/godot-cpp.tgz"
    mkdir -p "$sdk"
    tar -xzf "$work/godot-cpp.tgz" -C "$sdk" --strip-components=1
    touch "$sdk/.seric-sdk-ready"
  fi
fi

rustup target add "$target"
if [[ ${2:-} == --runtime-only ]]; then
  cargo build -p seric-ffi --locked --release --target "$target"
else
  cargo build --workspace --locked --release --target "$target"
fi
artifacts="$CARGO_TARGET_DIR/$target/release"
if [[ "$suffix" == dll ]]; then
  python3 scripts/build_windows.py --godot-cpp "$sdk" --artifacts "$artifacts" --out "$work/godot-bin"
else
  python3 runtimes/seric-godot/build_unix.py --arch "$arch" --godot-cpp "$sdk" \
    --ffi "$artifacts/libseric_ffi.$suffix" --out "$work/godot-bin"
fi
[[ ${2:-} != --runtime-only ]] || exit 0
dotnet build runtimes/seric-dotnet/Seric.Runtime.csproj -c Release
python3 scripts/package_desktop.py --target "$target" --artifacts "$artifacts" --godot "$work/godot-bin"
