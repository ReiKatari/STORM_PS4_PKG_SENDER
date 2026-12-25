// Built-in reference guide + real 8-step interactive spotlight tour
window.StormGuide = function (lang) {
  const isRu = ["ru", "uk", "be"].includes(lang);
  if (isRu) {
    return `
      <div class="card"><b>1. Подключение к PS4</b><p class="muted" style="margin-top:4px">Запустите STORM PS4 PKG INSTALLER на консоли PS4 (порты 12813, 12800, 12801 и UDP-маяк 12814) и нажмите «Найти PS4». Порт выбирается автоматически. Также поддерживается GoldHEN FTP (2121) и DirectPackageInstaller (9090).</p></div>
      <div class="card"><b>2. Группировка, сортировка, пауза и переименование</b><p class="muted" style="margin-top:4px">Все файлы одной игры (Игра, Обновление, Дополнение, Тема) объединяются в удобную группу с общей обложкой и размером. Доступны поиск, сортировка, автобэкпорт малых файлов, массовая и отдельная пауза, запуск и отмена, а также смена внутреннего имени игры в param.sfo.</p></div>
      <div class="card"><b>3. RuTracker PS4 и 5 порталов</b><p class="muted" style="margin-top:4px">Поиск только по играм PS4 на RuTracker, dlpsgame.com, catorrent.net, ps4torrent.net, torfiles.ru и pshome.org (после авторизации в модальном окне). Вы можете автоматически удалять или сохранять файлы после установки.</p></div>
      <div class="card"><b>4. Сверхбыстрая распаковка</b><p class="muted" style="margin-top:4px">Многопоточный движок на Rust (memmap2, rayon, libdeflater SIMD и 4 МБ буферы) распаковывает ZIP, 7z, RAR, TAR.ZST и многотомные .001.</p></div>
      <div class="card"><b>5. Сохранения PS4 и перенос между консолями</b><p class="muted" style="margin-top:4px">Обложки, реальные названия игр, пользователи и Account ID. Одиночный и массовый бэкап, восстановление и прямой перенос с проверкой Account ID и поддержкой Apollo Save Tool.</p></div>
      <div class="card"><b>6. Бэкпорт под все прошивки (3.55 - 14.05)</b><p class="muted" style="margin-top:4px">Поддерживаются все известные прошивки от 3.55 до 14.05. Можно включить автоматический бэкпорт маленьких файлов прямо при отправке.</p></div>
    `;
  }
  return `
    <div class="card"><b>1. Connect to PS4</b><p class="muted" style="margin-top:4px">Launch STORM PS4 PKG INSTALLER on your PS4 (ports 12813, 12800, 12801 + UDP beacon 12814) and click Find PS4. Optimal port is auto-selected.</p></div>
    <div class="card"><b>2. Grouping, sorting, playback, and rename</b><p class="muted" style="margin-top:4px">All files for one game (Game, Update, DLC, Theme) group cleanly under one row with shared cover art, size, search, sorting, auto-backport for small files, bulk and per-item start/pause/cancel, and internal SFO game renaming.</p></div>
    <div class="card"><b>3. RuTracker PS4 and 5 portals</b><p class="muted" style="margin-top:4px">Search strictly PS4 games on RuTracker, dlpsgame.com, catorrent.net, ps4torrent.net, torfiles.ru, and pshome.org (auth dialog included). Choose Keep or Auto-Delete after install.</p></div>
    <div class="card"><b>4. Ultra-fast extraction</b><p class="muted" style="margin-top:4px">Multi-threaded Rust engine (memmap2, rayon, libdeflater SIMD, 4 MB buffers) unpacks ZIP, 7z, RAR, TAR.ZST, and split .001 volumes automatically.</p></div>
    <div class="card"><b>5. PS4 saves and console transfer</b><p class="muted" style="margin-top:4px">Displays real game titles, icons, users, and Account IDs. Single and bulk backup, restore, and console-to-console transfer with Apollo Save Tool staging.</p></div>
    <div class="card"><b>6. Backport tool (3.55 - 14.05)</b><p class="muted" style="margin-top:4px">Full firmware matrix from 3.55 to 14.05 with automatic backporting of small packages during transfer.</p></div>
  `;
};

window.StormTour = (function () {
  let idx = 0;
  let active = false;
  let ctx = null;

  function stepsFor(lang) {
    const ru = ["ru", "uk", "be"].includes(lang);
    if (ru) return [
      { page: "sender", sel: "#btnConsolePill", title: "1. Подключение к PS4", body: "Здесь отображается подключенная консоль, ее IP и прошивка. Нажмите, чтобы открыть поиск по UDP 12814 или добавить PS4 вручную." },
      { page: "sender", sel: "#senderLibBar", title: "2. Поиск, сортировка и группировка", body: "Добавляйте файлы или целые папки PKG. Используйте живой поиск, сортировку по любому полю и группировку, чтобы база, патчи, DLC и темы одной игры всегда были вместе." },
      { page: "sender", sel: "#senderPlayBar", title: "3. Автобэкпорт и управление очередью", body: "Выбирайте оптимальный порт, включайте автоматический бэкпорт маленьких файлов и автоудаление. Управляйте всей очередью кнопками запуска, паузы и отмены." },
      { page: "sender", sel: "#queueTableWrap", title: "4. Таблица пакетов с обложками", body: "Каждая группа и файл показывают реальную обложку игры, код, тип, прошивку, размер и статус. В столбце действий есть отдельные кнопки запуска, паузы, отмены и смены внутреннего имени." },
      { page: "portals", sel: "#portalTabs", title: "5. Игровые порталы PS4 и RuTracker", body: "Встроенный каталог для dlpsgame.com, catorrent.net, ps4torrent.net, torfiles.ru, pshome.org (с окном авторизации) и отдельной вкладки RuTracker PS4." },
      { page: "saves", sel: "#page-saves .toolbar", title: "6. Менеджер сохранений PS4", body: "Загружайте сохранения с обложками, реальными названиями и Account ID. Делайте одиночные и массовые бэкапы, восстанавливайте и переносите сохранения на другую PS4." },
      { page: "backport", sel: "#page-backport .card", title: "7. Бэкпорт и редактор SFO", body: "Собирайте бэкпорт под все прошивки (3.55 - 14.05) и меняйте отображаемое в системе PS4 имя игры." },
      { page: "settings", sel: "#page-settings .settings-scroll", title: "8. Настройки, темы и автобэкпорт", body: "Выберите язык, одну из 9 тем, цвет акцента, шрифт, порог автобэкпорта маленьких файлов и папки хранения. Запустить это обучение повторно можно в любой момент кнопкой «?»." },
    ];
    return [
      { page: "sender", sel: "#btnConsolePill", title: "1. Connect to PS4", body: "Shows your active PS4 console, IP, and firmware. Click to open UDP 12814 discovery or add a console manually." },
      { page: "sender", sel: "#senderLibBar", title: "2. Search, sort, and grouping", body: "Add PKG files or folders. Use live search, sorting, and game grouping to keep base games, updates, DLCs, and themes together." },
      { page: "sender", sel: "#senderPlayBar", title: "3. Auto-backport and bulk controls", body: "Pick optimal transport, toggle automatic backporting for small files and auto-delete, and control the entire queue with Start, Pause, Resume, and Cancel." },
      { page: "sender", sel: "#queueTableWrap", title: "4. Queue table with game covers", body: "Every group and file shows official cover art, code, type, firmware, size, and status, plus per-row Start, Pause, Cancel, Rename, and Remove buttons." },
      { page: "portals", sel: "#portalTabs", title: "5. PS4 portals and RuTracker", body: "Browse strictly PS4 games on dlpsgame.com, catorrent.net, ps4torrent.net, torfiles.ru, pshome.org (auth gate included), and RuTracker PS4." },
      { page: "saves", sel: "#page-saves .toolbar", title: "6. PS4 saves manager", body: "Inspect saves with covers, real titles, and Account IDs. Create single or bulk backups, restore, and transfer directly to another PS4." },
      { page: "backport", sel: "#page-backport .card", title: "7. Backport and SFO editor", body: "Build backports for all firmwares (3.55 - 14.05) and edit internal game titles displayed on PS4." },
      { page: "settings", sel: "#page-settings .settings-scroll", title: "8. Settings, themes, and thresholds", body: "Customize language, 9 themes, accents, fonts, auto-backport size threshold, and folders. Replay this tutorial anytime via the ? button." },
    ];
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
    if (!el) {
      spot.style.cssText = "left:50%;top:50%;width:0;height:0;opacity:0";
      card.style.left = "50%";
      card.style.top = "50%";
      card.style.transform = "translate(-50%, -50%)";
      return;
    }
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
    if (cy + ch > window.innerHeight - 12) {
      cy = sy - ch - 14;
    }
    if (cy < 12) {
      cy = Math.max(12, Math.min(window.innerHeight - ch - 12, (window.innerHeight - ch) / 2));
    }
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
    document.getElementById("tourTitle").textContent = step.title;
    document.getElementById("tourBody").textContent = step.body;
    document.getElementById("tourStepNum").textContent = `${idx + 1} / ${list.length}`;
    document.getElementById("tourSkip").textContent = t("tour_skip");
    document.getElementById("tourPrev").textContent = t("tour_prev");
    document.getElementById("tourPrev").disabled = idx === 0;
    document.getElementById("tourNext").textContent = idx === list.length - 1 ? t("tour_done") : t("tour_next");
    setTimeout(positionCard, 90);
  }

  function finish(markDone) {
    active = false;
    const root = document.getElementById("tourOverlay");
    if (root) root.classList.add("hidden");
    if (markDone && ctx && ctx.onComplete) ctx.onComplete();
  }

  function start(options, startAt = 0) {
    ctx = options;
    idx = Math.max(0, startAt);
    active = true;
    const root = ensureDom();
    root.classList.remove("hidden");
    document.getElementById("tourSkip").onclick = () => finish(true);
    document.getElementById("tourPrev").onclick = () => { if (idx > 0) { idx--; renderStep(); } };
    document.getElementById("tourNext").onclick = () => {
      const list = stepsFor(ctx.getLang());
      if (idx < list.length - 1) { idx++; renderStep(); }
      else finish(true);
    };
    window.addEventListener("resize", positionCard);
    renderStep();
  }

  function stop() { finish(false); }
  function isActive() { return active; }

  return { start, stop, isActive, renderStep };
})();
