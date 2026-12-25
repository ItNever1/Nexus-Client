#!/usr/bin/env python3
"""
Генерация полного набора иконок приложения из assets/icon-master.png
без внешних утилит (только Pillow).

Создаёт:
  src-tauri/icons/32x32.png
  src-tauri/icons/128x128.png
  src-tauri/icons/128x128@2x.png
  src-tauri/icons/icon.png        (512×512, для Linux/окна)
  src-tauri/icons/icon.ico        (Windows)
  src-tauri/icons/icon.icns       (macOS, PNG-энтри)

Запуск:  python3 scripts/gen-icons.py
"""
from __future__ import annotations

import struct
import sys
from pathlib import Path

try:
    from PIL import Image
except ImportError:  # pragma: no cover
    sys.exit("Нужен Pillow: pip install pillow")

ROOT = Path(__file__).resolve().parent.parent
MASTER = ROOT / "assets" / "icon-master.png"
OUT = ROOT / "src-tauri" / "icons"

# Тип ICNS → размер PNG внутри
ICNS_TYPES = [
    (b"icp4", 16),
    (b"icp5", 32),
    (b"ic11", 32),
    (b"ic12", 64),
    (b"ic07", 128),
    (b"ic13", 256),
    (b"ic08", 256),
    (b"ic14", 512),
    (b"ic09", 512),
    (b"ic10", 1024),
]


def resize_square(img: Image.Image, size: int) -> Image.Image:
    return img.resize((size, size), Image.LANCZOS)


def main() -> int:
    if not MASTER.exists():
        return print(f"Не найден мастер-файл: {MASTER}") or 1

    OUT.mkdir(parents=True, exist_ok=True)
    base = Image.open(MASTER).convert("RGBA")
    if base.width != base.height:
        side = min(base.size)
        left = (base.width - side) // 2
        top = (base.height - side) // 2
        base = base.crop((left, top, left + side, top + side))

    # PNG-набор для Tauri
    for size, name in [
        (32, "32x32.png"),
        (128, "128x128.png"),
        (256, "128x128@2x.png"),
        (512, "icon.png"),
    ]:
        resize_square(base, size).save(OUT / name)
        print(f"  ✓ {name} ({size}×{size})")

    # ICO для Windows (несколько размеров в одном файле)
    ico_sizes = [(16, 16), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)]
    base.save(OUT / "icon.ico", sizes=ico_sizes)
    print("  ✓ icon.ico")

    # ICNS для macOS: контейнер 'icns' из PNG-энтри
    chunks = bytearray()
    for icns_type, size in ICNS_TYPES:
        import io

        buf = io.BytesIO()
        resize_square(base, size).save(buf, format="PNG", optimize=True)
        payload = buf.getvalue()
        chunks += icns_type + struct.pack(">I", len(payload) + 8) + payload
    icns = b"icns" + struct.pack(">I", len(chunks) + 8) + bytes(chunks)
    (OUT / "icon.icns").write_bytes(icns)
    print(f"  ✓ icon.icns ({len(icns) // 1024} КБ, {len(ICNS_TYPES)} размеров)")

    print("\nГотово. Иконки в", OUT)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
