#!/usr/bin/env bash
# ---------------------------------------------------------------------------
# NEXUS CLIENT — сборка .app и .dmg для macOS
#
# Запускать НА macOS (Intel или Apple Silicon). Нужны:
#   • Xcode Command Line Tools  (xcode-select --install)
#   • Rust                       (https://rustup.rs)
#   • Node.js 18+                (https://nodejs.org)
#
# Использование:
#   ./scripts/build-macos.sh              # сборка под текущую архитектуру
#   ./scripts/build-macos.sh --universal  # Universal 2 (arm64 + x86_64)
#   ./scripts/build-macos.sh --sign "Developer ID Application: ..." 
# ---------------------------------------------------------------------------
set -euo pipefail

cd "$(dirname "$0")/.."
ROOT="$(pwd)"

BLUE='\033[0;34m'; GREEN='\033[0;32m'; YELLOW='\033[0;33m'; RED='\033[0;31m'; NC='\033[0m'
log()  { printf "${BLUE}▸${NC} %s\n" "$1"; }
ok()   { printf "${GREEN}✓${NC} %s\n" "$1"; }
warn() { printf "${YELLOW}!${NC} %s\n" "$1"; }
die()  { printf "${RED}✗ %s${NC}\n" "$1"; exit 1; }

UNIVERSAL=0
SIGN_IDENTITY=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --universal) UNIVERSAL=1; shift ;;
    --sign) SIGN_IDENTITY="${2:-}"; shift 2 ;;
    *) die "Неизвестный аргумент: $1" ;;
  esac
done

# --- 1. Проверка окружения -------------------------------------------------
[[ "$(uname -s)" == "Darwin" ]] || die "Скрипт предназначен для macOS. На Linux/macOS-CI используйте GitHub Actions (см. .github/workflows/build-macos.yml)"
command -v xcode-select >/dev/null || die "Нет Xcode Command Line Tools: xcode-select --install"
xcode-select -p >/dev/null 2>&1 || die "Xcode CLI Tools не настроены: sudo xcode-select --switch /Applications/Xcode.app"
command -v rustc >/dev/null || die "Rust не установлен: curl https://sh.rustup.rs -sSf | sh"
command -v node  >/dev/null || die "Node.js не установлен: https://nodejs.org"
command -v npm   >/dev/null || die "npm не найден"

log "Rust: $(rustc --version)"
log "Node: $(node --version)"

# --- 2. Цели Rust ----------------------------------------------------------
if [[ $UNIVERSAL -eq 1 ]]; then
  log "Добавляем цели для Universal 2"
  rustup target add aarch64-apple-darwin x86_64-apple-darwin
  TARGET_ARGS=(--target universal-apple-darwin)
  BUILD_DIR="target/universal-apple-darwin/release/bundle"
else
  ARCH="$(uname -m)"
  TARGET_ARGS=()
  BUILD_DIR="target/release/bundle"
  log "Сборка под текущую архитектуру: $ARCH"
fi

# --- 3. Зависимости фронтенда ---------------------------------------------
if [[ ! -d node_modules ]]; then
  log "Устанавливаем npm-зависимости"
  npm ci 2>/dev/null || npm install
fi
[[ -x node_modules/.bin/tauri ]] || npm install

# --- 4. Иконки -------------------------------------------------------------
if [[ ! -f src-tauri/icons/icon.icns && -f assets/icon-master.png ]]; then
  log "Генерируем иконки из assets/icon-master.png"
  npx tauri icon assets/icon-master.png -o src-tauri/icons || warn "tauri icon не сработал — проверьте src-tauri/icons"
fi

# --- 5. Сборка -------------------------------------------------------------
log "Собираем релиз (frontend + Rust). Первый раз это долго…"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/src-tauri/target}"
npx tauri build "${TARGET_ARGS[@]}"

APP_PATH="$(find "$BUILD_DIR" -maxdepth 3 -name "Nexus Client.app" -print -quit || true)"
[[ -n "$APP_PATH" ]] || die "Не найден .app — сборка не завершилась"
ok "Приложение собрано: $APP_PATH"

# --- 6. Подпись (опционально) ---------------------------------------------
if [[ -n "$SIGN_IDENTITY" ]]; then
  log "Подписываем Developer ID: $SIGN_IDENTITY"
  codesign --deep --force --options runtime --timestamp \
    --entitlements src-tauri/entitlements.plist \
    --sign "$SIGN_IDENTITY" "$APP_PATH"
  codesign --verify --deep --strict --verbose=2 "$APP_PATH"
  ok "Подпись применена"
else
  warn "Без --sign приложение не пройдёт Gatekeeper на чужом Mac (для себя — работает)"
fi

# --- 7. DMG ---------------------------------------------------------------
DMG_PATH="$ROOT/NEXUS-CLIENT.dmg"
log "Собираем NEXUS-CLIENT.dmg"
"$ROOT/scripts/create-dmg.sh" "$APP_PATH" "$DMG_PATH"

ok "Готово!"
echo
echo "  Приложение: $APP_PATH"
echo "  Установщик: $DMG_PATH"
if [[ -n "$SIGN_IDENTITY" ]]; then
  echo
  echo "  Осталось нотаризовать (для распространения):"
  echo "    ./scripts/notarize.sh \"$DMG_PATH\""
fi
