#!/usr/bin/env bash
# ---------------------------------------------------------------------------
# Создание красивого DMG с перетаскиванием приложения в Applications.
#
# Использование: ./scripts/create-dmg.sh "/path/Nexus Client.app" "NEXUS-CLIENT.dmg"
#
# Если установлен `create-dmg` (brew install create-dmg) — используется он,
# иначе — встроенный hdiutil с той же раскладкой окна.
# ---------------------------------------------------------------------------
set -euo pipefail

APP_PATH="${1:-}"
DMG_PATH="${2:-NEXUS-CLIENT.dmg}"
VOL_NAME="Nexus Client"

BLUE='\033[0;34m'; GREEN='\033[0;32m'; RED='\033[0;31m'; NC='\033[0m'
log() { printf "${BLUE}▸${NC} %s\n" "$1"; }
ok()  { printf "${GREEN}✓${NC} %s\n" "$1"; }
die() { printf "${RED}✗ %s${NC}\n" "$1"; exit 1; }

[[ "$(uname -s)" == "Darwin" ]] || die "DMG собирается только на macOS"
[[ -n "$APP_PATH" && -d "$APP_PATH" ]] || die "Укажите путь к .app: create-dmg.sh <app> <dmg>"
command -v hdiutil >/dev/null || die "hdiutil не найден (это macOS?)"

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT

APP_NAME="$(basename "$APP_PATH")"
log "Копируем $APP_NAME во временную папку"
cp -R "$APP_PATH" "$STAGE/"
mkdir -p "$STAGE/.background"

# Фон окна DMG (рисуем простой градиент, если есть ImageMagick, иначе — без фона)
if command -v magick >/dev/null; then
  magick -size 660x420 gradient:'#0b0e17-#1b1030' \
    -fill '#8B5CF6' -pointsize 26 -gravity north -annotate +0+24 'Nexus Client' \
    -fill '#8B93A7' -pointsize 15 -gravity north -annotate +0+58 'Перетащите приложение в папку Applications' \
    "$STAGE/.background/background.png" 2>/dev/null || true
fi

# Симлинк на /Applications — обязательный элемент «перетащи и установи»
ln -s /Applications "$STAGE/Applications"

rm -f "$DMG_PATH"
TMP_DMG="${DMG_PATH%.dmg}-rw.dmg"

log "Создаём промежуточный образ"
hdiutil create -volname "$VOL_NAME" -srcfolder "$STAGE" -ov -format UDRW "$TMP_DMG" >/dev/null

log "Монтируем и настраиваем окно"
MOUNT_DIR="$(hdiutil attach "$TMP_DMG" -readwrite -noverify -noautoopen | grep -Eo '/Volumes/.*' | head -1)"
sleep 1

osascript <<APPLESCRIPT >/dev/null 2>&1 || true
tell application "Finder"
  tell disk "$VOL_NAME"
    open
    set current view of container window to icon view
    set toolbar visible of container window to false
    set statusbar visible of container window to false
    set the bounds of container window to {200, 160, 860, 580}
    set theViewOptions to the icon view options of container window
    set arrangement of theViewOptions to not arranged
    set icon size of theViewOptions to 120
    try
      set background picture of theViewOptions to file ".background:background.png"
    end try
    set position of item "$APP_NAME" of container window to {180, 190}
    set position of item "Applications" of container window to {480, 190}
    close
    open
    update without registering applications
    delay 1
  end tell
end tell
APPLESCRIPT

sync
hdiutil detach "$MOUNT_DIR" >/dev/null || true

log "Сжимаем в финальный DMG"
hdiutil convert "$TMP_DMG" -format UDZO -imagekey zlib-level=9 -o "$DMG_PATH" >/dev/null
rm -f "$TMP_DMG"

# Контрольная сумма рядом с файлом — удобно для проверки целостности
shasum -a 256 "$DMG_PATH" | tee "${DMG_PATH}.sha256" >/dev/null

ok "DMG готов: $DMG_PATH ($(du -h "$DMG_PATH" | cut -f1))"
ok "SHA-256 записан в ${DMG_PATH}.sha256"
