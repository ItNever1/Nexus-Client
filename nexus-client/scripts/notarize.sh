#!/usr/bin/env bash
# ---------------------------------------------------------------------------
# Нотаризация DMG для распространения.
#
# Требуется:
#   • Apple Developer Program ($99/год) и сертификат "Developer ID Application"
#   • App-specific password: https://appleid.apple.com → Безопасность
#
# Переменные окружения:
#   APPLE_ID        — Apple ID (email)
#   APPLE_PASSWORD  — app-specific password
#   APPLE_TEAM_ID   — Team ID (developer.apple.com → Membership)
#
# Использование: ./scripts/notarize.sh NEXUS-CLIENT.dmg
# ---------------------------------------------------------------------------
set -euo pipefail

DMG="${1:-NEXUS-CLIENT.dmg}"
: "${APPLE_ID:?Задайте APPLE_ID}"
: "${APPLE_PASSWORD:?Задайте APPLE_PASSWORD (app-specific password)}"
: "${APPLE_TEAM_ID:?Задайте APPLE_TEAM_ID}"

[[ "$(uname -s)" == "Darwin" ]] || { echo "Только macOS"; exit 1; }
[[ -f "$DMG" ]] || { echo "Файл не найден: $DMG"; exit 1; }

echo "▸ Отправляем $DMG на проверку Apple…"
xcrun notarytool submit "$DMG" \
  --apple-id "$APPLE_ID" \
  --password "$APPLE_PASSWORD" \
  --team-id "$APPLE_TEAM_ID" \
  --wait

echo "▸ Прикрепляем тикет к DMG (staple)"
xcrun stapler staple "$DMG"
xcrun stapler validate "$DMG"

echo "▸ Проверка Gatekeeper"
spctl -a -vvv -t install "$DMG" || true

echo "✓ Нотаризация завершена: $DMG"
