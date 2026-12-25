// Built-in reference guide + 10-step interactive spotlight tour (ASCII '-' only)
window.StormGuide = function (lang) {
  const isRu = ["ru", "uk", "be"].includes(lang);
  if (isRu) {
    return `
      <div class="card"><b>1. Сайдбар, кнопка-бутерброд и карточка PS4</b><p class="muted" style="margin-top:4px">Кнопка-бутерброд в верхнем левом углу сворачивает и разворачивает боковое меню. В нижней карточке сайдбара отображаются IP-адрес, активный или ручной порт, версия ПО, свободное место и статусы сервисов (12813, 12801, 12800, FTP, 9090).</p></div>
      <div class="card"><b>2. Подключение и ручной порт</b><p class="muted" style="margin-top:4px">Автопоиск работает по UDP-маяку (12814) и HTTP-сканеру подсети. При необходимости укажите любой ручной порт прямо на панели отправки, в карточке PS4 или в настройках.</p></div>
      <div class="card"><b>3. Версии, коды, языки и подсказки</b><p class="muted" style="margin-top:4px">В таблице отображаются код игры, регион, тип (FPKG или Retail), версия, минимальное ПО, SDK, найденные языки (RUS и другие), отметки уже установленных игр/обновлений, актуальные патчи Sony и подсказки по бэкпорту.</p></div>
      <div class="card"><b>4. Официальный загрузчик GoldHEN</b><p class="muted" style="margin-top:4px">Во вкладке «Консоль и GoldHEN» можно скачать и распаковать любую официальную версию напрямую с github.com/GoldHEN/GoldHEN с проверкой SHA-256, отправить payload на PS4 (9090) или сохранить goldhen.bin. Новейшие бета-сборки 2.4b18.x доступны на странице Ko-fi автора SiSTR0.</p></div>
      <div class="card"><b>5. Двухпанельный FTP-проводник и сохранения</b><p class="muted" style="margin-top:4px">Слева - локальный ПК, справа - PlayStation 4 (GoldHEN FTP 2121). Доступны загрузка/скачивание, рекурсивный поиск, предпросмотр изображений, добавление PKG в очередь, а также автобэкап и перенос сохранений между консолями.</p></div>
      <div class="card"><b>6. Бэкпорт под все прошивки (3.55 - 14.05)</b><p class="muted" style="margin-top:4px">Поддерживается одиночный и пакетный бэкпорт по своему списку прошивок, извлечение passcode из Base PKG, автобэкпорт маленьких файлов и переименование игр (In-Place, GP4, Live FTP).</p></div>
    `;
  }
  return `
    <div class="card"><b>1. Collapsible sidebar and PS4 card</b><p class="muted" style="margin-top:4px">Use the top-left hamburger button to toggle the sidebar. The bottom status card shows IP address, active or manual port, firmware, free storage, and live service indicators (12813, 12801, 12800, FTP, 9090).</p></div>
    <div class="card"><b>2. Discovery and manual port</b><p class="muted" style="margin-top:4px">Auto-discovery uses UDP 12814 beacon and LAN scan. You can also enter any custom manual port directly in the sender toolbar, console card editor, or settings.</p></div>
    <div class="card"><b>3. Versions, codes, languages, and advisories</b><p class="muted" style="margin-top:4px">Every PKG displays Title ID, region, FPKG/Retail badge, version, min FW, SDK, detected languages, installed/update comparison against PS4, official Sony patch status, and backport recommendations.</p></div>
    <div class="card"><b>4. Official GoldHEN downloader</b><p class="muted" style="margin-top:4px">Download and extract any official release strictly from github.com/GoldHEN/GoldHEN with SHA-256 verification, inject directly to PS4 BinLoader (9090), or export goldhen.bin. Latest 2.4b18.x betas are linked to SiSTR0's official Ko-fi page.</p></div>
    <div class="card"><b>5. Dual-panel FTP and saves</b><p class="muted" style="margin-top:4px">Browse local PC and PS4 side-by-side (GoldHEN FTP 2121), search recursively, preview images, queue PKGs, and run scheduled save backups or console-to-console transfers.</p></div>
    <div class="card"><b>6. Backport tool (3.55 - 14.05)</b><p class="muted" style="margin-top:4px">Includes single and custom multi-firmware batch backporting, Base PKG passcode extraction, automatic small-file backporting, and internal SFO game renaming.</p></div>
  `;
};

window.StormTour = (function () {
  let idx = 0;
  let active = false;
  let ctx = null;

  function stepsFor(lang) {
    const ru = ["ru", "uk", "be"].includes(lang);
    if (ru) return [
      { page: "sender", sel: "#btnToggleSidebar", title: "1. Кнопка-бутерброд меню", body: "Сворачивает и разворачивает боковой сайдбар, расширяя рабочую область таблицы на 100% экрана." },
      { page: "sender", sel: ".sidebar-status-card", title: "2. Карточка PS4 в сайдбаре", body: "Показывает IP-адрес, активный или ручной порт, версию ПО, свободное место и живые статусы сервисов. Нажмите «Настроить», чтобы изменить IP или порт вручную." },
      { page: "sender", sel: "#senderAdvisoryBar", title: "3. Проверка игр и патчей", body: "Сравнивает очередь с установленными играми на PS4 и официальной базой обновлений Sony Orbis, подсвечивая установленные версии, свежие патчи и нужные бэкпорты." },
      { page: "sender", sel: "#senderLibBar", title: "4. Поиск, группировка и столбцы", body: "Добавляйте файлы и папки PKG, фильтруйте по названию, коду или языку, скрывайте закрепленные и настраивайте видимость столбцов." },
      { page: "sender", sel: "#senderPlayBar", title: "5. Ручной порт, перезапись и автобэкпорт", body: "Выбирайте протокол или указывайте порт вручную, включайте перезапись установленных игр, автобэкпорт маленьких файлов и управляйте очередью." },
      { page: "sender", sel: "#queueTableWrap", title: "6. Таблица с языками и версиями", body: "Отображает обложки, языковые метки (RUS и др.), коды, регион, версии, ПО, SDK и статусы. Нажмите кнопку «i», чтобы открыть полный паспорт игры." },
      { page: "console", sel: "#consoleSubTabs", title: "7. Консоль и загрузчик GoldHEN", body: "Запускайте и переименовывайте установленные игры или скачивайте любую официальную версию GoldHEN с github.com/GoldHEN/GoldHEN с отправкой на порт 9090." },
      { page: "ftp", sel: "#page-ftp .dual-ftp-grid", title: "8. Двухпанельный FTP-проводник", body: "Удобная передача файлов между ПК и PS4, рекурсивный поиск, предпросмотр изображений и отправка PKG прямо в очередь." },
      { page: "backport", sel: "#page-backport .card", title: "9. Бэкпорт и passcode", body: "Извлекайте passcode из Base PKG и собирайте бэкпорт под одну или сразу несколько прошивок из вашего списка (3.55 - 14.05)." },
      { page: "settings", sel: "#settingsSubTabs", title: "10. Оформление, сеть и обновления", body: "Настраивайте 16 языков, 9 тем, 13 акцентов, 10 шрифтов, порты и зеркала обновлений GitHub / STORM GAMES WORLD." },
    ];
    return [
      { page: "sender", sel: "#btnToggleSidebar", title: "1. Hamburger sidebar toggle", body: "Collapse or expand the left navigation rail to maximize table space across the whole window." },
      { page: "sender", sel: ".sidebar-status-card", title: "2. Sidebar console status card", body: "Displays IP address, active or manual port, firmware, free storage, and live service indicators. Click Configure to set IP or port manually." },
      { page: "sender", sel: "#senderAdvisoryBar", title: "3. Installed and patch checks", body: "Cross-checks your queue against installed PS4 apps and official Sony Orbis patch XML to flag duplicates, newer patches, and backport needs." },
      { page: "sender", sel: "#senderLibBar", title: "4. Search, grouping, and columns", body: "Add PKGs or folders, filter by title/code/language, hide pinned entries, and toggle visible table columns." },
      { page: "sender", sel: "#senderPlayBar", title: "5. Manual port, overwrite, and auto-backport", body: "Pick a transport or enter a custom port, toggle overwrite mode and small-file auto-backport, and manage bulk playback." },
      { page: "sender", sel: "#queueTableWrap", title: "6. Rich metadata table", body: "Shows covers, language badges, codes, region, versions, FW, SDK, and advisory pills. Click Info to inspect the full game passport." },
      { page: "console", sel: "#consoleSubTabs", title: "7. Console and GoldHEN hub", body: "Launch or rename installed games and download any official GoldHEN release from github.com/GoldHEN/GoldHEN to inject over port 9090." },
      { page: "ftp", sel: "#page-ftp .dual-ftp-grid", title: "8. Dual-panel FTP explorer", body: "Transfer files between PC and PS4 side-by-side, search recursively, preview images, and add PKGs to the queue." },
      { page: "backport", sel: "#page-backport .card", title: "9. Backport and passcode", body: "Extract passcodes from Base PKGs and run single or batch multi-firmware backports (3.55 - 14.05)." },
      { page: "settings", sel: "#settingsSubTabs", title: "10. Canonical settings and updates", body: "Configure 16 languages, 9 themes, 13 accents, 10 fonts, ports, and GitHub / STORM GAMES WORLD update mirrors." },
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
    if (!el || el.offsetParent === null) {
      spot.style.cssText = "left:50%;top:50%;width:0;height:0;opacity:0";
      card.style.left = "50%"; card.style.top = "50%"; card.style.transform = "translate(-50%, -50%)";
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
    ctx = options; idx = Math.max(0, startAt); active = true;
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

  return { start, stop: () => finish(false), isActive: () => active, renderStep };
})();
