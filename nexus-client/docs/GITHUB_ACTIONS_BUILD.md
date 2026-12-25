# Сборка через GitHub Actions — пошагово, без своего Mac

Этот способ даёт **настоящий** `Nexus Client.app` и `NEXUS-CLIENT.dmg`: их собирает
машина GitHub с macOS 14 (Apple Silicon) или macOS 13 (Intel). Свой Mac для сборки
не нужен.

> **Важно понимать заранее.** GitHub умеет только *собирать*. Запустить лаунчер
> можно только на macOS — Intel или Apple Silicon. Windows и Linux лаунчер не
> поддерживает (Tauri-приложение собрано под macOS). Если Mac нет вообще, вы
> получите готовый файл, но открыть его будет не на чем.

Время: 10 минут подготовки + 25–45 минут на сборку (первый запуск дольше из-за
компиляции Rust).

---

## Шаг 1. Получите исходники

Скачайте `nexus-client-source.zip` из рабочей папки и распакуйте. Внутри — папка
`nexus-client` со всем проектом (без `node_modules` и `target`, они не нужны —
GitHub соберёт всё сам).

---

## Шаг 2. Создайте аккаунт и репозиторий на GitHub

1. Зарегистрируйтесь на <https://github.com> (если ещё нет аккаунта).
2. Нажмите **+ → New repository**.
3. Заполните:
   - **Repository name**: `nexus-client`
   - **Visibility**: **Public** ← так минуты macOS-раннеров бесплатны и без лимита
   - **Не** ставьте галочки «Add a README», «Add .gitignore», «Choose a license» —
     эти файлы уже есть в проекте, иначе будет конфликт.
4. **Create repository**.

### Про приватный репозиторий (если всё-таки нужен private)

Бесплатный план даёт 2000 минут в месяц, но macOS-раннеры считаются с
коэффициентом **×10**. Одна сборка Universal занимает ~40 минут = **400 минут**
квоты. То есть 4–5 сборок в месяц и лимит исчерпан. В публичном репозитории
стандартные раннеры **бесплатны без ограничений**. Исходники под MIT, так что
публичный репозиторий — обычная практика.

---

## Шаг 3. Загрузите файлы

Выберите **один** из трёх путей. Если вы не программист — берите A или B.

### Путь A. GitHub Desktop (проще всего, Windows / Linux / Mac)

1. Скачайте <https://desktop.github.com> и установите.
2. **File → Add local repository…** → укажите распакованную папку `nexus-client`.
   Если появится «not a Git repository» — нажмите **create a repository**.
3. Слева появится список файлов. Внизу слева в поле **Summary** напишите
   `initial commit` и нажмите **Commit to main**.
4. Сверху — **Publish repository**. Снимите галочку **Keep this code private**,
   если хотите бесплатные минуты. **Publish repository**.
5. Файлы уехали на GitHub. Переходите к шагу 4.

### Путь B. Командная строка (git)

Нужен установленный git: Windows — <https://git-scm.com/download/win>,
Linux — `sudo apt install git`, macOS — `xcode-select --install`.

```bash
cd путь/к/nexus-client

git init
git add .
git commit -m "Nexus Client: initial commit"
git branch -M main
git remote add origin https://github.com/ВАШ_ЛОГИН/nexus-client.git
git push -u origin main
```

При `push` попросят логин и пароль. **Пароль от аккаунта не подойдёт** — нужен
токен:

1. <https://github.com/settings/tokens> → **Generate new token (classic)**
2. Note: `nexus-client`, Expiration: 30 дней, галочка **`repo`** → **Generate**
3. Скопируйте токен (`ghp_…`) и вставьте его вместо пароля. Логин — ваш ник.

Альтернатива без токена: установите [GitHub CLI](https://cli.github.com) и
выполните `gh auth login` — дальше `git push` работает сам.

### Путь C. Загрузка через браузер (без установки программ)

1. В репозитории: **Add file → Upload files**.
2. Перетащите **содержимое** папки `nexus-client` (не саму папку) — `src`,
   `src-tauri`, `scripts`, `docs`, `assets`, `package.json` и т. д.
   Файлы больше 25 МБ браузер не пропустит; в проекте таких нет.
3. **Важно:** скрытые папки (`.github`, `.gitignore`) при перетаскивании часто
   теряются. Поэтому workflow создайте вручную:
   **Add file → Create new file** → в поле имени введите ровно
   `.github/workflows/build-macos.yml` → вставьте содержимое файла
   `.github/workflows/build-macos.yml` из архива → **Commit changes**.
   (Косая черта в имени создаёт папки автоматически.)
4. **Commit changes**.

Проверка, что всё на месте: в корне репозитория должны быть видны
`package.json`, `src-tauri`, `scripts`, `README.md`, а во вкладке **Actions** —
workflow **Build macOS app & DMG**.

---

## Шаг 4. Разрешите Actions

Для публичных репозиториев ничего делать не нужно. Если репозиторий приватный и
вкладка Actions пустая:

**Settings → Actions → General → Actions permissions** →
**Allow all actions and reusable workflows** → **Save**.

---

## Шаг 5. Запустите сборку

1. Вкладка **Actions** (сверху).
2. Слева выберите **Build macOS app & DMG**.
3. Справа **Run workflow ▾**:
   - **Use workflow from**: `main`
   - **Архитектура сборки**:
     - `universal` — один `.app`, работает и на M1–M4, и на Intel (рекомендуется);
     - `arm64` — только Apple Silicon, собирается быстрее;
     - `intel` — только Intel (собирается на macOS 13).
   - **Прогнать 76 тестов Rust**: оставьте включённым.
4. **Run workflow**.

Через 20 секунд в списке появится запуск с жёлтым кружком. Откройте его, чтобы
видеть логи в реальном времени. Порядок шагов: тесты Rust → типы TypeScript →
сборка Rust (самый долгий, 20–35 мин) → `.app` → DMG → артефакты.

Зелёная галочка = успех. Красный крестик = ошибка, см. «Если что-то пошло не так».

---

## Шаг 6. Скачайте результат

1. Откройте завершённый запуск.
2. Прокрутите страницу вниз до блока **Artifacts**.
3. Скачайте **nexus-client-universal** (или `-arm64` / `-intel`).
4. Распакуйте архив. Внутри:
   - `NEXUS-CLIENT.dmg` ← установщик с окном «перетащите в Applications»
   - `NEXUS-CLIENT.dmg.sha256` ← контрольная сумма
   - `Nexus Client.app` ← само приложение

Артефакты хранятся 30 дней, потом удаляются — качайте сразу.

---

## Шаг 7. Установка на Mac

1. Двойной клик по `NEXUS-CLIENT.dmg` → откроется окно с иконкой приложения и
   папкой **Applications**.
2. Перетащите **Nexus Client** на **Applications**.
3. Извлеките образ (стрелка рядом с названием в Finder).
4. Запустите из Launchpad или Spotlight (`⌘ + Space` → `Nexus`).

### Первый запуск: «Не удаётся открыть, так как разработчик не может быть проверен»

Это нормально для **неподписанной** сборки — у вас нет сертификата Apple
Developer ID. Три способа обойти:

- **Правильный**: правый клик (или Control+клик) по приложению → **Открыть** →
  в диалоге ещё раз **Открыть**. Дальше macOS запомнит выбор.
- **Через настройки**: Системные настройки → **Конфиденциальность и безопасность**
  → внизу «Приложение Nexus Client заблокировано…» → **Всё равно открыть**.
- **Через терминал** (если пишет «повреждено»):
  ```bash
  xattr -dr com.apple.quarantine "/Applications/Nexus Client.app"
  ```

### Что нужно приложению для работы

- **Вход в Microsoft** не заработает из коробки: нужен свой Azure Client ID.
  Инструкция — `docs/MICROSOFT_OAUTH_SETUP.md`, Client ID вводится в настройках
  лаунчера. Без него доступны версии, моды, серверы, но не запуск с аккаунтом.
- **Java** лаунчер скачает сам (официальный рантайм Mojang) или найдёт
  установленную.

---

## Необязательно: подпись и нотаризация

Нужны, если вы раздаёте сборку другим людям и не хотите объяснять про «Открыть
всё равно». Требуется **Apple Developer Program** ($99/год).

1. Получите сертификат **Developer ID Application** и экспортируйте его в `.p12`
   (делается в Keychain Access на Mac — либо через `openssl` из `.cer` + ключа;
   без Mac это самая неудобная часть, обычно проще попросить того, у кого Mac есть).
2. В репозитории: **Settings → Secrets and variables → Actions → New repository
   secret**. Добавьте:

   | Имя | Значение |
   |---|---|
   | `APPLE_CERTIFICATE_P12` | содержимое `.p12` в base64: `base64 -i cert.p12 \| pbcopy` |
   | `APPLE_CERTIFICATE_PASSWORD` | пароль от `.p12` |
   | `APPLE_SIGNING_IDENTITY` | `Developer ID Application: Имя (TEAMID)` |
   | `APPLE_ID` | Apple ID (email) |
   | `APPLE_PASSWORD` | app-specific password с <https://appleid.apple.com> |
   | `APPLE_TEAM_ID` | Team ID из developer.apple.com → Membership |

3. Запустите workflow заново — сборка подпишется и нотаризуется автоматически,
   `spctl` пройдёт без предупреждений.

Без этих секретов workflow всё равно работает: просто собирает неподписанное
приложение.

---

## Если что-то пошло не так

| Симптом | Причина и что делать |
|---|---|
| Жёлтый кружок висит >60 мин | Так и бывает на первом запуске (компиляция Rust с нуля). Следующие сборки с кешем — 10–15 мин. Лимит job — 90 мин. |
| `npm ci` упал | В репозитории нет `package-lock.json` (не загрузился). Workflow откатится на `npm install`, но лучше загрузить lock-файл. |
| `error: failed to select a version` / ошибки Rust | Проверьте, что загружены **все** файлы `src-tauri/crates/nexus-core/src/**` — при загрузке через браузер вложенные папки иногда теряются. |
| Workflow не появился во вкладке Actions | Файл лежит не по пути `.github/workflows/build-macos.yml` (частая ошибка: `.github/workflows/build-macos.yml.txt` или папка `workflows` внутри `.github` не создана). |
| `Run workflow` неактивна (серая) | Workflow есть только в ветке `main`? Или Actions выключены (шаг 4). |
| Артефакт пустой / нет `.app` | Смотрите строку «Сборка .app и DMG» в логах — там будет реальная причина (чаще всего не хватило какого-то файла из `src`). |
| Скачанный `.app` не открывается | Это карантин macOS, см. «Первый запуск» выше. |
| «Nexus Client повреждён» | `xattr -dr com.apple.quarantine "/Applications/Nexus Client.app"` |

---

## Что скачивать: `universal`, `arm64` или `intel`

| Ваш Mac | Выбирайте |
|---|---|
| M1 / M2 / M3 / M4 | `arm64` (быстрее собирается) или `universal` |
| Intel (Core i5/i7/i9) | `intel` или `universal` |
| Не знаете какой | `universal` — подойдёт любой |

Узнать модель: меню  → **Об этом Mac** → строка «Чип» (Apple M…) или
«Процессор» (Intel).
