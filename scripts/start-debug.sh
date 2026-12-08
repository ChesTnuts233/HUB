#!/usr/bin/env bash
# macOS / Linux Debug 启动入口：自动停止同仓库旧 Debug 实例、按需编译前端与 Rust 二进制并启动 HUB 桌面端。
set -euo pipefail

for extra_bin in /opt/homebrew/bin /usr/local/bin "$HOME/.cargo/bin"; do
  if [[ -d "$extra_bin" && ":$PATH:" != *":$extra_bin:"* ]]; then
    export PATH="$extra_bin:$PATH"
  fi
done

NO_BUILD=0
CHECK_ONLY=0
HUB_HOME_ARG=""

while [[ $# -gt 0 ]]; do
  case "$1" in
    --no-build|-NoBuild)
      NO_BUILD=1
      shift
      ;;
    --check-only|-CheckOnly)
      CHECK_ONLY=1
      shift
      ;;
    --hub-home|-HubHome)
      if [[ $# -lt 2 ]]; then
        echo "错误：--hub-home 需要目录参数" >&2
        exit 2
      fi
      HUB_HOME_ARG="$2"
      shift 2
      ;;
    *)
      echo "未知参数：$1（支持 --no-build / --check-only / --hub-home <dir>）" >&2
      exit 2
      ;;
  esac
done

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/.." && pwd -P)"
TARGET_ROOT="$PROJECT_ROOT/target"
BINARY_ROOT="$TARGET_ROOT/c04-target"

if [[ -n "$HUB_HOME_ARG" ]]; then
  if [[ "$HUB_HOME_ARG" = /* ]]; then
    DEBUG_HOME="$HUB_HOME_ARG"
  else
    DEBUG_HOME="$PROJECT_ROOT/$HUB_HOME_ARG"
  fi
else
  DEBUG_HOME="$TARGET_ROOT/local-debug/home"
fi

mkdir -p "$TARGET_ROOT/local-debug"
DEBUG_HOME="$(mkdir -p "$DEBUG_HOME" && cd "$DEBUG_HOME" && pwd -P)"

case "$DEBUG_HOME/" in
  "$TARGET_ROOT/"*) ;;
  *)
    echo "错误：调试路径必须是本仓库 target 内的独立子目录：$DEBUG_HOME" >&2
    exit 2
    ;;
esac

APP_BIN="$BINARY_ROOT/debug/hub-app"
HUB_BIN="$BINARY_ROOT/debug/hub"
HUBD_BIN="$BINARY_ROOT/debug/hubd"
SHIM_BIN="$BINARY_ROOT/debug/hub-shim"
MAC_DEBUG_BUNDLE="$TARGET_ROOT/local-debug/HUB-Debug.app"

echo "项目：${PROJECT_ROOT}"
echo "HUB_HOME：${DEBUG_HOME}（持久调试数据，重复启动保留）"
echo "程序：${APP_BIN}"

stop_existing_debug_instances() {
  local pids=""
  if command -v pgrep >/dev/null 2>&1; then
    pids="$(pgrep -f "($BINARY_ROOT/debug|$MAC_DEBUG_BUNDLE/Contents/MacOS)/hub-(app|d)" || true)"
  fi
  if [[ -z "$pids" ]]; then
    return 0
  fi
  if [[ "$CHECK_ONLY" -eq 1 ]]; then
    echo "检测到 Debug 实例正在运行（CheckOnly 模式不停止）：$(echo "$pids" | tr '\n' ' ')"
    return 0
  fi
  echo "检测到旧版 Debug 实例正在运行，正在自动结束旧实例：$(echo "$pids" | tr '\n' ' ')"
  if [[ -f "$DEBUG_HOME/run/endpoint.json" ]]; then
    mkdir -p "$DEBUG_HOME/run"
    printf 'quit\n' > "$DEBUG_HOME/run/stop" || true
    sleep 0.4
  fi
  for pid in $pids; do
    if kill -0 "$pid" 2>/dev/null; then
      kill "$pid" 2>/dev/null || true
    fi
  done
  sleep 0.4
  for pid in $pids; do
    if kill -0 "$pid" 2>/dev/null; then
      kill -9 "$pid" 2>/dev/null || true
    fi
  done
}

stop_existing_debug_instances

run_pnpm() {
  if command -v pnpm >/dev/null 2>&1; then
    npm_config_manage_package_manager_versions=false pnpm "$@"
  elif command -v corepack >/dev/null 2>&1; then
    corepack pnpm "$@"
  else
    echo "错误：未找到 pnpm 或 corepack；请先安装 Node.js 22+ 与 pnpm。" >&2
    exit 2
  fi
}

if [[ "$NO_BUILD" -eq 1 ]]; then
  for bin_path in "$HUB_BIN" "$HUBD_BIN" "$SHIM_BIN" "$APP_BIN"; do
    if [[ ! -x "$bin_path" ]]; then
      echo "缺少现有构建：${bin_path}；请去掉 --no-build 完成构建。" >&2
      exit 2
    fi
  done
  echo "模式：现有构建（--no-build）"
else
  if ! command -v node >/dev/null 2>&1; then
    echo "错误：未找到 node；请先准备 Node.js 22+。" >&2
    exit 2
  fi
  if ! command -v cargo >/dev/null 2>&1; then
    if [[ -x "$HOME/.cargo/bin/cargo" ]]; then
      export PATH="$HOME/.cargo/bin:$PATH"
    else
      echo "错误：未找到 cargo；请先安装 Rust 工具链。" >&2
      exit 2
    fi
  fi

  echo "执行：node $(node --version) / cargo $(cargo --version)"
  cd "$PROJECT_ROOT"
  if [[ ! -f "$PROJECT_ROOT/node_modules/.modules.yaml" ]]; then
    echo "执行：pnpm install --frozen-lockfile"
    run_pnpm install --frozen-lockfile
  fi

  echo "执行：构建 @hub/desktop-ui"
  if ! run_pnpm --filter @hub/desktop-ui build 2>/dev/null; then
    npm --prefix "$PROJECT_ROOT/web/hub" run build
  fi

  echo "执行：cargo build --locked -p hub-cli --bin hub --bin hubd --bin hub-shim"
  CARGO_TARGET_DIR="$BINARY_ROOT" cargo build --locked -p hub-cli --bin hub --bin hubd --bin hub-shim

  echo "执行：cargo build --locked -p hub-app --features desktop --bin hub-app"
  CARGO_TARGET_DIR="$BINARY_ROOT" cargo build --locked -p hub-app --features desktop --bin hub-app
fi

if [[ "$CHECK_ONLY" -eq 1 ]]; then
  echo "HUB Debug 检查通过（CheckOnly 模式，未启动桌面进程）。"
  exit 0
fi

STAMP="$(date -u +%Y%m%dT%H%M%SZ)"
LOG_DIR="$TARGET_ROOT/local-debug/logs/$STAMP"
LAUNCH_DIR="$TARGET_ROOT/local-debug/launches"
mkdir -p "$LOG_DIR" "$LAUNCH_DIR" "$TARGET_ROOT/test-tmp"

LAUNCH_BIN="$APP_BIN"
if [[ "$(uname -s)" == "Darwin" ]]; then
  BUNDLE_CONTENTS="$MAC_DEBUG_BUNDLE/Contents"
  mkdir -p "$BUNDLE_CONTENTS/MacOS" "$BUNDLE_CONTENTS/Resources"
  for bin_name in hub-app hub hubd hub-shim; do
    ln -f "$BINARY_ROOT/debug/$bin_name" "$BUNDLE_CONTENTS/MacOS/$bin_name" 2>/dev/null \
      || cp -f "$BINARY_ROOT/debug/$bin_name" "$BUNDLE_CONTENTS/MacOS/$bin_name"
  done
  if [[ -f "$PROJECT_ROOT/crates/hub-app/icons/icon-debug.icns" ]]; then
    cp -f "$PROJECT_ROOT/crates/hub-app/icons/icon-debug.icns" "$BUNDLE_CONTENTS/Resources/icon-debug.icns"
  fi
  cat >"$BUNDLE_CONTENTS/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key>
  <string>zh_CN</string>
  <key>CFBundleDisplayName</key>
  <string>HUB (Debug)</string>
  <key>CFBundleExecutable</key>
  <string>hub-app</string>
  <key>CFBundleIconFile</key>
  <string>icon-debug.icns</string>
  <key>CFBundleIdentifier</key>
  <string>org.makehub.desktop.debug</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>CFBundleName</key>
  <string>HUB Debug</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>0.1.0</string>
  <key>CFBundleVersion</key>
  <string>0.1.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
</dict>
</plist>
PLIST
  touch "$MAC_DEBUG_BUNDLE"
  /System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$MAC_DEBUG_BUNDLE" >/dev/null 2>&1 || true
  LAUNCH_BIN="$BUNDLE_CONTENTS/MacOS/hub-app"
fi

env -u HUB_GITHUB_TOKEN \
    -u HUB_SOURCE \
    -u HUB_GITHUB_API_BASE \
    -u HUB_TEST_CREDENTIAL_TOKEN \
    -u HUB_TEST_STAGE \
    -u HUB_TOKEN \
    -u HUB_ENDPOINT \
    -u HUB_TOOL_ID \
    -u NODE_OPTIONS \
    HUB_HOME="$DEBUG_HOME" \
    TMPDIR="$TARGET_ROOT/test-tmp" \
    RUST_BACKTRACE=1 \
    nohup "$LAUNCH_BIN" >"$LOG_DIR/app.stdout.log" 2>"$LOG_DIR/app.stderr.log" </dev/null &
APP_PID=$!

sleep 1.2
if ! kill -0 "$APP_PID" 2>/dev/null; then
  echo "HUB Debug 启动后立即退出，请检查日志：$LOG_DIR/app.stderr.log" >&2
  tail -n 30 "$LOG_DIR/app.stderr.log" >&2 || true
  exit 1
fi

cat >"$LAUNCH_DIR/latest.json" <<EOF
{
  "processId": $APP_PID,
  "binary": "$LAUNCH_BIN",
  "hubHome": "$DEBUG_HOME",
  "startedAtUtc": "$STAMP",
  "logDir": "$LOG_DIR"
}
EOF

echo "已启动 HUB Debug，PID=$APP_PID"
echo "日志目录：$LOG_DIR"
