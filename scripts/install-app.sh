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

osascript -e 'quit app "ClipSyncRust"' 2>/dev/null || true
for _ in 1 2 3 4 5; do
  pgrep -f "$EXE" >/dev/null || break
  sleep 0.3
done
pkill -f "$EXE" 2>/dev/null || true
sleep 0.3

# 绝不就地覆写运行中的 Mach-O：先落 .new，再同目录 rename，否则启动撞 CODESIGNING 击杀。
cp "$BIN" "$EXE.new"
mv -f "$EXE.new" "$EXE"
chmod +x "$EXE"

# Dock 读的是 bundle 里的 icns，光换二进制就还是那张通用贴纸。
cp "$ROOT/crates/clipsync-desktop/packaging/app.icns" "$APP/Contents/Resources/app.icns"
/usr/libexec/PlistBuddy -c "Set :CFBundleIconFile app.icns" "$APP/Contents/Info.plist" 2>/dev/null ||
  /usr/libexec/PlistBuddy -c "Add :CFBundleIconFile string app.icns" "$APP/Contents/Info.plist"
VER="$(sed -n 's/^version = "\([^"]*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)"
/usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $VER" "$APP/Contents/Info.plist"
/usr/libexec/PlistBuddy -c "Set :CFBundleVersion $VER" "$APP/Contents/Info.plist"
touch "$APP"

if [[ -n "$IDENTITY" ]]; then
  echo "签名证书：$IDENTITY"
  codesign --force --sign "$IDENTITY" --options runtime "$APP"
else
  echo "没有可用签名证书，使用 adhoc；屏幕录制/麦克风授权可能需要重新确认。" >&2
  codesign --force --sign - --options runtime "$APP"
fi
codesign --verify --strict "$APP"
open "$APP"
echo "installed -> $EXE"
