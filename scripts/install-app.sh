#!/usr/bin/env bash
# 把刚编好的 clipsync-desktop 直接换进 /Applications/ClipSyncRust.app。
# 签名优先使用环境变量或钥匙串里的 Apple Development 证书；没有证书时退回 adhoc。
# adhoc 的 cdhash 会随重新编译变化，屏幕录制/麦克风授权可能需要重新确认。
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BIN="$ROOT/target/debug/clipsync-desktop"
APP="/Applications/ClipSyncRust.app"
EXE="$APP/Contents/MacOS/ClipSyncRust"
IDENTITY="${CLIPSYNC_SIGN_IDENTITY:-}"

if [[ ! -x "$BIN" ]]; then
  echo "missing $BIN — run cargo build -p clipsync-desktop first" >&2
  exit 1
fi
if [[ ! -d "$APP" ]]; then
  echo "missing $APP — 这个脚本只做替换，不建包" >&2
  exit 1
fi
if [[ -n "$IDENTITY" ]]; then
  if ! security find-identity -v -p codesigning | grep -Fq "$IDENTITY"; then
    echo "找不到签名证书：$IDENTITY" >&2
    exit 1
  fi
else
  IDENTITY="$(security find-identity -v -p codesigning | sed -n 's/^[[:space:]]*[0-9][0-9]*) [A-F0-9]* "\(.*\)"$/\1/p' | grep -F 'Apple Development:' | head -n 1 || true)"
  if [[ -z "$IDENTITY" ]]; then
    IDENTITY="$(security find-identity -v -p codesigning | sed -n 's/^[[:space:]]*[0-9][0-9]*) [A-F0-9]* "\(.*\)"$/\1/p' | head -n 1 || true)"
  fi
fi

cargo build --locked --manifest-path "$ROOT/crates/clipsync-gpui/Cargo.toml" --target-dir "$ROOT/target/gpui-card"

if pgrep -f "$EXE" >/dev/null; then
  osascript -e 'quit app id "zhiqiu.app.clipsync.rust"' 2>/dev/null || true
fi
for _ in 1 2 3 4 5; do
  pgrep -f "$EXE" >/dev/null || break
  sleep 0.3
done
pkill -f "$EXE" 2>/dev/null || true
sleep 0.3

STAGE="$(mktemp -d "$(dirname "$APP")/.clipsync-rust-install.XXXXXX")"
trap 'rm -rf "$STAGE"' EXIT
STAGED_APP="$STAGE/ClipSyncRust.app"
ditto "$APP" "$STAGED_APP"
STAGED_EXE="$STAGED_APP/Contents/MacOS/ClipSyncRust"

cp "$BIN" "$STAGED_EXE"
chmod +x "$STAGED_EXE"
GPUI_EXE="$STAGED_APP/Contents/MacOS/clipsync-gpui-card"
install -m 755 "$ROOT/target/gpui-card/debug/clipsync-gpui-card" "$GPUI_EXE"
if [[ -n "$IDENTITY" ]]; then
  codesign --force --sign "$IDENTITY" --options runtime "$GPUI_EXE"
else
  codesign --force --sign - --options runtime "$GPUI_EXE"
fi

# Dock 读的是 bundle 里的 icns，光换二进制就还是那张通用贴纸。
cp "$ROOT/crates/clipsync-desktop/packaging/app.icns" "$STAGED_APP/Contents/Resources/app.icns"
/usr/libexec/PlistBuddy -c "Set :CFBundleIconFile app.icns" "$STAGED_APP/Contents/Info.plist" 2>/dev/null ||
  /usr/libexec/PlistBuddy -c "Add :CFBundleIconFile string app.icns" "$STAGED_APP/Contents/Info.plist"
VER="$(sed -n 's/^version = "\([^"]*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)"
/usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $VER" "$STAGED_APP/Contents/Info.plist"
/usr/libexec/PlistBuddy -c "Set :CFBundleVersion $VER" "$STAGED_APP/Contents/Info.plist"
plutil -replace NSLocalNetworkUsageDescription -string "ClipSyncRust 在局域网内发现设备并同步剪贴板和文件" "$STAGED_APP/Contents/Info.plist"
touch "$STAGED_APP"

if [[ -n "$IDENTITY" ]]; then
  echo "签名证书：$IDENTITY"
  codesign --force --sign "$IDENTITY" --options runtime "$STAGED_APP"
else
  echo "没有可用签名证书，使用 adhoc；屏幕录制/麦克风授权可能需要重新确认。" >&2
  codesign --force --sign - --options runtime "$STAGED_APP"
fi
codesign --verify --deep --strict "$STAGED_APP"
mv "$APP" "$STAGE/previous.app"
if ! mv "$STAGED_APP" "$APP"; then
  mv "$STAGE/previous.app" "$APP"
  exit 1
fi
if [[ "${CLIPSYNC_OPEN_GPUI:-0}" == "1" ]]; then
  open "$APP" --args --gpui-card
else
  open "$APP"
fi
echo "installed -> $EXE"
