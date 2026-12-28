---
name: storm-team-ps4-pkg-sender
description: ALWAYS-ON проектный AAA-совет STORM TEAM v7.0 (G-STORM-TEAM-ALWAYS-ON, G-ZERO-DROPPED-FINDINGS) для STORM PS4 PKG SENDER (35 Master/Principal/Tier-1 специалистов, Rust-First по подтверждению, утвержденный дизайн STORM HYPER VELVET 2.0.0 + межпроектная сверка audit-design, 3-фазный цикл Audit->Build->Verify).
---

# STORM TEAM Project Council: STORM PS4 PKG SENDER (35 специалистов, Tier-1)

> **СТАНДАРТ КОМАНДЫ (`G-STORM-TEAM-ALWAYS-ON` / `G-ZERO-DROPPED-FINDINGS`)**: Все специалисты во всех 97 отдельных профильных командах (11 дивизионов) соответствуют исключительно высочайшему профессиональному уровню (Master / Principal / Tier-1), обладают безупречной репутацией, глубокой экспертизой, культурой речи и способностью выдавать результат мирового класса.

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

<!-- STORM_INOCULATION_START -->
## Активный реестр нулевого повтора ошибок (`G-ZERO-REPEAT-ERRORS`, epoch=15)
- **Безусловное Always-On подключение (`G-STORM-TEAM-ALWAYS-ON`) и 0 пропущенных находок (`G-ZERO-DROPPED-FINDINGS`)**: совет подключается при КАЖДЫХ изменениях; 100% находок `P0/P1/P2` закрываются и сверяются `verify-ledger --strict`.
- **Автономный цикл самопроверки (`G-AUTONOMOUS-SELF-VERIFY-LOOP`)**: до показа результата пользователю ОБЯЗАТЕЛЕН цикл `AUTHOR -> независимый VERIFIER -> verify-release --strict -> исправление -> повторная проверка` до `0 P0 / 0 P1 / 0 P2`.
- **Жесткий предрелизный гейт (`G-PRE-DELIVERY-HARD-GATE`)**: `python "F:\STORM TEAM\tools\storm_team_cli.py" verify-release --project-dir "<PROJECT_DIR>" [--ui-target "<URL_OR_HTML>"] [--test-cmd "<CMD>"] --strict`.
- **Запрет повтора исторических ошибок (обязательный чек-лист для каждого `AUTHOR` и `VERIFIER`)**:
  - `DEF-001` (`P0`, Law 71, `DRAG_DROP_PROMPT_WITHOUT_HANDLER`): Dead Drag-and-Drop prompt without working desktop/UIPI drop pipeline - Never display Drag-and-Drop invitation text without an end-to-end verified drop pipeline (standard + elevated UIPI + Leave/Drop overlay cleanup) or replace with honest 'Выберите файл'.
  - `DEF-002` (`P1`, Law 74 / Law 61, `MONOCHROME_UI_ICONS_VIOLATION`): Dropped P1/P2 specialist findings and monochrome SVG icon blind spot (P1-023 class) - Capture 100% of P0/P1/P2 audit findings via init-ledger, close 100% in Phase 2, require independent VERIFIER sign-off (verified_by != fixed_by), pass verify-ledger --strict, and enforce var(--ico-*) full-color SVGs.
  - `DEF-003` (`P0`, Law 72, `CHECKBOX_SHAPE_DRIFT_VIOLATION`): Drifted checkboxes, native scrollbars, and unbordered/uncentered tables - Enforce 1-to-1 STORM control parity across checkboxes, switches, radios, selects, sliders, both V+H scrollbars with themed corner, and gridlined tables with centered bold headers.
  - `DEF-004` (`P0`, Law 73, `BLOCK_OVERLAP_COLLISION`): Overlapping/zero-gap blocks, clipped panels, and corrupted Cyrillic font decode - Maintain >=6-10px inter-block clearance and run silent headless storm_ui_runtime_audit.py (--strict) checking DOM overlaps, zero-gaps, viewport/container clipping, and Cyrillic decode sanity.
  - `DEF-005` (`P0`, Law 75, `CARD_ERGONOMICS_VIOLATION`): Cramped fixed sidebar and card text-on-badge or button clipping collisions - Require comfortable desktop sidebar (>=224-272px) with bounded drag .sidebar-resizer + dblclick reset and organic card tiers verified live via storm_ui_runtime_audit.py.
  - `DEF-006` (`P0`, Law 76, `EXTERNAL_CDN_SCRIPT_DEPENDENCY`): Offline external CDN failure, middot leakage, capsule bloat, and indistinct light themes - Guarantee 100% offline self-contained assets (0 failed network requests, 0 console errors), 0 U+00B7 middots, <=8px UI radii, pure #000000/#ffffff Century Gothic contrast, and >=30 RGB separation across DAY/DREAM/CITY.
  - `DEF-007` (`P0`, Law 76, `COLLAPSED_SIDEBAR_CONTAINMENT_VIOLATION`): Collapsed icon-only sidebar chopped brand, glued label+value, button text bleed, and sidebar scrollbar - Enforce overflow-x:hidden and hide all non-icon brand/theme/status/button labels in collapsed sidebars (<=68px), check Range.getBoundingClientRect() text bleed on every button page-wide, and auto-probe collapsed state in headless Edge.
  - `DEF-008` (`P0`, Law 76, `UI_MATRIX_EXHAUSTIVE_SWEEP_VIOLATION`): Single-state happy-path QA missing mobile 390px overflow, alternate tab breaks, and ragged button grids - Run storm_ui_runtime_audit.py audit-matrix --strict across Desktop Expanded, Desktop Collapsed, clickable Tabs, Light+Dark Themes, and Mobile 390x844 with 0 console/network/overflow/geometry errors and SHA-256 visual proof screenshots.
  - `DEF-009` (`P0`, Law 76, `POPOVER_OCCLUDED_BY_FOREIGN_ELEMENT`): Dropdown or popover menu sliced or occluded by sibling toolbar/chip stacking context - Keep sticky header/filter toolbars strictly above sibling workspace shells (z-index >= 900) and open dropdowns/popovers at z-index >= 9500 (or body-portaled), verified live via elementFromPoint grid hit-testing in storm_ui_runtime_audit.py.
  - `DEF-010` (`P0`, Law 76, `EXCESSIVE_PILL_RADIUS_VIOLATION`): Bright solid selection drowning icons, selection/focus outline clipping, capsule pill radius >6px/>8px, fake web Snap Layouts, duplicate Settings/About, and unrequested gimmicks - Use soft translucent accent tint (color-mix 12% / rgba 0.12) + 1.5px solid var(--accent) + #000000/#ffffff text for all active selections (icons 100% visible, >=3-4px inner buffer so focus/selection borders never clip), enforce <=6px max radius on buttons/badges/chips/filters and <=8px on panels/modals (ban 999px/14px..24px/50% on rectangles), restrict window controls and Windows 11 Snap strictly to native desktop maximize buttons (never websites), keep Big Picture/Eco-Shader/UI Sound/decorative 3D PBR opt-in disabled by default, and never duplicate Settings/About modal triggers.
  - `DEF-011` (`P0`, Law 76, `HORIZONTAL_PAGE_OVERFLOW`): Mobile 390x844 table horizontal scroll, tabs/KPI edge overflow, text clipping, and bottom-nav overlap on pagination - Enforce 0px horizontal scroll on 390x844 (switch tables to responsive card/stacked layout on narrow screens), contain all tabs/KPI grids within 100% viewport width without text clipping, and add >=64px bottom clearance above mobile bottom navigation so pagination and actions are never overlapped.
  - `DEF-012` (`P0`, Law 76, `AMBIGUOUS_INLINE_TOGGLE_ROW_VIOLATION`): Chaotic ragged option button rows, unnecessary background canvas shaders, ambiguous inline multi-toggle rows, and redundant website footers - Use equal-column CSS Grids (.hyp-option-grid repeat(N, minmax(0, 1fr))) for all option button groups, remove background canvas shaders / Eco-shader / UI micro-sounds by default, wrap every toggle switch in its own bordered card (.hyp-switch-card with clear title + description + right-aligned switch), and remove redundant web page footers while keeping a clean ergonomic pagination bar.
  - `DEF-013` (`P0`, Law 76 + Ecosystem Unification Section 5, `ECOSYSTEM_PROFILE_EXPLICIT_USER_ONLY_AND_PURE_STORM_HUB`): Silent background ecosystem_profile.json theme hijack and non-STORM apps inside STORM Ecosystem Hub - Write ecosystem_profile.json ONLY on explicit user appearance changes stamped with change_source=user_appearance and monotonic appearance_rev; ignore non-user/background overwrites in startup and live watchers; restrict STORM Ecosystem Hub strictly to STORM apps with version-stripped titles and unique multicolor var(--ico-*) SVG icons
  - `DEF-014` (`P0`, Law 11 + Law 70 + Law 76, `WINDOW_CONTROLS_SNAP_AND_MODE_EXIT_VIOLATION`): Compact mode exit button hidden by narrow media query, unframed window controls, and missing Win11 Snap Layouts HTMAXBUTTON - Never hide active mode-exit controls like #btnCompact at narrow widths; style Minimize/Maximize/Close identically 1-to-1 across all STORM desktop apps (34x28px / 28x26px compact, 6px radius, 1px bevel border + inner highlight, left divider, accent hover/snap-hover, crimson Close gradient, dynamic Maximize/Restore SVG); wire native Win11 Snap Layouts (min_inner_size <= 500px, app-region: drag on #btnWinMax when no modal open, in-process child HTTRANSPARENT pass-through, top-level WM_NCHITTEST -> HTMAXBUTTON + non-client hover/press/toggle sync)
  - `DEF-015` (`P0`, Law 70, `WEBVIEW2_SNAP_APP_REGION_HTTRANSPARENT_TRAP`): WebView2 Snap Layouts broken by app-region drag and HTTRANSPARENT child subclassing - For WebView2/tao/wry frameless windows, never put app-region: drag on #btnWinMax and never return HTTRANSPARENT from WebView2 child HWNDs; create a direct transparent native WS_CHILD overlay (dwExStyle=0 without WS_EX_TRANSPARENT, NULL_BRUSH, WM_ERASEBKGND=1, WM_PAINT=BeginPaint/EndPaint, HWND_TOP, WM_NCHITTEST=HTMAXBUTTON, WM_SETCURSOR=IDC_HAND, SW_HIDE on modals) and verify live Z-order, ChildWindowFromPointEx, WM_NCHITTEST==9, and PrintWindow pixels
<!-- STORM_INOCULATION_END -->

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

### Расширенный пул независимых верификаторов (v8.1.0)
- `ps4-pkg-sender-independent-pixel-screenshot-verifier` (`VERIFIER` - expanded independent QA & verification bench)
- `ps4-pkg-sender-independent-redteam-defect-hunter` (`VERIFIER` - expanded independent QA & verification bench)

### Расширенный пул независимых верификаторов (v8.1.0)
- `ps4-pkg-sender-qa-exploratory-edge-case-tester` (`VERIFIER` - expanded independent QA & verification bench)
- `ps4-pkg-sender-live-visual-matrix-geometry-verifier` (`VERIFIER` - expanded independent QA & verification bench)

### Расширенный пул независимых верификаторов (v8.1.0)
- `ps4-pkg-sender-independent-security-appsec-verifier` (`VERIFIER` - expanded independent QA & verification bench)
- `ps4-pkg-sender-independent-release-veto-ombudsman` (`VERIFIER` - expanded independent QA & verification bench)
