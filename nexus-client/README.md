# Nexus Client

Премиальный лаунчер **Minecraft Java Edition** для macOS. Rust + Tauri 2 в основе,
React + TypeScript + Tailwind + Framer Motion в интерфейсе, SQLite для профилей
и истории, macOS Keychain для токенов.

<p align="center">
  <img src="assets/icon-master.png" width="128" alt="Nexus Client">
</p>

## Скриншоты интерфейса

Все кадры сняты с реально работающего интерфейса (браузерный демо-режим,
`npm run dev`), не нарисованы в макете:

| | |
|---|---|
| ![Главная](docs/screenshots/Главная.png) | ![Версии](docs/screenshots/Версии.png) |
| **Главная** — плеер-кнопка, профиль, RAM, живой статус процесса, новости Mojang | **Версии** — официальный манифест Mojang, установка, проверка целостности |
| ![Моды](docs/screenshots/Моды.png) | ![Настройки](docs/screenshots/Настройки.png) |
| **Моды** — .jar ⇄ .jar.disabled, Modrinth, конфликты, бэкапы | **Настройки** — тема, масштаб, OAuth, хранение, история, логи |

Ещё: [Серверы](docs/screenshots/Серверы.png) · [Скриншоты](docs/screenshots/Скриншоты.png)

---

## ⚠️ Что в этом репозитории проверено, а что нет

Честно, без «готово на 100%»:

| Что | Статус |
|---|---|
| `nexus-core` (вся логика: установка, запуск, auth, загрузки, БД, монитор) | ✅ компилируется, **76 unit-тестов** прогнаны |
| Frontend (React/TS) | ✅ `tsc --noEmit` без ошибок, `vite build` собирается |
| Иконки (`icon.icns`, `icon.ico`, PNG-набор) | ✅ сгенерированы и валидны |
| Tauri-шелл (64 команды IPC, окно, события) | ✅ `cargo check -p nexus-client --all-targets` — **0 ошибок, 0 предупреждений** (rustc 1.101) |
| Линковка и запуск `.app` | ❌ здесь невозможны: нет macOS/webkit2gtk. Собирается на macOS одной командой |
| `.app` и `NEXUS-CLIENT.dmg` | ❌ **не собраны**: требуют macOS + Xcode (см. ниже) |
| Вход Microsoft | ⚠️ код готов, нужен **ваш** Azure Client ID |
| Keychain | ⚠️ реализован через `keyring`/apple-native, проверяется только на macOS |

Как именно это проверялось (можно повторить):

```bash
# 1. логика движка: 76 тестов
cd src-tauri && cargo test -p nexus-core --lib
# → test result: ok. 76 passed; 0 failed

# 2. весь Rust-код, включая Tauri-шелл (типы, IPC, события)
cargo check -p nexus-client --all-targets
# → Finished, без ошибок и предупреждений

# 3. интерфейс
npx tsc --noEmit          # 0 ошибок
npm run build             # dist: 343 kB JS + 25 kB CSS

# 4. живой прогон UI в браузере (демо-режим): 6/6 страниц, 0 ошибок в консоли
npm run dev  # → http://localhost:5173
```

Причина, по которой `.app`/`.dmg` здесь не появляются: это `tauri build` на macOS
(нужны Xcode CLI Tools, `hdiutil`, `codesign`). На Linux шелл проверен только
`cargo check` — линковка требует настоящих `webkit2gtk`/`gtk`, которых в этой
среде нет. Ниже — два способа получить настоящий DMG за один шаг.

---

## Сборка `NEXUS-CLIENT.dmg`

### Вариант A — на своём MacBook (5–15 минут, первый раз дольше)

```bash
# 1. инструменты
xcode-select --install          # если ещё не установлено
curl https://sh.rustup.rs -sSf | sh
brew install node              # или https://nodejs.org

# 2. сборка
git clone <repo> nexus-client && cd nexus-client
chmod +x scripts/*.sh
./scripts/build-macos.sh --universal
```

Результат:

```
src-tauri/target/universal-apple-darwin/release/bundle/macos/Nexus Client.app
./NEXUS-CLIENT.dmg            ← установщик с окном «перетащите в Applications»
./NEXUS-CLIENT.dmg.sha256
```

Для распространения (чтобы Gatekeeper не ругался на чужом Mac):

```bash
./scripts/build-macos.sh --universal --sign "Developer ID Application: Имя (TEAMID)"
./scripts/notarize.sh NEXUS-CLIENT.dmg     # требует Apple ID + app-specific password
```

### Вариант B — GitHub Actions (macOS-раннер, без своего Mac)

**Пошаговая инструкция со скриншот-уровневой детализацией: [docs/GITHUB_ACTIONS_BUILD.md](docs/GITHUB_ACTIONS_BUILD.md)**
(от «скачать архив» до «приложение в Applications»).

Готовый workflow: `.github/workflows/build-macos.yml`.

* Ручной запуск: **Actions → Build macOS app & DMG → Run workflow**.
  Выбор архитектуры — `universal` / `arm64` / `intel`.
* Собирается `.app`, создаётся `NEXUS-CLIENT.dmg` + `.sha256` → вкладка **Artifacts**.
* Публичный репозиторий: macOS-раннеры бесплатны без лимита.
  Приватный: квота считается с коэффициентом ×10 (~400 минут за одну Universal-сборку).
* Если добавить секреты `APPLE_CERTIFICATE_P12`, `APPLE_CERTIFICATE_PASSWORD`,
  `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID` —
  сборка автоматически подпишется и нотаризуется.

> Раннер GitHub — это настоящий macOS с Xcode, поэтому `.dmg` оттуда рабочий.

### Локальная разработка

```bash
npm install
npm run tauri:dev        # Vite + Tauri dev-окно
npm run build            # только фронтенд (tsc + vite)
cd src-tauri && cargo test -p nexus-core   # тесты движка
```

---

## Что умеет лаунчер

### Установка и запуск
* Официальный манифест Mojang (`version_manifest_v2.json`), **никаких зеркал**.
* Скачивание клиента, библиотек и ассетов с проверкой **SHA-1** из манифеста.
* Параллельный загрузчик: пул задач, ретраи, `.part` → переименование только после
  проверки, отмена в любой момент, троттлинг прогресса (10 Гц).
* Распаковка нативных библиотек с защитой от **zip-slip**.
* Правила ОС и features (`os.name = osx`, `arm64`/`x86_64`) — как в официальном лаунчере.
* Сборка командной строки Java: `${classpath}`, `${natives_directory}`, `${auth_access_token}`,
  `has_custom_resolution`, logging-конфиг, legacy `minecraftArguments`.
* Запуск процесса **без shell** (никаких инъекций), логи stdout/stderr в файл и в UI.
* Остановка игры, статус процесса (PID, CPU, RSS, время), история запусков и playtime.

### Версии и модлоадеры
* Vanilla, **Fabric**, **Quilt** — официальные meta-API (профиль + `inheritsFrom`).
* **Forge**, **NeoForge** — запуск официального installer-jar через Java (`--installClient`).
* OptiFine — не скачивается автоматически (нет открытой лицензии): импорт вашего `.jar`.
* «Проверить целостность» = пересчёт SHA-1 всех файлов; «Переустановить» = починка
  отсутствующих/битых файлов тем же пайплайном.

### Java
* Поиск JVM: `Nexus Client/java/*`, `/Library/Java/JavaVirtualMachines`,
  `~/Library/Java/...`, `PATH`.
* Разбор `java -version` (включая Java 8 `1.8.0_x`), выбор подходящей версии под игру.
* Скачивание официального рантайма Mojang (`launchermeta.../java-runtime/all.json`)
  для нужной мажорной версии — с проверкой SHA-1 каждого файла.

### Аккаунт
* OAuth 2.0 **device code flow** (публичный клиент, без client_secret).
* Цепочка Xbox Live → XSTS → Minecraft Services → профиль (`/minecraft/profile`).
* Проверка лицензии через `entitlements/mcstore`; понятные ошибки XSTS
  (нет Xbox-профиля, детский аккаунт, регион).
* Refresh-токен — в **macOS Keychain**, не в SQLite. Пароль не запрашивается никогда.

### Моды
* Чтение метаданных из `fabric.mod.json`, `quilt.mod.json`, `META-INF/mods.toml`.
* Включение/отключение (`*.jar` ⇄ `*.jar.disabled`), удаление, импорт `.jar`,
  резервные копии, детект дубликатов modId и несовпадений версии игры.
* Поиск и установка через публичный API **Modrinth**; загрузка только с
  `cdn.modrinth.com` + сверка SHA-1.

### Производительность и сервис
* Монитор CPU/RAM, список процессов, статистика игрового процесса.
* Рекомендации по RAM/разрешению/JVM по «железу» (без «магических» флагов).
* Очистка временных файлов, `*.part`, старых логов и лишних бэкапов.
* Экспорт диагностики в текстовый файл (без секретов).

### Интерфейс
* Тёмная (базовая) и светлая темы, масштаб 85–135 %, стеклянные панели,
  мягкие градиенты, микроанимации Framer Motion, retina-friendly.
* Экраны: Главная, Версии, Моды, Серверы, Скриншоты, Настройки (аккаунт, загрузки,
  статистика, логи, обслуживание).

---

## Что требует настройки с вашей стороны

1. **Microsoft Client ID** — без него вход невозможен. Инструкция:
   [`docs/MICROSOFT_OAUTH_SETUP.md`](docs/MICROSOFT_OAUTH_SETUP.md).
2. **Java 17+** для установки Forge/NeoForge (или нажмите «Скачать рантайм Mojang»).
3. **Подпись Developer ID + нотаризация** — для запуска на чужих Mac.
4. **OptiFine** — скачайте вручную с optifine.net и импортируйте `.jar`.

## Технические ограничения (и почему так)

| Ограничение | Причина |
|---|---|
| Температура CPU не отображается | На macOS доступна только через приватный SMC/IOKit; лаунчер не использует приватные API |
| Нет авто-скачивания OptiFine | OptiFine не разрешает автоматическое распространение |
| Нет «буста FPS» одной кнопкой | Реальный FPS дают Sodium/Iris и настройки игры; Rust ускоряет лаунчер, а не игру |
| Оффлайн-режим / пиратка отсутствуют | Намеренно: только официальная авторизация |

---

## Структура

```
nexus-client/
├── src/                        # React + TS + Tailwind + Framer Motion
│   ├── components/             # UI-кит: TitleBar, Sidebar, PLAY, оверлеи, тосты
│   ├── pages/                  # Dashboard, Versions, Mods, Servers, Screenshots, Settings
│   ├── hooks/                  # zustand-store, подписка на события
│   ├── services/               # IPC-мост, типизированный API, демо-данные для браузера
│   ├── styles/                 # токены темы, glassmorphism
│   └── assets/                 # logo.png (импортируется в интерфейс)
├── src-tauri/
│   ├── src/
│   │   ├── commands/           # system / versions / auth / instances / mods / misc
│   │   ├── system/             # платформа: версия macOS, Apple Silicon, reveal в Finder
│   │   ├── state.rs            # общее состояние, токены отмены, запущенная игра
│   │   ├── error.rs            # IPC-ошибки { code, message }
│   │   ├── lib.rs              # регистрация команд и событий
│   │   └── main.rs
│   ├── crates/nexus-core/      # ВСЯ логика, независима от GUI
│   │   └── src/
│   │       ├── minecraft/      # manifest, version(+rules/inherits), installer, java, launcher, loaders, mods
│   │       ├── auth/           # msa, xbox, keychain
│   │       ├── downloader/     # параллельный пул, SHA-1, отмена
│   │       ├── performance/    # monitor, recommend, cleanup
│   │       ├── storage/        # sqlite: db, models, settings
│   │       ├── paths.rs        # каталоги + защита от path traversal
│   │       └── http.rs, util.rs, error.rs
│   ├── tauri.conf.json
│   ├── capabilities/default.json
│   ├── entitlements.plist
│   └── icons/
├── scripts/
│   ├── build-macos.sh          # сборка .app (Intel / Universal 2) + DMG
│   ├── create-dmg.sh           # стилизованный DMG (hdiutil / create-dmg)
│   ├── notarize.sh             # notarytool submit + staple + проверка Gatekeeper
│   └── gen-icons.py            # все иконки из одного мастер-PNG
├── LICENSE
├── docs/
│   ├── MICROSOFT_OAUTH_SETUP.md
│   ├── FEATURES.md             # реализовано / требует настройки / невозможно
│   ├── SECURITY.md
│   └── screenshots/            # 6 кадров реального интерфейса
└── .github/workflows/build-macos.yml   # сборка .app + DMG на macOS-раннере
```

### Где какой модуль

Требуемая раскладка `src-tauri/src/{commands,minecraft,auth,downloader,performance,storage}`
реализована так, чтобы вся логика была отделена от GUI и покрывалась тестами:

| Модуль | Файл |
|---|---|
| `minecraft` | `src-tauri/crates/nexus-core/src/minecraft/` (manifest, version, installer, java, launcher, loaders, mods) |
| `auth` | `src-tauri/crates/nexus-core/src/auth/` (msa, xbox, keychain) |
| `downloader` | `src-tauri/crates/nexus-core/src/downloader/` (пул, SHA-1, отмена) |
| `performance` | `src-tauri/crates/nexus-core/src/performance/` (monitor, recommend, cleanup) |
| `storage` | `src-tauri/crates/nexus-core/src/storage/` (SQLite: db, models, settings) |
| `commands` | `src-tauri/src/commands/` (64 IPC-команды, тонкий слой) |
| `system` | `src-tauri/src/system/` (macOS: версия ОС, Apple Silicon, Finder) |

Так `cargo test -p nexus-core` прогоняет 76 тестов логики без запуска GUI.

---

## Данные и приватность

Всё лежит в `~/Library/Application Support/Nexus Client`:

```
versions/    библиотеки версий и jar
libraries/   maven-библиотеки
assets/      индексы и объекты ресурсов
instances/   профили (своя папка игры у каждого)
java/        рантаймы, скачанные лаунчером
logs/        логи запусков и диагностика
nexus.db     SQLite: профили, история, серверы, настройки
```

Лаунчер не отправляет телеметрию (по умолчанию выключено), не содержит рекламы
и не трогает файлы за пределами своего каталога и папок профилей.

## Лицензия

MIT. Minecraft — торговая марка Mojang Studios / Microsoft. Проект не связан
с Mojang и Microsoft.
