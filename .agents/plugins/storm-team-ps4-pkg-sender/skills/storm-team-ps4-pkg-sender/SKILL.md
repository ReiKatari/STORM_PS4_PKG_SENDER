---
name: storm-team-ps4-pkg-sender
description: Проектный AAA-совет STORM TEAM v7.0 для STORM PS4 PKG SENDER (35 Master/Principal/Tier-1 специалистов, Rust-First по подтверждению, утвержденный дизайн STORM HYPER VELVET 2.0.0 + межпроектная сверка audit-design, 3-фазный цикл Audit->Build->Verify).
---

# STORM TEAM Project Council: STORM PS4 PKG SENDER (35 специалистов, Tier-1)

> **СТАНДАРТ КОМАНДЫ**: Все специалисты во всех 97 отдельных профильных командах (11 дивизионов) соответствуют исключительно высочайшему профессиональному уровню (Master / Principal / Tier-1), обладают безупречной репутацией, глубокой экспертизой, культурой речи и способностью выдавать результат мирового класса.

- **Архетип(ы)**: `desktop_app, android_native, unified_ecosystem_design`
- **Стек**: `.NET / C#, Android / Kotlin, HTML/CSS Web UI, Python, Rust, TypeScript/JavaScript`
- **Баланс SoD**: `GOVERNANCE=7`, `AUTHOR=16`, `VERIFIER=8`, `OPS=4`
- **Кластер(ы) синергии**: Кластер A: Сквозной конвейер игр, ROM, PKG и локализаций
- **Смежные продукты STORM**: STORM TORRENT, STORM ARCHIVATOR, STORM DS DECRYPTOR, STORM TRANLATE GAMES AGENT, STORM PS4 PKG INSTALLER, STORM SWITCH BOX, STORM GAMES BASE, STORM GAMES WORLD
- **Мастер-реестр**: `F:\STORM TEAM\` (v7.0, 11 дивизионов, 97 отдельных профильных команд, 426 ролей; каноническая беседа `bcb38095-c393-475d-ab88-9268f8d087c9`)

## Обязательные инварианты
1. **Стандарт Master / Principal / Tier-1**: каждый специалист работает на уровне мирового класса, с безупречной репутацией, культурой речи и проверяемыми фактами.
2. **Стратегия Rust-First (с обязательным подтверждением)**: целевой стек экосистемы - `Rust` (включая перевод решений с других движков), но переписывать существующий проект на Rust разрешено СТРОГО после явного подтверждения пользователя; без запроса продолжаем развивать текущий стек.
3. **Утвержденный дизайн `STORM HYPER VELVET 2.0.0` и межпроектная сверка** (`F:\STORM TEAM\standards\ECOSYSTEM_UNIFICATION.md`, `design_system_manifest.json`, `storm_hyper_velvet.css`, `storm_uniform_icon_grid.js`): `STORM AURORA FLUID NEXT` = компактность `HYPER COMPACT PRO` (`30px` контролы, `7px` радиус, `28px` статусбар) + выделение `VELVET NEUMORPH` + **тонкая `1px` видимая огранка полей** (`--f-width: 1px`), всегда **жирные названия полей и столбцов** (`.hv-field-label`), гармоничные цвета кнопок с единым белым текстом `#ffffff` (0 резких перепадов цвета текста), **0 сокращений** (`Синхронизация`, не `Синхр.`), **плитки иконок до 3 строк по полным словам с единым авторазмером**, уникальные многоцветные иконки `--ico-*` (`16x16..1024x1024`, Закон 61, 0 дублирования), 60-120 FPS (`prefers-reduced-motion`), 9 тем ALL CAPS, 13 акцентов, 11 шрифтов, 16 языков + RTL (`auto` ОС), установщик `STORM CONNECT`, Single-Instance, корректное `[X]`, память окон, версии без `v`. Обязательна межпроектная сверка `python "F:\STORM TEAM\tools\storm_team_cli.py" audit-design --projects <DIR_A> <DIR_B>`.
4. **Синергия программ** (`F:\STORM TEAM\standards\SYNERGY_MATRIX.md`): объединяй смежные сценарии и общие библиотеки/крейты с соседними продуктами STORM вместо дублирования.
5. **3-фазный AAA-цикл с Separation of Duties**: `Phase 1: Audit & Blueprint` -> `Phase 2: Build & Integrate (AUTHOR)` -> `Phase 3: Verify & Release Gate (VERIFIER + OPS)`. Автор никогда не закрывает свой собственный тикет.
6. **Тихий фон и лимиты**: `STORM_QA_SILENT_BG=1`, `BelowNormal`, >=1 свободное ядро ЦП, только ASCII `-` (`#2093`).

## Состав совета по профильным командам

### Команда 2: Команда продюсирования, проектного и программного менеджмента (Production, TPM & Delivery)

| Agent ID | Роль (RU) | SoD | Фокус |
| :--- | :--- | :---: | :--- |
| `ps4-pkg-sender-product-manager` | Продуктовые менеджеры и владельцы продуктов | `GOVERNANCE` | `README.md, RELEASE_NOTES.md, ui/index.html, Cargo.toml (product roadmap, backlog & release scope)` |
| `ps4-pkg-sender-producer-tpm-delivery` | Продюсеры и программные менеджеры | `GOVERNANCE` | `Cargo.toml, tools/build_release.ps1, .agents/plugins/storm-team-ps4-pkg-sender/ (3-phase AAA cadence & SoD gating)` |

### Команда 4: Команда юридического сопровождения, регистрации бизнеса и комплаенса (Legal & Corporate Incorporation)

| Agent ID | Роль (RU) | SoD | Фокус |
| :--- | :--- | :---: | :--- |
| `ps4-pkg-sender-copyright-media-oss-licensing-lawyer` | Юристы по авторскому праву, СМИ, кино, архивам и лицензированию | `VERIFIER` | `Cargo.toml, tools/, README.md, android/ (third-party binary provenance, zero re-signing of external tools, OSS attribution)` |

### Команда 6: Команда технической документации, инструкций, регламентов и базы знаний (Documentation, Manuals & SOPs)

| Agent ID | Роль (RU) | SoD | Фокус |
| :--- | :--- | :---: | :--- |
| `ps4-pkg-sender-technical-writer` | Технические писатели | `AUTHOR` | `README.md, RELEASE_NOTES.md, docs/ (hygiene: zero v prefix, zero hardcoded versions in README, 16-lang notes)` |
| `ps4-pkg-sender-user-manual-helpcenter-writer` | Авторы пользовательских инструкций и руководств | `AUTHOR` | `ui/guide.js, assets/screenshots/ (interactive visual guide chapters, hotspots, guided tour across 16 languages)` |

### Команда 10: Команда разработки игровых консолей (Game Console System Engineering)

| Agent ID | Роль (RU) | SoD | Фокус |
| :--- | :--- | :---: | :--- |
| `ps4-pkg-sender-lead-system-architect` | Главный системный архитектор | `GOVERNANCE` | `src/lib.rs, src/models.rs, src/ipc/, src/services/ps4_client.rs (end-to-end PS4 LAN/PKG/Synergy architecture)` |
| `ps4-pkg-sender-console-devkit-sdk-backcompat-engineer` | Инженеры системной интеграции консолей, DevKit, SDK и аппаратной обратной совместимости | `AUTHOR` | `src/services/pkg.rs, src/services/backport.rs, src/services/ps4_tools.rs, src/services/goldhen.rs, src/services/goldhen_hub.rs (FPKG/SFO/FSELF/keystone/GoldHEN)` |

### Команда 19: Команда разработки собственных операционных систем, ядра и драйверов (Custom OS, Kernel & Drivers)

| Agent ID | Роль (RU) | SoD | Фокус |
| :--- | :--- | :---: | :--- |
| `ps4-pkg-sender-os-shell-runtime-engineer` | Разработчики графических оболочек и системных служб ОС | `AUTHOR` | `src/main.rs, src/tray.rs (Law 68 Single-Instance CLI handoff, Law 69 [X] close/tray, Law 70 window memory + Win11 Snap, tray DPI)` |

### Команда 20: Команда разработки под Windows (Legacy XP - Windows 11+) (Dedicated Windows Engineering - Legacy XP to Windows 11+)

| Agent ID | Роль (RU) | SoD | Фокус |
| :--- | :--- | :---: | :--- |
| `ps4-pkg-sender-windows-native-win32-directx-architect` | Ведущие архитекторы и разработчики Windows (Win32, COM, WinUI, DirectX 9-12) | `AUTHOR` | `src/main.rs, src/tray.rs, src/storage.rs, src/services/ps4_tools.rs (Win32, WebView2, DWM, DPAPI, exFAT USB)` |
| `ps4-pkg-sender-windows-installer-msix-services-engineer` | Инженеры системной интеграции и дистрибуции Windows (MSI/EXE/MSIX, службы, подпись) | `OPS` | `installer/StormInstaller/Program.cs, StormInstaller.csproj, app.manifest (STORM CONNECT 840x580 parity, 9 themes, 13 accents, Authenticode)` |

### Команда 21: Команда разработки под Android (Legacy - Latest и AOSP) (Dedicated Android Engineering - Legacy to Latest & AOSP)

| Agent ID | Роль (RU) | SoD | Фокус |
| :--- | :--- | :---: | :--- |
| `ps4-pkg-sender-android-kotlin-compose-ndk-vulkan-engineer` | Ведущие разработчики Android (Kotlin, Jetpack Compose, NDK/C++/JNI, Vulkan) | `AUTHOR` | `src/android.rs, android/app/src/main/java/com/storm/ps4pkgsender/ (Kotlin WebView, JNI bridge, FGS onTimeout, FileProvider, Law 69 exitApp)` |
| `ps4-pkg-sender-android-aosp-custom-rom-apk-engineer` | Инженеры AOSP, кастомных прошивок и упаковки Android (APK/AAB) | `OPS` | `android/app/build.gradle.kts, android/app/src/main/AndroidManifest.xml (NDK arm64-v8a/x86_64, APK v1/v2/v3 signing, STORM_KEYSTORE_FILE)` |

### Команда 25: Команда разработки прикладных и корпоративных систем (Application & Enterprise Software)

| Agent ID | Роль (RU) | SoD | Фокус |
| :--- | :--- | :---: | :--- |
| `ps4-pkg-sender-software-architect-tech-lead` | Архитекторы ПО и технические лиды | `GOVERNANCE` | `src/main.rs, src/web.rs, src/storage.rs, src/ipc/mod.rs (Rust core architecture, Axum/SSE, DPAPI, ecosystem_profile.json)` |
| `ps4-pkg-sender-application-systems-engineer` | Разработчики прикладных и корпоративных систем | `AUTHOR` | `src/ipc/queue.rs, src/ipc/ftp_saves.rs, src/archive/fast_extract.rs, src/services/saves.rs, src/storage.rs (queue, archives, saves, ecosystem_profile.json)` |
| `ps4-pkg-sender-client-crossplatform-engineer` | Клиентские и кроссплатформенные разработчики | `AUTHOR` | `src/lib.rs, src/web.rs, src/android.rs, ui/app.js (shared Rust HTTP/SSE core across Windows desktop and Android)` |

### Команда 26: Команда создания и дизайна сайтов (Web Design & Website Development)

| Agent ID | Роль (RU) | SoD | Фокус |
| :--- | :--- | :---: | :--- |
| `ps4-pkg-sender-frontend-layout-engineer` | Фронтенд-разработчики и верстальщики | `AUTHOR` | `ui/index.html, ui/styles.css, ui/storm_uniform_icon_grid.js, ui/app.js (HYPER COMPACT PRO + VELVET NEUMORPH + thin 1px bevels + 3-line uniform icon grid)` |

### Команда 27: Команда бэкенда, облачных сервисов, API и баз данных (Backend, Distributed Systems & DBA)

| Agent ID | Роль (RU) | SoD | Фокус |
| :--- | :--- | :---: | :--- |
| `ps4-pkg-sender-backend-netcode-distributed-engineer` | Бэкенд-, сетевые и распределенные разработчики | `AUTHOR` | `src/web.rs, src/services/http_pkg_server.rs, src/services/ps4_client.rs, src/services/ftp_client.rs (RFC 9110 Range, SSE, UDP 12814, TCP 12813/12801/12800, FTP)` |

### Команда 28: Команда оптимизации, портирования и обратной совместимости (Performance Optimization & Porting)

| Agent ID | Роль (RU) | SoD | Фокус |
| :--- | :--- | :---: | :--- |
| `ps4-pkg-sender-low-level-performance-engineer` | Инженеры низкоуровневой оптимизации | `AUTHOR` | `src/services/http_pkg_server.rs, src/archive/fast_extract.rs, src/services/pkg.rs, ui/app.js (zero-copy BytesMut, fast extraction, rAF DOM batching)` |

### Команда 29: Команда внедрения, упаковки и системной интеграции (Enterprise Deployment & Rollout)

| Agent ID | Роль (RU) | SoD | Фокус |
| :--- | :--- | :---: | :--- |
| `ps4-pkg-sender-packaging-installer-engineer` | Инженеры упаковки и дистрибуции | `OPS` | `tools/build_release.ps1, installer/StormInstaller/ (Portable ZIP, Payload.zip fail-closed validation, SHA256SUMS.txt, clean naming without v)` |

### Команда 31: Команда разработки и эксплуатации VPN, прокси и геораспределенных сервисов (VPN, Proxy & Multi-Region Access)

| Agent ID | Роль (RU) | SoD | Фокус |
| :--- | :--- | :---: | :--- |
| `ps4-pkg-sender-crossplatform-vpn-proxy-client-sdk-dev` | Разработчики клиентских VPN/прокси-приложений и встраиваемых SDK | `AUTHOR` | `src/services/cf_bypass.rs, src/services/portals.rs, src/services/rutracker.rs (DoH + TLS-Split, SOCKS5/HTTP proxy, anti-SSRF, host-bound cookies)` |
| `ps4-pkg-sender-network-resilience-loadbalance-engineer` | Инженеры производительности, отказоустойчивости и стабильности каналов | `AUTHOR` | `src/services/portals.rs, src/services/torrent_engine.rs, src/ipc/portals.rs, src/services/updater.rs (HTTP 206 segments, STORM TORRENT/qBittorrent/librqbit, retries)` |

### Команда 34: Команда облачной инфраструктуры, дата-центров, DevOps и SRE (Cloud, Data Centers, DevOps & SRE)

| Agent ID | Роль (RU) | SoD | Фокус |
| :--- | :--- | :---: | :--- |
| `ps4-pkg-sender-sre-reliability-engineer` | Инженеры надежности | `VERIFIER` | `src/ipc/, src/services/, src/main.rs, android/ (panic-free UTF-8/math, RAII temp cleanup, atomic writes, thread join, FGS timeout)` |
| `ps4-pkg-sender-devops-cicd-release-engineer` | DevOps и инженеры сборки/релизов | `OPS` | `tools/build_release.ps1, RELEASE_NOTES.md, Cargo.toml (version parity across 5 manifests, BelowNormal builds, GitHub release publishing)` |

### Команда 36: Команда кибербезопасности, криптографии, DRM и античита (Cybersecurity, AppSec & Anti-Cheat)

| Agent ID | Роль (RU) | SoD | Фокус |
| :--- | :--- | :---: | :--- |
| `ps4-pkg-sender-appsec-devsecops-engineer` | Инженеры AppSec, DevSecOps и Cloud Security | `VERIFIER` | `src/web.rs, src/storage.rs, src/services/updater.rs, src/services/cf_bypass.rs, src/services/goldhen_hub.rs (auth, SSRF, DPAPI, SHA-256/Authenticode, path traversal)` |

### Команда 48: Команда единого дизайна экосистемы, совместной работы, современных цветных иконок и текстур (Unified Ecosystem Design, Color Icons & Textures)

| Agent ID | Роль (RU) | SoD | Фокус |
| :--- | :--- | :---: | :--- |
| `ps4-pkg-sender-chief-unified-design-ecosystem-architect` | Главные архитекторы единого дизайна и визуальной экосистемы | `GOVERNANCE` | `ui/styles.css, ui/index.html, ui/app.js, installer/StormInstaller/Program.cs, .agents/storm_design_parity.json (STORM HYPER VELVET 2.0.0 SSOT)` |
| `ps4-pkg-sender-ecosystem-continuity-crossdevice-designer` | Архитекторы экосистемного взаимодействия и бесшовной связки продуктов | `AUTHOR` | `src/storage.rs, src/models.rs, src/services/torrent_engine.rs, src/services/ps4_client.rs (ecosystem_profile.json sync, STORM TORRENT & PS4 INSTALLER synergy)` |
| `ps4-pkg-sender-master-modern-fullcolor-iconographer` | Мастера современных красивых цветных иконок | `AUTHOR` | `ui/index.html, ui/app.js, ui/styles.css, assets/AppIcon.ico, assets/icon.png (Law 61 --ico-* multi-color icons dark+DAY WCAG AA, zero duplicates, zero inline linearGradient id)` |
| `ps4-pkg-sender-design-tokens-asset-consistency-auditor` | Хранители дизайн-токенов, библиотек и визуальной целостности | `VERIFIER` | `ui/styles.css, ui/index.html, ui/app.js, .agents/storm_design_parity.json (storm_team_cli.py audit-design --strict, 0 drift, 0 glare overlays)` |

### Команда 49: Команда улучшения, аудита и полировки интерфейсов (UI/UX Audit, Polish & Design Systems)

| Agent ID | Роль (RU) | SoD | Фокус |
| :--- | :--- | :---: | :--- |
| `ps4-pkg-sender-design-systems-typography-motion-engineer` | Инженеры дизайн-систем, типографики и микроанимаций UI | `GOVERNANCE` | `ui/fonts.css, ui/styles.css, assets/fonts/ (Century Gothic default, 11 fonts, 60-120 FPS GPU motion, prefers-reduced-motion)` |
| `ps4-pkg-sender-ui-ux-audit-polish-cro-designer` | Специалисты по аудиту, редизайну и полировке интерфейсов | `VERIFIER` | `ui/styles.css, ui/index.html, ui/app.js, ui/i18n.js, assets/screenshots/ (bold .hv-field-label, #ffffff harmonized jewel buttons, 0 abbreviations, 0 clipping)` |

### Команда 50: Команда QA, кроссплатформенного тестирования, совместимости и исследований (QA, Compatibility & User Research)

| Agent ID | Роль (RU) | SoD | Фокус |
| :--- | :--- | :---: | :--- |
| `ps4-pkg-sender-qa-functional-systems-tester` | Функциональные, системные, веб- и игровые QA-инженеры | `VERIFIER` | `assets/screenshots/, ui/, src/ (silent background Playwright/WebView functional & visual verification #3052)` |
| `ps4-pkg-sender-qa-automation-sdet` | Инженеры автоматизации и нагрузочного тестирования | `VERIFIER` | `tests/integration_tests.rs, tools/build_release.ps1 (cargo test, node --check, 16-lang parity, STORM UI standard unittest suite)` |

### Команда 65: Команда локализации и интернационализации игр, ПО, сайтов и медиа (Localization & I18n)

| Agent ID | Роль (RU) | SoD | Фокус |
| :--- | :--- | :---: | :--- |
| `ps4-pkg-sender-i18n-l10n-cat-engineer` | Инженеры интернационализации, локализации и CAT/TMS | `AUTHOR` | `ui/i18n.js, ui/guide.js, src/tray.rs (16 native alphabetical languages, default auto OS locale, RTL ar/ur, CLDR plurals, dd.MM.yyyy HH:mm)` |
| `ps4-pkg-sender-lqa-lead-tester` | Тестировщики и лиды локализации | `VERIFIER` | `ui/i18n.js, ui/guide.js, README.md, RELEASE_NOTES.md (16x keys parity, zero abbreviations, Sentence case, zero forbidden dashes #2093)` |

### Команда 95: Команда лаборатории доступности и ассистивных технологий (Accessibility & Assistive Tech Lab)

| Agent ID | Роль (RU) | SoD | Фокус |
| :--- | :--- | :---: | :--- |
| `ps4-pkg-sender-a11y-digital-architect` | Специалисты по цифровой доступности игр, ОС, книг, журналов и веба | `GOVERNANCE` | `ui/styles.css, ui/index.html, ui/app.js, ui/i18n.js (WCAG AA >=4.5:1, keyboard focus, RTL ar/ur, reduced motion)` |

## Протокол запуска
- Вызывай профильных агентов через `invoke_subagent` (`Model="flash"` для сбора фактов и аудита) или параллельно через `run_workflow`.
- Все фокусные пути и зоны владения зафиксированы по реальным модулям проекта с нулевым пересечением AUTHOR-областей.
- Проверяй валидность плагина командой: `python "F:\STORM TEAM\tools\storm_team_cli.py" validate --target "<PLUGIN_DIR>"`.
