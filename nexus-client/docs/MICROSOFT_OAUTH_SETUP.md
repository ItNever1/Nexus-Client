# Настройка входа через Microsoft

Nexus Client использует **официальный OAuth 2.0 (device code flow)**. Mojang не
выдаёт «общий» client id сторонним лаунчерам, поэтому нужен **свой** бесплатный
Azure app registration. Занимает ~5 минут и делается один раз.

> Почему device code: публичному desktop-клиенту нельзя хранить `client_secret`,
> а device code flow как раз для этого и придуман. Пользователь видит короткий код
> и вводит его на сайте Microsoft — пароль никогда не попадает в лаунчер.

---

## Шаг 1. Регистрация приложения в Azure

1. Откройте <https://portal.azure.com> → войдите под своим Microsoft-аккаунтом.
2. **Microsoft Entra ID** → **App registrations** → **New registration**.
3. Заполните:
   * **Name**: `Nexus Client`
   * **Supported account types**: **Personal Microsoft accounts only**
     (или «Accounts in any organizational directory and personal Microsoft accounts»,
     если нужны рабочие аккаунты)
   * **Redirect URI**: оставьте пустым — для device code он не нужен.
4. Нажмите **Register**.

## Шаг 2. Включите public client flows

1. В приложении: **Authentication** → внизу **Advanced settings**.
2. **Allow public client flows** → **Yes** → **Save**.

Без этого Microsoft вернёт `unauthorized_client` на запросе токена.

## Шаг 3. Скопируйте Client ID

На странице **Overview** скопируйте **Application (client) ID** —
это GUID вида `12345678-1234-1234-1234-123456789abc`.

## Шаг 4. Вставьте его в лаунчер

Nexus Client → **Настройки** → **Аккаунт Microsoft** → поле
«Azure Application (client) ID» → **Сохранить** → **Войти через Microsoft**.

Откроется окно с кодом (например `NX7-K4QP`) и ссылкой
`https://microsoft.com/link`. Введите код в браузере, подтвердите вход —
лаунчер сам получит токены.

---

## Что происходит под капотом

```
1. POST login.microsoftonline.com/consumers/oauth2/v2.0/devicecode
   client_id=..., scope="XboxLive.signin offline_access"
   → device_code, user_code, verification_uri, interval, expires_in

2. Лончер опрашивает /token (grant_type=urn:ietf:params:oauth:grant-type:device_code)
   пока пользователь не подтвердит вход.
   Обрабатываются ответы: authorization_pending, slow_down,
   expired_token, authorization_declined.

3. POST user.auth.xboxlive.com/user/authenticate   (RpsTicket=d=<MSA token>)
   → XBL user token + user hash (uhs)

4. POST xsts.auth.xboxlive.com/xsts/authorize      (RelyingParty=rp://api.minecraftservices.com/)
   → XSTS token + uhs + xuid
   Ошибки XErr объясняются человеческим языком:
     2148916233 — нет профиля Xbox
     2148916238 — детский аккаунт вне семьи
     2148916227 — аккаунт заблокирован и т.д.

5. POST api.minecraftservices.com/authentication/login_with_xbox
   identityToken = "XBL3.0 x=<uhs>;<XSTS>"
   → Minecraft access token (≈24 ч)

6. GET api.minecraftservices.com/entitlements/mcstore   → есть ли Java Edition
   GET api.minecraftservices.com/minecraft/profile      → id, name, skins, capes
```

Refresh-токен Microsoft сохраняется **в Keychain** (service `NexusClient`,
account `account:<uuid>:refresh`). Access-токен Minecraft живёт сутки и
обновляется автоматически при запуске игры.

---

## Частые ошибки

| Сообщение | Причина / решение |
|---|---|
| `не задан Microsoft Client ID` | Client ID не сохранён в настройках |
| `unauthorized_client` | Не включён «Allow public client flows» (шаг 2) |
| `AADSTS700016` | Неверный client id или приложение из другого tenant |
| `у аккаунта нет Minecraft Java Edition` | Игра не куплена на этот Microsoft-аккаунт |
| `у аккаунта нет профиля Xbox` | Зайдите на xbox.com, создайте профиль, повторите |
| `аккаунт несовершеннолетний…` | Организатор семьи Microsoft должен добавить аккаунт в семью |
| `Нет сохранённого токена` | Токен удалён из Keychain — войдите заново |

## Безопасность

* `client_secret` не используется и не хранится.
* Пароль Microsoft лаунчер не видит: вход происходит на сайте Microsoft.
* Токены не пишутся в SQLite, логи и файлы конфигурации.
* Выйти из аккаунта = удалить запись из Keychain (`Настройки → Выйти`).
