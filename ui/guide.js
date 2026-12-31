// Canonical interactive visual Guide (Law 46) + 10-step live spotlight tour (16 languages, ASCII '-' only)
window.StormGuide = (function () {
  const CHAPTERS = [
    {
      id: "sender",
      titleKey: "guide_chapter_sender",
      img: "/assets/screenshots/sender.png",
      boxes: [
        [0.6, 68.5, 17.3, 26.5],
        [19.7, 24.6, 79.2, 10.3],
        [19.7, 46.1, 79.2, 49.0],
      ],
    },
    {
      id: "portals",
      titleKey: "guide_chapter_portals",
      img: "/assets/screenshots/portals.png",
      boxes: [
        [19.7, 6.4, 79.2, 3.8],
        [19.7, 11.0, 79.2, 5.5],
        [19.7, 17.4, 79.2, 77.8],
      ],
    },
    {
      id: "console",
      titleKey: "guide_chapter_console",
      img: "/assets/screenshots/goldhen.png",
      boxes: [
        [19.7, 6.4, 79.2, 3.8],
        [19.7, 11.0, 79.2, 6.3],
        [19.7, 24.3, 79.2, 70.9],
      ],
    },
    {
      id: "saves",
      titleKey: "guide_chapter_saves",
      img: "/assets/screenshots/saves.png",
      boxes: [
        [19.7, 6.4, 67.2, 5.5],
        [19.7, 12.8, 79.2, 30.0],
        [87.8, 6.4, 11.1, 5.5],
      ],
    },
    {
      id: "backport",
      titleKey: "guide_chapter_backport",
      img: "/assets/screenshots/backport.png",
      boxes: [
        [19.7, 6.4, 78.6, 33.3],
        [19.7, 40.8, 78.6, 19.8],
        [19.7, 61.6, 78.6, 7.8],
      ],
    },
    {
      id: "settings",
      titleKey: "guide_chapter_settings",
      img: "/assets/screenshots/settings.png",
      boxes: [
        [19.7, 6.4, 79.2, 3.8],
        [19.7, 21.6, 78.4, 23.9],
        [19.7, 47.0, 79.2, 30.0],
      ],
    },
  ];

  // Compact 16-language chapter steps: [title, body] x 3 per chapter (index matches CHAPTERS order)
  const STEPS = {
    en: [
      [["Sidebar and PS4 card", "Toggle the left rail with the hamburger button. The bottom card shows IP, active port, firmware, APU/SoC temperature, and live service indicators."], ["Library, search and streaming", "Add PKG files, folders, split PKGs, Store ZIPs, or direct stream URLs. Search by title, code, or language and toggle grouping."], ["Rich queue table", "Inspect covers, PRO/HDR/VR pills, marriage checks, Sony patches, duplicates, and clickable PS4 error decoders."]],
      [["Five portals and FPKGi", "Switch instantly between dlpsgame, catorrent, ps4torrent, torfiles, pshome, and FPKGi JSON with cached tab state and a full-height adaptive card grid."], ["Sign-in and filters", "Sign in to pshome.org when needed, filter PS4 catalogs, and toggle automatic cleanup after installation."], ["Direct queue or stream", "Browse cover cards sized to your window, unpack archives at full speed, or push direct FPKGi URLs straight into the PKG sender."]],
      [["Console tabs", "Move cleanly between Console and games, GoldHEN releases, Patches/Config/Plugins, Live klog, and Database backup."], ["Official GoldHEN and PRX daemon", "Fetch verified SiSTR0 releases from SiSTR0 Ko-fi (2.4b19.2) / GitHub with SHA-256 checks, and install storm_bg_daemon.prx so GoldHEN SceShellUI receives PKGs over :12813 during gameplay."], ["Plugins, power and klog", "Manage 11 official GoldHEN plugins (game_patch, afr, gamepad_helper, fliprate_remover, no_share_watermark, button_swap, frame_limit, force_1080p_display, force_30_fps, frametime_logger, plugin_loader), TCP 3232 klog, and power actions."]],
      [["Load saves and trophies", "Read saves over GoldHEN FTP (2121), inspect Keystone presence, and optionally bundle trophies in backups."], ["Backup and restore", "Create compressed ZIP backups with Account ID and keystone SHA-256 manifests for safe recovery."], ["Transfer between consoles", "Move saves to another PS4 with Apollo Save Tool staging and automatic CE-33116-4 keystone mismatch checks."]],
      [["Backport and FSELF patch", "Single or batch multi-firmware backports (1.76 - 14.05) with in-memory Fake SELF patching, Popular HEN preset, and Base passcode extraction."], ["Remarry, keystone and USB", "Remarry update PKGs to a base game, extract or inject keystones, and prepare exFAT USB drives with PS4 folders."], ["param.sfo editor and validator", "Edit param.sfo values in-place without full rebuild and run deep PKG integrity validation."]],
      [["Canonical settings", "Switch between Appearance, PS4 and network, Downloads and backport, and About (4 canonical tabs; event log is inside PS4 and network)."], ["STORM PRISM appearance", "Preview and tune glass blur, optical dot-grid backdrop, 13 themes, 13 accents, and 11 fonts in real time."], ["Languages, Remote Play and updates", "Use 16 languages, scale UI 75% - 200%, toggle Remote Play fullscreen with Alt+Enter, and check GitHub or STORM GAMES WORLD updates."]],
    ],
    ru: [
      [["Сайдбар и карточка PS4", "Кнопка-бутерброд сворачивает меню. Внизу видны IP, активный порт, прошивка, температура APU/SoC и статусы сервисов."], ["Библиотека и потоки", "Добавляйте PKG, папки, split-части, ZIP без сжатия или прямые URL. Ищите по названию, коду и языку."], ["Таблица и диагностика", "Обложки, метки PRO/HDR/VR, проверка связки Base+Update, патчи Sony, дубликаты и расшифровка ошибок PS4."]],
      [["Пять порталов и FPKGi", "Мгновенно переключайтесь между dlpsgame, catorrent, ps4torrent, torfiles, pshome и FPKGi JSON с кэшем вкладок и адаптивной сеткой карточек на всю высоту."], ["Авторизация и фильтры", "Входите на pshome.org при необходимости, ищите только игры PS4 и включайте автоудаление после установки."], ["Прямая очередь или поток", "Просматривайте карточки обложек во всю высоту окна, распаковывайте архивы или отправляйте ссылки FPKGi сразу в очередь."]],
      [["Вкладки консоли", "Переключайтесь между играми, загрузчиком GoldHEN, патчами/config/плагинами, живым klog и резервной копией базы данных."], ["Официальный GoldHEN и PRX-демон", "Загружайте релизы SiSTR0 с SiSTR0 Ko-fi (2.4b19.2) / GitHub с SHA-256 и ставьте storm_bg_daemon.prx для приема PKG по :12813 через SceShellUI во время игры."], ["Плагины, питание и klog", "Управляйте 11 официальными плагинами (game_patch, afr, gamepad_helper, fliprate_remover, no_share_watermark, button_swap, frame_limit, force_1080p_display, force_30_fps, frametime_logger, plugin_loader), klog TCP 3232 и питанием."]],
      [["Сохранения и трофеи", "Загружайте сохранения по GoldHEN FTP (2121), проверяйте наличие Keystone и включайте трофеи в архив."], ["Бэкап и восстановление", "ZIP-копии хранят Account ID и SHA-256 keystone для безопасного восстановления без потери прогресса."], ["Перенос на другую PS4", "Переносите сохранения через Apollo Save Tool с автоматической проверкой риска ошибки CE-33116-4."]],
      [["Бэкпорт и FSELF", "Одиночный и пакетный бэкпорт (1.76 - 14.05) с патчем Fake SELF, пресетом Популярные HEN и извлечением passcode из Base PKG."], ["Remarry, keystone и USB", "Привязывайте патчи к базе, извлекайте и внедряйте keystone, готовьте USB/exFAT накопители для PS4."], ["Редактор param.sfo и проверка", "Редактируйте param.sfo прямо внутри PKG без полной пересборки и запускайте глубокую проверку целостности."]],
      [["Единые настройки", "Четыре единые вкладки: Оформление, PS4 и сеть (включая журнал событий), Загрузки и бэкпорт, О программе."], ["Оформление STORM PRISM", "Настраивайте размытие стекла, точечную сетку, 13 тем, 13 акцентов и 11 шрифтов с живым предпросмотром."], ["Языки, Remote Play и обновления", "16 языков, масштаб 75% - 200%, полный экран Remote Play по Alt+Enter и обновления с GitHub или STORM GAMES WORLD."]],
    ],
    de: [
      [["Seitenleiste und PS4-Karte", "Menü per Hamburger-Button umschalten. Unten erscheinen IP, Port, Firmware, APU/SoC-Temperatur und Dienste."], ["Bibliothek und Streams", "PKGs, Ordner, Split-Dateien, ZIP-Streams oder direkte URLs hinzufügen und nach Titel, Code oder Sprache filtern."], ["Erweiterte Tabelle", "Cover, PRO/HDR/VR, Verknüpfungsprüfung, Sony-Patches, Duplikate und klickbare PS4-Fehlercodes."]],
      [["Fünf Portale und FPKGi", "Wechsle dank Tab-Cache verzögerungsfrei zwischen dlpsgame, catorrent, ps4torrent, torfiles, pshome und FPKGi JSON im adaptiven Vollhöhen-Kartenraster."], ["Login und Filter", "Bei Bedarf bei pshome.org anmelden, PS4-Kataloge durchsuchen und Auto-Löschen umschalten."], ["Warteschlange oder Stream", "Nutze fensterfüllende Cover-Karten, entpacke Archive schnell oder sende FPKGi-Links direkt an den PKG-Sender."]],
      [["Konsolen-Tabs", "Wechsle zwischen Spielen, GoldHEN, Patches/Config/Plugins, Live-klog und Datenbank-Backup."], ["Offizielles GoldHEN und PRX-Daemon", "SiSTR0-Releases von SiSTR0 Ko-fi (2.4b19.2) / GitHub mit SHA-256 laden und storm_bg_daemon.prx installieren, damit GoldHEN SceShellUI beim Spielen PKGs über :12813 empfängt."], ["Plugins, Strom und klog", "Verwalte 11 offizielle Plugins (game_patch, afr, gamepad_helper, fliprate_remover, no_share_watermark, button_swap, frame_limit, force_1080p_display, force_30_fps, frametime_logger, plugin_loader), TCP-3232-klog und Stromoptionen."]],
      [["Speicherstände und Trophäen", "Über GoldHEN FTP (2121) laden, Keystone prüfen und optional Trophäen mitsichern."], ["Backup und Wiederherstellung", "ZIP-Backups speichern Account ID und Keystone-SHA-256 für sichere Wiederherstellung."], ["Auf andere PS4 übertragen", "Mit Apollo-Staging und automatischer CE-33116-4-Keystone-Prüfung übertragen."]],
      [["Backport und FSELF", "Einzel- oder Stapel-Backports (1.76 - 14.05) mit Fake-SELF-Patch und Base-Passcode-Extraktion."], ["Remarry, Keystone und USB", "Updates mit Basisspielen verknüpfen, Keystones verwalten und exFAT-USB-Laufwerke vorbereiten."], ["param.sfo-Editor und Prüfer", "param.sfo direkt im PKG bearbeiten und tiefe PKG-Integritätsprüfung starten."]],
      [["Einheitliche Einstellungen", "Vier einheitliche Tabs: Darstellung, PS4 und Netzwerk (inklusive Ereignisprotokoll), Downloads und Backport sowie Über."], ["STORM PRISM Darstellung", "Passe Glasunschärfe, Punktraster, 13 Designs, 13 Akzente und 11 Schriftarten direkt mit Live-Vorschau an."], ["Sprachen, Remote Play und Updates", "16 Sprachen, Skalierung 75% - 200%, Remote-Play-Vollbild per Alt+Enter und Updates via GitHub oder STORM GAMES WORLD."]],
    ],
    es: [
      [["Barra lateral y tarjeta PS4", "Alterna el menú con el botón hamburguesa. Abajo ves IP, puerto, firmware, temperatura APU/SoC y servicios."], ["Biblioteca y flujos", "Añade PKG, carpetas, archivos split, ZIP sin compresión o URLs directas y filtra por idioma o código."], ["Tabla enriquecida", "Portadas, PRO/HDR/VR, validación de vínculo, parches Sony, duplicados y decodificador de errores."]],
      [["Cinco portales y FPKGi", "Cambia al instante con caché de pestañas entre dlpsgame, catorrent, ps4torrent, torfiles, pshome y FPKGi JSON en una cuadrícula adaptativa a altura completa."], ["Acceso y filtros", "Inicia sesión en pshome.org si hace falta, busca juegos PS4 y activa el borrado automático."], ["Cola o streaming directo", "Explora tarjetas adaptadas a la ventana, descomprime rápido o envía enlaces FPKGi directo a la cola."]],
      [["Pestañas de consola", "Juegos, descargas GoldHEN, parches/config/plugins, klog en vivo y respaldo de base de datos."], ["GoldHEN oficial y demonio PRX", "Descarga versiones de SiSTR0 Ko-fi (2.4b19.2) / GitHub con SHA-256 e instala storm_bg_daemon.prx para recibir PKG por :12813 vía GoldHEN SceShellUI mientras juegas."], ["Plugins, energía y klog", "Gestiona 11 plugins oficiales (game_patch, afr, gamepad_helper, fliprate_remover, no_share_watermark, button_swap, frame_limit, force_1080p_display, force_30_fps, frametime_logger, plugin_loader), klog TCP 3232 y energía."]],
      [["Guardados y trofeos", "Lee guardados por GoldHEN FTP (2121), verifica keystone e incluye trofeos opcionalmente."], ["Respaldo y restauración", "Copias ZIP con Account ID y SHA-256 del keystone para restaurar sin riesgos."], ["Transferir entre PS4", "Usa Apollo Save Tool con detección automática de conflictos CE-33116-4."]],
      [["Backport y FSELF", "Backport individual o por lotes (1.76 - 14.05) con parche Fake SELF y extracción de passcode."], ["Remarry, keystone y USB", "Vincula parches a la base, gestiona keystones y prepara unidades USB exFAT."], ["Editor param.sfo y validador", "Edita param.sfo directamente en el PKG y ejecuta la validación profunda de integridad."]],
      [["Ajustes unificados", "Cuatro pestañas unificadas: Apariencia, PS4 y red (con registro de eventos), Descargas y backport, y Acerca de."], ["Apariencia STORM PRISM", "Ajusta el desenfoque de cristal, la rejilla de puntos, 13 temas, 13 acentos y 11 fuentes con vista previa en vivo."], ["Idiomas, Remote Play y actualizaciones", "16 idiomas, escala 75% - 200%, pantalla completa en Remote Play con Alt+Enter y espejos GitHub o STORM GAMES WORLD."]],
    ],
    fr: [
      [["Barre latérale et carte PS4", "Repliez le menu via le bouton hamburger. La carte affiche IP, port, firmware, température APU/SoC et services."], ["Bibliothèque et flux", "Ajoutez des PKG, dossiers, fichiers split, ZIP ou URL directes et filtrez par titre, code ou langue."], ["Tableau complet", "Jaquettes, PRO/HDR/VR, vérification de lien, patchs Sony, doublons et décodeur d'erreurs."]],
      [["Cinq portails et FPKGi", "Basculez instantanément grâce au cache d'onglets entre dlpsgame, catorrent, ps4torrent, torfiles, pshome et FPKGi JSON sur une grille adaptative pleine hauteur."], ["Connexion et filtres", "Connectez-vous à pshome.org si requis, filtrez les jeux PS4 et gérez la suppression automatique."], ["File ou flux direct", "Parcourez des cartes ajustées à la fenêtre, extrayez vite ou envoyez les liens FPKGi vers la file PKG."]],
      [["Onglets console", "Jeux, GoldHEN, patchs/config/plugins, klog en direct et sauvegarde de base de données."], ["GoldHEN officiel et démon PRX", "Téléchargez les versions depuis SiSTR0 Ko-fi (2.4b19.2) / GitHub vérifiées SHA-256 et installez storm_bg_daemon.prx pour recevoir des PKG sur :12813 via GoldHEN SceShellUI en cours de jeu."], ["Plugins, énergie et klog", "Gérez 11 plugins officiels (game_patch, afr, gamepad_helper, fliprate_remover, no_share_watermark, button_swap, frame_limit, force_1080p_display, force_30_fps, frametime_logger, plugin_loader), klog TCP 3232 et alimentation."]],
      [["Sauvegardes et trophées", "Lisez via GoldHEN FTP (2121), vérifiez keystone et incluez les trophées si voulu."], ["Sauvegarde et restauration", "Archives ZIP avec Account ID et SHA-256 du keystone."], ["Transfert entre PS4", "Transfert Apollo Save Tool avec alerte automatique CE-33116-4."]],
      [["Backport et FSELF", "Backport simple ou par lot (1.76 - 14.05) avec patch Fake SELF et passcode de base."], ["Remarry, keystone et USB", "Associez les patchs à la base, gérez les keystones et préparez vos clés USB exFAT."], ["Éditeur param.sfo et vérification", "Modifiez param.sfo sur place sans reconstruire et lancez la vérification approfondie PKG."]],
      [["Paramètres unifiés", "Quatre onglets unifiés: Apparence, PS4 et réseau (journal inclus), Téléchargements et backport, et À propos."], ["Apparence STORM PRISM", "Réglez le flou de verre, la grille de points, 13 thèmes, 13 accents et 11 polices avec aperçu en direct."], ["Langues, Remote Play et mises à jour", "16 langues, échelle 75% - 200%, plein écran Remote Play via Alt+Enter et miroirs GitHub ou STORM GAMES WORLD."]],
    ],
    it: [
      [["Barra laterale e scheda PS4", "Comprimi il menu col pulsante hamburger. In basso trovi IP, porta, firmware, temperatura APU/SoC e servizi."], ["Libreria e stream", "Aggiungi PKG, cartelle, file split, ZIP o URL diretti e filtra per titolo, codice o lingua."], ["Tabella completa", "Copertine, PRO/HDR/VR, controllo collegamento, patch Sony, duplicati e decodifica errori."]],
      [["Cinque portali e FPKGi", "Passa all'istante con cache delle schede tra dlpsgame, catorrent, ps4torrent, torfiles, pshome e FPKGi JSON su una griglia adattiva a tutta altezza."], ["Login e filtri", "Accedi a pshome.org se richiesto, cerca giochi PS4 e attiva l'eliminazione automatica."], ["Coda o stream diretto", "Sfoglia schede adattate alla finestra, estrai velocemente o invia link FPKGi nella coda PKG."]],
      [["Schede console", "Giochi, GoldHEN, patch/config/plugin, klog live e backup database."], ["GoldHEN ufficiale e demone PRX", "Scarica le release da SiSTR0 Ko-fi (2.4b19.2) / GitHub con SHA-256 e installa storm_bg_daemon.prx per ricevere PKG sulla porta :12813 via GoldHEN SceShellUI mentre giochi."], ["Plugin, energia e klog", "Gestisci 11 plugin ufficiali (game_patch, afr, gamepad_helper, fliprate_remover, no_share_watermark, button_swap, frame_limit, force_1080p_display, force_30_fps, frametime_logger, plugin_loader), klog TCP 3232 e alimentazione."]],
      [["Salvataggi e trofei", "Leggi via GoldHEN FTP (2121), verifica keystone e includi trofei su richiesta."], ["Backup e ripristino", "Archivi ZIP con Account ID e SHA-256 del keystone."], ["Trasferimento tra PS4", "Staging Apollo Save Tool con controllo automatico CE-33116-4."]],
      [["Backport e FSELF", "Backport singolo o multiplo (1.76 - 14.05) con patch Fake SELF ed estrazione passcode."], ["Remarry, keystone e USB", "Collega update al gioco base, gestisci keystone e prepara USB exFAT."], ["Editor param.sfo e verifica", "Modifica param.sfo sul posto nel PKG ed esegui la verifica profonda dell'integrità."]],
      [["Impostazioni unificate", "Quattro schede unificate: Aspetto, PS4 e rete (registro incluso), Download e backport e Informazioni."], ["Aspetto STORM PRISM", "Regola sfocatura vetro, griglia a punti, 13 temi, 13 accenti e 11 font con anteprima dal vivo."], ["Lingue, Remote Play e aggiornamenti", "16 lingue, scala 75% - 200%, schermo intero Remote Play con Alt+Enter e mirror GitHub o STORM GAMES WORLD."]],
    ],
    "pt-BR": [
      [["Barra lateral e card PS4", "Recolha o menu pelo botão hambúrguer. Abaixo veja IP, porta, firmware, temperatura APU/SoC e serviços."], ["Biblioteca e stream", "Adicione PKG, pastas, arquivos split, ZIP ou URLs diretas e filtre por nome, código ou idioma."], ["Tabela completa", "Capas, PRO/HDR/VR, verificação de vínculo, patches Sony, duplicados e decodificador de erros."]],
      [["Cinco portais e FPKGi", "Alterne na hora com cache de abas entre dlpsgame, catorrent, ps4torrent, torfiles, pshome e FPKGi JSON em grade adaptativa de altura total."], ["Login e filtros", "Entre no pshome.org quando necessário, pesquise jogos PS4 e ative a limpeza automática."], ["Fila ou stream direto", "Veja cards dimensionados pela janela, extraia rápido ou envie links FPKGi direto para a fila PKG."]],
      [["Abas do console", "Jogos, GoldHEN, patches/config/plugins, klog ao vivo e backup de banco de dados."], ["GoldHEN oficial e daemon PRX", "Baixe versões do SiSTR0 Ko-fi (2.4b19.2) / GitHub com SHA-256 e instale o storm_bg_daemon.prx para receber PKGs na porta :12813 via GoldHEN SceShellUI durante o jogo."], ["Plugins, energia e klog", "Gerencie 11 plugins oficiais (game_patch, afr, gamepad_helper, fliprate_remover, no_share_watermark, button_swap, frame_limit, force_1080p_display, force_30_fps, frametime_logger, plugin_loader), klog TCP 3232 e energia."]],
      [["Saves e troféus", "Leia via GoldHEN FTP (2121), veja o status do keystone e inclua troféus se desejar."], ["Backup e restauração", "Arquivos ZIP com Account ID e SHA-256 do keystone."], ["Transferência entre PS4", "Apollo Save Tool com alerta automático de conflito CE-33116-4."]],
      [["Backport e FSELF", "Backport único ou em lote (1.76 - 14.05) com patch Fake SELF e extração de passcode."], ["Remarry, keystone e USB", "Vincule updates à base, gerencie keystones e prepare pendrives USB exFAT."], ["Editor param.sfo e validador", "Edite o param.sfo diretamente no PKG e execute a verificação profunda de integridade."]],
      [["Configurações unificadas", "Quatro abas unificadas: Aparência, PS4 e rede (com registro de eventos), Downloads e backport e Sobre."], ["Aparência STORM PRISM", "Ajuste desfoque de vidro, grade de pontos, 13 temas, 13 destaques e 11 fontes com prévia em tempo real."], ["Idiomas, Remote Play e atualizações", "16 idiomas, escala 75% - 200%, tela cheia do Remote Play com Alt+Enter e espelhos GitHub ou STORM GAMES WORLD."]],
    ],
    vi: [
      [["Thanh bên và thẻ PS4", "Ẩn/hiện menu bằng nút ba gạch. Bên dưới hiện IP, cổng, firmware, nhiệt độ APU/SoC và dịch vụ."], ["Thư viện và luồng trực tiếp", "Thêm PKG, thư mục, tệp split, ZIP hoặc URL trực tiếp, lọc theo tên, mã hoặc ngôn ngữ."], ["Bảng thông tin đầy đủ", "Ảnh bìa, PRO/HDR/VR, kiểm tra ghép bản, patch Sony, trùng lặp và giải mã lỗi PS4."]],
      [["Năm cổng game và FPKGi", "Chuyển tức thì nhờ bộ nhớ đệm tab giữa dlpsgame, catorrent, ps4torrent, torfiles, pshome và FPKGi JSON trên lưới thẻ thích ứng toàn chiều cao."], ["Đăng nhập và lọc", "Đăng nhập pshome.org khi cần, tìm game PS4 và bật tự xóa sau khi cài."], ["Hàng đợi hoặc phát trực tiếp", "Xem thẻ bìa khớp chiều cao cửa sổ, giải nén nhanh hoặc gửi liên kết FPKGi thẳng vào hàng đợi PKG."]],
      [["Các tab máy chơi game", "Game, GoldHEN, patch/config/plugin, klog trực tiếp và sao lưu cơ sở dữ liệu."], ["GoldHEN chính thức và daemon PRX", "Tải bản phát hành từ SiSTR0 Ko-fi (2.4b19.2) / GitHub kiểm SHA-256 và cài storm_bg_daemon.prx để GoldHEN SceShellUI nhận PKG qua cổng :12813 ngay khi đang chơi game."], ["Plugin, nguồn và klog", "Quản lý 11 plugin chính thức (game_patch, afr, gamepad_helper, fliprate_remover, no_share_watermark, button_swap, frame_limit, force_1080p_display, force_30_fps, frametime_logger, plugin_loader), klog TCP 3232 và nguồn."]],
      [["Save và cúp", "Đọc qua GoldHEN FTP (2121), kiểm tra keystone và chọn gộp cúp vào bản sao lưu."], ["Sao lưu và khôi phục", "Tệp ZIP lưu kèm Account ID và SHA-256 keystone."], ["Chuyển giữa hai PS4", "Hỗ trợ Apollo Save Tool và cảnh báo lệch keystone CE-33116-4."]],
      [["Backport và FSELF", "Backport đơn hoặc hàng loạt (1.76 - 14.05) với vá Fake SELF và trích passcode."], ["Remarry, keystone và USB", "Ghép bản cập nhật vào game gốc, quản lý keystone và chuẩn bị USB exFAT."], ["Trình sửa param.sfo và kiểm tra", "Chỉnh sửa param.sfo trực tiếp trong PKG và chạy kiểm tra toàn vẹn sâu."]],
      [["Cài đặt thống nhất", "Bốn thẻ thống nhất: Giao diện, PS4 và mạng (gồm nhật ký), Tải xuống và backport và Giới thiệu."], ["Giao diện STORM PRISM", "Tinh chỉnh làm mờ kính, lưới chấm nền, 13 giao diện, 13 màu nhấn và 11 phông chữ với xem trước trực tiếp."], ["Ngôn ngữ, Remote Play và cập nhật", "16 ngôn ngữ, tỷ lệ 75% - 200%, toàn màn hình Remote Play bằng Alt+Enter và máy chủ GitHub hoặc STORM GAMES WORLD."]],
    ],
    be: [
      [["Сайдбар і картка PS4", "Кнопка меню згортвае панэль. Унізе бачныя IP, порт, прашыўка, тэмпература APU/SoC і сэрвісы."], ["Бібліятэка і патокі", "Дадавайце PKG, папкі, split-часткі, ZIP або прамыя URL і шукайце па назве ці мове."], ["Табліца і дыягностыка", "Вокладкі, PRO/HDR/VR, праверка звязкі, патчы Sony, дублікаты і расшыфроўка памылак."]],
      [["Пяць парталаў і FPKGi", "Імгненна пераключайцеся з кэшам укладак паміж dlpsgame, catorrent, ps4torrent, torfiles, pshome і FPKGi JSON у адаптыўнай сетцы картак на ўсю вышыню."], ["Уваход і фільтры", "Увайдзіце на pshome.org пры патрэбе, фільтруйце гульні PS4 і ўключайце аўтавыдаленне."], ["Чарга або паток", "Праглядайце карткі вокладак на поўную вышыню, распакоўвайце архівы або дасылайце спасылкі FPKGi адразу ў чаргу."]],
      [["Укладкі кансолі", "Гульні, GoldHEN, патчы/config/плагіны, жывы klog і рэзервовая копія базы даных."], ["Афіцыйны GoldHEN і PRX-дэман", "Спампоўвайце рэлізы з SiSTR0 Ko-fi (2.4b19.2) / GitHub з SHA-256 і стаўце storm_bg_daemon.prx для прыёму PKG праз :12813 у GoldHEN SceShellUI падчас гульні."], ["Плагіны, сілкаванне і klog", "Кіруйце 11 афіцыйнымі плагінамі (game_patch, afr, gamepad_helper, fliprate_remover, no_share_watermark, button_swap, frame_limit, force_1080p_display, force_30_fps, frametime_logger, plugin_loader), klog TCP 3232 і сілкаваннем."]],
      [["Захаванні і трафеі", "Чытайце па GoldHEN FTP (2121), правярайце keystone і дадавайце трафеі."], ["Бэкап і аднаўленне", "ZIP-копіі з Account ID і SHA-256 keystone."], ["Перанос на іншую PS4", "Apollo Save Tool з праверкай рызыкі CE-33116-4."]],
      [["Бэкпорт і FSELF", "Адзіночны і пакетны бэкпорт (1.76 - 14.05) з патчам Fake SELF і passcode."], ["Remarry, keystone і USB", "Прывязка патчаў да базы, keystone і падрыхтоўка USB/exFAT."], ["Рэдактар param.sfo і праверка", "Змяняйце param.sfo на месцы ўнутры PKG і выконвайце глыбокую праверку цэласнасці."]],
      [["Адзіныя налады", "Чатыры адзіныя ўкладкі: Афармленне, PS4 і сетка (разам з часопісам), Спампоўкі і бэкпорт і Аб праграме."], ["Афармленне STORM PRISM", "Наладжвайце размыццё шкла, кропкавую сетку, 13 тэм, 13 акцэнтаў і 11 шрыфтоў з жывым праглядам."], ["Мовы, Remote Play і абнаўленні", "16 моў, маштаб 75% - 200%, поўны экран Remote Play па Alt+Enter і люстэркі GitHub або STORM GAMES WORLD."]],
    ],
    uk: [
      [["Сайдбар і картка PS4", "Кнопка меню згортає панель. Внизу видно IP, порт, прошивку, температуру APU/SoC і сервіси."], ["Бібліотека і потоки", "Додавайте PKG, папки, split-частини, ZIP або прямі URL і шукайте за назвою чи мовою."], ["Таблиця та діагностика", "Обкладинки, PRO/HDR/VR, перевірка зв'язки, патчі Sony, дублікати та розшифровка помилок."]],
      [["П'ять порталів і FPKGi", "Миттєво перемикайтеся з кешем вкладок між dlpsgame, catorrent, ps4torrent, torfiles, pshome та FPKGi JSON в адаптивній сітці карток на всю висоту."], ["Вхід і фільтри", "Увійдіть на pshome.org за потреби, фільтруйте ігри PS4 та вмикайте автовидалення."], ["Черга або потік", "Переглядайте картки обкладинок на всю висоту вікна, розпаковуйте архіви або надсилайте посилання FPKGi одразу в чергу."]],
      [["Вкладки консолі", "Ігри, GoldHEN, патчі/config/плагіни, живий klog і резервна копія бази даних."], ["Офіційний GoldHEN і PRX-демон", "Завантажуйте релізи з SiSTR0 Ko-fi (2.4b19.2) / GitHub з SHA-256 і ставте storm_bg_daemon.prx для прийому PKG через :12813 у GoldHEN SceShellUI під час гри."], ["Плагіни, живлення і klog", "Керуйте 11 офіційними плагінами (game_patch, afr, gamepad_helper, fliprate_remover, no_share_watermark, button_swap, frame_limit, force_1080p_display, force_30_fps, frametime_logger, plugin_loader), klog TCP 3232 і живленням."]],
      [["Збереження і трофеї", "Читайте через GoldHEN FTP (2121), перевіряйте keystone та додавайте трофеї."], ["Бекап і відновлення", "ZIP-копії з Account ID та SHA-256 keystone."], ["Перенесення на іншу PS4", "Apollo Save Tool з перевіркою ризику CE-33116-4."]],
      [["Бекпорт і FSELF", "Одиночний і пакетний бекпорт (1.76 - 14.05) із патчем Fake SELF і passcode."], ["Remarry, keystone і USB", "Прив'язка патчів до бази, keystone та підготовка USB/exFAT."], ["Редактор param.sfo і перевірка", "Редагуйте param.sfo прямо всередині PKG і запускайте глибоку перевірку цілісності."]],
      [["Єдині налаштування", "Чотири єдині вкладки: Оформлення, PS4 і мережа (разом із журналом), Завантаження і бекпорт і Про програму."], ["Оформлення STORM PRISM", "Налаштовуйте розмиття скла, точкову сітку, 13 тем, 13 акцентів і 11 шрифтів із живим переглядом."], ["Мови, Remote Play і оновлення", "16 мов, масштаб 75% - 200%, повний екран Remote Play по Alt+Enter і дзеркала GitHub або STORM GAMES WORLD."]],
    ],
    ur: [
      [["سائیڈبار اور PS4 کارڈ", "ہیمبرگر بٹن سے مینو چھپائیں۔ نیچے IP، پورٹ، فرم ویئر، درجہ حرارت اور سروسز نظر آتی ہیں۔"], ["لائبریری اور اسٹریم", "PKG، فولڈرز، split، ZIP یا براہ راست URL شامل کریں اور زبان یا کوڈ سے تلاش کریں۔"], ["مکمل جدول", "کور، PRO/HDR/VR، جوڑ کی جانچ، Sony پیچز، ڈپلیکیٹس اور خرابی کوڈ کی وضاحت۔"]],
      [["پانچ پورٹلز اور FPKGi", "کیچڈ ٹیب سوئچنگ کے ساتھ dlpsgame، catorrent، ps4torrent، torfiles، pshome اور FPKGi JSON کے درمیان فوری منتقل ہوں اور پوری اونچائی کا کارڈ گرڈ دیکھیں۔"], ["لاگ ان اور فلٹر", "pshome.org پر لاگ ان کریں، صرف PS4 گیمز تلاش کریں اور آٹو حذف فعال کریں۔"], ["قطار یا براہ راست اسٹریم", "ونڈو کے مطابق ایڈاپٹیو کور کارڈز دیکھیں، تیزی سے ان زپ کریں یا FPKGi لنکس قطار میں بھیجیں۔"]],
      [["کنسول ٹیبز", "گیمز، GoldHEN، پیچز/config/پلگ انز، لائیو klog اور ڈیٹا بیس بیک اپ۔"], ["سرکاری GoldHEN اور PRX ڈیمون", "SHA-256 تصدیق شدہ ریلیز SiSTR0 Ko-fi (2.4b19.2) / GitHub سے حاصل کریں اور گیم کے دوران GoldHEN SceShellUI میں پورٹ :12813 پر PKG وصول کرنے کے لیے storm_bg_daemon.prx انسٹال کریں۔"], ["پلگ انز، پاور اور klog", "11 سرکاری پلگ انز (game_patch، afr، gamepad_helper، fliprate_remover، no_share_watermark، button_swap، frame_limit، force_1080p_display، force_30_fps، frametime_logger، plugin_loader)، klog TCP 3232 اور پاور آپشنز کا انتظام کریں۔"]],
      [["سیوز اور ٹرافیاں", "GoldHEN FTP (2121) سے پڑھیں، keystone دیکھیں اور ٹرافیاں شامل کریں۔"], ["بیک اپ اور بحالی", "Account ID اور keystone SHA-256 کے ساتھ محفوظ ZIP بیک اپ۔"], ["دوسرے PS4 پر منتقلی", "Apollo Save Tool اور CE-33116-4 کی خودکار جانچ۔"]],
      [["بیک پورٹ اور FSELF", "Fake SELF پیچ اور Base passcode کے ساتھ 1.76 - 14.05 بیک پورٹ۔"], ["Remarry، keystone اور USB", "اپ ڈیٹ جوڑ، keystone ٹولز اور exFAT USB تیاری۔"], ["param.sfo ایڈیٹر اور جانچ", "PKG کے اندر براہ راست param.sfo ترمیم کریں اور گہری جانچ چلائیں۔"]],
      [["یکساں ترتیبات", "چار یکساں ٹیبز: ظاہری شکل، PS4 اور نیٹ ورک (لاگ سمیت)، ڈاؤن لوڈ اور بیک پورٹ اور تعارف۔"], ["ظاہری شکل STORM PRISM", "گلاس بلر، ڈاٹ گرڈ بیک ڈراپ، 13 تھیمز، 13 رنگ اور 11 فونٹس لائیو پیش نظارہ کے ساتھ ترتیب دیں۔"], ["زبانیں، Remote Play اور اپ ڈیٹس", "16 زبانیں، 75% - 200% اسکیل، Alt+Enter سے Remote Play فل اسکرین اور GitHub/STORM GAMES WORLD اپ ڈیٹس۔"]],
    ],
    ar: [
      [["الشريط الجانبي وبطاقة PS4", "أخفِ القائمة بزر القائمة. بالأسفل تظهر IP والمنفذ والنظام وحرارة APU/SoC والخدمات."], ["المكتبة والبث", "أضف PKG ومجلدات وملفات مقسمة و ZIP أو روابط بث مباشرة وابحث باللغة أو الرمز."], ["الجدول الغني", "الأغلفة و PRO/HDR/VR وفحص الربط وتحديثات Sony والتكرارات ومحلل الأخطاء."]],
      [["خمس بوابات و FPKGi", "بدّل فورا بذاكرة التبويبات بين dlpsgame و catorrent و ps4torrent و torfiles و pshome و FPKGi JSON مع شبكة بطاقات متكيفة بكامل الارتفاع."], ["الدخول والتصفية", "سجل الدخول في pshome.org عند الحاجة وفعل الحذف التلقائي بعد التثبيت."], ["القائمة أو البث", "تصفح بطاقات الأغلفة حسب ارتفاع النافذة وفك الضغط بسرعة أو أرسل روابط FPKGi للقائمة."]],
      [["تبويبات المنصة", "الألعاب و GoldHEN والباتشات/config/الإضافات و klog المباشر ونسخ القواعد."], ["GoldHEN الرسمي والخدمة الخلفية PRX", "حمّل إصدارات SiSTR0 Ko-fi (2.4b19.2) / GitHub مع SHA-256 وثبّت storm_bg_daemon.prx لاستقبال PKG عبر :12813 من خلال GoldHEN SceShellUI أثناء اللعب."], ["الإضافات والطاقة و klog", "أدر 11 إضافة رسمية (game_patch و afr و gamepad_helper و fliprate_remover و no_share_watermark و button_swap و frame_limit و force_1080p_display و force_30_fps و frametime_logger و plugin_loader) و klog TCP 3232 وإجراءات الطاقة."]],
      [["الحفظ والكؤوس", "اقرأ عبر GoldHEN FTP (2121) وتحقق من keystone وأدرج الكؤوس اختياريا."], ["النسخ والاستعادة", "ملفات ZIP تتضمن Account ID و SHA-256 للـ keystone."], ["النقل بين منصتين", "Apollo Save Tool مع كشف تعارض CE-33116-4 تلقائيا."]],
      [["باكبورت و FSELF", "باكبورت فردي أو دفعي (1.76 - 14.05) مع ترقيع Fake SELF واستخراج passcode."], ["الربط و keystone و USB", "اربط التحديثات بالأساس وأدر keystones وهيئ أقراص USB exFAT."], ["محرر param.sfo والفحص", "عدّل param.sfo مباشرة داخل PKG وشغّل الفحص العميق لسلامة الحزمة."]],
      [["إعدادات موحدة", "أربعة تبويبات موحدة: المظهر و PS4 والشبكة (مع السجل) والتنزيلات والباكبورت وحول البرنامج."], ["مظهر STORM PRISM", "اضبط ضبابية الزجاج وشبكة النقاط و 13 سمة و 13 لونا و 11 خطا مع معاينة مباشرة."], ["اللغات و Remote Play والتحديثات", "16 لغة ومقياس 75% - 200% وملء شاشة Remote Play بزر Alt+Enter وتحديثات GitHub أو STORM GAMES WORLD."]],
    ],
    hi: [
      [["साइडबार और PS4 कार्ड", "मेनू बटन से साइडबार बदलें। नीचे IP, पोर्ट, फ़र्मवेयर, APU/SoC तापमान और सेवाएं दिखती हैं।"], ["लाइब्रेरी और स्ट्रीम", "PKG, फ़ोल्डर, split, ZIP या सीधे URL जोड़ें और भाषा या कोड से खोजें।"], ["विस्तृत तालिका", "कवर, PRO/HDR/VR, जोड़ जांच, Sony पैच, डुप्लिकेट और क्लिकेबल त्रुटि डिकोडर।"]],
      [["पांच पोर्टल और FPKGi", "कैश्ड टैब स्विचिंग के साथ dlpsgame, catorrent, ps4torrent, torfiles, pshome और FPKGi JSON के बीच तुरंत बदलें और पूर्ण ऊंचाई का एडाप्टिव कार्ड ग्रिड देखें।"], ["लॉग इन और फ़िल्टर", "ज़रूरत होने पर pshome.org पर लॉग इन करें और ऑटो हटाएं चालू करें।"], ["कतार या सीधी स्ट्रीम", "विंडो के अनुसार फिट होने वाले कवर कार्ड ब्राउज़ करें या FPKGi लिंक सीधे PKG कतार में भेजें।"]],
      [["कंसोल टैब", "गेम, GoldHEN, पैच/config/प्लगइन, लाइव klog और डेटाबेस बैकअप।"], ["आधिकारिक GoldHEN और PRX डेमन", "SHA-256 सत्यापित रिलीज़ SiSTR0 Ko-fi (2.4b19.2) / GitHub से पाएं और गेम चलते समय GoldHEN SceShellUI द्वारा पोर्ट :12813 पर PKG लेने हेतु storm_bg_daemon.prx इंस्टॉल करें।"], ["प्लगइन, पावर और klog", "11 आधिकारिक प्लगइन (game_patch, afr, gamepad_helper, fliprate_remover, no_share_watermark, button_swap, frame_limit, force_1080p_display, force_30_fps, frametime_logger, plugin_loader), klog TCP 3232 और पावर प्रबंधित करें।"]],
      [["सेव और ट्रॉफ़ी", "GoldHEN FTP (2121) से पढ़ें, keystone जांचें और चाहें तो ट्रॉफ़ी जोड़ें।"], ["बैकअप और पुनर्स्थापना", "Account ID और keystone SHA-256 के साथ सुरक्षित ZIP कॉपी।"], ["दूसरी PS4 पर भेजें", "Apollo Save Tool और CE-33116-4 जांच के साथ ट्रांसफ़र।"]],
      [["बैकपोर्ट और FSELF", "Fake SELF पैच और Base passcode के साथ 1.76 - 14.05 बैकपोर्ट।"], ["Remarry, keystone और USB", "अपडेट जोड़ें, keystone बदलें और exFAT USB फ़ोल्डर तैयार करें।"], ["param.sfo संपादक और जांच", "PKG के भीतर सीधे param.sfo संपादित करें और गहरी अखंडता जांच चलाएं।"]],
      [["एकीकृत सेटिंग्स", "चार एकीकृत टैब: रूप, PS4 और नेटवर्क (लॉग सहित), डाउनलोड और बैकपोर्ट और परिचय।"], ["STORM PRISM रूप और रंग", "ग्लास ब्लर, डॉट ग्रिड बैकड्रॉप, 13 थीम, 13 एक्सेंट और 11 फ़ॉन्ट लाइव पूर्वावलोकन के साथ ट्यून करें।"], ["भाषाएं, Remote Play और अपडेट", "16 भाषाएं, 75% - 200% स्केल, Alt+Enter से Remote Play फ़ुलस्क्रीन और GitHub/STORM GAMES WORLD अपडेट।"]],
    ],
    bn: [
      [["সাইডবার ও PS4 কার্ড", "মেনু বোতামে সাইডবার লুকান। নিচে IP, পোর্ট, ফার্মওয়্যার, APU/SoC তাপমাত্রা ও সেবা দেখা যায়।"], ["লাইব্রেরি ও স্ট্রিম", "PKG, ফোল্ডার, split, ZIP বা সরাসরি URL যোগ করুন এবং ভাষা বা কোডে খুঁজুন।"], ["বিস্তারিত টেবিল", "কভার, PRO/HDR/VR, সংযোগ যাচাই, Sony প্যাচ, ডুপ্লিকেট ও ত্রুটি ডিকোডার।"]],
      [["পাঁচ পোর্টাল ও FPKGi", "ক্যাশড ট্যাব পরিবর্তনে dlpsgame, catorrent, ps4torrent, torfiles, pshome এবং FPKGi JSON-এ তাৎক্ষণিক যান এবং পূর্ণ উচ্চতার অ্যাডাপ্টিভ কার্ড গ্রিড দেখুন।"], ["লগ ইন ও ফিল্টার", "প্রয়োজনে pshome.org এ লগ ইন করুন ও অটো মোছা চালু করুন।"], ["সারি বা সরাসরি স্ট্রিম", "উইন্ডোর উচ্চতা অনুযায়ী কভার কার্ড দেখুন, দ্রুত আনপ্যাক করুন বা FPKGi লিঙ্ক সারিতে পাঠান।"]],
      [["কনসোল ট্যাব", "গেম, GoldHEN, প্যাচ/config/প্লাগইন, লাইভ klog ও ডেটাবেস ব্যাকআপ।"], ["অফিশিয়াল GoldHEN ও PRX ডেমন", "SHA-256 যাচাইকৃত রিলিজ SiSTR0 Ko-fi (2.4b19.2) / GitHub থেকে নিন এবং গেম চলাকালীন GoldHEN SceShellUI দিয়ে :12813 পোর্টে PKG পেতে storm_bg_daemon.prx ইনস্টল করুন।"], ["প্লাগইন, পাওয়ার ও klog", "11টি অফিশিয়াল প্লাগইন (game_patch, afr, gamepad_helper, fliprate_remover, no_share_watermark, button_swap, frame_limit, force_1080p_display, force_30_fps, frametime_logger, plugin_loader), TCP 3232 klog ও পাওয়ার চালান।"]],
      [["সেভ ও ট্রফি", "GoldHEN FTP (2121) থেকে পড়ুন, keystone যাচাই করুন এবং ট্রফি যুক্ত করুন।"], ["ব্যাকআপ ও পুনরুদ্ধার", "Account ID এবং keystone SHA-256 সহ ZIP ব্যাকআপ।"], ["অন্য PS4 এ স্থানান্তর", "Apollo Save Tool এবং CE-33116-4 সতর্কতা সহ স্থানান্তর।"]],
      [["ব্যাকপোর্ট ও FSELF", "Fake SELF প্যাচ ও Base passcode সহ 1.76 - 14.05 ব্যাকপোর্ট।"], ["Remarry, keystone ও USB", "আপডেট যুক্ত করুন, keystone পরিচালনা করুন ও exFAT USB তৈরি করুন।"], ["param.sfo এডিটর ও যাচাই", "পুনর্নির্মাণ ছাড়াই PKG-র ভেতরে param.sfo সম্পাদনা ও গভীর যাচাই করুন।"]],
      [["একীভূত সেটিংস", "চারটি একীভূত ট্যাব: চেহারা, PS4 ও নেটওয়ার্ক (লগসহ), ডাউনলোড ও ব্যাকপোর্ট এবং পরিচিতি।"], ["STORM PRISM চেহারা", "গ্লাস ব্লার, ডট গ্রিড ব্যাকড্রপ, 13 থিম, 13 রঙ ও 11 ফন্ট লাইভ প্রিভিউসহ টিউন করুন।"], ["ভাষা, Remote Play ও আপডেট", "16 ভাষা, 75% - 200% স্কেল, Alt+Enter-এ Remote Play পূর্ণ পর্দা এবং GitHub বা STORM GAMES WORLD আপডেট।"]],
    ],
    ja: [
      [["サイドバーと PS4 カード", "左上のボタンでメニューを開閉。下部に IP、ポート、ファームウェア、APU/SoC 温度、各サービスを表示。"], ["ライブラリとストリーム", "PKG・フォルダ・分割・無圧縮 ZIP・直リンクを追加し、名前・コード・言語で検索。"], ["詳細なキュー表", "カバー、PRO/HDR/VR、結合判定、Sony パッチ、重複警告、エラー解析を搭載。"]],
      [["5 ポータルと FPKGi", "タブキャッシュで dlpsgame、catorrent、ps4torrent、torfiles、pshome、FPKGi JSON を即時切替し、画面高さいっぱいの可変カードグリッドで閲覧できます。"], ["認証とフィルタ", "必要時に pshome.org へログインし、導入後の自動削除を設定可能。"], ["キュー追加または直配信", "ウィンドウに合わせたカバーカードから高速展開や FPKGi リンク直送りを行います。"]],
      [["本体タブ", "ゲーム一覧、GoldHEN、パッチ/config/プラグイン、ライブ klog、データベースバックアップ。"], ["公式 GoldHEN と PRX デーモン", "SHA-256 検証付きの SiSTR0 Ko-fi (2.4b19.2) / GitHub 版を取得し、storm_bg_daemon.prx を導入するとゲーム中でも GoldHEN SceShellUI 経由で :12813 から PKG を受信できます。"], ["プラグイン・電源・klog", "11 種の公式プラグイン (game_patch、afr、gamepad_helper、fliprate_remover、no_share_watermark、button_swap、frame_limit、force_1080p_display、force_30_fps、frametime_logger、plugin_loader)、TCP 3232 klog、電源操作を管理。"]],
      [["セーブとトロフィー", "GoldHEN FTP (2121) で読込、keystone 確認、トロフィー同梱バックアップに対応。"], ["保存と復元", "Account ID と keystone SHA-256 を含む ZIP バックアップ。"], ["別 PS4 への転送", "Apollo Save Tool 経由と CE-33116-4 自動警告に対応。"]],
      [["バックポートと FSELF", "1.76 - 14.05 対応の単体/一括作成、Fake SELF 修正、Passcode 抽出。"], ["結合・keystone・USB", "更新の結合、keystone 抽出/注入、exFAT USB フォルダ作成。"], ["param.sfo 編集と検証", "再構築なしで PKG 内の param.sfo を編集し、深い整合性検証を実行。"]],
      [["統一設定", "4 つの統一タブ: 外観、PS4 とネットワーク (イベントログ内蔵)、取得とバックポート、情報。"], ["STORM PRISM 外観設定", "ガラスぼかし、ドットグリッド背景、13 テーマ、13 色、11 フォントをリアルタイムで調整・プレビュー。"], ["言語・Remote Play・更新", "16 言語、75% - 200% 倍率、Alt+Enter での Remote Play フルスクリーン切替、GitHub / STORM GAMES WORLD 更新に対応。"]],
    ],
    zh: [
      [["侧边栏与 PS4 状态卡", "点击左上角汉堡按钮折叠菜单，底部显示 IP、端口、固件、APU/SoC 温度及服务状态。"], ["资源库与直链推流", "支持 PKG、文件夹、分卷、无压缩 ZIP 及直链 URL，按名称、编号或语言搜索。"], ["高信息密度队列", "显示封面、PRO/HDR/VR、配对检测、Sony 补丁、重复提醒及可点击错误解析。"]],
      [["五大门户与 FPKGi", "依托标签页缓存，在 dlpsgame、catorrent、ps4torrent、torfiles、pshome 与 FPKGi JSON 订阅间即时切换，并自适应铺满窗口高度的封面网格。"], ["登录与筛选", "按需登录 pshome.org，仅浏览 PS4 游戏并支持安装后自动清理。"], ["加入队列或直推", "按窗口高度浏览自适应封面卡片，极速解压或将 FPKGi 链接直推 PKG 发送队列。"]],
      [["主机功能标签", "包含已装游戏、GoldHEN、补丁/配置/插件、实时 klog 与数据库备份。"], ["官方 GoldHEN 与 PRX 守护进程", "从 SiSTR0 Ko-fi (2.4b19.2) / GitHub 获取带 SHA-256 校验的版本，并可安装 storm_bg_daemon.prx，在游戏运行期间通过 GoldHEN SceShellUI 于 :12813 端口接收 PKG。"], ["插件、电源与 klog", "管理 11 个官方插件 (game_patch、afr、gamepad_helper、fliprate_remover、no_share_watermark、button_swap、frame_limit、force_1080p_display、force_30_fps、frametime_logger、plugin_loader)、TCP 3232 klog 与电源。"]],
      [["存档与奖杯", "通过 GoldHEN FTP (2121) 读取，检测 keystone 并可选打包奖杯。"], ["备份与还原", "ZIP 备份内含 Account ID 与 keystone SHA-256 清单。"], ["跨主机传输", "支持 Apollo Save Tool 目录并自动提示 CE-33116-4 风险。"]],
      [["降级与 FSELF", "支持 1.76 - 14.05 单包与批量降级、Fake SELF 修补及 passcode 提取。"], ["重配对、keystone 与 USB", "重新绑定更新包、提取/注入 keystone，并一键准备 exFAT USB 目录。"], ["param.sfo 编辑与校验", "无需重新打包即可原地修改 param.sfo，并执行 PKG 深度完整性校验。"]],
      [["统一设置", "四个统一标签页: 外观、PS4 与网络 (内置事件日志)、下载与降级、关于。"], ["STORM PRISM 外观调节", "实时调节并预览玻璃模糊、点阵网格背景、13 套主题、13 种强调色与 11 款字体。"], ["语言、Remote Play 与更新", "支持 16 种语言、75% - 200% 缩放、Alt+Enter 切换 Remote Play 全屏及 GitHub / STORM GAMES WORLD 更新。"]],
    ],
  };

  let curChapter = 0;
  let curStep = 0;
  let boundKey = false;

  function render(mountEl, lang, onLaunchTour) {
    if (!mountEl) return;
    const t = k => window.StormI18n.t(lang, k);
    const ch = CHAPTERS[curChapter] || CHAPTERS[0];
    const pack = STEPS[lang] || STEPS.en;
    const chSteps = pack[curChapter] || STEPS.en[curChapter];
    if (curStep >= chSteps.length) curStep = 0;

    // Screenshots are LTR captures - keep callout box coordinates pinned directly to screenshot pixels even in RTL locales
    const tabsHtml = CHAPTERS.map((c, i) => `<button class="guide-tab ${i === curChapter ? "active" : ""}" data-gch="${i}">${i + 1}. ${t(c.titleKey)}</button>`).join("");
    const overlaysHtml = ch.boxes.map((b, i) => {
      const [x, y, w, h] = b;
      return `<div class="guide-box ${i === curStep ? "active" : ""}" style="left:${x}%;top:${y}%;width:${w}%;height:${h}%"></div>
              <button type="button" class="guide-pin ${i === curStep ? "active" : ""}" data-gst="${i}" style="left:${Math.min(97, Math.max(3, x))}%;top:${Math.min(96, Math.max(4, y))}%">${i + 1}</button>`;
    }).join("");
    const cardsHtml = chSteps.map(([title, body], i) => `
      <div class="guide-step-card ${i === curStep ? "active" : ""}" data-gst="${i}">
        <span class="guide-card-num">${i + 1}</span>
        <div style="min-width:0"><h4>${title}</h4><p>${body}</p></div>
      </div>`).join("");

    mountEl.innerHTML = `
      <div class="page-head">
        <div>
          <b style="font-size:16px">${t("guide_title")}</b>
          <div class="muted" style="font-size:11.5px">${t("guide_subtitle")}</div>
        </div>
        <button class="btn sm primary" id="guideBtnTour">${t("guide_launch_tour")}</button>
      </div>
      <div class="guide-tabs">${tabsHtml}</div>
      <div class="guide-grid">
        <div class="guide-left-col">
          <div class="guide-shot-wrap">
            <img src="${ch.img}" alt="${t(ch.titleKey)}" draggable="false"/>
            ${overlaysHtml}
          </div>
          <div class="guide-kb-strip">
            <strong class="guide-kb-title">${t("kb_title")}:</strong>
            <span><kbd>F11</kbd> ${t("hk_fullscreen")}</span>
            <span><kbd>Ctrl+K</kbd> ${t("search")}</span>
            <span><kbd>F1</kbd> / <kbd>?</kbd> ${t("hk_title")}</span>
            <span><kbd>Ctrl+,</kbd> ${t("nav_settings")}</span>
            <span><kbd>&larr;/&rarr;</kbd> ${t("tour_prev")} / ${t("tour_next")}</span>
            <span><kbd>Esc</kbd> ${t("close")}</span>
          </div>
        </div>
        <div class="guide-steps">
          <div class="guide-steps-list">${cardsHtml}</div>
          <div class="guide-nav-row">
            <button class="btn sm" id="guidePrev" ${curStep === 0 && curChapter === 0 ? "disabled" : ""}>${t("tour_prev")}</button>
            <span class="guide-counter mono">${curChapter + 1} / ${CHAPTERS.length} | ${curStep + 1} / ${chSteps.length}</span>
            <button class="btn sm primary" id="guideNext">${curChapter === CHAPTERS.length - 1 && curStep === chSteps.length - 1 ? t("tour_done") : t("tour_next")}</button>
          </div>
        </div>
      </div>
    `;

    mountEl.querySelectorAll("[data-gch]").forEach(b => b.onclick = () => {
      curChapter = Number(b.dataset.gch);
      curStep = 0;
      render(mountEl, lang, onLaunchTour);
    });
    mountEl.querySelectorAll("[data-gst]").forEach(b => b.onclick = () => {
      curStep = Number(b.dataset.gst);
      render(mountEl, lang, onLaunchTour);
    });
    const prevBtn = mountEl.querySelector("#guidePrev");
    const nextBtn = mountEl.querySelector("#guideNext");
    const tourBtn = mountEl.querySelector("#guideBtnTour");
    if (tourBtn && onLaunchTour) tourBtn.onclick = onLaunchTour;
    if (prevBtn) prevBtn.onclick = () => {
      if (curStep > 0) curStep--;
      else if (curChapter > 0) { curChapter--; curStep = 2; }
      render(mountEl, lang, onLaunchTour);
    };
    if (nextBtn) nextBtn.onclick = () => {
      if (curStep < chSteps.length - 1) curStep++;
      else if (curChapter < CHAPTERS.length - 1) { curChapter++; curStep = 0; }
      else { curChapter = 0; curStep = 0; }
      render(mountEl, lang, onLaunchTour);
    };
    if (!boundKey) {
      boundKey = true;
      document.addEventListener("keydown", e => {
        const pg = document.getElementById("page-guide");
        if (!pg || !pg.classList.contains("active")) return;
        if (e.target && (e.target.tagName === "INPUT" || e.target.tagName === "TEXTAREA")) return;
        if (e.key === "ArrowRight") { const n = document.getElementById("guideNext"); if (n) n.click(); }
        else if (e.key === "ArrowLeft") { const p = document.getElementById("guidePrev"); if (p) p.click(); }
      });
    }
  }

  return { render, CHAPTERS };
})();

window.StormTour = (function () {
  let idx = 0;
  let active = false;
  let ctx = null;

  const TOUR_SELECTORS = [
    ["sender", "#btnToggleSidebar"],
    ["sender", ".sidebar-status-card"],
    ["sender", "#senderAdvisoryBar"],
    ["sender", "#senderLibBar"],
    ["sender", "#senderPlayBar"],
    ["sender", "#queueTableWrap"],
    ["console", "#consoleSubTabs"],
    ["ftp", "#page-ftp .dual-ftp-grid"],
    ["backport", "#page-backport .card"],
    ["settings", "#settingsSubTabs"],
  ];

  const TOUR_TEXTS = {
    en: [
      ["1. Hamburger sidebar toggle", "Collapse or expand the left navigation rail to maximize table space."],
      ["2. Sidebar PS4 card", "Displays IP, active port, firmware, APU/SoC temperatures, and live service indicators."],
      ["3. Checks and stream URL", "Cross-checks installed apps and Sony patches, or add a direct PKG stream URL."],
      ["4. Search, group and post-queue", "Filter by title, code, or language and pick an action after the queue finishes."],
      ["5. Bulk controls and active flags", "Run Send selected, Send all, Pause, Resume, Cancel, and inspect active port/overwrite/auto-backport flags."],
      ["6. Rich queue table", "Shows covers, PRO/HDR/VR, marriage checks, patches, and clickable error badges."],
      ["7. Console, GoldHEN, klog and database", "Manage apps, official GoldHEN releases, 60 FPS patches, live klog, and database backup."],
      ["8. Dual-panel FTP explorer", "Transfer files side-by-side, preview images, and queue PKGs directly."],
      ["9. Backport, remarry, keystone and USB", "Batch backports (1.76 - 14.05), FSELF patching, remarry, and exFAT USB preparation."],
      ["10. Settings and live preview", "16 languages, Auto OS mode, 13 themes, 13 accents, 11 fonts, and updates."],
    ],
    ru: [
      ["1. Кнопка-бутерброд меню", "Сворачивает и разворачивает боковой сайдбар, расширяя рабочую область таблицы."],
      ["2. Карточка PS4 в сайдбаре", "Показывает IP, активный порт, прошивку, температуру APU/SoC и живые статусы сервисов."],
      ["3. Проверка игр и поток URL", "Сверяет очередь с установленными играми и патчами Sony, позволяет добавить прямой URL."],
      ["4. Поиск, группировка и постобработка", "Фильтруйте по названию, коду или языку, выбирайте действие после очереди."],
      ["5. Массовое управление и активные флаги", "Запуск, пауза, возобновление, отмена очереди и индикатор активного порта, перезаписи и автобэкпорта."],
      ["6. Таблица с PRO/HDR/VR и ошибками", "Показывает обложки, языки, связку Base+Update, патчи и кликабельные коды ошибок."],
      ["7. Консоль, GoldHEN, klog и база данных", "Управляйте играми, скачивайте официальный GoldHEN, патчи 60 FPS, klog и резервную копию базы данных."],
      ["8. Двухпанельный FTP-проводник", "Передавайте файлы между ПК и PS4, просматривайте фото и добавляйте PKG в очередь."],
      ["9. Бэкпорт, remarry, keystone и USB", "Пакетный бэкпорт (1.76 - 14.05), FSELF-патчи, привязка обновлений и exFAT USB."],
      ["10. Настройки и предпросмотр", "16 языков, автоопределение, 13 тем, 13 акцентов, 11 шрифтов и обновления."],
    ],
    de: [
      ["1. Hamburger-Menü", "Seitenleiste ein- oder ausklappen, um die Tabelle zu maximieren."],
      ["2. PS4-Statuskarte", "Zeigt IP, Port, Firmware, APU/SoC-Temperatur und Dienststatus."],
      ["3. Prüfungen und Stream-URL", "Gleicht installierte Spiele und Sony-Patches ab oder fügt direkte URLs hinzu."],
      ["4. Suche, Gruppen und Nachlauf", "Nach Titel, Code oder Sprache filtern und Aktion nach Abschluss wählen."],
      ["5. Massensteuerung und aktive Modi", "Senden, Pause, Fortsetzen, Abbrechen sowie Anzeige der aktiven Port- und Backport-Optionen."],
      ["6. Erweiterte Tabelle", "Cover, PRO/HDR/VR, Verknüpfung, Patches und klickbare Fehlercodes."],
      ["7. Konsole, GoldHEN, klog und Datenbank", "Apps, offizielles GoldHEN, 60-FPS-Patches, Live-klog und Datenbank-Backup."],
      ["8. Dual-FTP-Explorer", "Dateien zwischen PC und PS4 übertragen, Bilder prüfen und PKGs einreihen."],
      ["9. Backport, Remarry, Keystone, USB", "Stapel-Backports (1.76 - 14.05), FSELF-Patch, Remarry und exFAT-USB."],
      ["10. Einstellungen und Vorschau", "16 Sprachen, Auto-Modus, 13 Designs, 13 Akzente, 11 Schriften und Updates."],
    ],
    es: [
      ["1. Menú hamburguesa", "Contrae o expande la barra lateral para ganar espacio en la tabla."],
      ["2. Tarjeta PS4", "Muestra IP, puerto, firmware, temperatura APU/SoC y servicios."],
      ["3. Comprobaciones y URL", "Compara con la PS4 y parches Sony, o añade una URL directa de PKG."],
      ["4. Búsqueda y acción final", "Filtra por título, código o idioma y elige qué hacer al terminar la cola."],
      ["5. Control masivo y opciones activas", "Envía, pausa, reanuda o cancela la cola y revisa los indicadores activos de puerto y backport."],
      ["6. Tabla enriquecida", "Portadas, PRO/HDR/VR, vínculo, parches y errores decodificables."],
      ["7. Consola, GoldHEN, klog y base de datos", "Apps, GoldHEN oficial, parches 60 FPS, klog en vivo y copia de base de datos."],
      ["8. Explorador FTP doble", "Transfiere archivos entre PC y PS4, previsualiza imágenes y encola PKGs."],
      ["9. Backport, remarry y USB", "Backports por lotes (1.76 - 14.05), FSELF, remarry y USB exFAT."],
      ["10. Ajustes y vista previa", "16 idiomas, modo Auto, 13 temas, 13 acentos, 11 fuentes y updates."],
    ],
    fr: [
      ["1. Bouton menu", "Repliez ou dépliez la barre latérale pour agrandir le tableau."],
      ["2. Carte PS4", "Affiche IP, port, firmware, température APU/SoC et services."],
      ["3. Vérifications et URL", "Compare avec la PS4 et les patchs Sony ou ajoute une URL PKG directe."],
      ["4. Recherche et action finale", "Filtrez par titre, code ou langue et choisissez l'action après la file."],
      ["5. Actions globales et modes actifs", "Lancez, mettez en pause, reprenez ou annulez la file et consultez les modes actifs."],
      ["6. Tableau enrichi", "Jaquettes, PRO/HDR/VR, lien, patchs et codes d'erreur cliquables."],
      ["7. Console, GoldHEN, klog et base de données", "Apps, GoldHEN officiel, patchs 60 FPS, klog en direct et sauvegarde de base de données."],
      ["8. Explorateur FTP double", "Transférez entre PC et PS4, aperçu d'images et ajout PKG en file."],
      ["9. Backport, remarry et USB", "Backports par lot (1.76 - 14.05), FSELF, remarry et USB exFAT."],
      ["10. Paramètres et aperçu", "16 langues, mode Auto, 13 thèmes, 13 accents, 11 polices et mises à jour."],
    ],
    it: [
      ["1. Pulsante menu", "Comprimi o espandi la barra laterale per avere più spazio."],
      ["2. Scheda PS4", "Mostra IP, porta, firmware, temperatura APU/SoC e servizi."],
      ["3. Controlli e URL", "Confronta con PS4 e patch Sony o aggiungi un URL PKG diretto."],
      ["4. Ricerca e azione finale", "Filtra per titolo, codice o lingua e scegli cosa fare a fine coda."],
      ["5. Controlli multipli e opzioni attive", "Avvia, metti in pausa, riprendi o annulla la coda e verifica i parametri attivi."],
      ["6. Tabella avanzata", "Copertine, PRO/HDR/VR, legame, patch ed errori cliccabili."],
      ["7. Console, GoldHEN, klog e database", "App, GoldHEN ufficiale, patch 60 FPS, klog live e backup database."],
      ["8. Explorer FTP doppio", "Trasferisci tra PC e PS4, anteprima immagini e accoda PKG."],
      ["9. Backport, remarry e USB", "Backport multipli (1.76 - 14.05), FSELF, remarry e USB exFAT."],
      ["10. Impostazioni e anteprima", "16 lingue, Auto, 13 temi, 13 accenti, 11 font e aggiornamenti."],
    ],
    "pt-BR": [
      ["1. Botão menu", "Recolha ou expanda a barra lateral para ampliar a tabela."],
      ["2. Card PS4", "Mostra IP, porta, firmware, temperatura APU/SoC e serviços."],
      ["3. Verificações e URL", "Compara com PS4 e patches Sony ou adiciona URL direta de PKG."],
      ["4. Busca e ação final", "Filtre por título, código ou idioma e escolha a ação pós-fila."],
      ["5. Controles em lote e modos ativos", "Envie, pause, retome ou cancele a fila e acompanhe os modos ativos de porta e backport."],
      ["6. Tabela completa", "Capas, PRO/HDR/VR, vínculo, patches e erros clicáveis."],
      ["7. Console, GoldHEN, klog e banco de dados", "Apps, GoldHEN oficial, patches 60 FPS, klog ao vivo e backup de banco de dados."],
      ["8. FTP duplo", "Transfira entre PC e PS4, veja imagens e enfileire PKGs."],
      ["9. Backport, remarry e USB", "Backports em lote (1.76 - 14.05), FSELF, remarry e USB exFAT."],
      ["10. Configurações e prévia", "16 idiomas, Auto, 13 temas, 13 cores, 11 fontes e atualizações."],
    ],
    vi: [
      ["1. Nút menu", "Ẩn hoặc hiện thanh bên để mở rộng bảng."],
      ["2. Thẻ PS4", "Hiển thị IP, cổng, firmware, nhiệt độ APU/SoC và dịch vụ."],
      ["3. Kiểm tra và URL", "Đối chiếu PS4 và patch Sony hoặc thêm URL PKG trực tiếp."],
      ["4. Tìm kiếm và sau hàng đợi", "Lọc theo tên, mã hoặc ngôn ngữ và chọn hành động sau khi xong."],
      ["5. Điều khiển hàng loạt và trạng thái", "Gửi, tạm dừng, tiếp tục, hủy hàng đợi và xem nhanh các tùy chọn đang bật."],
      ["6. Bảng thông tin đầy đủ", "Ảnh bìa, PRO/HDR/VR, ghép bản, patch và mã lỗi có thể nhấn."],
      ["7. Máy, GoldHEN, klog và cơ sở dữ liệu", "Ứng dụng, GoldHEN chính thức, patch 60 FPS, klog và sao lưu cơ sở dữ liệu."],
      ["8. FTP hai bảng", "Truyền tệp PC/PS4, xem trước ảnh và thêm PKG vào hàng đợi."],
      ["9. Backport, remarry và USB", "Backport hàng loạt (1.76 - 14.05), FSELF, remarry và USB exFAT."],
      ["10. Cài đặt và xem trước", "16 ngôn ngữ, Auto, 13 giao diện, 13 màu, 11 phông và cập nhật."],
    ],
    be: [
      ["1. Кнопка меню", "Згортвае і разгортвае бакавую панэль для пашырэння табліцы."],
      ["2. Картка PS4", "Паказвае IP, порт, прашыўку, тэмпературу APU/SoC і сэрвісы."],
      ["3. Праверкі і паток URL", "Звярае чаргу з PS4 і патчамі Sony, дадае прамыя URL."],
      ["4. Пошук і пасля чаргі", "Фільтруйце па назве, кодзе ці мове і выбірайце дзеянне пасля."],
      ["5. Масавае кіраванне і актыўныя сцягі", "Адпраўка, паўза, аднаўленне, адмена чаргі і індыкатар актыўных налад."],
      ["6. Табліца з PRO/HDR/VR", "Вокладкі, мовы, звязка, патчы і клікабельныя коды памылак."],
      ["7. Кансоль, GoldHEN, klog і база даных", "Гульні, афіцыйны GoldHEN, патчы 60 FPS, klog і рэзервовая копія базы даных."],
      ["8. Двухпанэльны FTP", "Перадача паміж ПК і PS4, прагляд фота і даданне PKG."],
      ["9. Бэкпорт, remarry і USB", "Пакетны бэкпорт (1.76 - 14.05), FSELF, remarry і exFAT USB."],
      ["10. Налады і прагляд", "16 моў, аўтавыбар, 13 тэм, 13 акцэнтаў, 11 шрыфтоў і абнаўленні."],
    ],
    uk: [
      ["1. Кнопка меню", "Згортає та розгортає бічну панель для розширення таблиці."],
      ["2. Картка PS4", "Показує IP, порт, прошивку, температуру APU/SoC і сервіси."],
      ["3. Перевірки та потік URL", "Звіряє чергу з PS4 і патчами Sony, додає прямі URL."],
      ["4. Пошук і після черги", "Фільтруйте за назвою, кодом чи мовою та обирайте дію після."],
      ["5. Масове керування та активні параметри", "Надсилання, пауза, відновлення, скасування черги та індикатор активних опцій."],
      ["6. Таблиця з PRO/HDR/VR", "Обкладинки, мови, зв'язка, патчі та клікабельні коди помилок."],
      ["7. Консоль, GoldHEN, klog і база даних", "Ігри, офіційний GoldHEN, патчі 60 FPS, klog і резервна копія бази даних."],
      ["8. Двопанельний FTP", "Передача між ПК і PS4, перегляд фото та додавання PKG."],
      ["9. Бекпорт, remarry і USB", "Пакетний бекпорт (1.76 - 14.05), FSELF, remarry та exFAT USB."],
      ["10. Налаштування і перегляд", "16 мов, автовибір, 13 тем, 13 акцентів, 11 шрифтів і оновлення."],
    ],
    ur: [
      ["1. مینو بٹن", "جدول کی جگہ بڑھانے کے لیے سائیڈبار کھولیں یا بند کریں۔"],
      ["2. PS4 کارڈ", "IP، پورٹ، فرم ویئر، APU/SoC درجہ حرارت اور سروسز دکھاتا ہے۔"],
      ["3. جانچ اور اسٹریم URL", "PS4 اور Sony پیچز چیک کریں یا براہ راست PKG URL شامل کریں۔"],
      ["4. تلاش اور اختتامی عمل", "نام، کوڈ یا زبان سے فلٹر کریں اور قطار کے بعد کا عمل چنیں۔"],
      ["5. اجتماعی کنٹرول اور فعال اختیارات", "قطار شروع کریں، روکیں، بحال یا منسوخ کریں اور فعال ترتیبات دیکھیں۔"],
      ["6. مکمل جدول", "کور، PRO/HDR/VR، جوڑ کی جانچ، پیچز اور خرابی کی وضاحت۔"],
      ["7. کنسول، GoldHEN، klog اور ڈیٹا بیس", "ایپس، سرکاری GoldHEN، 60 FPS پیچز، klog اور ڈیٹا بیس بیک اپ۔"],
      ["8. دوہرا FTP", "PC اور PS4 کے درمیان فائلیں بھیجیں اور تصاویر دیکھیں۔"],
      ["9. بیک پورٹ، remarry اور USB", "1.76 - 14.05 بیک پورٹ، FSELF، remarry اور exFAT USB۔"],
      ["10. ترتیبات اور پیش نظارہ", "16 زبانیں، آٹو، 13 تھیمز، 13 رنگ، 11 فونٹس اور اپ ڈیٹس۔"],
    ],
    ar: [
      ["1. زر القائمة", "إظهار أو إخفاء الشريط الجانبي لتوسيع مساحة الجدول."],
      ["2. بطاقة PS4", "تعرض IP والمنفذ والنظام وحرارة APU/SoC والخدمات."],
      ["3. الفحص ورابط البث", "مقارنة مع PS4 وتحديثات Sony أو إضافة رابط PKG مباشر."],
      ["4. البحث وما بعد القائمة", "تصفية بالاسم أو الرمز أو اللغة واختيار إجراء الانتهاء."],
      ["5. التحكم الجماعي والوضع النشط", "إرسال وإيقاف مؤقت واستئناف وإلغاء القائمة مع عرض الخيارات النشطة."],
      ["6. جدول غني بالمعلومات", "أغلفة و PRO/HDR/VR وفحص الربط وتحليل الأخطاء."],
      ["7. المنصة و GoldHEN و klog وقواعد البيانات", "الألعاب و GoldHEN الرسمي وباتشات 60 FPS ونسخ قواعد البيانات."],
      ["8. مستكشف FTP مزدوج", "نقل الملفات ومعاينة الصور وإضافة PKG للقائمة."],
      ["9. باكبورت و remarry و USB", "باكبورت دفعي (1.76 - 14.05) و FSELF وتهيئة USB exFAT."],
      ["10. الإعدادات والمعاينة", "16 لغة وكشف تلقائي و 13 سمة و 13 لونا و 11 خطا."],
    ],
    hi: [
      ["1. मेनू बटन", "तालिका के लिए जगह बढ़ाने हेतु साइडबार खोलें या बंद करें।"],
      ["2. PS4 कार्ड", "IP, पोर्ट, फ़र्मवेयर, APU/SoC तापमान और सेवाएं दिखाता है।"],
      ["3. जांच और स्ट्रीम URL", "PS4 व Sony पैच जांचें या सीधा PKG URL जोड़ें।"],
      ["4. खोज और कतार के बाद", "नाम, कोड या भाषा से फ़िल्टर करें और समाप्ति क्रिया चुनें।"],
      ["5. सामूहिक नियंत्रण और सक्रिय विकल्प", "कतार भेजें, रोकें, फिर चलाएं या रद्द करें और सक्रिय विकल्प देखें।"],
      ["6. विस्तृत तालिका", "कवर, PRO/HDR/VR, जोड़ जांच, पैच और क्लिकेबल त्रुटियां।"],
      ["7. कंसोल, GoldHEN, klog और डेटाबेस", "ऐप्स, आधिकारिक GoldHEN, 60 FPS पैच, klog और डेटाबेस बैकअप।"],
      ["8. दोहरा FTP", "PC व PS4 में फ़ाइलें भेजें, छवियां देखें और PKG जोड़ें।"],
      ["9. बैकपोर्ट, remarry और USB", "बैच बैकपोर्ट (1.76 - 14.05), FSELF, remarry और exFAT USB।"],
      ["10. सेटिंग्स और पूर्वावलोकन", "16 भाषाएं, ऑटो मोड, 13 थीम, 13 रंग, 11 फ़ॉन्ट और अपडेट।"],
    ],
    bn: [
      ["1. মেনু বোতাম", "টেবিলের জায়গা বাড়াতে সাইডবার লুকান বা দেখান।"],
      ["2. PS4 কার্ড", "IP, পোর্ট, ফার্মওয়্যার, APU/SoC তাপমাত্রা ও সেবা দেখায়।"],
      ["3. যাচাই ও স্ট্রিম URL", "PS4 ও Sony প্যাচ যাচাই করুন বা সরাসরি PKG URL দিন।"],
      ["4. অনুসন্ধান ও সারির পর", "নাম, কোড বা ভাষায় খুঁজুন ও শেষের কাজ বাছুন।"],
      ["5. বাল্ক নিয়ন্ত্রণ ও সক্রিয় বিকল্প", "সারি পাঠান, বিরতি, পুনরায় শুরু বা বাতিল করুন এবং সক্রিয় বিকল্প দেখুন।"],
      ["6. বিস্তারিত টেবিল", "কভার, PRO/HDR/VR, সংযোগ যাচাই, প্যাচ ও ত্রুটি ডিকোডার।"],
      ["7. কনসোল, GoldHEN, klog ও ডেটাবেস", "অ্যাপ, অফিসিয়াল GoldHEN, 60 FPS প্যাচ, klog ও ডেটাবেস ব্যাকআপ।"],
      ["8. দ্বৈত FTP", "PC ও PS4 ফাইল আদান-প্রদান, ছবি প্রিভিউ ও PKG সারি।"],
      ["9. ব্যাকপোর্ট, remarry ও USB", "ব্যাচ ব্যাকপোর্ট (1.76 - 14.05), FSELF, remarry ও exFAT USB।"],
      ["10. সেটিংস ও প্রিভিউ", "16 ভাষা, অটো, 13 থিম, 13 রঙ, 11 ফন্ট ও আপডেট।"],
    ],
    ja: [
      ["1. メニュー切替ボタン", "サイドバーを開閉してテーブル領域を最大化します。"],
      ["2. PS4 ステータスカード", "IP、ポート、ファームウェア、APU/SoC 温度、各サービスを表示。"],
      ["3. 照合とストリーム URL", "PS4 導入済・Sony パッチ照合、直リンク PKG 追加に対応。"],
      ["4. 検索と完了後アクション", "名前・コード・言語で絞り込み、完了後の動作を設定。"],
      ["5. 一括操作と有効フラグ", "送信・一時停止・再開・キャンセルと有効なポートおよびオプション表示。"],
      ["6. 高密度キュー表", "カバー、PRO/HDR/VR、結合判定、パッチ、エラー解析。"],
      ["7. 本体・GoldHEN・klog・データベース", "アプリ管理、公式 GoldHEN、60 FPS パッチ、klog、データベース保存。"],
      ["8. 2 ペイン FTP", "PC/PS4 間転送、画像プレビュー、PKG キュー追加。"],
      ["9. バックポート・結合・USB", "一括作成 (1.76 - 14.05)、FSELF 修正、結合、exFAT USB。"],
      ["10. 設定とプレビュー", "16 言語、自動判定、13 テーマ、13 色、11 フォント、更新。"],
    ],
    zh: [
      ["1. 菜单折叠按钮", "折叠或展开侧边栏，为队列列表留出最大空间。"],
      ["2. PS4 状态卡片", "显示 IP、端口、固件、APU/SoC 温度与服务状态。"],
      ["3. 校验与推流 URL", "核对 PS4 已装游戏与 Sony 补丁，或添加直链 PKG 地址。"],
      ["4. 搜索与完成后动作", "按名称、编号或语言筛选，并设定队列完成后的动作。"],
      ["5. 批量控制与当前选项", "批量发送、暂停、恢复或取消队列，并查看当前端口与降级选项状态。"],
      ["6. 高信息密度表格", "封面、PRO/HDR/VR、配对检测、补丁及可点击错误解析。"],
      ["7. 主机、GoldHEN、klog 与数据库", "管理游戏、官方 GoldHEN、60 FPS 补丁、klog 与数据库备份。"],
      ["8. 双栏 FTP 浏览器", "PC 与 PS4 并排传输、图片预览并一键将 PKG 加入队列。"],
      ["9. 降级、重配对与 USB", "批量降级 (1.76 - 14.05)、FSELF 修补、重配对及 exFAT USB。"],
      ["10. 设置与实时预览", "16 种语言、自动识别、13 套主题、13 种强调色、11 款字体。"],
    ],
  };

  function stepsFor(lang) {
    const texts = TOUR_TEXTS[lang] || TOUR_TEXTS.en;
    return TOUR_SELECTORS.map(([page, sel], i) => ({ page, sel, title: texts[i][0], body: texts[i][1] }));
  }

  function ensureDom() {
    let root = document.getElementById("tourOverlay");
    if (root) return root;
    root = document.createElement("div");
    root.id = "tourOverlay";
    root.className = "tour-overlay hidden";
    root.innerHTML = `
      <div class="tour-spotlight" id="tourSpot"></div>
      <div class="tour-card" id="tourCard">
        <div class="tour-head">
          <b id="tourTitle"></b>
          <span class="badge cyan" id="tourStepNum"></span>
        </div>
        <div class="tour-body muted" id="tourBody"></div>
        <div class="tour-foot">
          <button class="btn sm" id="tourSkip"></button>
          <div style="flex:1"></div>
          <button class="btn sm" id="tourPrev"></button>
          <button class="btn sm primary" id="tourNext"></button>
        </div>
      </div>
    `;
    document.body.appendChild(root);
    return root;
  }

  function positionCard() {
    if (!active || !ctx) return;
    const list = stepsFor(ctx.getLang());
    const step = list[idx];
    const spot = document.getElementById("tourSpot");
    const card = document.getElementById("tourCard");
    const el = document.querySelector(step.sel);
    if (!el || el.offsetParent === null) {
      spot.style.cssText = "left:50%;top:50%;width:0;height:0;opacity:0";
      card.style.left = "50%"; card.style.top = "50%"; card.style.transform = "translate(-50%, -50%)";
      return;
    }
    try { el.scrollIntoView({ block: "nearest", inline: "nearest" }); } catch (err) { console.debug("[Guide:scrollIntoView]", err); }
    const r = el.getBoundingClientRect();
    const pad = 6;
    const sx = Math.max(4, r.left - pad);
    const sy = Math.max(4, r.top - pad);
    const sw = Math.min(window.innerWidth - sx - 4, r.width + pad * 2);
    const sh = Math.min(window.innerHeight - sy - 4, r.height + pad * 2);
    spot.style.cssText = `left:${sx}px;top:${sy}px;width:${sw}px;height:${sh}px;opacity:1`;
    card.style.transform = "none";
    const cw = Math.min(410, window.innerWidth - 24);
    card.style.width = cw + "px";
    const ch = card.offsetHeight || 170;
    let cx = Math.min(Math.max(12, sx), window.innerWidth - cw - 12);
    let cy = sy + sh + 14;
    if (cy + ch > window.innerHeight - 40) cy = sy - ch - 14;
    if (cy < 12) cy = Math.max(12, Math.min(window.innerHeight - ch - 40, (window.innerHeight - ch) / 2));
    card.style.left = cx + "px";
    card.style.top = cy + "px";
  }

  function renderStep() {
    if (!active || !ctx) return;
    const lang = ctx.getLang();
    const t = k => window.StormI18n.t(lang, k);
    const list = stepsFor(lang);
    const step = list[idx];
    ctx.switchPage(step.page);
    if (document.body.classList.contains("sidebar-collapsed") && (step.sel.includes("sidebar-status-card") || step.sel.includes("sidebar"))) {
      document.body.classList.remove("sidebar-collapsed");
    }
    document.getElementById("tourTitle").textContent = step.title;
    document.getElementById("tourBody").textContent = step.body;
    document.getElementById("tourStepNum").textContent = `${idx + 1} / ${list.length}`;
    document.getElementById("tourSkip").textContent = t("tour_skip");
    document.getElementById("tourPrev").textContent = t("tour_prev");
    document.getElementById("tourPrev").disabled = idx === 0;
    document.getElementById("tourNext").textContent = idx === list.length - 1 ? t("tour_done") : t("tour_next");
    setTimeout(positionCard, 110);
  }

  function finish(markDone) {
    active = false;
    window.removeEventListener("resize", positionCard);
    const root = document.getElementById("tourOverlay");
    if (root) root.classList.add("hidden");
    if (window.StormModalStack && typeof window.StormModalStack.remove === "function") {
      window.StormModalStack.remove("storm-tour");
    }
    if (markDone && ctx && ctx.onComplete) ctx.onComplete();
  }

  function start(options, startAt = 0) {
    if (window.StormContextMenu) window.StormContextMenu.close();
    ctx = options; idx = Math.max(0, startAt); active = true;
    const root = ensureDom();
    root.classList.remove("hidden");
    if (window.StormModalStack && typeof window.StormModalStack.push === "function") {
      window.StormModalStack.push("storm-tour", () => finish(true));
    }
    document.getElementById("tourSkip").onclick = () => finish(true);
    document.getElementById("tourPrev").onclick = () => { if (idx > 0) { idx--; renderStep(); } };
    document.getElementById("tourNext").onclick = () => {
      const list = stepsFor(ctx.getLang());
      if (idx < list.length - 1) { idx++; renderStep(); }
      else finish(true);
    };
    window.removeEventListener("resize", positionCard);
    window.addEventListener("resize", positionCard);
    renderStep();
  }

  return { start, stop: (markDone = true) => finish(markDone), isActive: () => active, renderStep };
})();
