<div align="center">

<img src="src/icons/icon.svg" width="88" alt="">

# Limitik

**Лимиты нейросетей в панели задач Windows**

[English](README.md) · **Русский**

[![Latest release](https://img.shields.io/github/v/release/egsok/limitik?style=for-the-badge&color=2c1a72)](https://github.com/egsok/limitik/releases/latest)
![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%7C%2011-452ba6?style=for-the-badge)
[![License: MIT](https://img.shields.io/badge/License-MIT-e11b76?style=for-the-badge)](LICENSE)

[**Скачать для Windows**](https://github.com/egsok/limitik/releases/latest) · [Руководство (англ.)](USER_GUIDE.md) · [Что нового](https://github.com/egsok/limitik/releases)

<img src=".github/limitik.gif" width="420" alt="Limitik в панели задач Windows крупным планом: шкалы, проценты и время до сброса для Claude, Gemini и Codex. Данные тестовые.">

</div>

Сколько осталось от недели в Claude? Когда сбросится пятичасовое окно? Лимитик держит
ответ в панели задач, и посреди работы не нужно открывать настройки или набирать `/usage`.

## Что вы видите

Каждая строка — один лимит: сервис, окно (`5h`, `7d`, `30d`), шкала, израсходованный процент
и время до сброса. Так выглядит стандартная тема Icon Grid в трёх палитрах:

![Icon Grid с тестовыми данными Claude, Gemini, Codex, OpenCode, Cursor, Grok и Copilot в трёх палитрах и на светлой панели задач](.github/icon-grid.ru.png)

- **Семь сервисов.** Claude Code, Codex, Google Antigravity, OpenCode Go, Cursor,
  Grok Build и GitHub Copilot. Включайте только те, которыми пользуетесь.
- **Несколько учётных записей** для Claude Code и Codex.
- **Все мониторы.** На каждой панели задач может быть своя копия со своим местом и масштабом.
- **Израсходовано или осталось.** Считайте от нуля вверх или от полного лимита вниз.
- **Свой вид.** Выберите другую готовую тему или нарисуйте свою в Студии тем.

## Установка

Нужны Windows 10 или 11 и хотя бы один сервис из списка, в который вы уже вошли.

1. Скачайте `claude-code-usage-monitor.exe` из [последнего выпуска](https://github.com/egsok/limitik/releases/latest).
   У файла осталось прежнее имя программы, чтобы старые копии могли обновляться.
2. Положите его в постоянную папку, например `%LOCALAPPDATA%\Programs\Limitik`, и запустите.
3. Нажмите правой кнопкой на виджет или значок в трее, выберите **Открыть панель**
   и включите свои сервисы в разделе **Настройки → Провайдеры**.

У EXE нет сертификата издателя Windows, поэтому при первом запуске SmartScreen может показать
предупреждение. Прежде чем нажать **Подробнее → Выполнить в любом случае**, сверьте хеш файла
с `SHA256SUMS.txt` из того же выпуска:

```powershell
Get-FileHash .\claude-code-usage-monitor.exe -Algorithm SHA256
```

**Обновления.** Лимитик сообщает о новой версии и ставит её только после вашего согласия.
Перед заменой EXE он проверяет подпись выпуска, а старый файл сохраняет. Версии до 2.23.7
нужно [обновить вручную](docs/updater.md#manual-update-and-recovery) (инструкция на английском).

## Подключение сервисов

Лимитик использует вход, который у вас уже есть, и никогда не спрашивает пароль.

| Сервис | Что сделать |
| --- | --- |
| Claude Code | Войти через CLI или приложение Claude. Находит вход и в Windows, и в WSL. |
| Codex | Войти в Codex CLI. |
| Google Antigravity | Войти в Antigravity. |
| Cursor | Войти в Cursor. |
| Grok Build | Выполнить `grok login`. |
| GitHub Copilot | Войти через Copilot CLI (`copilot`, затем `/login`) или `gh auth login`. |
| OpenCode Go | Указать ID рабочего пространства и cookie сессии, [как это сделать](USER_GUIDE.md#opencode-go) (англ.). |

Переменные окружения и другие подробности — в [руководстве](USER_GUIDE.md#provider-details) (англ.).

## Данные и приватность

- **Своего сервера у нас нет.** Лимитик читает локальный вход и сам спрашивает расход
  у каждого включённого сервиса. Телеметрии и аналитики нет.
- **Файлы входа не меняются.** Когда вход истекает, вы обновляете его в приложении самого сервиса.
- **Лимиты не тратятся.** Расход Claude приходит только из `GET /api/oauth/usage`, без тестовых
  сообщений. Агентов Лимитик не запускает.
- **Сервисы не перегружаются.** Автоматические запросы идут не чаще заданного вами интервала.
  Исключение одно: если вход Claude сменился во время запроса, Лимитик один раз повторит его.
  Любой запрос учитывает `Retry-After` от сервера.

Кроме самих сервисов, Лимитик обращается только к GitHub, чтобы проверить новую версию.

## Если не работает

**Нет показаний или видна ошибка.** Наведите курсор на значок в трее, там будет причина. Она же
есть в разделе **Настройки → Провайдеры → Учётные записи**. Если истёк вход, войдите заново
в приложении сервиса и нажмите **Обновить сейчас**.

**Всё равно не работает.** Включите журнал в разделе **Диагностика**, повторите проблему,
скопируйте журнал и создайте [issue](https://github.com/egsok/limitik/issues), можно по-русски.
Сначала уберите из журнала имена учётных записей и другие личные данные. Об уязвимостях
сообщайте закрыто, как описано в [SECURITY.md](SECURITY.md).

| | |
| --- | --- |
| Журнал | `%TEMP%\claude-code-usage-monitor-hardened-upstream2.log` |
| Настройки | `%APPDATA%\ClaudeCodeUsageMonitorHardenedUpstream2\settings.json` |

## Сборка из исходников

Нужны [Rust](https://www.rust-lang.org/tools/install) и Visual Studio C++ Build Tools:

```powershell
cargo +1.95.0 build --release --locked
```

Готовый файл — `target\release\claude-code-usage-monitor.exe`.
Подробности для разработчиков — в [CONTRIBUTING.md](CONTRIBUTING.md) (англ.).

## Откуда взялся

Лимитик вырос из [Claude Code Usage Monitor](https://github.com/CodeZeno/Claude-Code-Usage-Monitor)
компании Code Zeno. В этом форке появились независимый виджет на каждом мониторе, подписанные
обновления и свои темы. Ради показаний он не запускает агентов и не отправляет сообщений.
До версии 2.23.9 программа называлась Claude Code Usage Monitor — Hardened. Подробности —
в [заметках об интеграции](docs/UPSTREAM-V2.23-INTEGRATION.md).

## Автор

Сделал [Егор Соколов](https://egorsokolov.ru/): 10 лет в продукте (Сбер, Рольф, Клаустрофобия),
теперь строю инструменты с помощью AI-агентов. Пишу об этом в Telegram-канале «Нейросеть не виновата».

[![Telegram: Нейросеть не виновата](https://img.shields.io/badge/Telegram-%D0%9D%D0%B5%D0%B9%D1%80%D0%BE%D1%81%D0%B5%D1%82%D1%8C%20%D0%BD%D0%B5%20%D0%B2%D0%B8%D0%BD%D0%BE%D0%B2%D0%B0%D1%82%D0%B0-26A5E4?style=for-the-badge&logo=telegram&logoColor=white)](https://t.me/+ENz-Q2RhiR0xZWEy)

Другие мои открытые проекты:

- [plan-tango](https://github.com/egsok/plan-tango): Claude и Codex по кругу правят план, пока не кончатся замечания.
- [press-1](https://github.com/egsok/press-1): отвечает на запросы разрешений Claude Code одной клавишей из любого окна.
- [klava-nevinovata](https://github.com/egsok/klava-nevinovata): офлайн-диктовка для русского языка и IT-терминов, форк Handy.
- [napotom](https://github.com/egsok/napotom): загрузчик видео с очередью на основе yt-dlp.

## Лицензия

[MIT](LICENSE). Лицензии библиотек, шрифтов и значков — в [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).

Limitik — независимый проект. Он не связан с Anthropic, OpenAI, Google, Anysphere, xAI, GitHub,
Microsoft и OpenCode, не одобрен и не спонсируется ими. Названия и логотипы принадлежат
их владельцам и нужны здесь только для обозначения сервисов.
