> 💡 **Релиз 2.6.0** - *Внедрение штатного клиента PS4 и PS4 Pro Remote Play по локальной сети (обнаружение, пробуждение, сопряжение по PIN, аппаратное декодирование H.264/Opus через WebCodecs, геймпад 125 Гц, полноэкранный режим Alt+Enter и сенсорный оверлей DualShock 4), менеджер в 1 клик фонового демона storm_bg_daemon.prx для приема PKG по порту 12813 во время игры, расширенный каталог из 11+ официальных плагинов GoldHEN с автозаписью в plugins.ini, отображение реальных названий игр с TTL-кэшированием GoldHEN Hub, адаптивная сетка карточек на всю высоту, кэш вкладок, content-visibility и поиск с задержкой ввода, а также обновление дизайн-системы до STORM MONOLITH с управлением матовым стеклом, сеткой точек и 16-язычной локализацией.*

---

<details>
<summary><b>Deutsch</b></summary>

### Wichtige Änderungen und Verbesserungen

- **PS4 und PS4 Pro Remote Play (LAN)**: Lokale Konsolensuche und Aufwecken aus dem Ruhemodus (`UDP 987`), Standard-PIN-Kopplung mit deiner PSN Account ID (`UDP/TCP 9295`, DPAPI-Schutz und Maskierung in Snapshots), verschlüsselte `Takion v9`-Übertragung (`UDP 9296`, RP-Crypt AES-128-CFB128, GKCrypt AES-128-ECB + 16B-IV AES-128-GMAC, secp256k1 ECDH), WebCodecs `H.264`/`Opus` + `WebAudio`, Live-Telemetrie-HUD, Screenshots, 125-Hz-Gamepad mit Vibration, Tastatursteuerung und konfigurierbares DualShock-4-Touch-Overlay samt Android-Querformat- und Bildschirmschutzmodus.
- **GoldHEN Hub, PRX-Daemon und Plugins**: Echte Spieltitel über `json.txt`/`shn.txt`, XML `<Metadata Title>` und Sony PS4 TMDB2 mit TTL-Cache, 1-Klick-Manager für `storm_bg_daemon.prx` (`[NPXS20001]` `SceShellUI` / `[default]` auf `:12813` während laufender Spiele) sowie 11+ offizielle GoldHEN-Plugins (`game_patch`, `afr`, `gamepad_helper`, `fliprate_remover`, `no_share_watermark`, `button_swap`, `frame_limit`, `force_1080p_display`, `force_30_fps`, `frametime_logger`, `plugin_loader`) mit automatischer `plugins.ini`-Eintragung.
- **UI/UX, Leistung und Lokalisierung**: Adaptives Vollhöhen-Kartenraster (`--grid-cover-h`), Multi-Tab-Caching, `content-visibility`, entprellte Suche, `STORM MONOLITH` (Glasunschärfe, 22x22-Punktraster, 13 Themes, 13 Akzente, 11 Schriftarten), Remote-Play-Vollbild per `Alt+Enter`, entfernte doppelte `#btnRtAuth`, Abstände `>= 6px`, `--ico-*`-SVG-Icons und +11 neue PRX-Keys in allen 16 Sprachen.

</details>

<details>
<summary><b>English</b></summary>

### Key changes and improvements

- **PS4 and PS4 Pro Remote Play (LAN)**: Added pure-Rust local console discovery and Rest Mode wakeup (`UDP 987`), standard 8-digit PIN pairing with user-supplied PSN Account ID (`UDP/TCP 9295`, DPAPI encrypted storage and masked snapshots), `Takion v9` streaming (`UDP 9296`, `k256` secp256k1 ECDH, RP-Crypt AES-128-CFB128, GKCrypt AES-128-ECB + 16B-IV AES-128-GMAC), authenticated binary WebSocket `/api/remoteplay/ws`, hardware WebCodecs `H.264`/`Opus` + `WebAudio` playback, live HUD (FPS/bitrate/resolution/loss), screenshots, 125 Hz Gamepad API + dual-rumble + keyboard input, and an LTR-locked customizable DualShock 4 multi-touch overlay with Android WebView landscape/keep-screen-on and gamepad-B guards.
- **GoldHEN Hub, PRX Daemon, and Plugins**: Replaced repeated `CUSA` IDs with full game titles via `json.txt`/`shn.txt`, Patch XML `<Metadata Title>`, and TTL-cached Sony PS4 TMDB2 lookups; added a 1-click `storm_bg_daemon.prx` manager (`[NPXS20001]` `SceShellUI` / `[default]` on `:12813` while games run) and an expanded 11+ official GoldHEN plugins catalog (`game_patch`, `afr`, `gamepad_helper`, `fliprate_remover`, `no_share_watermark`, `button_swap`, `frame_limit`, `force_1080p_display`, `force_30_fps`, `frametime_logger`, `plugin_loader`) with automatic `plugins.ini` registration.
- **UI/UX, Performance, and 16-Language Parity**: Adaptive full-height card grid (`--grid-cover-h`), multi-tab state caching, `content-visibility` rendering, debounced search, `STORM MONOLITH` appearance controls (glass blur, 22x22 px dot-grid, 13 themes, 13 accents, 11 fonts), `Alt+Enter` Remote Play fullscreen, removed duplicate `#btnRtAuth`, Law 73 gaps `>= 6px`, `--ico-*` SVG tokens, and 11 new PRX localization keys across all 16 languages.

</details>

<details>
<summary><b>Español</b></summary>

### Cambios clave y mejoras

- **PS4 y PS4 Pro Remote Play (LAN)**: Búsqueda y activación local (`UDP 987`), vinculación estándar por PIN de 8 dígitos con tu PSN Account ID (`UDP/TCP 9295`, cifrado DPAPI), transmisión `Takion v9` (`UDP 9296`), decodificación por hardware `H.264`/`Opus` con `WebCodecs` + `WebAudio`, telemetría en vivo, capturas, mando a 125 Hz con vibración, teclado y panel táctil DualShock 4 configurable con modo horizontal en Android.
- **GoldHEN Hub, demonio PRX y plugins**: Títulos completos mediante `json.txt`/`shn.txt`, XML `<Metadata Title>` y Sony PS4 TMDB2 con caché TTL; gestor en 1 clic para `storm_bg_daemon.prx` (`[NPXS20001]` `SceShellUI` / `[default]` en `:12813` durante el juego) y catálogo ampliado de 11+ plugins oficiales con registro automático en `plugins.ini`.
- **UI/UX, rendimiento y 16 idiomas**: Cuadrícula adaptativa a altura completa, caché multipestaña, `content-visibility`, búsqueda con retardo antirrebote, controles `STORM MONOLITH` (desenfoque y rejilla de puntos), pantalla completa `Alt+Enter` en Remote Play y 11 nuevas claves PRX en los 16 idiomas.

</details>

<details>
<summary><b>Français</b></summary>

### Changements clés et améliorations

- **Lecture à distance PS4 et PS4 Pro (LAN)**: Découverte locale et réveil (`UDP 987`), association standard par code PIN avec votre PSN Account ID (`UDP/TCP 9295`, protection DPAPI), flux `Takion v9` (`UDP 9296`), décodage matériel WebCodecs `H.264`/`Opus` + `WebAudio`, HUD télémétrie, captures d'écran, manette 125 Hz avec vibrations, clavier et superposition tactile DualShock 4 adaptée à Android.
- **GoldHEN Hub, démon PRX et plugins**: Vrais titres issus de `json.txt`/`shn.txt`, `<Metadata Title>` et Sony PS4 TMDB2 avec cache TTL; gestionnaire en 1 clic pour `storm_bg_daemon.prx` (`[NPXS20001]` `SceShellUI` / `[default]` sur `:12813` en cours de jeu) et catalogue de 11+ plugins officiels avec inscription auto dans `plugins.ini`.
- **Interface, performance et 16 langues**: Grille adaptative pleine hauteur, cache multi-onglets, `content-visibility`, recherche avec temporisation, contrôles `STORM MONOLITH` (flou de verre, grille de points), plein écran `Alt+Enter` en Lecture à distance et 11 nouvelles clés PRX sur les 16 langues.

</details>

<details>
<summary><b>Italiano</b></summary>

### Modifiche principali e miglioramenti

- **Riproduzione remota PS4 e PS4 Pro (LAN)**: Ricerca locale e risveglio (`UDP 987`), associazione standard con PIN a 8 cifre e PSN Account ID (`UDP/TCP 9295`, protezione DPAPI), streaming `Takion v9` (`UDP 9296`), decodifica hardware `WebCodecs` `H.264`/`Opus` + `WebAudio`, HUD telemetria, istantanee, controller 125 Hz con vibrazione, tastiera e comandi touch DualShock 4 con orientamento orizzontale su Android.
- **GoldHEN Hub, demone PRX e plugin**: Titoli completi tramite `json.txt`/`shn.txt`, XML `<Metadata Title>` e Sony PS4 TMDB2 con cache TTL; gestore in 1 clic per `storm_bg_daemon.prx` (`[NPXS20001]` `SceShellUI` / `[default]` su `:12813` in gioco) e catalogo di 11+ plugin ufficiali con registrazione automatica in `plugins.ini`.
- **UI/UX, prestazioni e 16 lingue**: Griglia adattiva a tutta altezza, cache multi-scheda, `content-visibility`, ricerca con ritardo ottimizzato, controlli `STORM MONOLITH` (sfocatura vetro e griglia a punti), schermo intero `Alt+Enter` in Riproduzione remota e 11 nuove chiavi PRX nelle 16 lingue.

</details>

<details>
<summary><b>Português (Brasil)</b></summary>

### Principais alterações e melhorias

- **Uso remoto PS4 e PS4 Pro (LAN)**: Descoberta e ativação local (`UDP 987`), pareamento padrão por PIN de 8 dígitos com PSN Account ID (`UDP/TCP 9295`, proteção DPAPI), transmissão `Takion v9` (`UDP 9296`), decodificação por hardware `WebCodecs` `H.264`/`Opus` + `WebAudio`, HUD ao vivo, capturas, controle a 125 Hz com vibração, teclado e controles táteis DualShock 4 com suporte paisagem no Android.
- **GoldHEN Hub, daemon PRX e plugins**: Títulos completos via `json.txt`/`shn.txt`, XML `<Metadata Title>` e Sony PS4 TMDB2 com cache TTL; gerenciador em 1 clique do `storm_bg_daemon.prx` (`[NPXS20001]` `SceShellUI` / `[default]` em `:12813` durante jogos) e catálogo com 11+ plugins oficiais registrados automaticamente no `plugins.ini`.
- **UI/UX, desempenho e 16 idiomas**: Grade adaptativa de altura total, cache de múltiplas abas, `content-visibility`, busca com atraso inteligente, ajustes `STORM MONOLITH` (desfoque e grade de pontos), tela cheia `Alt+Enter` no Uso remoto e 11 novas chaves PRX nos 16 idiomas.

</details>

<details>
<summary><b>Tiếng Việt</b></summary>

### Thay đổi và cải tiến chính

- **PS4 và PS4 Pro Remote Play (LAN)**: Tìm kiếm và đánh thức qua mạng nội bộ (`UDP 987`), ghép nối mã PIN tiêu chuẩn với PSN Account ID (`UDP/TCP 9295`, bảo vệ DPAPI), truyền phát `Takion v9` (`UDP 9296`), giải mã phần cứng `WebCodecs` `H.264`/`Opus` + `WebAudio`, HUD thông số, chụp màn hình, tay cầm 125 Hz, bàn phím và phím cảm ứng DualShock 4 cho Android.
- **GoldHEN Hub, daemon PRX và plugin**: Tên game đầy đủ từ `json.txt`/`shn.txt`, XML `<Metadata Title>` và Sony PS4 TMDB2 có bộ nhớ đệm TTL; trình quản lý 1 chạm cho `storm_bg_daemon.prx` (`[NPXS20001]` `SceShellUI` / `[default]` trên cổng `:12813` khi đang chơi) và danh mục 11+ plugin chính thức tự ghi vào `plugins.ini`.
- **Giao diện, hiệu năng và 16 ngôn ngữ**: Lưới thẻ thích ứng toàn chiều cao, bộ nhớ đệm đa tab, `content-visibility`, tìm kiếm có trễ chống dội, tùy chỉnh `STORM MONOLITH` (làm mờ kính, lưới chấm), toàn màn hình `Alt+Enter` cho Remote Play và 11 khóa PRX mới trên cả 16 ngôn ngữ.

</details>

<details>
<summary><b>Беларуская</b></summary>

### Ключавыя змены і паляпшэнні

- **Дыстанцыйная гульня PS4 і PS4 Pro Remote Play (LAN)**: Пошук і абуджэнне кансолі ў лакальнай сетцы (`UDP 987`), штатнае спалучэнне па 8-значнаму PIN-коду з PSN Account ID (`UDP/TCP 9295`, абарона DPAPI), трансляцыя `Takion v9` (`UDP 9296`), апаратнае дэкадаванне `WebCodecs` `H.264`/`Opus` + `WebAudio`, тэлеметрыя, здымкі экрана, геймпад 125 Гц з вібрацыяй, клавіятура і наладжвальны сэнсарны оверлей DualShock 4.
- **GoldHEN Hub, PRX-дэман і плагіны**: Поўныя назвы гульняў праз `json.txt`/`shn.txt`, XML `<Metadata Title>` і Sony PS4 TMDB2 з TTL-кэшаваннем, менеджар у 1 клік для `storm_bg_daemon.prx` (`[NPXS20001]` `SceShellUI` / `[default]` на `:12813` падчас гульні) і пашыраны каталог з 11+ афіцыйных плагінаў з аўтазапісам у `plugins.ini`.
- **Інтэрфейс, хуткасць і 16 моў**: Адаптыўная сетка на ўсю вышыню, кэш укладак, `content-visibility`, пошук з затрымкай уводу, налады `STORM MONOLITH` (размыццё шкла, кропкавая сетка), поўны экран `Alt+Enter` у Remote Play і 11 новых PRX-ключоў ва ўсіх 16 мовах.

</details>

<details>
<summary><b>Русский</b></summary>

### Ключевые изменения и улучшения

- **Штатный клиент PS4 и PS4 Pro Remote Play (локальная сеть)**:
  - Реализован чистый Rust-стек стандартного протокола PS4 Remote Play: поиск и пробуждение консоли из режима покоя (`UDP 987`), штатное 8-значное сопряжение по PIN-коду с вашим `PSN Account ID` (`UDP/TCP 9295`, автофолбэк `PS4_10 -> PS4_9`), хранение ключей профилей под защитой DPAPI и их маскировка в снимках состояния.
  - Реализован потоковый движок `Takion v9` (`UDP 9296`) с ECDH `secp256k1` (`k256`), RP-Crypt AES-128-CFB128, GKCrypt AES-128-ECB и 16-байтным IV AES-128-GMAC, сборкой видеопотока H.264 с автовосстановлением кадров (`CORRUPTFRAME` / `IDRREQUEST`) и аудиопотока Opus, а также защищенным бинарным WebSocket `/api/remoteplay/ws`.
  - В интерфейсе добавлена вкладка **Трансляция PS4** с аппаратным декодированием `WebCodecs` (`VideoDecoder` с `prefer-hardware` и `optimizeForLatency` + `AudioDecoder` через `WebAudio`), живым HUD телеметрии (FPS, битрейт, разрешение, потери), снимками экрана, управлением с геймпада (125 Гц и виброотдача) и клавиатуры, а также настраиваемым мобильным сенсорным оверлеем DualShock 4 (включая тачпад `1920x942`, фиксацию физического LTR-расположения в RTL-языках, удержание экрана и альбомный режим Android).
- **GoldHEN Hub, фоновый демон PRX и плагины**:
  - В таблице «Патчи, config и плагины» выводятся реальные названия игр из индексов `json.txt` и `shn.txt`, тегов `<Metadata Title>` в XML и справочника Sony PS4 TMDB2 с TTL-кэшированием каталога GoldHEN Hub.
  - Добавлен менеджер в 1 клик для `storm_bg_daemon.prx` (установка, обновление, включение и выключение в `plugins.ini` под `[NPXS20001]` `SceShellUI` или `[default]` для приема PKG по порту `:12813` прямо во время другой запущенной игры) и расширенный каталог из 11+ официальных плагинов GoldHEN (`game_patch`, `afr`, `gamepad_helper`, `fliprate_remover`, `no_share_watermark`, `button_swap`, `frame_limit`, `force_1080p_display`, `force_30_fps`, `frametime_logger`, `plugin_loader`) с автоматической регистрацией в `plugins.ini`.
- **Интерфейс, производительность и локализация `STORM MONOLITH`**:
  - Адаптивная сетка карточек на всю высоту (`--grid-cover-h`, `getGridPageSize()`, `ResizeObserver`), многовкладочное кэширование без лишних перезагрузок, `content-visibility` для быстрой отрисовки длинных списков, поиск с задержкой ввода и полноэкранный режим Remote Play по `Alt+Enter`.
  - Внедрена дизайн-система **STORM MONOLITH**: управление размытием матового стекла и оптической сеткой точек `22x22 px`, 13 канонических тем (`STORM DAY` по умолчанию) с синхронизацией палитры в трее Windows, изменяемый сайдбар (`224-420px`) и мобильные карточные таблицы без горизонтальной прокрутки.
  - Закрыты все замечания совета STORM TEAM: отступы `>= 6px` (Закон 73), многоцветные SVG-иконки `--ico-*` (Закон 61/74), добавлены все 11 PRX-ключей локализации во все 16 языков (692 ключа в каждом пакете) и актуализирована интерактивная инструкция.

</details>

<details>
<summary><b>Українська</b></summary>

### Ключові зміни та покращення

- **Дистанційна гра PS4 та PS4 Pro Remote Play (LAN)**: Пошук і пробудження консолі (`UDP 987`), штатне сполучення за 8-значним PIN-кодом і PSN Account ID (`UDP/TCP 9295`, захист DPAPI), трансляція `Takion v9` (`UDP 9296`), апаратне декодування `WebCodecs` `H.264`/`Opus` + `WebAudio`, живий HUD, знімки екрана, геймпад 125 Гц із вібрацією, клавіатура і мобільний сенсорний оверлей DualShock 4.
- **GoldHEN Hub, PRX-демон і плагіни**: Повні назви ігор через `json.txt`/`shn.txt`, XML `<Metadata Title>` і Sony PS4 TMDB2 із TTL-кешем, менеджер в 1 клік для `storm_bg_daemon.prx` (`[NPXS20001]` `SceShellUI` / `[default]` на `:12813` під час гри) і каталог із 11+ офіційних плагінів з автозаписом у `plugins.ini`.
- **Інтерфейс, швидкодія та 16 мов**: Адаптивна сітка на всю висоту, кеш вкладок, `content-visibility`, пошук із затримкою введення, налаштування `STORM MONOLITH` (розмиття скла, сітка точок), повний екран `Alt+Enter` у Remote Play і 11 нових PRX-ключів у всіх 16 мовах.

</details>

<details>
<summary><b>اردو</b></summary>

### اہم تبدیلیاں اور بہتریاں

- **PS4 اور PS4 Pro ریموٹ پلے (مقامی نیٹ ورک)**: `UDP 987` تلاش اور جگانا، 8 ہندسوں کے PIN اور PSN Account ID سے جوڑنا (`UDP/TCP 9295`، DPAPI تحفظ)، `Takion v9` اسٹریمنگ (`UDP 9296`)، ہارڈویئر `WebCodecs` `H.264`/`Opus` + `WebAudio`، ٹیلی میٹری، اسکرین شاٹس، گیم پیڈ (125 Hz) اور موبائل DualShock 4 ٹچ کنٹرول۔
- **GoldHEN Hub، PRX ڈیمون اور پلگ انز**: `json.txt`/`shn.txt`، XML `<Metadata Title>` اور TTL کیچ کے ساتھ Sony PS4 TMDB2 سے مکمل نام؛ گیم کے دوران `:12813` پر PKG وصول کرنے کے لیے `storm_bg_daemon.prx` (`[NPXS20001]` `SceShellUI` / `[default]`) کا ایک کلک مینیجر اور `plugins.ini` میں آٹو رجسٹریشن کے ساتھ 11+ سرکاری پلگ انز۔
- **انٹرفیس، کارکردگی اور 16 زبانیں**: پوری اونچائی کا ایڈاپٹیو کارڈ گرڈ، ملٹی ٹیب کیچنگ، `content-visibility`، تاخیری فلٹرنگ کے ساتھ تلاش، `STORM MONOLITH` (گلاس بلر اور ڈاٹ گرڈ)، `Alt+Enter` فل اسکرین ریموٹ پلے اور تمام 16 زبانوں میں 11 نئی PRX کلیدیں۔

</details>

<details>
<summary><b>العربية</b></summary>

### التغييرات والتحسينات الرئيسية

- **اللعب عن بعد PS4 و PS4 Pro (الشبكة المحلية)**: البحث والإيقاظ (`UDP 987`)، الاقتران القياسي برمز PIN ومعرف PSN Account ID (`UDP/TCP 9295` بحماية DPAPI)، بث `Takion v9` (`UDP 9296`)، فك التشفير العتادي `WebCodecs` `H.264`/`Opus` + `WebAudio`، لوحة القياسات، اللقطات، يد التحكم بتردد 125 هرتز ولوحة لمس DualShock 4 القابلة للتخصيص.
- **GoldHEN Hub والخدمة الخلفية PRX والإضافات**: عرض الأسماء الكاملة للألعاب عبر `json.txt`/`shn.txt` و XML `<Metadata Title>` و Sony PS4 TMDB2 مع ذاكرة TTL، ومدير بنقرة واحدة لـ `storm_bg_daemon.prx` (`[NPXS20001]` `SceShellUI` / `[default]` على المنفذ `:12813` أثناء اللعب) وكتالوج موسع يضم 11+ إضافة رسمية مع التسجيل التلقائي في `plugins.ini`.
- **الواجهة والأداء و 16 لغة**: شبكة بطاقات متكيفة بكامل الارتفاع، وتخزين مؤقت متعدد التبويبات، و `content-visibility`، وبحث مؤقت لتقليل التكرار، وضوابط `STORM MONOLITH` (ضبابية الزجاج وشبكة النقاط)، ووضع ملء الشاشة `Alt+Enter` في اللعب عن بعد و 11 مفتاحا جديدا لـ PRX في جميع اللغات الـ 16.

</details>

<details>
<summary><b>हिन्दी</b></summary>

### मुख्य बदलाव और सुधार

- **PS4 और PS4 Pro रिमोट प्ले (LAN)**: लोकल नेटवर्क खोज और वेकअप (`UDP 987`), 8-अंकीय PIN और PSN Account ID पेयरिंग (`UDP/TCP 9295`, DPAPI सुरक्षा), `Takion v9` स्ट्रीमिंग (`UDP 9296`), हार्डवेयर `WebCodecs` `H.264`/`Opus` + `WebAudio`, लाइव टेलीमेट्री HUD, स्क्रीनशॉट, 125 Hz गेमपैड और कस्टमाइज़ेबल DualShock 4 टच ओवरले।
- **GoldHEN Hub, PRX डेमन और प्लगइन**: `json.txt`/`shn.txt`, XML `<Metadata Title>` और TTL कैश के साथ Sony PS4 TMDB2 से सही नाम; गेम चलते समय `:12813` पर PKG पाने के लिए `storm_bg_daemon.prx` (`[NPXS20001]` `SceShellUI` / `[default]`) का 1-क्लिक मैनेजर और `plugins.ini` ऑटो-पंजीकरण के साथ 11+ आधिकारिक प्लगइन।
- **UI/UX, प्रदर्शन और 16 भाषाएं**: पूर्ण ऊंचाई एडाप्टिव कार्ड ग्रिड, मल्टी-टैब कैशिंग, `content-visibility`, विलंब-नियंत्रित खोज, `STORM MONOLITH` (ग्लास ब्लर व डॉट ग्रिड), `Alt+Enter` फ़ुलस्क्रीन रिमोट प्ले और सभी 16 भाषाओं में 11 नई PRX कुंजियां।

</details>

<details>
<summary><b>বাংলা</b></summary>

### মূল পরিবর্তন ও উন্নতি

- **PS4 এবং PS4 Pro রিমোট প্লে (LAN)**: লোকাল ডিসকভারি ও ওয়েকআপ (`UDP 987`), 8-অঙ্কের PIN ও PSN Account ID পেয়ারিং (`UDP/TCP 9295`, DPAPI সুরক্ষা), `Takion v9` স্ট্রিমিং (`UDP 9296`), হার্ডওয়্যার `WebCodecs` `H.264`/`Opus` + `WebAudio`, টেলিমেট্রি HUD, স্ক্রিনশট, 125 Hz গেমপ্যাড ও মোবাইল DualShock 4 টাচ ওভারলে।
- **GoldHEN Hub, PRX ডেমন ও প্লাগইন**: `json.txt`/`shn.txt`, XML `<Metadata Title>` এবং TTL-ক্যাশড Sony PS4 TMDB2 থেকে সম্পূর্ণ নাম; গেম চলাকালীন `:12813` পোর্টে PKG পেতে `storm_bg_daemon.prx` (`[NPXS20001]` `SceShellUI` / `[default]`)-এর 1-ক্লিক ম্যানেজার এবং `plugins.ini` অটো-নিবন্ধনসহ 11+ অফিশিয়াল প্লাগইন।
- **UI/UX, গতি ও 16 ভাষা**: পূর্ণ উচ্চতার অ্যাডাপ্টিভ কার্ড গ্রিড, মাল্টি-ট্যাব ক্যাশিং, `content-visibility`, বিলম্ব-নিয়ন্ত্রিত অনুসন্ধান, `STORM MONOLITH` (গ্লাস ব্লার ও ডট গ্রিড), `Alt+Enter` পূর্ণ পর্দা রিমোট প্লে এবং সব 16 ভাষায় 11টি নতুন PRX কী।

</details>

<details>
<summary><b>日本語</b></summary>

### 主な変更と改善点

- **PS4 / PS4 Pro リモートプレイ (LAN)**: ローカル検出と起動 (`UDP 987`)、PSN Account ID と 8 桁 PIN による標準ペアリング (`UDP/TCP 9295`、DPAPI 保護)、`Takion v9` ストリーミング (`UDP 9296`)、`WebCodecs` `H.264`/`Opus` ハードウェアデコード、125 Hz ゲームパッド・振動・キーボード対応および DualShock 4 タッチ操作オーバーレイを搭載。
- **GoldHEN Hub・PRX デーモン・プラグイン**: `json.txt`/`shn.txt`、XML `<Metadata Title>`、TTL キャッシュ対応 `Sony PS4 TMDB2` による正式タイトル表示に加え、`storm_bg_daemon.prx` (`[NPXS20001]` `SceShellUI` / `[default]` によるゲーム中 `:12813` 受信) の 1 クリック管理と `plugins.ini` 自動登録付き 11 種以上の公式プラグインを導入。
- **UI/UX・高速化・16 言語対応**: 画面高さいっぱいの可変カードグリッド、マルチタブキャッシュ、`content-visibility`、デバウンス検索、`STORM MONOLITH` (ガラスぼかし・ドットグリッド)、Remote Play の `Alt+Enter` フルスクリーン、16 言語への 11 新規 PRX キー追加を実施。

</details>

<details>
<summary><b>简体中文</b></summary>

### 主要更新与改进

- **PS4 与 PS4 Pro 远程游玩 (局域网)**: 新增纯 Rust 本地搜索与唤醒 (`UDP 987`)、使用 PSN Account ID 的标准 8 位 PIN 配对 (`UDP/TCP 9295`，DPAPI 加密保护)、`Takion v9` 串流 (`UDP 9296`)、硬件 `WebCodecs` `H.264`/`Opus` 与 `WebAudio` 解码、实时 HUD、截图、125 Hz 手柄与震动、键盘控制以及可调节 DualShock 4 触控界面与 Android 横屏常亮适配。
- **GoldHEN Hub、PRX 守护进程与插件**: 通过 `json.txt`/`shn.txt`、XML `<Metadata Title>` 与带 TTL 缓存的 Sony PS4 TMDB2 解析真实游戏名称；新增一键管理 `storm_bg_daemon.prx`（游戏运行期间通过 `[NPXS20001]` `SceShellUI` / `[default]` 在 `:12813` 接收 PKG）以及支持自动写入 `plugins.ini` 的 11+ 官方 GoldHEN 插件目录。
- **界面性能与 16 种语言一致**: 全高度自适应封面网格、多标签页缓存、`content-visibility` 渲染优化、防抖搜索、`STORM MONOLITH`（玻璃模糊与点阵背景）、Remote Play `Alt+Enter` 全屏切换，并补齐全部 16 种语言的 11 个 PRX 本地化键位。

</details>

<details>
<summary><b>Файлы и вложения к релизу (нажмите, чтобы развернуть)</b></summary>

- **Прикрепленные файлы**:
  - `STORM_PS4_PKG_SENDER_2.6.0_Setup.exe` (71.69 МБ) - SHA-256: `b716102d35e5f3f0ab478a0e6ecc97100cffb78a6742c785e68a72e83fb7ff2d`
  - `STORM_PS4_PKG_SENDER_2.6.0_Portable.zip` (20.81 МБ) - SHA-256: `a6fd21578fddd8c8acce49afd370e236cf38363ce0f3951fb8d92987f054b2eb`
  - `STORM_PS4_PKG_SENDER_2.6.0.apk` (21.17 МБ) - SHA-256: `5fd3ea45a4e894cbd478f80ad38bd79148b107c8038f436706a6b404efcfda61`
  - `SHA256SUMS.txt` - сводный файл контрольных сумм для автоматической проверки целостности.
- **Контроль целостности**: Все исполняемые файлы Windows подписаны сертификатом `CN=STORM TEAM, O=STORM TEAM` с меткой времени SHA-256 (`Valid`, DigiCert/Sectigo), Android APK подписан релизным ключом `CN=STORM SERTIFICATE` (`apksigner verify` OK, v1/v2/v3).
- **Установка**: Скачайте соответствующий файл из списка Assets и выполните стандартную установку или распаковку.

</details>
