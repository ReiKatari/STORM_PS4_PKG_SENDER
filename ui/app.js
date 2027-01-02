// STORM PS4 PKG SENDER 2.8.0 - Unified Frontend Controller (STORM PRISM 5.0.0, ASCII '-' only)
(function () {
  const qs = new URLSearchParams(location.search);
  const TOKEN = qs.get("token") || "";
  let state = {
    version: "2.8.0",
    platform: "windows",
    httpServerPort: 8899,
    isPortable: false,
    resolvedLanguage: "en",
    rutrackerIndexCount: 0,
    patchesCache: {},
    settings: {
      language: "auto", theme: "midnight", accent: "#8B5CF6", font: "Century Gothic",
      navStructure: "s1", iconPack: "sculpted_toy_hd", layoutView: "flagship",
      iconOnlyNav: false, reducedMotion: false,
      glassBlur: 18, glassEnabled: true, dotGridEnabled: true,
      uiScale: 100, uiScaleMode: "auto", ecosystemSync: true, postQueueAction: "none", fanThresholdC: 70,
      myFirmware: "9.00", manualPort: 0, manualFtpPort: 2121,
      manualPayloadPort: 9090, overwriteInstalled: false, autoDeleteAfterInstall: false, hidePinned: false,
      concurrentInstalls: 1, sidebarCollapsed: false, autoBackportSmall: true,
      autoBackportMaxMb: 25, groupByGame: true, tourCompleted: true,
      autoCheckUpdates: true, rutrackerUseDoh: true, rutrackerProxy: "",
      torrentClientMode: "auto", stormTorrentUrl: "http://127.0.0.1:18090",
      stormTorrentPin: "", stormTorrentUser: "", stormTorrentPass: "", stormTorrentAutoImport: true,
      hiddenColumns: [], myBackportFirmwares: ["5.05", "6.72", "7.55", "9.00", "11.00", "12.02", "12.52"],
      updateMirror: "github", skippedVersion: "", fpkgiFeedUrls: [], consoles: [],
    },
    queue: [], pipelineJobs: [], installedApps: [], firmwares: [], logs: [], pshomeLoggedIn: false,
  };

  const DEFAULT_PAGE_SIZE = 20;
  let rtViewMode = (typeof localStorage !== "undefined" && localStorage.getItem("storm_rt_view")) || "grid";
  let stFilterPs4 = true;
  let stPollTimer = null;
  let telemetryTimer = null;
  let rtSearchTimer = null;
  let rtHitsCache = [];
  let rtPage = 1;
  let rtIsLive = false;
  let rtIndexTotal = 0;
  let rtPvcTotal = 0;
  let rtLastQuery = null;
  let rtLastRusOnly = null;
  let rtLoadSeq = 0;
  let bpStartTs = 0;
  let bpTimer = null;
  let sfoCurrentPath = "";

  let activePage = "sender";
  let activeConsoleTab = "apps";
  let activeSettingsTab = "appearance";
  let activePortal = "dlpsgame";
  let portalPage = 1;
  let portalGamesBuffer = [];
  let portalSeenUrls = new Set();
  let portalPageMap = Object.create(null);
  let portalTotalPages = 1;
  let portalTotalKnown = false;
  let portalTotalItems = 0;
  let portalUiPage = 1;
  let portalRemotePage = 1;
  let portalHasMore = false;
  let portalLastQuery = "";
  let portalLoading = false;
  let portalLoadSeq = 0;
  const portalSiteCache = Object.create(null);
  let pshomeSubCat = "";
  let fpkgiPage = 1;
  let savesCache = [];
  let goldhenCache = [];
  let goldhenFilterMyFw = false;
  let ghRepoCache = [];
  let ghRepoKind = "all";
  let ghRepoLoadedKind = "";
  let ghPluginsCache = [];
  let ghPluginsIniLoaded = false;
  let ghConfigLoaded = false;
  let stormBgEnabled = false;
  let stormBgSection = "NPXS20001";
  let consoleAppsLoadedAt = 0;
  let fpkgiCache = [];
  let fpkgiCatFilter = "ALL";
  let fpkgiSearchQuery = "";
  let fpkgiAutoLoadedOnce = false;
  const gameDetailCache = new Map();
  let usbDrivesCache = [];
  let selectedUsbDrive = "";
  let klogLines = [];
  let klogFilter = "ALL";
  let telemetry = { ramMb: 0, cpuThreads: 0, isPortable: false, httpServerPort: 0 };
  let speedHistory = new Array(32).fill(0);
  let queueSearch = "";
  let sortField = "default";
  let sortAsc = true;
  let groupByGame = true;
  let collapsedGroups = new Set();
  let autoTourPrompted = false;
  let localCurrentPath = "";
  let localEntriesCache = [];
  let remoteCurrentPath = "/user/home/";
  let remoteEntriesCache = [];
  let ftpFilterQuery = "";
  let ftpActivePane = "local";
  let localSelectedPaths = new Set();
  let remoteSelectedPaths = new Set();
  let localLastClickedIdx = -1;
  let remoteLastClickedIdx = -1;
  let ftpClipboard = null; // { mode: "cut"|"copy", pane: "local"|"remote", items: [{ path, name, isDir }] }
  let ftpCtxEl = null;
  let sfoCurrentEntries = [];
  let sfoCurrentKind = "pkg";
  let modalDownOnBackdrop = false;
  let isAppFullscreen = false;
  let lastDiagData = null;
  let dismissedErrorSig = "";
  let lastQueueStructSig = "";
  let queueDomDirty = false;
  let lastPipelineStructSig = "";
  let pipelineDomDirty = false;
  let settingsDomDirty = false;
  let portalDetailSeq = 0;
  let lastActiveSpeedNonZero = false;
  let lastChartW = 0;
  let lastChartH = 0;
  let klogRenderPending = false;
  let stormUniversalCtx = null;
  let lastSpeedMeterLit = -1;
  const pageHistory = [];
  const pageRedoStack = [];
  let navigatingHistory = false;

  const THEMES = [
    ["day", "STORM DAY", { bg: "#f8fafd", bg2: "#edf2f8", surface: "#ffffff", surface2: "rgba(241, 245, 251, 0.96)", text: "#000000", muted: "#000000", border: "rgba(15, 23, 42, 0.18)" }],
    ["night", "STORM NIGHT", { bg: "#06070a", bg2: "#0d1016", surface: "#12161f", surface2: "rgba(27, 33, 46, 0.84)", text: "#ffffff", muted: "#ffffff", border: "rgba(255, 255, 255, 0.22)" }],
    ["midnight", "STORM MIDNIGHT", { bg: "#0a091c", bg2: "#121030", surface: "#18163e", surface2: "rgba(34, 31, 84, 0.82)", text: "#ffffff", muted: "#ffffff", border: "rgba(186, 198, 255, 0.26)" }],
    ["dream", "STORM DREAM", { bg: "#e4d2fc", bg2: "#d6bcf9", surface: "#f7eeff", surface2: "rgba(236, 220, 251, 0.92)", text: "#000000", muted: "#000000", border: "rgba(109, 40, 217, 0.34)" }],
    ["elements", "STORM ELEMENTS", { bg: "#efede4", bg2: "#e4e1d5", surface: "#fcfbf7", surface2: "rgba(237, 234, 224, 0.94)", text: "#000000", muted: "#000000", border: "rgba(45, 62, 48, 0.24)" }],
    ["gothic", "STORM GOTHIC", { bg: "#100b14", bg2: "#1a1221", surface: "#21172b", surface2: "rgba(45, 31, 58, 0.84)", text: "#ffffff", muted: "#ffffff", border: "rgba(216, 180, 254, 0.26)" }],
    ["energy", "STORM ENERGY", { bg: "#09121e", bg2: "#101e30", surface: "#15273e", surface2: "rgba(29, 53, 84, 0.84)", text: "#ffffff", muted: "#ffffff", border: "rgba(56, 189, 248, 0.30)" }],
    ["blade", "STORM BLADE", { bg: "#0f1216", bg2: "#181c22", surface: "#1f252d", surface2: "rgba(41, 49, 59, 0.84)", text: "#ffffff", muted: "#ffffff", border: "rgba(203, 213, 225, 0.24)" }],
    ["electro", "STORM ELECTRO", { bg: "#061522", bg2: "#0b2236", surface: "#102d47", surface2: "rgba(23, 61, 94, 0.84)", text: "#ffffff", muted: "#ffffff", border: "rgba(34, 211, 238, 0.32)" }],
    ["fantasy", "STORM FANTASY", { bg: "#130e24", bg2: "#1d1636", surface: "#251c45", surface2: "rgba(49, 37, 90, 0.84)", text: "#ffffff", muted: "#ffffff", border: "rgba(234, 197, 114, 0.34)" }],
    ["cyberpunk_2077", "STORM CYBERPUNK 2077", { bg: "#08070c", bg2: "#14080e", surface: "#1d0c14", surface2: "rgba(40, 16, 27, 0.86)", text: "#ffffff", muted: "#ffffff", border: "rgba(252, 238, 10, 0.48)" }],
    ["warhammer_40k", "STORM WARHAMMER 40K", { bg: "#0b0908", bg2: "#16100e", surface: "#1f1613", surface2: "rgba(43, 29, 25, 0.86)", text: "#ffffff", muted: "#ffffff", border: "rgba(212, 175, 55, 0.52)" }],
    ["city", "STORM CITY", { bg: "#b9c3d1", bg2: "#a8b4c5", surface: "#d3dce7", surface2: "rgba(198, 209, 223, 0.92)", text: "#000000", muted: "#000000", border: "rgba(15, 23, 42, 0.40)" }],
  ];
  const ACCENTS = [
    "#8B5CF6", "#06B6D4", "#3B82F6", "#6366F1", "#14B8A6", "#10B981", "#84CC16",
    "#F59E0B", "#F97316", "#EF4444", "#F43F5E", "#EC4899", "#E2E8F0",
  ];
  // Canonical STORM PRISM WCAG AA (>=4.5:1) deep jewel button gradients with uniform #ffffff text
  const ACCENT_BTN_GRADIENTS = {
    "#8B5CF6": ["#7c3aed", "#6d28d9"],
    "#06B6D4": ["#0e7490", "#155e75"],
    "#3B82F6": ["#2563eb", "#1d4ed8"],
    "#6366F1": ["#4f46e5", "#4338ca"],
    "#14B8A6": ["#0f766e", "#115e59"],
    "#10B981": ["#047857", "#065f46"],
    "#84CC16": ["#4d7c0f", "#3f6212"],
    "#F59E0B": ["#b45309", "#92400e"],
    "#F97316": ["#c2410c", "#9a3412"],
    "#EF4444": ["#dc2626", "#b91c1c"],
    "#F43F5E": ["#e11d48", "#be123c"],
    "#EC4899": ["#db2777", "#be185d"],
    "#E2E8F0": ["#475569", "#334155"],
  };
  const accentBtnPair = hex => ACCENT_BTN_GRADIENTS[String(hex || "").trim().toUpperCase()] || ["#7c3aed", "#6d28d9"];
  const normalizeTheme = th => {
    const k = String(th || "").trim().toLowerCase().replace(/^storm[\s_-]+/, "").replace(/[\s-]+/g, "_");
    if (THEMES.some(x => x[0] === k)) return k;
    if (k === "cyberpunk") return "cyberpunk_2077";
    if (k === "warhammer" || k === "warhammer40k") return "warhammer_40k";
    if (k === "elemental") return "elements";
    if (k === "matrix" || k === "storm") return "electro";
    if (k === "dark") return "blade";
    return "midnight";
  };
  const isLightTheme = th => ["day", "dream", "elements", "city"].includes(normalizeTheme(th));
  const NAV_STRUCTS = [
    { id: "s1", key: "hyp_nav_s1" },
    { id: "s2", key: "hyp_nav_s2" },
    { id: "s3", key: "hyp_nav_s3" },
    { id: "s4", key: "hyp_nav_s4" },
    { id: "s5", key: "hyp_nav_s5" },
  ];
  const LAYOUT_VIEWS = [
    { id: "flagship", key: "hyp_view_flagship" },
    { id: "compact", key: "hyp_view_compact" },
    { id: "minimal", key: "hyp_view_minimal" },
    { id: "cybergrid", key: "hyp_view_cybergrid" },
  ];
  const ICON_PACKS = [
    { id: "sculpted_toy_hd", label: "Точеная 3D-Миниатюра HD" },
    { id: "ultra_gloss_3d", label: "Ультра-четкий Нео-3D Глянец" },
    { id: "jewel_enamel_chrome", label: "Ювелирная Эмаль и Хром" },
    { id: "hyper_vector_25d", label: "Кристальный Гипер-Вектор 2.5D" },
    { id: "studio_cel_vivid", label: "Нео-Поп Цел-Шейдинг 3D" },
    { id: "anodized_neon_precision", label: "Анодированный Титан и Неон" },
    { id: "crisp_optical_glass", label: "Оптический Кристалл" },
    { id: "vivid_porcelain_3d", label: "Глазурованная 3D-Керамика HD" },
    { id: "premium_ink_vivid", label: "Премиум Иллюстрация (Ink & Vivid)" },
    { id: "luxe_electro_3d", label: "Кибер-Золото и Электро" },
  ];
  const normalizeNavStruct = v => {
    const k = String(v || "").trim().toLowerCase();
    return NAV_STRUCTS.some(x => x.id === k) ? k : "s1";
  };
  const normalizeLayoutView = v => {
    const k = String(v || "").trim().toLowerCase();
    return LAYOUT_VIEWS.some(x => x.id === k) ? k : "flagship";
  };
  const normalizeIconPack = v => {
    const k = String(v || "").trim().toLowerCase().replace(/[\s-]+/g, "_");
    return ICON_PACKS.some(x => x.id === k) ? k : "sculpted_toy_hd";
  };
  const normalizeAccent = acc => {
    const k = String(acc || "").trim().toUpperCase();
    if (k === "#00FF66") return "#10B981";
    return ACCENTS.includes(k) ? k : "#8B5CF6";
  };
  const FONTS = [
    { id: "Century Gothic", label: "Century Gothic", family: '"Century Gothic", "Trebuchet MS", sans-serif' },
    { id: "Inter Variable", label: "Inter Variable", family: '"Inter", "Segoe UI", system-ui, sans-serif' },
    { id: "Plus Jakarta Sans", label: "Plus Jakarta Sans", family: '"Plus Jakarta Sans", "Bahnschrift", "Segoe UI", sans-serif' },
    { id: "Geist Sans", label: "Geist Sans", family: '"Geist", "Calibri", "Segoe UI", sans-serif' },
    { id: "Manrope", label: "Manrope", family: '"Manrope", "Corbel", "Segoe UI", sans-serif' },
    { id: "Outfit", label: "Outfit", family: '"Outfit", "Candara", "Segoe UI", sans-serif' },
    { id: "Montserrat", label: "Montserrat", family: '"Montserrat", "Trebuchet MS", "Segoe UI", sans-serif' },
    { id: "Rubik", label: "Rubik", family: '"Rubik", "Verdana", "Segoe UI", sans-serif' },
    { id: "Orbitron", label: "Orbitron", family: '"Orbitron", "Rajdhani", "Franklin Gothic Medium", "Segoe UI", sans-serif' },
    { id: "JetBrains Mono", label: "JetBrains Mono", family: '"JetBrains Mono", "Consolas", monospace' },
    { id: "Fira Code", label: "Fira Code", family: '"Fira Code", "Cascadia Code", "JetBrains Mono", monospace' },
  ];
  const normalizeFont = f => {
    const raw = String(f || "").trim();
    if (!raw) return "Century Gothic";
    if (raw === "Inter") return "Inter Variable";
    if (raw === "Geist") return "Geist Sans";
    if (raw === "Rajdhani") return "Orbitron";
    if (raw === "Cascadia Code") return "Fira Code";
    return FONTS.some(x => x.id === raw) ? raw : "Century Gothic";
  };
  const fontEntry = f => FONTS.find(x => x.id === normalizeFont(f)) || FONTS[0];
  const QUEUE_COLS = [
    { key: "cover", i18n: "col_cover", w: "58px" },
    { key: "title", i18n: "col_title", sort: "title" },
    { key: "tid", i18n: "col_tid", w: "110px" },
    { key: "ver", i18n: "col_ver", w: "94px" },
    { key: "cat", i18n: "col_cat", sort: "type", w: "94px" },
    { key: "fw", i18n: "col_fw", sort: "fw", w: "68px" },
    { key: "size", i18n: "col_size", sort: "size", w: "86px" },
    { key: "status", i18n: "col_status", sort: "status", w: "126px" },
    { key: "actions", i18n: "col_actions", w: "178px" },
  ];

  function activeIconPack() {
    return normalizeIconPack((state.settings && state.settings.iconPack) || "sculpted_toy_hd");
  }
  function monolithIcon(key, size = 16, onAccent = false) {
    if (window.StormPrismIcons && typeof window.StormPrismIcons.render === "function") {
      return window.StormPrismIcons.render(key, size, activeIconPack(), !!onAccent);
    }
    return "";
  }
  const SVG = {
    get play() { return monolithIcon("play", 16); },
    get pause() { return monolithIcon("pause", 16); },
    get stop() { return monolithIcon("stop", 16); },
    get info() { return monolithIcon("info", 16); },
    get edit() { return monolithIcon("edit", 16); },
    get more() { return monolithIcon("more", 16); },
    get x() { return monolithIcon("close", 14); },
    get chev() { return monolithIcon("chevRight", 12); },
    get chevUp() { return monolithIcon("chevUp", 16); },
    get chevDown() { return monolithIcon("chevDown", 16); },
    get dl() { return monolithIcon("download", 16); },
    get folder() { return monolithIcon("folder", 16); },
    get trash() { return monolithIcon("trash", 16); },
    get file() { return monolithIcon("file", 16); },
    get pkg() { return monolithIcon("pkg", 16); },
    get arrowRight() { return monolithIcon("arrowRight", 16); },
    get arrowLeft() { return monolithIcon("arrowLeft", 16); },
    get ext() { return monolithIcon("ext", 14); },
    get bolt() { return monolithIcon("bolt", 14, true); },
    get menu() { return monolithIcon("menu", 16); },
  };

  // Interactive guard + unified double-click / mobile double-tap helper with 450ms debounce
  const INTERACTIVE_SEL = "button,input,select,textarea,a,label,.badge.clickable,.grp-chevron,.icon-btn,.queue-err-line,[data-errcode]";
  const actionInFlight = new Set();
  let lastDblActionAt = 0;
  let mobileDrawerOpen = false;
  let cmdPaletteSelectedIdx = 0;
  let uiReadyNotified = false;

  async function runGuardedAction(key, fn) {
    if (actionInFlight.has(key)) return;
    actionInFlight.add(key);
    try { return await fn(); } finally { actionInFlight.delete(key); }
  }

  function ensureAndroidBgService() {
    if (state.platform === "android" && window.StormAndroid && typeof window.StormAndroid.onAction === "function") {
      try {
        window.StormAndroid.onAction(JSON.stringify({ action: "ensureBackgroundService" }));
      } catch (err) {
        console.debug("[App:androidBgService]", err);
      }
    }
  }

  function bindDoubleAction(el, onSingle, onDouble, allowSelf = false) {
    if (!el) return;
    const isBlockedTarget = e => {
      const hit = e.target && e.target.closest && e.target.closest(INTERACTIVE_SEL);
      return !!(hit && !(allowSelf && hit === el));
    };
    let lastTapAt = 0;
    el.addEventListener("click", e => {
      if (isBlockedTarget(e)) return;
      if (onSingle) onSingle(e);
    });
    el.addEventListener("dblclick", e => {
      if (isBlockedTarget(e)) return;
      const now = Date.now();
      if (now - lastDblActionAt < 450) return;
      lastDblActionAt = now;
      e.preventDefault();
      if (onDouble) onDouble(e);
    });
    el.addEventListener("pointerup", e => {
      if (e.pointerType !== "touch") return;
      if (isBlockedTarget(e)) return;
      const now = Date.now();
      if (now - lastTapAt < 340 && now - lastDblActionAt >= 450) {
        lastTapAt = 0;
        lastDblActionAt = now;
        if (onDouble) onDouble(e);
      } else {
        lastTapAt = now;
      }
    });
  }

  function postNativeIpc(obj) {
    if (window.ipc && typeof window.ipc.postMessage === "function") {
      try {
        window.ipc.postMessage(JSON.stringify(obj));
        return true;
      } catch (err) {
        console.debug("[App:nativeIpc]", err);
      }
    }
    return false;
  }

  function syncSnapMaxRect() {
    if (state.platform === "android") return;
    const btn = $("btnMax");
    if (!btn) return;
    const modalOpen = $("modalBackdrop") && !$("modalBackdrop").classList.contains("hidden");
    const cmdOpen = $("cmdPaletteOverlay") && !$("cmdPaletteOverlay").classList.contains("hidden");
    const portalOpen = !!document.querySelector(".ss-portal");
    const tourOpen = !!(window.StormTour && window.StormTour.isActive());
    const ctxOpen = !!(stormUniversalCtx && stormUniversalCtx.isOpen());
    const r = btn.getBoundingClientRect();
    const visible = !isAppFullscreen && !modalOpen && !cmdOpen && !portalOpen && !tourOpen && !ctxOpen && r.width > 0 && r.height > 0;
    postNativeIpc({
      cmd: "sync_snap_max_rect",
      x: r.left,
      y: r.top,
      w: r.width,
      h: r.height,
      width: r.width,
      height: r.height,
      dpr: window.devicePixelRatio || 1,
      visible,
    });
  }
  const syncWinMaxSnapRect = () => syncSnapMaxRect();
  window.__stormSyncSnapRect = syncSnapMaxRect;

  window.__stormFullscreenChanged = function (active) {
    isAppFullscreen = !!active;
    document.body.classList.toggle("is-fullscreen", isAppFullscreen);
    setTimeout(() => {
      syncSnapMaxRect();
      drawSpeedChart();
    }, 30);
  };

  function notifyUiReady() {
    if (uiReadyNotified) return;
    uiReadyNotified = true;
    postNativeIpc({ cmd: "ui_ready" });
    setTimeout(syncSnapMaxRect, 60);
  }

  window.__stormSnapMaxState = function (st) {
    const btn = $("btnMax");
    if (!btn) return;
    btn.classList.toggle("snap-hover", st === "hover" || st === "down" || st === "active");
    btn.classList.toggle("snap-active", st === "down" || st === "active");
  };

  window.__stormWinMaximized = function (isMax) {
    const btn = $("btnMax");
    if (!btn) return;
    const im = btn.querySelector(".ico-max");
    const ir = btn.querySelector(".ico-restore");
    if (im) im.classList.toggle("hidden", !!isMax);
    if (ir) ir.classList.toggle("hidden", !isMax);
    setTimeout(syncSnapMaxRect, 40);
  };

  window.__stormDropState = function (phase) {
    const ov = $("dropOverlay");
    if (!ov) return;
    const show = phase === "enter" || phase === "over";
    ov.classList.toggle("hidden", !show);
  };

  window.__stormApplyInsets = function (top, right, bottom, left, imeBottom) {
    const root = document.documentElement.style;
    const effBottom = Math.max(0, Number(bottom || 0), Number(imeBottom || 0));
    root.setProperty("--sa-top", `${Math.max(0, Number(top || 0))}px`);
    root.setProperty("--sa-right", `${Math.max(0, Number(right || 0))}px`);
    root.setProperty("--sa-bottom", `${effBottom}px`);
    root.setProperty("--sa-left", `${Math.max(0, Number(left || 0))}px`);
  };

  function setMobileDrawer(open) {
    mobileDrawerOpen = !!open;
    document.body.classList.toggle("mobile-drawer-open", mobileDrawerOpen);
    const scrim = $("sidebarScrim");
    if (scrim) scrim.classList.toggle("hidden", !mobileDrawerOpen);
  }

  function renderMobileBottomNav() {
    const bar = $("mobileBottomNav");
    if (!bar) return;
    const items = [
      { id: "sender", nav: NAV.find(n => n.id === "sender"), mobKey: "mob_sender" },
      { id: "rutracker", nav: NAV.find(n => n.id === "rutracker"), mobKey: "mob_rutracker" },
      { id: "portals", nav: NAV.find(n => n.id === "portals"), mobKey: "mob_portals" },
      { id: "console", nav: NAV.find(n => n.id === "console"), mobKey: "mob_console" },
      { id: "__menu", mobKey: "mob_menu" },
    ];
    bar.innerHTML = items.map(it => {
      if (it.id === "__menu") {
        return `<button type="button" class="mob-nav-btn ${mobileDrawerOpen ? "active" : ""}" data-mob="__menu">${SVG.menu}<span>${esc(t("mob_menu"))}</span></button>`;
      }
      const n = it.nav;
      return `<button type="button" class="mob-nav-btn ${activePage === it.id && !mobileDrawerOpen ? "active" : ""}" data-mob="${it.id}">${renderNavIcon(n, state.settings.iconPack)}<span>${esc(t(it.mobKey))}</span></button>`;
    }).join("");
    bar.querySelectorAll("[data-mob]").forEach(btn => btn.onclick = () => {
      const id = btn.dataset.mob;
      if (id === "__menu") setMobileDrawer(!mobileDrawerOpen);
      else { setMobileDrawer(false); switchPage(id); }
      renderMobileBottomNav();
    });
  }

  function getCmdPaletteItems(query) {
    const q = String(query || "").trim().toLowerCase();
    const out = [];
    NAV.forEach(item => {
      const label = t(item.key);
      if (!q || label.toLowerCase().includes(q) || item.id.includes(q)) {
        out.push({ cat: t("cmd_cat_nav"), label, run: () => switchPage(item.id) });
      }
    });
    const actions = [
      { label: t("add_files"), run: () => ipc("pick_files", { mode: "pkg" }) },
      { label: t("add_folder"), run: () => ipc("pick_folder", { target: "pkgs" }) },
      { label: t("discover_ps4"), run: () => { switchPage("console"); switchConsoleTab("apps"); discoverPs4(); } },
      { label: t("send_all"), run: () => { ensureAndroidBgService(); ipc("send_all", { transport: state.settings.transportMode || "auto", deleteAfter: !!state.settings.autoDeleteAfterInstall }); } },
      { label: t("check_updates"), run: () => ipc("check_updates", { manual: true, mirror: state.settings.updateMirror || "github" }) },
      { label: t("nav_settings"), run: () => { switchPage("settings"); switchSettingsTab("appearance"); } },
    ];
    actions.forEach(a => {
      if (!q || a.label.toLowerCase().includes(q)) out.push({ cat: t("cmd_cat_action"), label: a.label, run: a.run });
    });
    (state.queue || []).slice(0, 60).forEach(it => {
      const label = `${it.alias || it.title} (${it.titleId || it.fileName})`;
      if (!q || label.toLowerCase().includes(q)) {
        out.push({
          cat: t("cmd_cat_queue"),
          label,
          run: () => { switchPage("sender"); openGamePassportModal(it); },
        });
      }
    });
    return out.slice(0, 32);
  }

  function renderCmdPalette() {
    const listEl = $("cmdPaletteList");
    const inp = $("cmdPaletteInput");
    if (!listEl || !inp) return;
    const items = getCmdPaletteItems(inp.value);
    if (cmdPaletteSelectedIdx >= items.length) cmdPaletteSelectedIdx = 0;
    if (!items.length) {
      listEl.innerHTML = `<div class="empty-state" style="padding:14px">${esc(t("msg_no_results"))}</div>`;
      return;
    }
    listEl.innerHTML = items.map((it, i) => `<button type="button" class="hyp-cmd-item ${i === cmdPaletteSelectedIdx ? "selected" : ""}" data-cmdi="${i}"><span>${esc(it.label)}</span><span class="badge xs">${esc(it.cat)}</span></button>`).join("");
    listEl.querySelectorAll("[data-cmdi]").forEach(btn => btn.onclick = () => {
      const it = items[Number(btn.dataset.cmdi)];
      closeCmdPalette();
      if (it && it.run) it.run();
    });
  }

  function openCmdPalette() {
    const ov = $("cmdPaletteOverlay");
    const inp = $("cmdPaletteInput");
    if (!ov || !inp) return;
    ov.classList.remove("hidden");
    inp.value = "";
    cmdPaletteSelectedIdx = 0;
    renderCmdPalette();
    inp.focus();
    if (window.StormModalStack && typeof window.StormModalStack.push === "function") {
      window.StormModalStack.push("storm-cmd-palette", closeCmdPalette);
    }
    syncSnapMaxRect();
  }

  function closeCmdPalette() {
    const ov = $("cmdPaletteOverlay");
    if (ov) ov.classList.add("hidden");
    if (window.StormModalStack && typeof window.StormModalStack.remove === "function") {
      window.StormModalStack.remove("storm-cmd-palette");
    }
    syncSnapMaxRect();
  }

  // Unique multi-color --ico-* nav icons (Law 61 / Law 74, zero duplicates, dark + DAY WCAG AA)
  const NAV = [
    { id: "sender", key: "nav_sender", multi: true, svg: '<path d="M12 2L2 7l10 5 10-5-10-5z" fill="var(--ico-violet)" fill-opacity="0.28" stroke="var(--ico-violet)"/><path d="M2 12l10 5 10-5" stroke="var(--ico-sky)"/><path d="M2 17l10 5 10-5" stroke="var(--ico-cyan)"/>' },
    { id: "rutracker", key: "nav_rutracker", multi: true, svg: '<circle cx="11" cy="11" r="7" fill="var(--ico-sky)" fill-opacity="0.22" stroke="var(--ico-sky)"/><line x1="21" y1="21" x2="16.65" y2="16.65" stroke="var(--ico-indigo)" stroke-width="2.3"/>' },
    { id: "portals", key: "nav_portals", multi: true, svg: '<circle cx="12" cy="12" r="9" fill="var(--ico-pink)" fill-opacity="0.20" stroke="var(--ico-pink)"/><path d="M3 12h18" stroke="var(--ico-violet)"/><path d="M12 3a14 14 0 0 1 0 18" stroke="var(--ico-sky)"/><path d="M12 3a14 14 0 0 0 0 18" stroke="var(--ico-violet)"/>' },
    { id: "downloads", key: "nav_downloads", multi: true, svg: '<path d="M12 3v12" stroke="var(--ico-emerald)"/><path d="M7 10l5 5 5-5" stroke="var(--ico-emerald)"/><path d="M5 21h14" stroke="var(--ico-cyan)"/>' },
    { id: "saves", key: "nav_saves", multi: true, svg: '<path d="M19 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11l5 5v11a2 2 0 0 1-2 2z" fill="var(--ico-amber)" fill-opacity="0.22" stroke="var(--ico-amber)"/><polyline points="17 21 17 13 7 13 7 21" stroke="var(--ico-orange)"/><line x1="7" y1="3" x2="7" y2="8" stroke="var(--ico-orange)"/>' },
    { id: "console", key: "nav_console", multi: true, svg: '<rect x="2" y="6" width="20" height="12" rx="3" fill="var(--ico-indigo)" fill-opacity="0.24" stroke="var(--ico-indigo)"/><line x1="6" y1="12" x2="10" y2="12" stroke="var(--ico-emerald)"/><line x1="8" y1="10" x2="8" y2="14" stroke="var(--ico-emerald)"/><circle cx="16" cy="11" r="1.1" fill="var(--ico-amber)" stroke="none"/><circle cx="18.3" cy="13.2" r="1.1" fill="var(--ico-pink)" stroke="none"/>' },
    { id: "remoteplay", key: "nav_remoteplay", multi: true, svg: '<rect x="2" y="3" width="20" height="13" rx="2.5" fill="var(--ico-indigo)" fill-opacity="0.24" stroke="var(--ico-sky)"/><path d="M8 21h8" stroke="var(--ico-cyan)"/><path d="M12 16v5" stroke="var(--ico-cyan)"/><path d="M7.5 9.5h3M9 8v3" stroke="var(--ico-emerald)"/><circle cx="15.5" cy="8.5" r="1" fill="var(--ico-pink)" stroke="none"/><circle cx="17.3" cy="10.3" r="1" fill="var(--ico-amber)" stroke="none"/>' },
    { id: "ftp", key: "nav_ftp", multi: true, svg: '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" fill="var(--ico-teal)" fill-opacity="0.24" stroke="var(--ico-teal)"/><path d="M8 14h8" stroke="var(--ico-sky)"/>' },
    { id: "backport", key: "nav_backport", multi: true, svg: '<path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z" fill="var(--ico-rose)" fill-opacity="0.22" stroke="var(--ico-rose)"/><path d="M9 12l2 2 4-4" stroke="var(--ico-amber)"/>' },
    { id: "guide", key: "nav_guide", multi: true, svg: '<path d="M2 4h7a4 4 0 0 1 4 4v12a3 3 0 0 0-3-3H2z" fill="var(--ico-sky)" fill-opacity="0.22" stroke="var(--ico-sky)"/><path d="M22 4h-7a4 4 0 0 0-4 4v12a3 3 0 0 1 3-3h8z" fill="var(--ico-indigo)" fill-opacity="0.22" stroke="var(--ico-indigo)"/>' },
    { id: "settings", key: "nav_settings", multi: true, svg: '<circle cx="12" cy="12" r="3" fill="var(--ico-cyan)" fill-opacity="0.28" stroke="var(--ico-cyan)"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06-2 2-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21h-2.8v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06-2-2 .06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3v-2.8h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06 2-2 .06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3h2.8v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06 2 2-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21v2.8h-.09a1.65 1.65 0 0 0-1.51 1z" stroke="var(--ico-violet)"/>' },
  ];

  const NAV_PRISM_ICON = {
    sender: "launcher",
    rutracker: "torrent",
    portals: "database",
    downloads: "download",
    saves: "shield",
    console: "cpu",
    remoteplay: "remote",
    ftp: "folder",
    backport: "sparkles",
    guide: "reader",
    settings: "settings",
  };
  function renderNavIcon(item, iconPack) {
    const pk = normalizeIconPack(iconPack || (state.settings && state.settings.iconPack));
    const key = NAV_PRISM_ICON[item.id];
    if (key && window.StormPrismIcons && typeof window.StormPrismIcons.render === "function") {
      return `<span class="nav-ico nav-ico-prism">${window.StormPrismIcons.render(key, 24, pk)}</span>`;
    }
    return `<span class="nav-ico nav-ico-multi"><svg class="storm-ico" viewBox="0 0 24 24" fill="none" stroke="var(--ico-sky)" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${item.svg}</svg></span>`;
  }

  const detectOsLangFromState = () => {
    const raw = String(state.osLanguage || state.resolvedLanguage || (typeof navigator !== "undefined" && navigator.language) || "en").toLowerCase().replace("_", "-");
    if (raw.startsWith("pt")) return "pt-BR";
    if (raw.startsWith("zh")) return "zh";
    const two = raw.split("-")[0];
    return window.StormI18n.LANGS.some(l => l.code === two) ? two : "en";
  };
  const lang = () => window.StormI18n.resolveLang(state.settings && state.settings.language, state.osLanguage || state.resolvedLanguage);
  const t = k => window.StormI18n.t(lang(), k);
  const tr = (k, fallback = "") => {
    const res = t(k);
    if (res && res !== k) return res;
    return fallback || k;
  };
  const fmtDt = raw => window.StormI18n.fmtDateTime(lang(), raw);
  const esc = s => String(s == null ? "" : s).replace(/[&<>"']/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
  const $ = id => document.getElementById(id);
  function copyToClipboard(text) {
    const val = String(text || "");
    if (!val) return;
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(val).catch(err => {
        console.debug("[App:clipboardWrite]", err);
      });
    }
    ipc("copy_text", { text: val });
    toast("ok", tr("copied_ok", "Copied"));
  }
  // STORM PRISM: All harmonized semantic/primary jewel buttons strictly use #ffffff text (WCAG AA >= 4.5:1)
  const accentFgFor = () => "#ffffff";
  const tempCls = c => c > 80 ? "temp-hot" : c >= 75 ? "temp-warn" : "temp-ok";
  const themeDef = id => THEMES.find(x => x[0] === normalizeTheme(id)) || THEMES[2];

  const COMMA_DECIMAL_LANGS = new Set(["ru", "be", "uk", "de", "fr", "es", "it", "pt-BR", "vi"]);
  const fmtNum = (val, digits = 0) => {
    const n = Number(val || 0);
    const fixed = n.toFixed(digits);
    const [intPart, fracPart] = fixed.split(".");
    const useComma = COMMA_DECIMAL_LANGS.has(lang());
    const sep = useComma ? " " : ",";
    const grouped = intPart.replace(/\B(?=(\d{3})+(?!\d))/g, sep);
    return fracPart != null ? `${grouped}${useComma ? "," : "."}${fracPart}` : grouped;
  };
  const fmtBytes = b => {
    const n = Number(b || 0);
    if (n >= 1073741824) return fmtNum(n / 1073741824, 2) + " " + t("unit_gb");
    if (n >= 1048576) return fmtNum(n / 1048576, 1) + " " + t("unit_mb");
    if (n >= 1024) return fmtNum(n / 1024, 0) + " " + t("unit_kb");
    return fmtNum(n, 0) + " " + t("unit_b");
  };
  const activeCon = () => (state.settings.consoles || []).find(c => c.id === state.settings.activeConsoleId) || (state.settings.consoles || [])[0] || null;
  const colHidden = k => (state.settings.hiddenColumns || []).includes(k);
  const catLabel = c => {
    const k = String(c || "GAME").trim().toUpperCase();
    const mapped = (k === "PATCH" || k === "GP") ? "UPDATE" : (k === "GD" ? "GAME" : (k === "AC" ? "DLC" : (k === "TH" ? "THEME" : k)));
    return t(`cat_${mapped}`);
  };
  const stLabel = s => {
    const k = String(s || "IDLE").trim().toUpperCase();
    const mapped = (k === "COMPLETED" || k === "DONE") ? "INSTALLED" : k;
    return t(`st_${mapped}`);
  };
  const stageLabel = s => t(`stage_${s || "queued"}`);
  const portLabel = (m, mp) => {
    const p = Number(mp || 0);
    if (p > 0) return `${p} (${t("port_manual")})`;
    if (!m || m === "auto") return t("port_auto");
    return m.toUpperCase();
  };
  const imgOrigin = () => "";
  const cleanVerBadge = v => String(v || "").trim().replace(/^[vV]+[\s._-]*(?=\d)/, "");
  const isSafeLocalOrRasterData = u => {
    if (!u) return false;
    if (/^\/(?!\/)[^'"\\()<>;\s]*$/.test(u)) return true;
    return /^data:image\/(?:png|jpeg|jpg|webp|gif);base64,[A-Za-z0-9+/=]+$/i.test(u);
  };
  const proxyCover = (site, url, title = "", tid = "") => {
    const raw = String(url || "").trim();
    const rawLow = raw.toLowerCase();
    if (raw && (raw.startsWith("/") || rawLow.startsWith("data:"))) {
      return isSafeLocalOrRasterData(raw) ? raw : "/assets/icon_128.png";
    }
    if (!raw && !title && !tid) return "/assets/icon_128.png";
    const qs = [
      `site=${encodeURIComponent(site || "")}`,
      `url=${encodeURIComponent(raw)}`,
      title ? `title=${encodeURIComponent(title)}` : "",
      tid ? `tid=${encodeURIComponent(tid)}` : "",
      `token=${encodeURIComponent(TOKEN)}`,
    ].filter(Boolean).join("&");
    return `${imgOrigin()}/api/img-proxy?${qs}`;
  };
  const rtCoverUrl = h => `${imgOrigin()}/api/title-cover?tid=${encodeURIComponent(h.titleId || "")}&title=${encodeURIComponent(h.title || "")}&token=${encodeURIComponent(TOKEN)}`;
  function debounce(fn, waitMs = 120) {
    let timer = null;
    return function (...args) {
      if (timer) clearTimeout(timer);
      timer = setTimeout(() => {
        timer = null;
        fn.apply(this, args);
      }, waitMs);
    };
  }
  const prewarmedUrls = new Set();
  function prewarmImages(urls) {
    if (!Array.isArray(urls) || !urls.length) return;
    const todo = urls.filter(u => u && !prewarmedUrls.has(u)).slice(0, 24);
    if (!todo.length) return;
    const run = () => {
      if (document.hidden) return;
      todo.forEach(u => {
        if (prewarmedUrls.size > 400) prewarmedUrls.clear();
        prewarmedUrls.add(u);
        const img = new Image();
        img.decoding = "async";
        img.src = u;
      });
    };
    if (typeof requestIdleCallback === "function") {
      requestIdleCallback(run, { timeout: 1500 });
    } else {
      setTimeout(run, 180);
    }
  }
  let gridRefitRaf = null;
  const gridRefitPending = new Set();
  function scheduleGridRefit(kind) {
    if (!kind) return;
    gridRefitPending.add(kind);
    if (gridRefitRaf !== null) return;
    gridRefitRaf = requestAnimationFrame(() => {
      gridRefitRaf = null;
      const kinds = Array.from(gridRefitPending);
      gridRefitPending.clear();
      kinds.forEach(k => {
        if (k === "rt" && activePage === "rutracker" && rtViewMode === "grid") {
          const el = $("rtGrid");
          const rect = el ? el.getBoundingClientRect() : null;
          if (rect && rect.width >= 120 && rect.height >= 120) renderRuTrackerPage();
        } else if (k === "portal" && activePage === "portals") {
          const el = $("portalGrid");
          const rect = el ? el.getBoundingClientRect() : null;
          if (rect && rect.width >= 120 && rect.height >= 120) {
            if (activePortal === "fpkgi") renderFpkgiGrid(getFilteredFpkgiItems());
            else renderPortalBufferPage();
          }
        }
      });
    });
  }
  function getGridPageSize(gridEl, minW = 175, minCardH = 268, chromeH = 112) {
    if (!gridEl) return DEFAULT_PAGE_SIZE;
    const cs = getComputedStyle(gridEl);
    const padX = (parseFloat(cs.paddingLeft) || 0) + (parseFloat(cs.paddingRight) || 0);
    const padY = (parseFloat(cs.paddingTop) || 0) + (parseFloat(cs.paddingBottom) || 0);
    const rect = gridEl.getBoundingClientRect();
    const isUnconstrained = window.innerWidth <= 860 || cs.overflowY === "visible";
    const rawH = isUnconstrained ? Math.max(360, window.innerHeight - 230) : rect.height;
    const w = Math.max(0, rect.width - padX);
    const h = Math.max(0, rawH - padY);
    if (w < 120 || h < 120) {
      const kind = gridEl.id === "rtGrid" ? "rt" : gridEl.id === "portalGrid" ? "portal" : "";
      scheduleGridRefit(kind);
      return DEFAULT_PAGE_SIZE;
    }
    const rootStyle = getComputedStyle(document.documentElement);
    const rawScale = parseFloat(rootStyle.getPropertyValue("--storm-ui-scale"));
    const fontFallback = (parseFloat(rootStyle.fontSize) || 16) / 16;
    const uiScale = Math.max(0.75, Math.min(2.0, Number.isFinite(rawScale) && rawScale > 0 ? rawScale : fontFallback));
    const effMinW = Math.round(minW * uiScale);
    const effMinCardH = Math.round(minCardH * uiScale);
    const effChromeH = Math.round(chromeH * uiScale);
    const effSmallW = Math.round(140 * uiScale);
    const effSlack = Math.round(28 * uiScale);
    const effHeadroom = Math.round(92 * uiScale);
    const colGap = parseFloat(cs.columnGap) || 10;
    const rowGap = parseFloat(cs.rowGap) || 10;
    const cols = w < 520
      ? Math.max(1, Math.min(2, Math.floor((w + colGap) / (effSmallW + colGap))))
      : Math.max(1, Math.floor((w + colGap) / (effMinW + colGap)));
    let rows = Math.max(2, Math.floor((h + rowGap) / (effMinCardH + rowGap)));
    const used = rows * effMinCardH + (rows - 1) * rowGap;
    const rem = h - used;
    if (rem > effMinCardH * 0.45 && Math.floor((h - rows * rowGap) / (rows + 1)) >= effMinCardH - effSlack) {
      rows++;
    }
    const rawCardH = Math.max(effMinCardH - effSlack, Math.floor((h - (rows - 1) * rowGap) / rows));
    const idealCardH = Math.min(effMinCardH + effHeadroom, rawCardH);
    const coverH = Math.max(Math.round(120 * Math.min(uiScale, 1.4)), idealCardH - effChromeH);
    gridEl.style.setProperty("--grid-cols", String(cols));
    gridEl.style.setProperty("--grid-card-h", `${idealCardH}px`);
    gridEl.style.setProperty("--grid-cover-h", `${coverH}px`);
    const maxRows = Math.max(1, Math.floor(96 / cols));
    return Math.min(96, cols * Math.min(rows, maxRows));
  }
  function getTablePageSize(wrapEl, rowH = 34) {
    if (!wrapEl) return DEFAULT_PAGE_SIZE;
    const cs = getComputedStyle(wrapEl);
    const isUnconstrained = window.innerWidth <= 860 || cs.overflowY === "visible";
    const h = isUnconstrained ? Math.max(360, window.innerHeight - 230) : wrapEl.clientHeight;
    if (wrapEl.clientWidth < 120 || h < 120) return DEFAULT_PAGE_SIZE;
    return Math.min(80, Math.max(14, Math.ceil((h - 34) / rowH)));
  }
  function getRtPageSize() {
    return rtViewMode === "grid"
      ? getGridPageSize($("rtGrid"), 175, 290, 134)
      : getTablePageSize($("rtTableWrap"), 34);
  }
  function getPortalPageSize() {
    return getGridPageSize($("portalGrid"), 175, activePortal === "fpkgi" ? 298 : 272, activePortal === "fpkgi" ? 134 : 118);
  }
  function sendWindowCmd(action) {
    if (window.ipc && typeof window.ipc.postMessage === "function") {
      try {
        window.ipc.postMessage(JSON.stringify({ cmd: "window_cmd", action }));
        return;
      } catch (err) {
        console.debug("[App:windowCmd]", err);
      }
    }
    ipc("window_cmd", { action });
  }
  const fwNum = s => {
    const m = String(s || "0").match(/(\d+)\.(\d+)/);
    return m ? Number(m[1]) * 100 + Number(m[2].padEnd(2, "0").slice(0, 2)) : 0;
  };
  const updateRangePct = el => {
    if (!el) return;
    const min = el.min !== "" ? Number(el.min) : 0;
    const max = el.max !== "" ? Number(el.max) : 100;
    const val = el.value !== "" ? Number(el.value) : min;
    const pct = max > min ? Math.max(0, Math.min(100, ((val - min) / (max - min)) * 100)) : 0;
    const pctStr = `${pct.toFixed(1)}%`;
    el.style.setProperty("--st-pct", pctStr);
    el.style.setProperty("--range-pct", pctStr);
  };
  function syncAllRangePcts(root) {
    (root || document).querySelectorAll('input[type="range"]').forEach(el => {
      updateRangePct(el);
      if (!el.dataset.stPctBound) {
        el.dataset.stPctBound = "1";
        el.addEventListener("input", () => updateRangePct(el));
      }
    });
  }
  function updateSpeedMeter(speedMbs) {
    const meter = $("stSpeedMeter");
    if (!meter) return;
    const sp = Math.max(0, Number(speedMbs || 0));
    const ratio = sp <= 0 ? 0 : Math.max(0, Math.min(1, Math.log10(1 + sp) / Math.log10(101)));
    const activeCount = sp <= 0 ? 0 : Math.max(1, Math.min(12, Math.round(ratio * 12)));
    const segs = meter.querySelectorAll(".st-meter-seg");
    const sig = `${activeCount}:${segs.length}`;
    if (sig === lastSpeedMeterLit) return;
    lastSpeedMeterLit = sig;
    meter.setAttribute("aria-valuenow", String(Math.round(ratio * 100)));
    segs.forEach((seg, idx) => {
      seg.classList.toggle("is-on", idx < activeCount);
    });
  }
  const hexToRgb = hex => {
    const h = String(hex || "#8B5CF6").replace("#", "");
    const n = parseInt(h.length === 3 ? h.split("").map(x => x + x).join("") : h, 16);
    return `${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255}`;
  };
  const pathSep = p => String(p || "").includes("\\") ? "\\" : "/";
  const joinPath = (base, name) => {
    const sep = pathSep(base);
    return `${String(base || "").replace(/[\\/]+$/, "")}${sep}${name}`;
  };

  async function ipc(cmd, payload = {}) {
    const r = await fetch(`/api/cmd${TOKEN ? "?token=" + encodeURIComponent(TOKEN) : ""}`, {
      method: "POST",
      headers: { "Content-Type": "application/json", "X-Storm-Token": TOKEN },
      body: JSON.stringify({ cmd, payload }),
    });
    const out = await r.json();
    if (out && out.ok && (cmd === "send_all" || cmd === "send_selected" || cmd === "send_single" || cmd === "start_pipeline")) {
      ensureAndroidBgService();
    }
    return out;
  }

  function localizeError(raw) {
    const s = String(raw || "").trim();
    if (!s) return t("err_network");
    const low = s.toLowerCase();
    if (low.includes("error decoding response body")) return t("err_decode_body");
    if (low.includes("timed out") || low.includes("timeout")) return t("err_timeout");
    if (low.includes("cloudflare") || low.includes("cf-challenge") || low.includes("just a moment")) return t("err_cloudflare");
    if (low.includes("auth required") || low.includes("login_failed") || low.includes("unauthorized")) return t("err_auth_required");
    if (low.includes("ps4 offline")) return t("err_ps4_offline");
    if (low.includes("storm torrent") && (low.includes("refused") || low.includes("error sending") || low.includes("offline"))) return t("err_st_offline");
    if (low.includes("dns") || low.includes("error sending request") || low.includes("connection refused")) return t("err_network");
    return s;
  }

  function toast(kind, text) {
    const wrap = $("toastWrap");
    if (!wrap) return;
    const el = document.createElement("div");
    el.className = `toast ${kind || ""}`;
    el.textContent = kind === "err" ? localizeError(text) : String(text || "");
    wrap.appendChild(el);
    setTimeout(() => el.remove(), 4200);
  }

  function openModal(title, bodyHtml, buttons = [], extraClass = "") {
    const card = $("modalCard");
    card.className = `modal-card ${extraClass}`.trim();
    $("modalTitle").textContent = title;
    $("modalBody").innerHTML = bodyHtml;
    const foot = $("modalFoot");
    foot.innerHTML = "";
    buttons.forEach(b => {
      const btn = document.createElement("button");
      btn.className = `btn ${b.cls || ""}`;
      btn.textContent = b.label;
      btn.onclick = b.onClick || closeModal;
      foot.appendChild(btn);
    });
    if (!buttons.length) {
      const closeBtn = document.createElement("button");
      closeBtn.className = "btn";
      closeBtn.textContent = t("close");
      closeBtn.onclick = closeModal;
      foot.appendChild(closeBtn);
    }
    $("modalBackdrop").classList.remove("hidden");
    if (window.StormModalStack && typeof window.StormModalStack.push === "function") {
      window.StormModalStack.push("storm-main-modal", closeModal);
    }
    syncSnapMaxRect();
  }

  function closeModal() {
    $("modalBackdrop").classList.add("hidden");
    if (window.StormModalStack && typeof window.StormModalStack.remove === "function") {
      window.StormModalStack.remove("storm-main-modal");
    }
    syncSnapMaxRect();
  }

  const backdrop = $("modalBackdrop");
  backdrop.addEventListener("pointerdown", e => { modalDownOnBackdrop = (e.target === backdrop); });
  backdrop.addEventListener("click", e => {
    if (e.target === backdrop && modalDownOnBackdrop) closeModal();
    modalDownOnBackdrop = false;
  });

  function showExitConfirm() {
    openModal("STORM PS4 PKG SENDER", `<div style="text-align:center;font-size:13.4px">${esc(t("exit_confirm"))}</div>`, [
      { label: t("cancel"), onClick: closeModal },
      { label: t("exit_btn"), cls: "danger", onClick: () => {
        if (state.platform === "android" && window.StormAndroid && typeof window.StormAndroid.onAction === "function") {
          try {
            window.StormAndroid.onAction(JSON.stringify({ action: "exitApp" }));
          } catch (err) {
            console.debug("[App:androidExit]", err);
          }
        }
        ipc("force_quit");
      } },
    ]);
  }

  function openGuidePage() {
    switchPage("guide");
  }

  function isTypingTarget(el) {
    if (!el) return false;
    const tag = String(el.tagName || "").toUpperCase();
    return tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || !!el.isContentEditable;
  }

  function openHotkeyMapModal() {
    const rows = [
      ["F11", t("hk_fullscreen")],
      ["Esc", t("hk_esc")],
      ["Ctrl+K", t("hk_cmd")],
      ["Ctrl+F", t("hk_find")],
      ["Ctrl+,", t("hk_settings")],
      ["Ctrl+B", t("hk_sidebar")],
      ["F1 / ?", t("hk_help")],
      ["F5 / Ctrl+R", t("hk_refresh")],
      ["Ctrl+S", t("hk_save")],
      ["Ctrl+Z / Ctrl+Y", t("hk_undo_redo")],
      ["Ctrl++ / - / 0", t("hk_zoom")],
      ["Ctrl+1..6", t("hk_tabs")],
      ["Alt+1..5", t("hk_subtabs")],
    ];
    openModal(t("hk_title"), `
      <div class="hk-grid">
        ${rows.map(([k, lbl]) => `<div class="hk-row"><span>${esc(lbl)}</span><kbd class="hyp-kbd">${esc(k)}</kbd></div>`).join("")}
      </div>
    `, [
      { label: t("hk_open_guide"), cls: "primary", onClick: () => { closeModal(); openGuidePage(); } },
      { label: t("close"), onClick: closeModal },
    ]);
  }

  const SCALE_STEPS = [75, 85, 100, 115, 125, 150, 175, 200];
  function adjustUiScale(mode) {
    if (state.platform === "android") return;
    if (mode === "reset") {
      state.settings.uiScaleMode = "auto";
      state.settings.uiScale = 100;
    } else {
      const cur = state.settings.uiScaleMode === "auto" ? 100 : Number(state.settings.uiScale || 100);
      let idx = SCALE_STEPS.findIndex(v => v >= cur);
      if (idx < 0) idx = 2;
      idx = Math.max(0, Math.min(SCALE_STEPS.length - 1, idx + (mode === "up" ? 1 : -1)));
      state.settings.uiScaleMode = "manual";
      state.settings.uiScale = SCALE_STEPS[idx];
    }
    applyThemeSettings();
    renderSettingsControls();
    ipc("save_settings", { uiScaleMode: state.settings.uiScaleMode, uiScale: state.settings.uiScale });
  }

  function focusActiveSearch() {
    const map = {
      sender: "queueSearchInput",
      rutracker: "rtSearchInput",
      portals: activePortal === "fpkgi" ? "fpkgiSourceInput" : "portalSearchInput",
      console: activeConsoleTab === "ghhub" ? "ghRepoSearch" : "manualIpInput",
      ftp: "ftpSearchInput",
      downloads: "dlDirectUrl",
    };
    const el = $(map[activePage]);
    if (el && el.offsetParent !== null) {
      el.focus();
      if (typeof el.select === "function") el.select();
    } else {
      openCmdPalette();
    }
  }

  function refreshActiveView() {
    if (activePage === "sender") {
      ipc("sync_installed_apps").then(r => { if (r.ok) toast("ok", `${t("msg_synced")} ${r.data.count}`); else toast("err", r.error); });
    } else if (activePage === "rutracker") {
      if (rtIsLive) runRuTrackerSearch();
      else runRuTrackerInstant();
    } else if (activePage === "portals") {
      if (activePortal === "fpkgi") loadFpkgiFeed();
      else loadPortal(true);
    } else if (activePage === "downloads") {
      loadStormTorrentState();
    } else if (activePage === "saves") {
      loadSaves();
    } else if (activePage === "console") {
      if (activeConsoleTab === "apps") { loadConsoleApps(); refreshConsoleDiagnostics(true); }
      else if (activeConsoleTab === "goldhen") loadGoldhenReleases();
      else if (activeConsoleTab === "ghhub") loadGhHubAll(true);
    } else if (activePage === "ftp") {
      loadLocalFs(localCurrentPath || state.settings.downloadDir || "");
      loadFtp(remoteCurrentPath || "/user/home/");
    } else if (activePage === "backport") {
      refreshUsbDrives();
    }
  }

  function saveActiveView() {
    if (activePage === "settings") {
      if (activeSettingsTab === "network" && $("btnSaveNetSettings")) $("btnSaveNetSettings").click();
      else if (activeSettingsTab === "downloads" && $("btnSaveSettings")) $("btnSaveSettings").click();
      else ipc("save_settings", state.settings).then(() => toast("ok", t("msg_saved")));
    } else if (activePage === "console" && activeConsoleTab === "ghhub") {
      if ($("btnGhCfgSave")) $("btnGhCfgSave").click();
    } else if (activePage === "backport" && sfoCurrentPath && $("btnSfoSaveInplace")) {
      $("btnSfoSaveInplace").click();
    } else {
      ipc("save_settings", state.settings).then(() => toast("ok", t("msg_saved")));
    }
  }

  function handleEscapeLifo() {
    if (ftpCtxEl) { closeFtpCtxMenu(); return true; }
    if (stormUniversalCtx && stormUniversalCtx.isOpen()) { stormUniversalCtx.close(); return true; }
    if (window.StormTour && window.StormTour.isActive()) { window.StormTour.stop(); return true; }
    if ($("cmdPaletteOverlay") && !$("cmdPaletteOverlay").classList.contains("hidden")) { closeCmdPalette(); return true; }
    if (document.querySelector(".ss-portal")) { closeDropdownPortal(); return true; }
    if (gdLightboxEl) { closeScreenshotLightbox(); return true; }
    if (window.StormModalStack && typeof window.StormModalStack.closeTop === "function" && window.StormModalStack.closeTop()) { return true; }
    if (!backdrop.classList.contains("hidden")) { closeModal(); return true; }
    if (mobileDrawerOpen) { setMobileDrawer(false); renderMobileBottomNav(); return true; }
    if (window.StormRemotePlay && typeof window.StormRemotePlay.exitFullscreen === "function" && window.StormRemotePlay.exitFullscreen()) {
      return true;
    }
    if (isAppFullscreen && state.platform !== "android") {
      sendWindowCmd("exit_fullscreen");
      return true;
    }
    return false;
  }

  window.__stormOnBack = window.__stormBack = function () {
    if (handleEscapeLifo()) return true;
    if (activePage === "remoteplay" && window.StormRemotePlay && window.StormRemotePlay.isStreaming()) {
      window.StormRemotePlay.disconnect();
      return true;
    }
    if (activePage !== "sender") { switchPage("sender"); return true; }
    showExitConfirm();
    return true;
  };

  // Law 77 (DEF-021): Complete Physical e.code Hotkey Matrix (RU + EN layout parity) + F11 Fullscreen
  document.addEventListener("keydown", e => {
    const code = e.code || "";
    const ctrl = !!(e.ctrlKey || e.metaKey);
    const alt = !!e.altKey;
    const shift = !!e.shiftKey;
    const typing = isTypingTarget(e.target);

    if (code === "F11" && !ctrl && !alt && state.platform !== "android") {
      e.preventDefault();
      sendWindowCmd("toggle_fullscreen");
      return;
    }
    if (code === "Escape" || e.key === "Escape") {
      if (handleEscapeLifo()) e.preventDefault();
      return;
    }
    if (ctrl && !alt && code === "KeyK") {
      e.preventDefault();
      if ($("cmdPaletteOverlay") && !$("cmdPaletteOverlay").classList.contains("hidden")) closeCmdPalette();
      else openCmdPalette();
      return;
    }
    if (ctrl && !alt && code === "KeyF") {
      e.preventDefault();
      focusActiveSearch();
      return;
    }
    if (ctrl && !alt && code === "Comma") {
      e.preventDefault();
      switchPage("settings");
      return;
    }
    if (ctrl && !alt && !shift && code === "KeyS") {
      e.preventDefault();
      saveActiveView();
      return;
    }
    if (ctrl && !alt && (code === "Equal" || code === "NumpadAdd")) {
      e.preventDefault();
      adjustUiScale("up");
      return;
    }
    if (ctrl && !alt && (code === "Minus" || code === "NumpadSubtract")) {
      e.preventDefault();
      adjustUiScale("down");
      return;
    }
    if (ctrl && !alt && (code === "Digit0" || code === "Numpad0")) {
      e.preventDefault();
      adjustUiScale("reset");
      return;
    }
    if (typing) return;

    if (code === "F1" || (!ctrl && !alt && shift && code === "Slash") || (!ctrl && !alt && e.key === "?")) {
      e.preventDefault();
      openHotkeyMapModal();
      return;
    }
    if (ctrl && !alt && !shift && code === "KeyB") {
      e.preventDefault();
      if ($("btnToggleSidebar")) $("btnToggleSidebar").click();
      return;
    }
    if (code === "F5" || (ctrl && !alt && code === "KeyR")) {
      e.preventDefault();
      refreshActiveView();
      return;
    }
    if (ctrl && !alt && !shift && code === "KeyZ") {
      if (pageHistory.length) {
        e.preventDefault();
        const prev = pageHistory.pop();
        pageRedoStack.push(activePage);
        navigatingHistory = true;
        switchPage(prev);
        navigatingHistory = false;
      }
      return;
    }
    if (ctrl && !alt && (code === "KeyY" || (shift && code === "KeyZ"))) {
      if (pageRedoStack.length) {
        e.preventDefault();
        const next = pageRedoStack.pop();
        pageHistory.push(activePage);
        navigatingHistory = true;
        switchPage(next);
        navigatingHistory = false;
      }
      return;
    }
    if (ctrl && !alt && !shift && /^Digit[1-6]$/.test(code)) {
      const idx = Number(code.slice(5)) - 1;
      const pages = ["sender", "rutracker", "portals", "downloads", "saves", "console"];
      if (pages[idx]) {
        e.preventDefault();
        switchPage(pages[idx]);
      }
      return;
    }
    if (alt && !ctrl && !shift && /^Digit[1-5]$/.test(code)) {
      const idx = Number(code.slice(5)) - 1;
      if (activePage === "console") {
        const tabs = ["apps", "goldhen", "ghhub", "klog", "db"];
        if (tabs[idx]) { e.preventDefault(); switchConsoleTab(tabs[idx]); }
      } else if (activePage === "settings") {
        const tabs = ["appearance", "network", "downloads", "about"];
        if (tabs[idx]) { e.preventDefault(); switchSettingsTab(tabs[idx]); }
      } else if (activePage === "portals") {
        const sites = ["dlpsgame", "catorrent", "ps4torrent", "torfiles", "pshome"];
        if (sites[idx]) {
          e.preventDefault();
          const btn = document.querySelector(`.portal-tab[data-site="${sites[idx]}"]`);
          if (btn) btn.click();
        }
      }
    }
  });

  function closeDropdownPortal() {
    document.querySelectorAll(".ss-portal").forEach(el => el.remove());
    if (window.StormModalStack && typeof window.StormModalStack.remove === "function") {
      window.StormModalStack.remove("storm-dropdown-portal");
    }
    syncSnapMaxRect();
  }

  function renderDropdown(mountId, options, currentVal, onChange, title = "", iconHtml = "", opts = {}) {
    const wrap = $(mountId);
    if (!wrap) return;
    const cols = Number((opts && opts.cols) || 1);
    const field = wrap.closest(".set-field");
    const lblEl = field ? field.querySelector(".set-label") : null;
    const lblIconSvg = lblEl ? lblEl.querySelector("svg") : null;
    const ico = iconHtml || (lblIconSvg ? lblIconSvg.outerHTML : "");
    const resolvedTitle = title || (lblEl ? lblEl.textContent.trim() : "");
    let activeVal = currentVal;
    const cur = options.find(o => o.value === activeVal) || options[0] || { value: "", label: "-" };
    const curIco = cur.iconHtml || ico;
    wrap.innerHTML = `<button type="button" class="storm-select-trigger"><span class="ss-trig-left">${curIco}<span class="ss-trig-label">${esc(cur.label)}</span></span><span class="ss-chev monolith-ico-slot">${monolithIcon("chevDown", 14)}</span></button>`;
    const btn = wrap.querySelector(".storm-select-trigger");
    btn.onclick = e => {
      e.stopPropagation();
      closeDropdownPortal();
      const portal = document.createElement("div");
      portal.className = "ss-portal";
      portal.setAttribute("role", "dialog");
      portal.setAttribute("aria-modal", "true");
      const menu = document.createElement("div");
      menu.className = `ss-menu${cols === 3 ? " ss-cols-3" : ""}`;
      const headTitle = resolvedTitle || cur.label || "";
      if (headTitle) {
        const hd = document.createElement("div");
        hd.className = "ss-head";
        hd.innerHTML = `<span class="ss-head-title">${ico}<span>${esc(headTitle)}</span></span>`;
        menu.appendChild(hd);
      }
      const list = document.createElement("div");
      list.className = `ss-list${cols === 3 ? " ss-cols-3" : ""}`;
      options.forEach(opt => {
        const item = document.createElement("button");
        item.type = "button";
        item.className = `ss-item ${opt.value === activeVal ? "selected" : ""}`;
        item.innerHTML = `<span class="ss-mark"></span>${opt.iconHtml || ""}<span>${esc(opt.label)}</span>`;
        item.onclick = ev => {
          ev.stopPropagation();
          activeVal = opt.value;
          const lblSpan = btn.querySelector(".ss-trig-label");
          if (lblSpan) lblSpan.textContent = opt.label;
          const leftEl = btn.querySelector(".ss-trig-left");
          if (leftEl && (opt.iconHtml || ico)) {
            leftEl.innerHTML = `${opt.iconHtml || ico}<span class="ss-trig-label">${esc(opt.label)}</span>`;
          }
          closeDropdownPortal();
          onChange(opt.value);
        };
        if (opts && typeof opts.onPreview === "function") {
          item.onpointerenter = () => opts.onPreview(opt.value);
          item.onfocus = () => opts.onPreview(opt.value);
          item.onpointerleave = () => opts.onPreview(null);
          item.onblur = () => opts.onPreview(null);
        }
        list.appendChild(item);
      });
      menu.appendChild(list);
      const foot = document.createElement("div");
      foot.className = "ss-foot";
      const closeBtn = document.createElement("button");
      closeBtn.type = "button";
      closeBtn.className = "btn";
      closeBtn.textContent = t("close");
      closeBtn.onclick = ev => {
        ev.stopPropagation();
        closeDropdownPortal();
      };
      foot.appendChild(closeBtn);
      menu.appendChild(foot);
      portal.appendChild(menu);
      let downOnPortal = false;
      portal.addEventListener("pointerdown", ev => { downOnPortal = (ev.target === portal); });
      portal.addEventListener("click", ev => {
        if (ev.target === portal && downOnPortal) closeDropdownPortal();
        downOnPortal = false;
      });
      document.body.appendChild(portal);
      if (window.StormModalStack && typeof window.StormModalStack.push === "function") {
        window.StormModalStack.push("storm-dropdown-portal", closeDropdownPortal);
      }
      syncSnapMaxRect();
      const selEl = list.querySelector(".ss-item.selected");
      if (selEl && typeof selEl.scrollIntoView === "function") {
        selEl.scrollIntoView({ block: "nearest" });
      }
    };
  }

  function renderPaginationBar(mountId, currentPage, totalPages, totalItems, hasMoreRemote, onPageChange, isLoading = false, pageSize = DEFAULT_PAGE_SIZE) {
    const el = $(mountId);
    if (!el) return;
    const ps = Math.max(1, Number(pageSize || DEFAULT_PAGE_SIZE));
    const tp = Math.max(1, Number(totalPages || 1));
    const cp = Math.max(1, Math.min(Number(currentPage || 1), hasMoreRemote ? Math.max(tp, Number(currentPage || 1) + 1) : tp));
    const total = Math.max(0, Number(totalItems || 0));
    const from = total === 0 ? 0 : (cp - 1) * ps + 1;
    const to = Math.min(total, cp * ps);
    const totalDisp = hasMoreRemote ? `${total}+` : String(total);
    const infoTxt = `${t("pg_showing")} ${from}-${to} ${t("pg_of")} ${totalDisp} ${t("pg_items")}`;
    const pages = [];
    const winStart = Math.max(1, cp - 2);
    const winEnd = Math.min(tp, cp + 2);
    if (winStart > 1) pages.push(1);
    if (winStart > 2) pages.push("...");
    for (let p = winStart; p <= winEnd; p++) pages.push(p);
    if (winEnd < tp - 1) pages.push("...");
    if (winEnd < tp) pages.push(tp);
    const canPrev = cp > 1;
    const canNext = cp < tp || !!hasMoreRemote;
    const nextLbl = isLoading ? `${esc(t("pg_next"))} ...` : `${esc(t("pg_next"))} &rsaquo;`;
    el.innerHTML = `
      <div class="pg-left">
        <span class="pg-info">${esc(infoTxt)}</span>
        <span class="pg-pill-meta">${ps} / ${esc(t("pg_per_page"))}</span>
      </div>
      <div class="pg-center">
        <button type="button" class="pg-btn" data-pg="1" ${canPrev ? "" : "disabled"} data-storm-tip="1">&laquo;</button>
        <button type="button" class="pg-btn pg-nav" data-pg="${cp - 1}" ${canPrev ? "" : "disabled"}>&lsaquo; ${esc(t("pg_prev"))}</button>
        ${pages.map(p => p === "..."
          ? `<span class="pg-ellipsis">...</span>`
          : `<button type="button" class="pg-btn ${p === cp ? "active" : ""}" data-pg="${p}">${p}</button>`
        ).join("")}
        <button type="button" class="pg-btn pg-nav" data-pg="${cp + 1}" ${canNext ? "" : "disabled"}>${nextLbl}</button>
        <button type="button" class="pg-btn" data-pg="${tp}" ${(!hasMoreRemote && cp < tp) ? "" : "disabled"} data-storm-tip="${tp}">&raquo;</button>
      </div>
      <div class="pg-right">
        <span class="pg-jump-lbl">${esc(t("pg_jump_lbl"))}</span>
        <input type="number" min="1" max="${hasMoreRemote ? 9999 : tp}" value="${cp}" class="pg-jump-input" data-pg-jump="1"/>
        <span class="muted mono" style="font-size:11px">/ ${hasMoreRemote ? `${tp}+` : tp}</span>
        <button type="button" class="pg-btn" data-pg-go="1">&rarr;</button>
      </div>`;
    el.querySelectorAll("[data-pg]").forEach(btn => {
      btn.onclick = () => {
        const target = Number(btn.dataset.pg);
        if (target >= 1 && target !== cp) onPageChange(target);
      };
    });
    const jumpIn = el.querySelector("[data-pg-jump]");
    const jumpBtn = el.querySelector("[data-pg-go]");
    const doJump = () => {
      if (!jumpIn) return;
      const raw = Number(jumpIn.value || cp);
      const target = hasMoreRemote ? Math.max(1, raw) : Math.max(1, Math.min(tp, raw));
      if (target !== cp) onPageChange(target);
    };
    if (jumpBtn) jumpBtn.onclick = doJump;
    if (jumpIn) jumpIn.onkeydown = ev => { if (ev.key === "Enter") doJump(); };
  }

  // Live Appearance Preview updater (STORM PRISM 5.0.0, DEF-047 multi-axis live stage)
  function updateAppearancePreview(overrides = null) {
    const el = $("appearancePreview");
    const badge = $("previewStateBadge");
    const sample = $("previewFontSample");
    if (!el) return;
    const s = state.settings;
    const tId = normalizeTheme((overrides && overrides.theme) || s.theme || "midnight");
    const acc = normalizeAccent((overrides && overrides.accent) || s.accent || "#8B5CF6");
    const [btnTop, btnBot] = accentBtnPair(acc);
    const fObj = fontEntry((overrides && overrides.font) || s.font || "Century Gothic");
    const ns = normalizeNavStruct((overrides && overrides.navStructure) || s.navStructure);
    const lv = normalizeLayoutView((overrides && overrides.layoutView) || s.layoutView);
    const ip = normalizeIconPack((overrides && overrides.iconPack) || s.iconPack);
    const lg = (overrides && overrides.language) || (s.language === "auto" ? detectOsLangFromState() : (s.language || detectOsLangFromState()));
    const scVal = (overrides && overrides.uiScale !== undefined)
      ? overrides.uiScale
      : (s.uiScaleMode === "auto" ? "auto" : (Number(s.uiScale || 100) / 100));
    const td = themeDef(tId);
    const pal = td[2];
    el.dataset.previewTheme = tId;
    el.style.setProperty("--prev-bg", pal.bg);
    el.style.setProperty("--prev-bg-2", pal.bg2);
    el.style.setProperty("--prev-surface", pal.surface);
    el.style.setProperty("--prev-surface-2", pal.surface2 || pal.surface);
    el.style.setProperty("--prev-text", pal.text);
    el.style.setProperty("--prev-muted", pal.muted);
    el.style.setProperty("--prev-border", pal.border || `rgba(${hexToRgb(acc)}, 0.30)`);
    el.style.setProperty("--prev-accent", acc);
    el.style.setProperty("--prev-accent-rgb", hexToRgb(acc));
    el.style.setProperty("--prev-accent-fg", "#ffffff");
    el.style.setProperty("--prev-btn-top", btnTop);
    el.style.setProperty("--prev-btn-bot", btnBot);
    el.style.setProperty("--prev-font", fObj.family);
    if (sample) sample.textContent = fObj.label;
    if (window.StormLivePreview && typeof window.StormLivePreview.renderStage === "function") {
      const themeIdx = Math.max(0, THEMES.findIndex(x => x[0] === tId));
      const tCode = `t${String(themeIdx + 1).padStart(2, "0")}`;
      const accEntry = Object.entries(window.StormLivePreview.ACCENTS || {}).find(([, meta]) => meta && meta.hex && meta.hex.toUpperCase() === acc.toUpperCase());
      const previewLabel = overrides ? `${td[1]} - ${ip}` : "";
      el.style.padding = "0";
      el.style.border = "none";
      el.style.background = "transparent";
      window.StormLivePreview.renderStage(el, {
        theme: tCode,
        accent: accEntry ? accEntry[0] : "default",
        font: fObj.id,
        scale: scVal,
        structId: ns,
        viewMode: lv,
        iconPack: ip,
        lang: lg,
      }, { isPreview: !!overrides, previewLabel });
    }
    if (badge) {
      const prefix = t(overrides ? "prev_state_preview" : "prev_state_saved");
      badge.textContent = `${prefix}: ${td[1]} - ${String(acc).toUpperCase()} - ${fObj.label}`;
      badge.className = `preview-state-badge${overrides ? " is-hovering" : ""}`;
    }
  }

  function updateSenderFlagsBadge() {
    const b = $("senderActiveFlagsBadge");
    if (!b) return;
    const s = state.settings || {};
    const parts = [];
    if (Number(s.manualPort || 0) > 0) parts.push(`${t("port_ph")}: ${s.manualPort}`);
    if (s.overwriteInstalled) parts.push(t("overwrite_lbl"));
    if (s.autoBackportSmall !== false) parts.push(t("auto_bp_lbl"));
    if (s.autoDeleteAfterInstall) parts.push(t("col_autodel"));
    if (!parts.length) parts.push(t("nav_settings"));
    b.textContent = parts.join(" | ");
    b.title = t("nav_settings");
  }

  function applyThemeSettings() {
    const s = state.settings;
    const activeLang = lang();
    const normTheme = normalizeTheme(s.theme);
    const acc = normalizeAccent(s.accent);
    const [btnTop, btnBot] = accentBtnPair(acc);
    const fObj = fontEntry(s.font);
    const navStruct = normalizeNavStruct(s.navStructure);
    const layoutView = normalizeLayoutView(s.layoutView);
    const iconPack = normalizeIconPack(s.iconPack);
    const rawBlur = s.glassBlur;
    const parsedBlur = (rawBlur === null || rawBlur === undefined || rawBlur === "") ? NaN : Number(rawBlur);
    const glassBlur = Math.max(0, Math.min(28, Number.isFinite(parsedBlur) ? Math.round(parsedBlur) : 18));
    const glassEnabled = s.glassEnabled !== false;
    const dotGridEnabled = s.dotGridEnabled !== false;
    const isAndroid = state.platform === "android";
    s.theme = normTheme;
    s.accent = acc;
    s.font = fObj.id;
    s.navStructure = navStruct;
    s.layoutView = layoutView;
    s.iconPack = iconPack;
    s.glassBlur = glassBlur;
    s.glassEnabled = glassEnabled;
    s.dotGridEnabled = dotGridEnabled;

    document.documentElement.classList.toggle("is-android", isAndroid);
    const cls = [
      `theme-${normTheme.replace(/_/g, "-")}`,
      (s.sidebarCollapsed || s.iconOnlyNav) ? "sidebar-collapsed" : "",
      s.reducedMotion ? "reduced-motion" : "",
      !glassEnabled ? "st-no-glass" : "",
      !dotGridEnabled ? "st-no-dots" : "",
      isAndroid ? "platform-android" : "",
      mobileDrawerOpen ? "mobile-drawer-open" : "",
      isAppFullscreen ? "is-fullscreen" : "",
    ].filter(Boolean).join(" ");
    document.body.className = cls;
    document.body.classList.toggle("st-no-glass", !glassEnabled);
    document.body.classList.toggle("st-no-dots", !dotGridEnabled);
    document.documentElement.removeAttribute("data-design-system");
    const themeIdx = Math.max(0, THEMES.findIndex(x => x[0] === normTheme));
    document.body.dataset.theme = `t${String(themeIdx + 1).padStart(2, "0")}`;
    document.body.dataset.struct = isAndroid ? "s1" : navStruct;
    document.body.dataset.view = layoutView;
    document.body.dataset.iconPack = iconPack;

    const pal = themeDef(normTheme)[2];
    const lightMode = isLightTheme(normTheme);
    document.documentElement.style.setProperty("--accent", acc);
    document.documentElement.style.setProperty("--accent-rgb", hexToRgb(acc));
    document.documentElement.style.setProperty("--accent-fg", "#ffffff");
    document.documentElement.style.setProperty("--s-btn-top", btnTop);
    document.documentElement.style.setProperty("--s-btn-bot", btnBot);
    document.documentElement.style.setProperty("--font-family", fObj.family);
    document.documentElement.style.setProperty("--st-glass-blur", `${glassEnabled ? glassBlur : 0}px`);
    let metaScheme = document.querySelector('meta[name="color-scheme"]');
    if (!metaScheme) {
      metaScheme = document.createElement("meta");
      metaScheme.name = "color-scheme";
      document.head.appendChild(metaScheme);
    }
    metaScheme.content = lightMode ? "only light" : "only dark";
    let metaThemeColor = document.querySelector('meta[name="theme-color"]');
    if (!metaThemeColor) {
      metaThemeColor = document.createElement("meta");
      metaThemeColor.name = "theme-color";
      document.head.appendChild(metaThemeColor);
    }
    metaThemeColor.content = pal.bg;

    const gbEl = $("setGlassBlur");
    if (gbEl) {
      if (document.activeElement !== gbEl) gbEl.value = String(glassBlur);
      updateRangePct(gbEl);
    }
    if ($("valGlassBlur")) $("valGlassBlur").textContent = `${glassBlur}px`;
    if ($("setGlassEnabled")) $("setGlassEnabled").checked = glassEnabled;
    if ($("setDotGridEnabled")) $("setDotGridEnabled").checked = dotGridEnabled;
    syncAllRangePcts();

    const effectiveScale = s.uiScaleMode === "auto" ? 100 : Number(s.uiScale || 100);
    const scaleStr = String(effectiveScale / 100);
    document.documentElement.style.setProperty("--ui-scale", scaleStr);
    document.documentElement.style.setProperty("--storm-ui-scale", scaleStr);
    document.documentElement.lang = activeLang;
    document.documentElement.dir = window.StormI18n.isRtl(activeLang) ? "rtl" : "ltr";
    document.querySelectorAll("[data-i18n]").forEach(el => { el.textContent = t(el.dataset.i18n); });
    document.querySelectorAll("[data-i18n-ph]").forEach(el => { el.placeholder = t(el.dataset.i18nPh); });
    document.querySelectorAll("[data-i18n-tip]").forEach(el => { el.dataset.stormTip = t(el.dataset.i18nTip); });
    document.querySelectorAll("[data-i18n-title]").forEach(el => { el.dataset.stormTip = t(el.dataset.i18nTitle); el.removeAttribute("title"); });
    const cleanVer = String(state.version || "2.8.0").replace(/^[vV]+(?=\d)/, "");
    if ($("tbVersion")) {
      $("tbVersion").textContent = cleanVer;
      $("tbVersion").setAttribute("data-version", cleanVer);
      $("tbVersion").setAttribute("data-app-version", cleanVer);
    }
    if ($("aboutVersionBadge")) $("aboutVersionBadge").textContent = cleanVer;
    const legalCopyEl = $("stormLegalCopy");
    if (legalCopyEl) {
      const yr = new Date().getFullYear();
      legalCopyEl.replaceChildren(
        document.createTextNode(`STORM PS4 PKG SENDER ${cleanVer} | Разработано STORM TEAM | `),
        (() => {
          const sp = document.createElement("span");
          sp.className = "storm-copyright-sign";
          sp.setAttribute("data-no-emoji-replace", "1");
          sp.textContent = "\u00A9";
          return sp;
        })(),
        document.createTextNode(` ${yr} STORM TEAM. Все права защищены.`)
      );
    }
    if ($("btnToggleGroup")) $("btnToggleGroup").classList.toggle("active-toggle", groupByGame);
    if ($("btnSortDir")) $("btnSortDir").innerHTML = sortAsc ? SVG.chevUp : SVG.chevDown;
    if ($("ghBinPortBadge")) $("ghBinPortBadge").textContent = String(s.manualPayloadPort || 9090);
    if ($("previewSampleMeta")) $("previewSampleMeta").textContent = `${fmtNum(78.35, 2)} ${t("unit_gb")} - 68%`;
    if ($("savesTbody") && !$("savesTbody").children.length) {
      $("savesTbody").innerHTML = `<tr><td colspan="9" class="empty-state">${esc(t("empty_saves"))}</td></tr>`;
    }
    if ($("appsTbody") && !$("appsTbody").children.length) {
      $("appsTbody").innerHTML = `<tr><td colspan="6" class="empty-state">${esc(t("console_hint"))}</td></tr>`;
    }
    updateSenderFlagsBadge();
    if (isAndroid && window.StormAndroid && typeof window.StormAndroid.onAction === "function") {
      try {
        window.StormAndroid.onAction(JSON.stringify({
          action: "setSystemUiTheme",
          isLight: lightMode,
          bg: pal.bg,
        }));
      } catch (err) {
        console.debug("[App:androidSystemUi]", err);
      }
    }
    if (window.StormPrismIcons && typeof window.StormPrismIcons.hydrateDom === "function") {
      window.StormPrismIcons.hydrateDom(document, iconPack);
    }
    updateAppearancePreview(null);
    renderSidebar();
    renderMobileBottomNav();
    renderFooter();
    if (activePage === "sender") renderQueue();
    if (activePage === "rutracker") renderRuTrackerPage();
    if (activePage === "portals" && activePortal !== "fpkgi" && portalGamesBuffer.length) renderPortalBufferPage();
    if (activePage === "console") renderConsoleDiagStrip();
    if (activePage === "guide" && window.StormGuide) {
      window.StormGuide.render($("guideShell"), activeLang, startTour);
    }
    setTimeout(syncSnapMaxRect, 30);
  }

  // Sidebar with Scrollable Nav Rail (.sidebar-nav-scroll) + Pinned PS4 Status Card (zero clipping at 720p/768p)
  function updateSidebarActiveState() {
    const nav = $("sidebar");
    if (!nav || !nav.querySelector(".sidebar-nav-scroll")) {
      renderSidebar();
      return;
    }
    nav.querySelectorAll(".nav-item[data-nav]").forEach(btn => {
      btn.classList.toggle("active", btn.dataset.nav === activePage);
    });
  }

  function renderSidebar() {
    const nav = $("sidebar");
    if (!nav) return;
    const prevScrollEl = nav.querySelector(".sidebar-nav-scroll");
    const prevScrollTop = prevScrollEl ? prevScrollEl.scrollTop : 0;
    nav.innerHTML = "";
    const scrollBox = document.createElement("div");
    scrollBox.className = "sidebar-nav-scroll";
    NAV.forEach(item => {
      const btn = document.createElement("button");
      btn.className = `nav-item ${activePage === item.id ? "active" : ""}`;
      btn.dataset.nav = item.id;
      btn.dataset.tip = t(item.key);
      btn.innerHTML = `${renderNavIcon(item, state.settings.iconPack)}<span class="nav-lbl">${esc(t(item.key))}</span>`;
      btn.onclick = () => {
        if (mobileDrawerOpen) setMobileDrawer(false);
        switchPage(item.id);
      };
      scrollBox.appendChild(btn);
    });
    nav.appendChild(scrollBox);
    if (prevScrollTop > 0) scrollBox.scrollTop = prevScrollTop;

    const con = activeCon();
    const mp = Number(state.settings.manualPort || (con && con.customPort) || 0);
    const activePortStr = con
      ? (mp > 0 ? `${mp} (${t("port_manual")})` : (con.stormActive ? "12813 (STORM)" : con.pkgflowActive ? "12801 (Flow)" : con.rpiActive ? "12800 (RPI)" : t("port_auto")))
      : "-";
    const freeStr = con && con.storageTotalGb > 0
      ? `${con.storageFreeGb} / ${con.storageTotalGb} ${t("unit_gb")}`
      : "-";
    const hasCpu = con && typeof con.cpuTempC === "number" && con.cpuTempC >= 0;
    const hasSoc = con && typeof con.socTempC === "number" && con.socTempC >= 0;
    const tempRow = (hasCpu || hasSoc)
      ? `<div class="sidebar-status-row"><span>${esc(t("temp_apu"))} / ${esc(t("temp_soc"))}</span><b class="mono tabular"><span class="${hasCpu ? tempCls(con.cpuTempC) : ""}">${hasCpu ? con.cpuTempC + "\u00b0C" : "-"}</span> / <span class="${hasSoc ? tempCls(con.socTempC) : ""}">${hasSoc ? con.socTempC + "\u00b0C" : "-"}</span></b></div>`
      : "";

    const footer = document.createElement("div");
    footer.className = "sidebar-footer";
    footer.innerHTML = `
      <div class="sidebar-status-card">
        <div class="ssc-head">
          <div class="ssc-head-left">
            <span class="dot ${con ? "ok" : ""}"></span>
            <span>${esc(con ? (con.model || "PlayStation 4") : t("status_offline"))}</span>
          </div>
          ${con && con.hen ? `<span class="badge xs amber">${esc(con.hen)}</span>` : ""}
        </div>
        <div class="sidebar-status-row"><span>${esc(t("ssc_ip"))}</span><b class="mono tabular">${esc(con ? con.ip : "-")}</b></div>
        <div class="sidebar-status-row"><span>${esc(t("ssc_port"))}</span><b class="mono tabular">${esc(activePortStr)}</b></div>
        <div class="sidebar-status-row"><span>${esc(t("ssc_fw"))}</span><b class="mono tabular">${esc((con && con.firmware) || state.settings.myFirmware || "-")}</b></div>
        ${con && con.storageTotalGb > 0 ? `<div class="sidebar-status-row"><span>${esc(t("ssc_free"))}</span><b class="mono tabular">${esc(freeStr)}</b></div>` : ""}
        ${tempRow}
        <div class="ssc-ports">
          <span class="svc-pill ${con && con.stormActive ? "on" : ""}">12813</span>
          <span class="svc-pill ${con && con.pkgflowActive ? "on" : ""}">12801</span>
          <span class="svc-pill ${con && con.rpiActive ? "on" : ""}">12800</span>
          <span class="svc-pill ${con && con.ftpActive ? "on" : ""}">FTP</span>
          <span class="svc-pill ${con && con.payloadActive ? "on" : ""}">9090</span>
        </div>
        <div class="ssc-actions">
          <button class="btn xs primary" id="sscFind">${monolithIcon("ps4", 14)}<span>${esc(t("discover_ps4"))}</span></button>
          <button class="btn xs" id="sscEdit">${esc(t("configure_ps4"))}</button>
        </div>
      </div>
    `;
    nav.appendChild(footer);
    footer.querySelector("#sscFind").onclick = () => { setMobileDrawer(false); switchPage("console"); switchConsoleTab("apps"); discoverPs4(); };
    footer.querySelector("#sscEdit").onclick = () => { setMobileDrawer(false); openConsoleEditModal(); };
  }

  function renderVolumesBox() {
    const box = $("consoleVolumesBox");
    if (!box) return;
    const con = activeCon();
    const vols = (con && Array.isArray(con.volumes)) ? con.volumes : [];
    if (!vols.length) {
      box.style.display = "none";
      box.innerHTML = "";
      return;
    }
    box.style.display = "grid";
    box.style.gridTemplateColumns = `repeat(${Math.min(vols.length, 3)}, minmax(0, 1fr))`;
    box.innerHTML = vols.map(v => {
      const totalGb = Number(v.totalGb != null ? v.totalGb : (Number(v.totalBytes || 0) / 1073741824));
      const freeGb = Number(v.freeGb != null ? v.freeGb : (Number(v.freeBytes || 0) / 1073741824));
      const total = Math.max(0.01, totalGb);
      const usedPct = Math.min(100, Math.max(0, ((total - freeGb) / total) * 100));
      const vName = String(v.name || v.id || v.path || "");
      const lbl = vName.toLowerCase().includes("ext") ? t("vol_extended") : t("vol_internal");
      return `<div style="display:flex;flex-direction:column;gap:4px">
        <div style="display:flex;justify-content:space-between;font-size:11.2px"><b>${esc(lbl)} (${esc(v.path || vName)})</b><span class="mono">${fmtNum(freeGb, 1)} ${esc(t("vol_free_of"))} ${fmtNum(totalGb, 1)} ${esc(t("unit_gb"))}</span></div>
        <div class="prog-track"><div class="prog-fill" style="width:${usedPct.toFixed(0)}%"></div></div>
      </div>`;
    }).join("");
  }

  function openConsoleEditModal() {
    const con = activeCon() || { ip: "", customPort: 0, ftpPort: 2121, payloadPort: 9090, firmware: state.settings.myFirmware || "9.00", model: "PS4 Pro" };
    openModal(t("configure_ps4"), `
      <div class="settings-grid">
        <div class="set-field"><span class="set-label">${esc(t("ssc_ip"))}</span><input class="input" id="ceIp" value="${esc(con.ip)}" placeholder="192.168.1.50"/></div>
        <div class="set-field"><span class="set-label">${esc(t("manual_port_lbl"))}</span><input class="input" type="number" min="0" max="65535" id="cePort" value="${esc(state.settings.manualPort || con.customPort || 0)}"/></div>
        <div class="set-field"><span class="set-label">${esc(t("ftp_port_lbl"))}</span><input class="input" type="number" min="1" max="65535" id="ceFtp" value="${esc(con.ftpPort || 2121)}"/></div>
        <div class="set-field"><span class="set-label">${esc(t("payload_port_lbl"))}</span><input class="input" type="number" min="1" max="65535" id="cePayload" value="${esc(con.payloadPort || 9090)}"/></div>
        <div class="set-field"><span class="set-label">${esc(t("ssc_fw"))}</span><input class="input" id="ceFw" value="${esc(con.firmware || state.settings.myFirmware || "9.00")}"/></div>
        <div class="set-field"><span class="set-label">${esc(t("ps4_model_lbl"))}</span><input class="input" id="ceModel" value="${esc(con.model || "PS4")}"/></div>
      </div>
    `, [
      { label: t("cancel"), onClick: closeModal },
      { label: t("save"), cls: "primary", onClick: async () => {
        const r = await ipc("update_console_profile", {
          ip: $("ceIp").value.trim(),
          customPort: Number($("cePort").value || 0),
          ftpPort: Number($("ceFtp").value || 2121),
          payloadPort: Number($("cePayload").value || 9090),
          firmware: $("ceFw").value.trim(),
          model: $("ceModel").value.trim(),
        });
        if (r.ok) {
          consoleAppsLoadedAt = 0;
          state.installedApps = [];
          ghConfigLoaded = false;
          ghPluginsIniLoaded = false;
          savesCache = [];
          toast("ok", t("msg_saved"));
          closeModal();
        }
        else toast("err", r.error);
      } },
    ]);
  }

  function renderFooter() {
    const httpPort = state.httpServerPort || telemetry.httpServerPort || 0;
    if ($("sbDot")) $("sbDot").className = `dot ${httpPort > 0 ? "ok" : ""}`;
    if ($("sbEngine")) $("sbEngine").textContent = `${t("ft_http")}: ${httpPort > 0 ? httpPort : "-"}`;

    const q = state.queue || [];
    const totalSz = q.reduce((s, i) => s + (i.sizeBytes || 0), 0);
    const instCnt = q.filter(i => ["installed", "same_version", "older_patch", "newer_patch"].includes(i.installedStatus)).length;
    const updCnt = q.filter(i => i.latestPatchVer && fwNum(i.latestPatchVer) > fwNum(i.version)).length;
    const bpCnt = q.filter(i => i.backportHint === "needs_backport" || i.backportHint === "auto_backport").length;
    if ($("sbCenter")) $("sbCenter").textContent = `${q.length} PKG | ${fmtBytes(totalSz)} | ${instCnt} ${t("ft_installed_short")} | ${window.StormI18n.pluralPatches(lang(), updCnt)} | ${window.StormI18n.pluralBackports(lang(), bpCnt)}`;

    const modeLbl = (state.isPortable || telemetry.isPortable) ? t("ft_portable") : t("ft_installed");
    const ram = telemetry.ramMb ? `${t("ft_ram")}: ${telemetry.ramMb} ${t("unit_mb")}` : "";
    const thr = telemetry.cpuThreads ? `${telemetry.cpuThreads} ${t("ft_threads")}` : "";
    if ($("sbRight")) $("sbRight").textContent = [ram, thr, modeLbl].filter(Boolean).join(" | ");
  }

  function startStPollTimer() {
    if (stPollTimer) { clearInterval(stPollTimer); stPollTimer = null; }
    if (activePage === "downloads" && !document.hidden) {
      stPollTimer = setInterval(loadStormTorrentState, 2000);
    }
  }

  function saveCurrentPortalState(siteKey = activePortal) {
    if (!siteKey || siteKey === "fpkgi") return;
    portalSiteCache[siteKey] = {
      buffer: portalGamesBuffer.slice(),
      seenUrls: new Set(portalSeenUrls),
      pageMap: Object.assign(Object.create(null), portalPageMap),
      totalPages: portalTotalPages,
      totalKnown: portalTotalKnown,
      totalItems: portalTotalItems,
      remotePage: portalRemotePage,
      hasMore: portalHasMore,
      uiPage: portalUiPage,
      query: portalLastQuery,
      subCat: siteKey === "pshome" ? pshomeSubCat : "",
    };
  }

  function hydrateConsoleAppsIfNeeded() {
    const cached = Array.isArray(state.installedApps) ? state.installedApps : [];
    if (cached.length > 0) renderConsoleApps(cached);
    const isStale = !consoleAppsLoadedAt || (Date.now() - consoleAppsLoadedAt > 45000);
    if (activeCon() && (!cached.length || isStale)) loadConsoleApps();
  }

  function switchPage(pageId) {
    const prevPage = activePage;
    if (prevPage === "portals" && pageId !== "portals") {
      saveCurrentPortalState(activePortal);
    }
    if (!navigatingHistory && activePage && activePage !== pageId) {
      pageHistory.push(activePage);
      if (pageHistory.length > 24) pageHistory.shift();
      pageRedoStack.length = 0;
    }
    activePage = pageId;
    document.querySelectorAll(".page").forEach(p => p.classList.remove("active"));
    const target = $(`page-${pageId}`);
    if (target) target.classList.add("active");
    if (stPollTimer) { clearInterval(stPollTimer); stPollTimer = null; }
    updateSidebarActiveState();
    renderMobileBottomNav();
    if (pageId === "sender" && queueDomDirty) {
      queueDomDirty = false;
      renderQueue(true);
    }
    if (pageId === "downloads" && pipelineDomDirty) {
      pipelineDomDirty = false;
      renderPipeline(true);
    }
    if (pageId === "settings" && settingsDomDirty) {
      settingsDomDirty = false;
      renderSettingsControls();
    }
    if (pageId === "rutracker") {
      requestAnimationFrame(() => {
        const q = $("rtSearchInput") ? $("rtSearchInput").value.trim() : "";
        const rusOnly = !!($("chkRtRusOnly") && $("chkRtRusOnly").checked);
        if (rtHitsCache.length > 0 && rtLastQuery === q && rtLastRusOnly === rusOnly) {
          renderRuTrackerPage();
        } else {
          runRuTrackerInstant();
        }
      });
    }
    if (pageId === "portals") { requestAnimationFrame(() => loadPortal(false)); }
    if (pageId === "saves" && savesCache.length > 0 && $("savesTbody") && !$("savesTbody").querySelector("[data-sidx]")) {
      renderSavesTable();
    }
    if (pageId === "downloads") {
      loadStormTorrentState();
      startStPollTimer();
    }
    if (pageId === "ftp" && !localEntriesCache.length) initDualFtp();
    if (pageId === "console") {
      renderVolumesBox();
      renderConsoleDiagStrip();
      if (!lastDiagData && activeCon()) refreshConsoleDiagnostics(true);
      hydrateConsoleAppsIfNeeded();
      if (activeConsoleTab === "goldhen" && !goldhenCache.length) loadGoldhenReleases();
      if (activeConsoleTab === "ghhub") loadGhHubAll(false);
    }
    if (pageId === "backport") {
      if (!usbDrivesCache.length) refreshUsbDrives();
      if ($("ddBpFwWrap") && !$("ddBpFwWrap").children.length) renderSettingsControls();
      refreshBpToolsStatus();
    }
    if (pageId === "remoteplay" && window.StormRemotePlay) window.StormRemotePlay.onPageShow();
    if (pageId === "guide" && window.StormGuide) window.StormGuide.render($("guideShell"), lang(), startTour);
  }

  function switchConsoleTab(tab) {
    activeConsoleTab = tab;
    document.querySelectorAll("#consoleSubTabs .sub-tab").forEach(b => b.classList.toggle("active", b.dataset.ctab === tab));
    document.querySelectorAll(".ctab-pane").forEach(p => p.classList.toggle("hidden", p.id !== `ctab-${tab}`));
    if (tab === "apps") {
      renderVolumesBox();
      hydrateConsoleAppsIfNeeded();
    }
    if (tab === "goldhen" && !goldhenCache.length) loadGoldhenReleases();
    if (tab === "ghhub") loadGhHubAll(false);
  }

  function switchSettingsTab(tab) {
    activeSettingsTab = tab;
    document.querySelectorAll("#settingsSubTabs .sub-tab").forEach(b => b.classList.toggle("active", b.dataset.stab === tab));
    document.querySelectorAll(".stab-pane").forEach(p => p.classList.toggle("hidden", p.id !== `stab-${tab}`));
    if (tab === "about") renderAboutTab();
  }

  function sortItems(items) {
    const catRank = c => ({ GAME: 0, UPDATE: 1, DLC: 2, THEME: 3 }[c] ?? 4);
    const stRank = s => ({ INSTALLING: 0, BACKPORTING: 1, QUEUED: 2, PAUSED: 3, IDLE: 4, UNCONFIRMED: 5, ALREADY_INSTALLED: 6, INSTALLED: 7, COMPLETED: 7, DONE: 7, CANCELLED: 8, ERROR: 9 }[s] ?? 10);
    const dir = sortAsc ? 1 : -1;
    return items.slice().sort((a, b) => {
      if (a.pinned !== b.pinned) return a.pinned ? -1 : 1;
      if (sortField === "title") return dir * (a.alias || a.title || "").localeCompare(b.alias || b.title || "");
      if (sortField === "size") return dir * ((a.sizeBytes || 0) - (b.sizeBytes || 0));
      if (sortField === "type") return dir * (catRank(a.category) - catRank(b.category));
      if (sortField === "fw") return dir * (fwNum(a.minFw) - fwNum(b.minFw));
      if (sortField === "status") return dir * (stRank(a.status) - stRank(b.status));
      return (catRank(a.category) - catRank(b.category)) || (a.alias || a.title || "").localeCompare(b.alias || b.title || "");
    });
  }

  function renderQueueHeader() {
    const prevAllChecked = !!($("chkQueueAll") && $("chkQueueAll").checked);
    const thead = $("queueThead");
    let h = `<tr><th style="width:34px"><input type="checkbox" id="chkQueueAll"${prevAllChecked ? " checked" : ""}/></th>`;
    QUEUE_COLS.forEach(c => {
      if (colHidden(c.key)) return;
      const cls = c.sort ? ` class="sortable"` : "";
      const ds = c.sort ? ` data-sort="${c.sort}"` : "";
      const st = c.w ? ` style="width:${c.w}"` : "";
      const arrow = c.sort && sortField === c.sort ? (sortAsc ? " ^" : " v") : "";
      h += `<th${cls}${ds}${st}>${esc(t(c.i18n))}${arrow}</th>`;
    });
    h += `</tr>`;
    thead.innerHTML = h;
    const chkAll = $("chkQueueAll");
    if (chkAll) chkAll.onchange = e => document.querySelectorAll(".q-chk").forEach(c => c.checked = e.target.checked);
    thead.querySelectorAll("th.sortable").forEach(th => th.onclick = () => {
      const f = th.dataset.sort;
      if (sortField === f) sortAsc = !sortAsc;
      else { sortField = f; sortAsc = true; }
      renderQueue();
    });
  }

  function advisoryBadgesHtml(it) {
    const out = [];
    const langs = Array.isArray(it.languages) ? it.languages : [];
    langs.slice(0, 4).forEach(l => out.push(`<span class="lang-pill ${l === "RU" ? "rus" : ""}">${esc(l === "RU" ? "RUS" : l)}</span>`));
    if (langs.length > 4) out.push(`<span class="lang-pill" data-storm-tip="${esc(langs.join(", "))}">+${langs.length - 4}</span>`);
    if (it.proEnhanced) out.push(`<span class="lang-pill pro">PRO</span>`);
    if (it.hdrSupport) out.push(`<span class="lang-pill hdr">HDR</span>`);
    if (it.vrSupport) out.push(`<span class="lang-pill vr">VR</span>`);
    if (it.sourceKind === "split") out.push(`<span class="lang-pill src">${esc(t("src_split"))}</span>`);
    else if (it.sourceKind === "zip_store") out.push(`<span class="lang-pill src">${esc(t("src_zip"))}</span>`);
    else if (it.sourceKind === "proxy_url") out.push(`<span class="lang-pill src">${esc(t("src_url"))}</span>`);

    if (it.installedStatus === "same_version") out.push(`<span class="badge xs ok" data-storm-tip="PS4: ${esc(it.installedVer)}">${esc(t("adv_same"))}</span>`);
    else if (it.installedStatus === "installed") out.push(`<span class="badge xs ok" data-storm-tip="PS4: ${esc(it.installedVer)}">${esc(t("adv_installed"))}</span>`);
    else if (it.installedStatus === "newer_patch") out.push(`<span class="badge xs cyan" data-storm-tip="PS4: ${esc(it.installedVer)}">${esc(t("adv_newer"))}</span>`);
    else if (it.installedStatus === "older_patch") out.push(`<span class="badge xs amber" data-storm-tip="PS4: ${esc(it.installedVer)}">${esc(t("adv_older"))}</span>`);
    else if (it.installedStatus === "missing_base") out.push(`<span class="badge xs err">${esc(t("adv_no_base"))}</span>`);

    if (it.marriageStatus === "ok") out.push(`<span class="badge xs ok" data-storm-tip="${esc(it.marriageNote || "")}">${esc(t("marriage_ok"))}</span>`);
    else if (it.marriageStatus === "mismatch") out.push(`<span class="badge xs err clickable" data-errcode="CE-36434-0" data-storm-tip="${esc(it.marriageNote || "")}">${esc(t("marriage_mismatch"))}</span>`);

    if (it.backportHint === "auto_backport") out.push(`<span class="badge xs cyan">${esc(t("adv_bp_auto"))}</span>`);
    else if (it.backportHint === "needs_backport") out.push(`<span class="badge xs amber">${esc(t("adv_bp_need"))}</span>`);
    else if (it.backportHint === "backported") out.push(`<span class="badge xs ok">${esc(t("adv_bp_ready"))}</span>`);
    else if (it.backportHint === "compatible") out.push(`<span class="badge xs ok">${esc(t("adv_bp_ok"))}</span>`);

    if (it.latestPatchVer) {
      if (fwNum(it.latestPatchVer) > fwNum(it.version)) {
        out.push(`<span class="badge xs amber" data-storm-tip="${esc(t("adv_patch_avail"))}: ${esc(it.latestPatchVer)} (${esc(t("fw_short"))} ${esc(it.latestPatchFw || "-")})">${esc(t("adv_patch_avail"))} ${esc(it.latestPatchVer)}</span>`);
      } else {
        out.push(`<span class="badge xs ok">${esc(t("adv_patch_latest"))}</span>`);
      }
    }
    (Array.isArray(it.queueWarnings) ? it.queueWarnings : []).forEach(w => {
      out.push(`<span class="badge xs amber" data-storm-tip="${esc(w)}">${esc(w)}</span>`);
    });
    return out.length ? `<div class="meta-strip">${out.join("")}</div>` : "";
  }

  const isDoneStatus = s => s === "INSTALLED" || s === "ALREADY_INSTALLED" || s === "COMPLETED" || s === "DONE";

  function statusCellHtml(it) {
    const cls = isDoneStatus(it.status) ? "ok"
      : (it.status === "ERROR" || it.status === "CANCELLED") ? "err"
      : (it.status === "INSTALLING" || it.status === "BACKPORTING") ? "cyan"
      : (it.status === "PAUSED" || it.status === "UNCONFIRMED") ? "amber" : "";
    let extra = "";
    if (it.status === "INSTALLING" || it.status === "BACKPORTING") {
      const pct = Math.min(100, Number(it.progress || 0));
      extra = `<div class="prog-track"><div class="prog-fill" data-qprog="${esc(it.id || "")}" style="width:${pct}%"></div></div><div class="muted mono" data-qprogtxt="${esc(it.id || "")}" style="font-size:9.8px;margin-top:2px">${pct.toFixed(0)}%${it.speedMbps > 0 ? ` | ${fmtNum(it.speedMbps, 1)} ${t("unit_mbs")}` : ""}</div>`;
    }
    if (it.errorCode) {
      extra += `<div style="margin-top:3px"><span class="badge xs err clickable" data-errcode="${esc(it.errorCode)}" data-storm-tip="${esc(it.errorHint || it.message || "")}">${esc(it.errorCode)}</span></div>`;
    }
    if (it.status === "ERROR" || it.status === "UNCONFIRMED") {
      const detail = String(it.errorHint || it.message || "").trim();
      if (detail) {
        const attr = it.errorCode
          ? ` data-errcode="${esc(it.errorCode)}"`
          : ` data-errmsg="${esc(detail)}" data-errtitle="${esc(it.alias || it.title || stLabel(it.status))}"`;
        extra += `<div class="queue-err-line ${it.status === "UNCONFIRMED" ? "warn" : ""}"${attr} data-storm-tip="${esc(detail)}">${esc(detail)}</div>`;
      }
    }
    return `<span class="badge ${cls}" data-storm-tip="${esc(it.message || "")}">${esc(stLabel(it.status))}</span>${extra}`;
  }

  function renderSenderErrorBanner() {
    const banner = $("senderErrorBanner");
    if (!banner) return;
    const failed = (state.queue || []).find(it => it.status === "ERROR" || it.status === "UNCONFIRMED");
    if (!failed) {
      banner.classList.add("hidden");
      dismissedErrorSig = "";
      return;
    }
    const sig = `${failed.id}|${failed.status}|${failed.errorCode || ""}|${failed.message || ""}`;
    if (dismissedErrorSig === sig) {
      banner.classList.add("hidden");
      return;
    }
    const titleEl = $("senderErrorTitle");
    const detailEl = $("senderErrorDetail");
    const detailBtn = $("btnBannerErrDetails");
    const fwBtn = $("btnBannerFixFirewall");
    const codePart = failed.errorCode ? ` (${failed.errorCode})` : "";
    if (titleEl) titleEl.textContent = `${t("sender_err_banner_title")}: ${failed.alias || failed.title}${codePart}`;
    if (detailEl) detailEl.textContent = String(failed.errorHint || failed.message || stLabel(failed.status));
    if (detailBtn) {
      detailBtn.classList.toggle("hidden", !failed.errorCode);
      detailBtn.onclick = () => { if (failed.errorCode) openErrorDecoderModal(failed.errorCode); };
    }
    if (fwBtn) {
      const txt = `${failed.errorCode || ""} ${failed.message || ""} ${failed.errorHint || ""} ${failed.status || ""}`.toUpperCase();
      const fwLikely = state.platform !== "android" && (
        txt.includes("FIREWALL") || txt.includes("0X8041") || txt.includes("TIMED OUT") ||
        txt.includes("REFUSED") || txt.includes("UNCONFIRMED") || txt.includes("0X8099")
      );
      fwBtn.classList.toggle("hidden", !fwLikely);
    }
    if ($("btnDismissSenderErr")) {
      $("btnDismissSenderErr").onclick = () => {
        dismissedErrorSig = sig;
        banner.classList.add("hidden");
      };
    }
    banner.classList.remove("hidden");
  }

  function catBadge(cat) {
    const cls = cat === "GAME" ? "" : cat === "UPDATE" ? "cyan" : cat === "DLC" ? "amber" : "";
    return `<span class="badge ${cls}">${esc(catLabel(cat))}</span>`;
  }

  function renderFileRow(it, isChild = false) {
    const pinMark = it.pinned ? `<span class="badge xs amber">PIN</span> ` : "";
    let row = `<tr class="${isChild ? "child-row" : ""}" data-qid="${esc(it.id)}" data-storm-tip="${esc(t("dblclick_send_hint"))}">`;
    row += `<td class="c-center"><input type="checkbox" class="q-chk" data-id="${esc(it.id)}"/></td>`;
    if (!colHidden("cover")) row += `<td class="c-center" data-label="${esc(t("col_cover"))}"><img class="pkg-icon ${isChild ? "sm" : ""}" data-qcover="${esc(it.id)}" data-storm-tip="${esc(t("dblclick_open_hint"))}" src="/api/pkg-icon/${esc(it.id)}" decoding="async" onerror="this.src='/assets/icon_128.png'" alt=""/></td>`;
    if (!colHidden("title")) {
      row += `<td class="col-title${isChild ? " child-indent" : ""}" data-label="${esc(t("col_title"))}">
        <div style="font-weight:700">${pinMark}${esc(it.alias || it.title)}</div>
        <div class="muted mono" style="font-size:10px">${esc(it.fileName)}</div>
        ${advisoryBadgesHtml(it)}
      </td>`;
    }
    if (!colHidden("tid")) {
      row += `<td class="c-center mono nowrap" data-label="${esc(t("col_tid"))}">
        <div><b>${esc(it.titleId)}</b></div>
        <div class="meta-strip" style="justify-content:center">
          <span class="lang-pill">${esc(it.region || "-")}</span>
          <span class="lang-pill ${it.isFpkg ? "fpkg" : ""}">${it.isFpkg ? "FPKG" : "RETAIL"}</span>
        </div>
      </td>`;
    }
    if (!colHidden("ver")) {
      row += `<td class="c-center mono nowrap" data-label="${esc(t("col_ver"))}">
        <div><b>${esc(it.appVer || it.version || "-")}</b></div>
        ${it.installedVer ? `<div class="muted" style="font-size:9.8px">PS4: ${esc(it.installedVer)}</div>` : ""}
        ${it.latestPatchVer ? `<div style="font-size:9.8px;color:var(--cyan)">Sony: ${esc(it.latestPatchVer)}</div>` : ""}
      </td>`;
    }
    if (!colHidden("cat")) row += `<td class="c-center" data-label="${esc(t("col_cat"))}">${catBadge(it.category)}</td>`;
    if (!colHidden("fw")) {
      row += `<td class="c-center mono nowrap" data-label="${esc(t("col_fw"))}">
        <div><b>${esc(it.minFw || "-")}</b></div>
        ${it.sdkVer && it.sdkVer !== it.minFw ? `<div class="muted" style="font-size:9.5px">SDK ${esc(it.sdkVer)}</div>` : ""}
      </td>`;
    }
    if (!colHidden("size")) row += `<td class="c-center mono nowrap" data-label="${esc(t("col_size"))}">${fmtBytes(it.sizeBytes)}</td>`;
    if (!colHidden("status")) row += `<td class="c-center" data-label="${esc(t("col_status"))}">${statusCellHtml(it)}</td>`;
    if (!colHidden("actions")) {
      row += `<td class="c-center nowrap" data-label="${esc(t("col_actions"))}"><div class="act-row">
        <button class="icon-btn xs play" data-start="${esc(it.id)}" data-storm-tip="${esc(t("tip_start"))}">${SVG.play}</button>
        <button class="icon-btn xs pause" data-pause="${esc(it.id)}" data-storm-tip="${esc(t("tip_pause"))}">${SVG.pause}</button>
        <button class="icon-btn xs cancel" data-cancel="${esc(it.id)}" data-storm-tip="${esc(t("tip_cancel"))}">${SVG.stop}</button>
        <button class="icon-btn xs info" data-info="${esc(it.id)}" data-storm-tip="${esc(t("tip_info"))}">${SVG.info}</button>
        <button class="icon-btn xs edit" data-rename="${esc(it.id)}" data-storm-tip="${esc(t("tip_rename"))}">${SVG.edit}</button>
        <button class="icon-btn xs" data-more="${esc(it.id)}" data-storm-tip="${esc(t("col_actions"))}">${SVG.more}</button>
        <button class="icon-btn xs del" data-rm="${esc(it.id)}" data-storm-tip="${esc(t("tip_remove"))}">${SVG.x}</button>
      </div></td>`;
    }
    row += `</tr>`;
    return row;
  }

  function renderQueue(forceRebuild = false) {
    const rawQ = state.queue || [];
    const totalSz = rawQ.reduce((s, i) => s + (i.sizeBytes || 0), 0);
    const activeSpeed = rawQ.reduce((s, i) => s + (i.status === "INSTALLING" ? Number(i.speedMbps || 0) : 0), 0);
    if (activeSpeed > 0 || lastActiveSpeedNonZero) {
      speedHistory.push(activeSpeed);
      if (speedHistory.length > 32) speedHistory.shift();
      lastActiveSpeedNonZero = activeSpeed > 0;
    }
    const hint = $("chartEmptyHint");
    if (hint) hint.classList.toggle("hidden", speedHistory.some(v => v > 0));

    $("statQueueCount").textContent = rawQ.length;
    $("statQueueSize").textContent = fmtBytes(totalSz);
    $("statSpeed").textContent = `${fmtNum(activeSpeed, activeSpeed > 0 ? 1 : 0)} ${t("unit_mbs")}`;
    updateSpeedMeter(activeSpeed);

    const mp = Number(state.settings.manualPort || 0);
    $("statConsolePort").textContent = portLabel(state.settings.transportMode, mp);

    const instCnt = rawQ.filter(i => ["installed", "same_version", "older_patch", "newer_patch"].includes(i.installedStatus)).length;
    const updCnt = rawQ.filter(i => i.latestPatchVer && fwNum(i.latestPatchVer) > fwNum(i.version)).length;
    const bpCnt = rawQ.filter(i => i.backportHint === "needs_backport" || i.backportHint === "auto_backport").length;
    const missCnt = rawQ.filter(i => i.installedStatus === "missing_base").length;
    $("advisorySummary").innerHTML = [
      `<span class="badge ok">${esc(t("adv_installed"))}: ${instCnt}</span>`,
      `<span class="badge cyan">${esc(t("adv_patch_avail"))}: ${updCnt}</span>`,
      `<span class="badge amber">${esc(t("adv_bp_need"))}: ${bpCnt}</span>`,
      missCnt ? `<span class="badge err">${esc(t("adv_no_base"))}: ${missCnt}</span>` : "",
    ].filter(Boolean).join("");
    renderSenderErrorBanner();
    renderFooter();

    if (!forceRebuild && activePage !== "sender") {
      queueDomDirty = true;
      return;
    }

    const structSig = JSON.stringify([
      lang(),
      groupByGame,
      sortField,
      sortAsc,
      queueSearch.trim().toLowerCase(),
      !!state.settings.hidePinned,
      state.settings.hiddenColumns || [],
      Array.from(collapsedGroups).sort(),
      rawQ.map(it => [
        it.id, it.alias, it.title, it.status, it.pinned, it.errorCode, it.message,
        it.installedStatus, it.installedVer, it.latestPatchVer, it.backportHint,
        it.marriageStatus, it.category, it.minFw, it.sizeBytes,
      ]),
    ]);
    const tb = $("queueTbody");
    if (!forceRebuild && structSig === lastQueueStructSig && tb && tb.children.length > 0) {
      // Fast-path: patch active item & parent group progress/speed in place without rebuilding table DOM
      const groupAgg = groupByGame ? new Map() : null;
      rawQ.forEach(it => {
        if (groupAgg) {
          const tid = it.titleId && it.titleId !== "Unknown" ? it.titleId : it.id;
          let entry = groupAgg.get(tid);
          if (!entry) { entry = { sumProg: 0, count: 0, speed: 0, active: false }; groupAgg.set(tid, entry); }
          entry.count++;
          entry.sumProg += Number(it.progress || (isDoneStatus(it.status) ? 100 : 0));
          if (it.status === "INSTALLING" || it.status === "BACKPORTING") {
            entry.active = true;
            if (it.status === "INSTALLING") entry.speed += Number(it.speedMbps || 0);
          }
        }
        if (it.status !== "INSTALLING" && it.status !== "BACKPORTING") return;
        const pct = Math.min(100, Number(it.progress || 0));
        const fill = tb.querySelector(`[data-qprog="${CSS.escape(it.id)}"]`);
        if (fill) fill.style.width = `${pct}%`;
        const txt = tb.querySelector(`[data-qprogtxt="${CSS.escape(it.id)}"]`);
        if (txt) txt.textContent = `${pct.toFixed(0)}%${it.speedMbps > 0 ? ` | ${fmtNum(it.speedMbps, 1)} ${t("unit_mbs")}` : ""}`;
      });
      if (groupAgg) {
        groupAgg.forEach((entry, tid) => {
          if (!entry.active || entry.count < 2) return;
          const gKey = `__grp:${tid}`;
          const gProg = Math.min(100, Math.round(entry.sumProg / Math.max(1, entry.count)));
          const fill = tb.querySelector(`[data-qprog="${CSS.escape(gKey)}"]`);
          if (fill) fill.style.width = `${gProg}%`;
          const txt = tb.querySelector(`[data-qprogtxt="${CSS.escape(gKey)}"]`);
          if (txt) txt.textContent = `${gProg.toFixed(0)}%${entry.speed > 0 ? ` | ${fmtNum(entry.speed, 1)} ${t("unit_mbs")}` : ""}`;
        });
      }
      return;
    }
    lastQueueStructSig = structSig;
    queueDomDirty = false;
    renderQueueHeader();

    const hidePin = !!state.settings.hidePinned;
    const qStr = queueSearch.trim().toLowerCase();
    const filtered = rawQ.filter(it => {
      if (hidePin && it.pinned) return false;
      if (!qStr) return true;
      return `${it.title} ${it.alias} ${it.titleId} ${it.fileName} ${it.category} ${(it.languages || []).join(" ")}`.toLowerCase().includes(qStr);
    });

    const visibleSpan = 1 + QUEUE_COLS.filter(c => !colHidden(c.key)).length;
    if (!filtered.length) {
      tb.innerHTML = `<tr><td colspan="${visibleSpan}" class="empty-state">${esc(qStr ? t("msg_no_results") : t("empty_queue"))}</td></tr>`;
      return;
    }

    if (!groupByGame) {
      tb.innerHTML = sortItems(filtered).map(it => renderFileRow(it, false)).join("");
    } else {
      const map = new Map();
      for (const it of filtered) {
        const key = it.titleId && it.titleId !== "Unknown" ? it.titleId : it.id;
        if (!map.has(key)) map.set(key, []);
        map.get(key).push(it);
      }
      const groups = Array.from(map.entries()).map(([tid, items]) => {
        const sorted = sortItems(items);
        const base = sorted.find(x => x.category === "GAME") || sorted[0];
        const sz = sorted.reduce((s, x) => s + (x.sizeBytes || 0), 0);
        const maxFw = sorted.reduce((m, x) => fwNum(x.minFw) > fwNum(m) ? x.minFw : m, base.minFw || "-");
        const st = sorted.some(x => x.status === "INSTALLING") ? "INSTALLING"
          : sorted.some(x => x.status === "BACKPORTING") ? "BACKPORTING"
          : sorted.some(x => x.status === "PAUSED") ? "PAUSED"
          : sorted.some(x => x.status === "QUEUED") ? "QUEUED"
          : sorted.every(x => isDoneStatus(x.status)) ? "INSTALLED"
          : sorted.some(x => x.status === "ERROR") ? "ERROR" : "IDLE";
        return { tid, items: sorted, base, sz, maxFw, st };
      });
      const dir = sortAsc ? 1 : -1;
      groups.sort((a, b) => {
        if (sortField === "title") return dir * (a.base.alias || a.base.title).localeCompare(b.base.alias || b.base.title);
        if (sortField === "size") return dir * (a.sz - b.sz);
        if (sortField === "fw") return dir * (fwNum(a.maxFw) - fwNum(b.maxFw));
        return (a.base.alias || a.base.title).localeCompare(b.base.alias || b.base.title);
      });

      let html = "";
      for (const g of groups) {
        if (g.items.length === 1) { html += renderFileRow(g.items[0], false); continue; }
        const open = !collapsedGroups.has(g.tid);
        const cntText = window.StormI18n.pluralFiles(lang(), g.items.length);
        html += `<tr class="group-row" data-gtid="${esc(g.tid)}">`;
        html += `<td class="c-center"><span class="grp-chevron ${open ? "open" : ""}" data-gtoggle="${esc(g.tid)}">${SVG.chev}</span></td>`;
        if (!colHidden("cover")) html += `<td class="c-center" data-label="${esc(t("col_cover"))}"><img class="pkg-icon" src="/api/pkg-icon/${esc(g.base.id)}" onerror="this.src='/assets/icon_128.png'" alt=""/></td>`;
        if (!colHidden("title")) html += `<td class="col-title" data-label="${esc(t("col_title"))}"><div style="display:flex;align-items:center;gap:7px;flex-wrap:wrap"><span>${esc(g.base.alias || g.base.title)}</span><span class="badge">${esc(cntText)}</span>${g.base.hasRus ? '<span class="lang-pill rus">RUS</span>' : ""}${g.base.proEnhanced ? '<span class="lang-pill pro">PRO</span>' : ""}${g.base.hdrSupport ? '<span class="lang-pill hdr">HDR</span>' : ""}</div></td>`;
        if (!colHidden("tid")) html += `<td class="c-center mono nowrap" data-label="${esc(t("col_tid"))}">${esc(g.tid)}</td>`;
        if (!colHidden("ver")) html += `<td class="c-center mono nowrap" data-label="${esc(t("col_ver"))}">${esc(g.base.appVer || g.base.version || "-")}</td>`;
        if (!colHidden("cat")) html += `<td class="c-center" data-label="${esc(t("col_cat"))}">${catBadge(g.base.category)}</td>`;
        if (!colHidden("fw")) html += `<td class="c-center mono nowrap" data-label="${esc(t("col_fw"))}">${esc(g.maxFw || "-")}</td>`;
        if (!colHidden("size")) html += `<td class="c-center mono nowrap" data-label="${esc(t("col_size"))}">${fmtBytes(g.sz)}</td>`;
        const gProg = Math.round(g.items.reduce((s, x) => s + Number(x.progress || (isDoneStatus(x.status) ? 100 : 0)), 0) / Math.max(1, g.items.length));
        const gSpeed = g.items.reduce((s, x) => s + (x.status === "INSTALLING" ? Number(x.speedMbps || 0) : 0), 0);
        if (!colHidden("status")) html += `<td class="c-center" data-label="${esc(t("col_status"))}">${statusCellHtml({ id: `__grp:${g.tid}`, status: g.st, progress: gProg, speedMbps: gSpeed, message: "" })}</td>`;
        if (!colHidden("actions")) {
          html += `<td class="c-center nowrap" data-label="${esc(t("col_actions"))}"><div class="act-row">
            <button class="icon-btn xs play" data-gstart="${esc(g.tid)}" data-storm-tip="${esc(t("tip_start_group"))}">${SVG.play}</button>
            <button class="icon-btn xs pause" data-gpause="${esc(g.tid)}" data-storm-tip="${esc(t("tip_pause_group"))}">${SVG.pause}</button>
            <button class="icon-btn xs cancel" data-gcancel="${esc(g.tid)}" data-storm-tip="${esc(t("tip_cancel_group"))}">${SVG.stop}</button>
          </div></td>`;
        }
        html += `</tr>`;
        if (open) html += g.items.map(it => renderFileRow(it, true)).join("");
      }
      tb.innerHTML = html;
    }

    const delAfter = !!state.settings.autoDeleteAfterInstall;
    const tr = state.settings.transportMode || "auto";
    const triggerQueueSend = async it => {
      if (!it) return;
      await runGuardedAction(`send:${it.id}`, async () => {
        ensureAndroidBgService();
        if (it.status === "PAUSED") {
          const r = await ipc("resume_item", { id: it.id });
          if (r.ok) toast("ok", `${t("msg_resumed")}: ${it.alias || it.title}`);
          else toast("err", r.error);
        } else {
          const r = await ipc("send_single", { id: it.id, transport: tr, deleteAfter: delAfter });
          if (!r.ok) toast("err", r.error);
        }
      });
    };
    tb.querySelectorAll("[data-gtoggle]").forEach(b => b.onclick = () => {
      const k = b.dataset.gtoggle;
      if (collapsedGroups.has(k)) collapsedGroups.delete(k); else collapsedGroups.add(k);
      renderQueue();
    });
    tb.querySelectorAll("tr.group-row[data-gtid]").forEach(row => {
      bindDoubleAction(row, null, () => {
        const k = row.dataset.gtid;
        if (collapsedGroups.has(k)) collapsedGroups.delete(k); else collapsedGroups.add(k);
        renderQueue();
      });
    });
    tb.querySelectorAll("tr[data-qid]").forEach(row => {
      const it = rawQ.find(x => x.id === row.dataset.qid);
      if (!it) return;
      bindDoubleAction(row, () => {
        tb.querySelectorAll("tr.row-selected").forEach(r => r.classList.remove("row-selected"));
        row.classList.add("row-selected");
      }, e => {
        if (e && (e.altKey || (e.target && e.target.closest && e.target.closest("[data-qcover]")))) {
          openGamePassportModal(it);
        } else {
          triggerQueueSend(it);
        }
      });
    });
    tb.querySelectorAll("[data-errcode]").forEach(b => b.onclick = e => {
      e.stopPropagation();
      openErrorDecoderModal(b.dataset.errcode);
    });
    tb.querySelectorAll("[data-errmsg]").forEach(b => b.onclick = e => {
      e.stopPropagation();
      openModal(b.dataset.errtitle || t("st_ERROR"), `<div class="card" style="border-color:var(--err)"><div style="font-size:12px;word-break:break-word">${esc(b.dataset.errmsg)}</div></div>`);
    });
    tb.querySelectorAll("[data-gstart]").forEach(b => b.onclick = () => { ensureAndroidBgService(); ipc("send_group", { titleId: b.dataset.gstart, transport: tr, deleteAfter: delAfter }); });
    tb.querySelectorAll("[data-gpause]").forEach(b => b.onclick = () => ipc("pause_group", { titleId: b.dataset.gpause }));
    tb.querySelectorAll("[data-gcancel]").forEach(b => b.onclick = () => ipc("cancel_group", { titleId: b.dataset.gcancel }));
    tb.querySelectorAll("[data-start]").forEach(b => b.onclick = () => {
      const it = rawQ.find(x => x.id === b.dataset.start);
      triggerQueueSend(it);
    });
    tb.querySelectorAll("[data-pause]").forEach(b => b.onclick = () => ipc("pause_item", { id: b.dataset.pause }));
    tb.querySelectorAll("[data-cancel]").forEach(b => b.onclick = () => ipc("cancel_item", { id: b.dataset.cancel }));
    tb.querySelectorAll("[data-info]").forEach(b => b.onclick = () => {
      const it = rawQ.find(x => x.id === b.dataset.info);
      if (it) openGamePassportModal(it);
    });
    tb.querySelectorAll("[data-more]").forEach(b => b.onclick = () => {
      const it = rawQ.find(x => x.id === b.dataset.more);
      if (it) openItemActionsModal(it);
    });
    tb.querySelectorAll("[data-rm]").forEach(b => b.onclick = () => ipc("queue_remove", { id: b.dataset.rm }));
    tb.querySelectorAll("[data-rename]").forEach(b => b.onclick = () => {
      const it = rawQ.find(x => x.id === b.dataset.rename);
      if (it) openRenameModal(it);
    });
    renderFooter();
  }

  async function openErrorDecoderModal(code) {
    const r = await ipc("decode_error", { code });
    const info = r.ok && r.data ? r.data.match : null;
    if (!info) {
      openModal(t("err_code_lbl"), `<div class="muted">${esc(t("err_unknown"))}: <b class="mono">${esc(code)}</b></div>`);
      return;
    }
    openModal(`${info.code} - ${info.category}`, `
      <div class="kv-grid">
        <div class="kv-item"><div class="k">${esc(t("err_code_lbl"))}</div><div class="v mono">${esc(info.code)}</div></div>
        <div class="kv-item"><div class="k">${esc(t("err_meaning_lbl"))}</div><div class="v">${esc(info.title)}</div></div>
      </div>
      <div class="card" style="background:var(--bg-2)"><div class="muted" style="font-size:11.6px">${esc(info.cause)}</div></div>
      <div class="card" style="border-color:var(--ok)"><b style="color:var(--ok);font-size:11.6px">${esc(t("err_hint_lbl"))}</b><div style="font-size:12px;margin-top:4px">${esc(info.fix)}</div></div>
    `);
  }

  function openGamePassportModal(it) {
    const langs = (it.languages || []).join(", ") || "-";
    const patchInfo = (state.patchesCache || {})[(it.titleId || "").toUpperCase()] || null;
    const changelogHtml = patchInfo && Array.isArray(patchInfo.changelog) && patchInfo.changelog.length
      ? `<div class="card" style="background:var(--bg-2);max-height:150px;overflow-y:auto"><b>${esc(t("changelog_title"))}</b>${patchInfo.changelog.map(([v, n]) => `<div style="margin-top:6px"><span class="badge xs cyan">${esc(v)}</span> <span class="muted" style="font-size:11.2px">${esc(n)}</span></div>`).join("")}</div>`
      : "";
    openModal(it.alias || it.title, `
      <div style="display:flex;gap:14px;align-items:center">
        <img src="/api/pkg-icon/${esc(it.id)}" onerror="this.src='/assets/icon_128.png'" style="width:82px;height:82px;border-radius:8px;object-fit:cover;border:1px solid var(--border-strong)"/>
        <div>
          <div style="font-size:15px;font-weight:800">${esc(it.title)}</div>
          <div class="muted mono" style="font-size:11px;margin-top:3px">${esc(it.contentId || it.fileName)}</div>
          <div style="margin-top:6px">${advisoryBadgesHtml(it)}</div>
        </div>
      </div>
      <div class="kv-grid">
        <div class="kv-item"><div class="k">${esc(t("col_tid"))}</div><div class="v mono">${esc(it.titleId)} (${esc(it.region)})</div></div>
        <div class="kv-item"><div class="k">${esc(t("col_ver"))}</div><div class="v mono">${esc(it.appVer || it.version || "-")} / PKG ${esc(it.pkgVer || "-")}</div></div>
        <div class="kv-item"><div class="k">${esc(t("col_fw"))} / SDK</div><div class="v mono">${esc(it.minFw || "-")} / ${esc(it.sdkVer || "-")}</div></div>
        <div class="kv-item"><div class="k">${esc(t("col_lang"))}</div><div class="v">${esc(langs)}</div></div>
        <div class="kv-item"><div class="k">${esc(t("col_date"))}</div><div class="v mono">${esc(it.creationDate ? fmtDt(it.creationDate) : "-")}</div></div>
        <div class="kv-item"><div class="k">${esc(t("col_size"))}</div><div class="v mono">${fmtBytes(it.sizeBytes)}</div></div>
        <div class="kv-item"><div class="k">${esc(t("col_keystone"))}</div><div class="v mono">${it.keystonePresent ? `${esc(t("ks_present"))} (${esc(String(it.keystoneSha256 || "").slice(0, 12))}...)` : esc(t("ks_missing"))}</div></div>
        <div class="kv-item"><div class="k">${esc(t("sony_latest_patch"))}</div><div class="v mono">${esc(it.latestPatchVer || "-")} (${esc(t("fw_short"))} ${esc(it.latestPatchFw || "-")})</div></div>
      </div>
      ${changelogHtml}
      <div id="validatorOut"></div>
    `, [
      { label: t("btn_validate_pkg"), onClick: async () => {
        const box = $("validatorOut");
        if (box) box.innerHTML = `<span class="muted">...</span>`;
        const r = await ipc("validate_pkg_deep", { path: it.path });
        if (!box) return;
        if (r.ok) {
          const rep = r.data;
          box.innerHTML = `<div class="card" style="border-color:${rep.valid ? "var(--ok)" : "var(--err)"}"><b>${esc(t("validator_title"))}: ${esc(rep.valid ? t("validator_ok") : t("validator_fail"))}</b><div class="muted mono" style="font-size:11px;margin-top:4px">FPKG: ${rep.isFpkg} | SFO: ${rep.sfoOk} | Digests: ${rep.digestsChecked} (fail: ${rep.digestsFailed}) | Keystone: ${rep.keystonePresent}</div>${(rep.issues || []).length ? `<div style="color:var(--err);font-size:11.2px;margin-top:4px">${esc(rep.issues.join("; "))}</div>` : ""}</div>`;
        } else box.innerHTML = `<div style="color:var(--err)">${esc(r.error)}</div>`;
      } },
      { label: t("tip_folder"), onClick: () => ipc("show_in_folder", { path: it.path }) },
      { label: t("close"), cls: "primary", onClick: closeModal },
    ]);
  }

  function openStreamUrlModal() {
    openModal(t("stream_url_title"), `
      <div class="set-field"><span class="set-label">URL</span><input class="input" id="suUrl" placeholder="${esc(t("stream_url_ph"))}"/></div>
      <div class="set-field"><span class="set-label">${esc(t("col_name"))}</span><input class="input" id="suTitle" placeholder="${esc(t("stream_title_ph"))}"/></div>
      <div class="set-field"><span class="set-label">${esc(t("col_tid_only"))}</span><input class="input" id="suTid" placeholder="CUSA00000"/></div>
    `, [
      { label: t("cancel"), onClick: closeModal },
      { label: t("btn_add"), cls: "primary", onClick: async () => {
        const r = await ipc("add_proxy_pkg_url", {
          url: $("suUrl").value.trim(),
          title: $("suTitle").value.trim(),
          titleId: $("suTid").value.trim(),
        });
        if (r.ok) { toast("ok", t("btn_stream_url")); closeModal(); }
        else toast("err", r.error);
      } },
    ]);
  }

  function openItemActionsModal(it) {
    openModal(it.alias || it.title, `
      <div class="muted mono" style="font-size:11px;text-align:center">${esc(it.fileName)}</div>
      <div style="display:grid;grid-template-columns:1fr 1fr;gap:8px">
        <button class="btn" id="iaPin">${esc(it.pinned ? t("tip_unpin") : t("tip_pin"))}</button>
        <button class="btn" id="iaIcon">${esc(t("tip_icon"))}</button>
        <button class="btn" id="iaFolder">${esc(t("tip_folder"))}</button>
        <button class="btn" id="iaRenDisk">${esc(t("tip_ren_disk"))}</button>
        <button class="btn" id="iaBp">${esc(t("nav_backport"))}</button>
        <button class="btn primary" id="iaInfo">${esc(t("tip_info"))}</button>
      </div>
    `, [{ label: t("close"), onClick: closeModal }]);
    $("iaPin").onclick = () => { ipc("queue_toggle_pin", { id: it.id }); closeModal(); };
    $("iaIcon").onclick = async () => {
      const r = await ipc("extract_pkg_icon_file", { id: it.id });
      toast(r.ok ? "ok" : "err", r.ok ? r.data.outputPath : r.error);
      closeModal();
    };
    $("iaFolder").onclick = () => { ipc("show_in_folder", { path: it.path }); closeModal(); };
    $("iaRenDisk").onclick = () => {
      openModal(t("tip_ren_disk"), `<input class="input" id="rdName" value="${esc(it.fileName)}"/>`, [
        { label: t("cancel"), onClick: closeModal },
        { label: t("apply"), cls: "primary", onClick: async () => {
          const r = await ipc("rename_pkg_file", { id: it.id, newName: $("rdName").value.trim() });
          toast(r.ok ? "ok" : "err", r.ok ? r.data.fileName : r.error);
          if (r.ok) closeModal();
        } },
      ]);
    };
    $("iaBp").onclick = () => { $("bpPkgPath").value = it.path; switchPage("backport"); closeModal(); };
    $("iaInfo").onclick = () => openGamePassportModal(it);
  }

  function openColumnsModal() {
    const hidden = new Set(state.settings.hiddenColumns || []);
    const html = QUEUE_COLS.map(c => `<label class="chk-pill" style="padding:4px 0"><input type="checkbox" class="col-vis-chk" data-col="${c.key}" ${hidden.has(c.key) ? "" : "checked"}/><span>${esc(t(c.i18n))}</span></label>`).join("");
    openModal(t("btn_columns"), `<div style="display:grid;grid-template-columns:1fr 1fr;gap:8px">${html}</div>`, [
      { label: t("cancel"), onClick: closeModal },
      { label: t("save"), cls: "primary", onClick: async () => {
        const nextHidden = [];
        document.querySelectorAll(".col-vis-chk").forEach(ch => { if (!ch.checked) nextHidden.push(ch.dataset.col); });
        state.settings.hiddenColumns = nextHidden;
        await ipc("save_settings", { hiddenColumns: nextHidden });
        renderQueue();
        closeModal();
      } },
    ]);
  }

  function openRenameModal(item) {
    let mode = "inplace";
    openModal(t("rename_game"), `
      <div class="muted">${esc(item.titleId)} - ${esc(item.fileName)}</div>
      <input class="input" id="rnNewTitle" value="${esc(item.title)}" placeholder="${esc(t("bp_title_ph"))}"/>
      <div id="ddRenameModeWrap"></div>
    `, [
      { label: t("cancel"), onClick: closeModal },
      { label: t("apply"), cls: "primary", onClick: async () => {
        const nt = $("rnNewTitle").value.trim();
        if (!nt) return;
        const res = await ipc("rename_pkg_internal", { path: item.path, newTitle: nt, mode });
        if (res.ok) { toast("ok", `${t("msg_renamed")} ${nt}`); closeModal(); }
        else toast("err", res.error);
      } },
    ]);
    renderDropdown("ddRenameModeWrap", [
      { value: "inplace", label: t("inplace_mode") },
      { value: "rebuild", label: t("rebuild_mode") },
    ], mode, v => mode = v);
  }

  function renderPipeline(forceRebuild = false) {
    if (activePage !== "downloads" && !forceRebuild) {
      pipelineDomDirty = true;
      return;
    }
    const tb = $("pipelineTbody");
    if (!tb) return;
    const list = state.pipelineJobs || [];
    if (!list.length) {
      lastPipelineStructSig = "empty";
      tb.innerHTML = `<tr><td colspan="6" class="empty-state">${esc(t("empty_pipeline"))}</td></tr>`;
      return;
    }
    const structSig = list.map(j => `${j.id}:${j.stage || "queued"}:${j.error ? 1 : 0}:${j.deleteAfter ? 1 : 0}`).join("|");
    if (!forceRebuild && structSig === lastPipelineStructSig && tb.querySelector("tr[data-pidx]")) {
      list.forEach((j, idx) => {
        const row = tb.querySelector(`tr[data-pidx="${idx}"]`);
        if (!row) return;
        const fill = row.querySelector(".prog-fill");
        if (fill) fill.style.width = `${Math.min(100, j.progress || 0)}%`;
        const meta = row.querySelector(".pipe-prog-meta");
        if (meta) meta.textContent = `${fmtNum(j.progress || 0, 1)}% | ${fmtBytes(j.downloadedBytes)} / ${fmtBytes(j.totalBytes)}`;
      });
      return;
    }
    lastPipelineStructSig = structSig;
    tb.innerHTML = list.map((j, idx) => {
      const stage = String(j.stage || "queued");
      const isPaused = stage === "paused";
      const isTerminal = ["done", "cancelled", "error", "storm_torrent"].includes(stage);
      const badgeCls = stage === "done" ? "ok" : stage === "error" ? "err" : isPaused ? "amber" : stage === "cancelled" ? "muted" : "cyan";
      const dirPath = (j.outputFiles && j.outputFiles[0]) || j.outputPath || j.saveDir || state.settings.downloadDir || "";
      let acts = "";
      if (isTerminal) {
        acts = `<div class="act-row">
          ${dirPath ? `<button class="icon-btn xs" data-oj="${esc(dirPath)}" data-storm-tip="${esc(t("tip_open_folder"))}">${SVG.folder}</button>` : ""}
          <button class="icon-btn xs del" data-dj="${esc(j.id)}" data-storm-tip="${esc(t("tip_remove"))}">${SVG.trash}</button>
        </div>`;
      } else if (isPaused) {
        acts = `<div class="act-row">
          <button class="icon-btn xs play" data-rj="${esc(j.id)}" data-storm-tip="${esc(t("tip_resume"))}">${SVG.play}</button>
          <button class="icon-btn xs del" data-cj="${esc(j.id)}" data-storm-tip="${esc(t("tip_cancel"))}">${SVG.stop}</button>
        </div>`;
      } else if (["queued", "downloading"].includes(stage)) {
        acts = `<div class="act-row">
          <button class="icon-btn xs pause" data-pj="${esc(j.id)}" data-storm-tip="${esc(t("tip_pause"))}">${SVG.pause}</button>
          <button class="icon-btn xs del" data-cj="${esc(j.id)}" data-storm-tip="${esc(t("tip_cancel"))}">${SVG.stop}</button>
        </div>`;
      } else {
        acts = `<div class="act-row">
          <button class="icon-btn xs del" data-cj="${esc(j.id)}" data-storm-tip="${esc(t("tip_cancel"))}">${SVG.stop}</button>
        </div>`;
      }
      return `
      <tr data-pidx="${idx}" data-storm-tip="${esc(t("dblclick_open_hint"))}">
        <td class="col-title" data-label="${esc(t("col_task"))}"><b>${esc(j.title)}</b>${j.error ? `<div style="color:var(--err);font-size:10.5px">${esc(j.error)}</div>` : ""}</td>
        <td class="c-center" data-label="${esc(t("col_source"))}"><span class="badge">${esc(j.source)}</span></td>
        <td class="c-center" data-label="${esc(t("col_stage"))}"><span class="badge ${badgeCls}">${esc(stageLabel(stage))}</span></td>
        <td style="width:190px" data-label="${esc(t("col_progress"))}"><div class="prog-track"><div class="prog-fill" style="width:${Math.min(100, j.progress || 0)}%"></div></div><div class="muted mono c-center pipe-prog-meta" style="font-size:10px">${fmtNum(j.progress || 0, 1)}% | ${fmtBytes(j.downloadedBytes)} / ${fmtBytes(j.totalBytes)}</div></td>
        <td class="c-center" data-label="${esc(t("col_autodel"))}">${j.deleteAfter ? esc(t("yes")) : esc(t("no"))}</td>
        <td class="c-center nowrap" data-label="${esc(t("col_actions"))}">${acts}</td>
      </tr>`;
    }).join("");
    tb.querySelectorAll("[data-pj]").forEach(b => b.onclick = () => ipc("pause_pipeline", { id: b.dataset.pj }));
    tb.querySelectorAll("[data-rj]").forEach(b => b.onclick = () => ipc("resume_pipeline", { id: b.dataset.rj }));
    tb.querySelectorAll("[data-cj]").forEach(b => b.onclick = () => ipc("cancel_pipeline", { id: b.dataset.cj }));
    tb.querySelectorAll("[data-dj]").forEach(b => b.onclick = () => ipc("remove_pipeline", { id: b.dataset.dj }));
    tb.querySelectorAll("[data-oj]").forEach(b => b.onclick = () => ipc("open_path", { path: b.dataset.oj }));
    tb.querySelectorAll("tr[data-pidx]").forEach(row => {
      const j = list[Number(row.dataset.pidx)];
      bindDoubleAction(row, () => {
        tb.querySelectorAll("tr.row-selected").forEach(r => r.classList.remove("row-selected"));
        row.classList.add("row-selected");
      }, () => {
        if (!j) return;
        const p = j.outputPath || j.saveDir || state.settings.downloadDir || "";
        if (j.stage === "installing" || j.stage === "done") switchPage("sender");
        else if (p) ipc("open_path", { path: p });
      });
    });
  }

  function drawSpeedChart() {
    const canvas = $("speedChart");
    if (!canvas || activePage !== "sender") return;
    const rect = canvas.parentElement.getBoundingClientRect();
    const nextW = Math.max(300, Math.round(rect.width));
    const nextH = Math.max(36, Math.round(rect.height));
    if (nextW !== lastChartW || nextH !== lastChartH) {
      canvas.width = nextW;
      canvas.height = nextH;
      lastChartW = nextW;
      lastChartH = nextH;
    }
    const ctx = canvas.getContext("2d");
    const w = canvas.width, h = canvas.height;
    ctx.clearRect(0, 0, w, h);
    const maxV = Math.max(10, ...speedHistory);
    ctx.beginPath();
    speedHistory.forEach((v, i) => {
      const x = (i / (speedHistory.length - 1)) * w;
      const y = h - (v / maxV) * (h - 10) - 5;
      if (i === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
    });
    const accent = state.settings.accent || "#8B5CF6";
    ctx.strokeStyle = accent;
    ctx.lineWidth = 2.2;
    ctx.stroke();
    ctx.lineTo(w, h); ctx.lineTo(0, h); ctx.closePath();
    const grad = ctx.createLinearGradient(0, 0, 0, h);
    grad.addColorStop(0, `rgba(${hexToRgb(accent)}, 0.35)`);
    grad.addColorStop(1, "rgba(0,0,0,0)");
    ctx.fillStyle = grad;
    ctx.fill();
  }

  // ---------- STORM TORRENT Live Panel ----------
  async function loadStormTorrentState() {
    const tb = $("stTbody");
    const dot = $("stDot");
    const ver = $("stVersion");
    const scope = $("stScopeBadge");
    const stats = $("stStatsLine");
    if (!tb) return;
    const r = await ipc("storm_torrent_state", { ps4Only: stFilterPs4 });
    if (!r.ok || !r.data || !r.data.online) {
      if (dot) dot.className = "dot";
      if (ver) ver.textContent = t("st_offline");
      if (scope) { scope.textContent = ""; scope.classList.add("hidden"); }
      if (stats) stats.textContent = "";
      tb.innerHTML = `<tr><td colspan="5" class="empty-state">${esc(t("err_st_offline"))}</td></tr>`;
      return;
    }
    if (dot) dot.className = "dot ok";
    if (ver) ver.textContent = r.data.version ? (String(r.data.version).replace(/^v/i, "") || t("st_online")) : t("st_online");
    const all = r.data.torrents || [];
    const ps4Cnt = Number(r.data.ps4Count != null ? r.data.ps4Count : all.filter(x => x.isPs4).length);
    const totCnt = Number(r.data.totalCount != null ? r.data.totalCount : all.length);
    if (scope) { scope.textContent = `${t("st_scope_ps4")}: ${ps4Cnt} / ${totCnt}`; scope.classList.remove("hidden"); }
    if (stats) stats.textContent = `DL ${fmtBytes(r.data.totalDlBps)}/s | UL ${fmtBytes(r.data.totalUpBps)}/s | ${t("st_dht")}: ${r.data.dhtNodes || 0}`;
    const list = stFilterPs4
      ? all.filter(x => {
          if (typeof x.isPs4 === "boolean") return x.isPs4;
          const cat = String(x.category || "").toUpperCase();
          const nm = String(x.name || "").toUpperCase();
          const tags = (x.tags || []).join(" ").toUpperCase();
          return cat.includes("PS4") || tags.includes("PS4") || nm.includes("PS4") || nm.includes("CUSA") || nm.includes(".PKG");
        })
      : all;
    if (!list.length) {
      tb.innerHTML = `<tr><td colspan="5" class="empty-state">${esc(t("st_empty"))}</td></tr>`;
      return;
    }
    const shown = list.slice(0, 80);
    tb.innerHTML = shown.map((it, i) => `
      <tr data-stidx="${i}" data-storm-tip="${esc(t("dblclick_open_hint"))}">
        <td class="col-title" data-label="${esc(t("col_title"))}"><b>${esc(it.name)}</b><div class="muted mono" style="font-size:10px">${esc(it.state)} | ${fmtBytes(it.downloadedBytes)} / ${fmtBytes(it.sizeBytes)}</div></td>
        <td data-label="${esc(t("col_progress"))}"><div class="prog-track"><div class="prog-fill" style="width:${Math.min(100, Number(it.progress || 0)).toFixed(1)}%"></div></div><div class="muted mono c-center" style="font-size:10px">${fmtNum(Number(it.progress || 0), 1)}%</div></td>
        <td class="c-center mono nowrap" data-label="${esc(t("st_col_speed"))}">${it.dlSpeed > 0 ? fmtBytes(it.dlSpeed) + "/s" : "-"}</td>
        <td class="c-center" data-label="${esc(t("col_cat"))}"><span class="badge xs">${esc(it.category || "-")}</span></td>
        <td class="c-center nowrap" data-label="${esc(t("col_actions"))}"><div class="act-row">
          <button class="icon-btn xs pause" data-sta="pause" data-sth="${esc(it.hash)}" data-storm-tip="${esc(t("tip_pause"))}">${SVG.pause}</button>
          <button class="icon-btn xs play" data-sta="resume" data-sth="${esc(it.hash)}" data-storm-tip="${esc(t("tip_start"))}">${SVG.play}</button>
          <button class="btn xs" data-sta="boost_trackers" data-sth="${esc(it.hash)}">${esc(t("st_boost"))}</button>
          <button class="btn xs ok" data-stimp="${i}">${esc(t("st_import_pkg"))}</button>
          <button class="icon-btn xs del" data-sta="delete" data-sth="${esc(it.hash)}" data-storm-tip="${esc(t("btn_delete"))}">${SVG.trash}</button>
        </div></td>
      </tr>`).join("");
    const importStItem = async it => {
      if (!it) return;
      await runGuardedAction(`stimp:${it.hash}`, async () => {
        const r2 = await ipc("storm_torrent_import_pkg", {
          hash: it.hash, name: it.name, category: it.category, tags: it.tags || [],
          savePath: it.savePath, contentPath: it.contentPath, deleteAfter: !!state.settings.autoDeleteAfterInstall,
        });
        if (r2.ok) { toast("ok", `+${r2.data.added} PKG`); switchPage("sender"); }
        else toast("err", r2.error);
      });
    };
    tb.querySelectorAll("[data-sta]").forEach(b => b.onclick = async () => {
      await ipc("storm_torrent_action", { action: b.dataset.sta, hashes: [b.dataset.sth], deleteFiles: false });
      loadStormTorrentState();
    });
    tb.querySelectorAll("[data-stimp]").forEach(b => b.onclick = () => importStItem(shown[Number(b.dataset.stimp)]));
    tb.querySelectorAll("tr[data-stidx]").forEach(row => {
      const it = shown[Number(row.dataset.stidx)];
      bindDoubleAction(row, () => {
        tb.querySelectorAll("tr.row-selected").forEach(r => r.classList.remove("row-selected"));
        row.classList.add("row-selected");
      }, async () => {
        if (!it) return;
        if (Number(it.progress || 0) >= 99.9) await importStItem(it);
        else {
          const isPaused = String(it.state || "").toLowerCase().includes("pause");
          await ipc("storm_torrent_action", { action: isPaused ? "resume" : "pause", hashes: [it.hash], deleteFiles: false });
          loadStormTorrentState();
        }
      });
    });
  }

  // ---------- GoldHEN Releases & Ecosystem Hub ----------
  async function loadGoldhenReleases() {
    const tb = $("ghTbody");
    tb.innerHTML = `<tr><td colspan="8" class="empty-state">${esc(t("msg_loading_portal"))}</td></tr>`;
    const r = await ipc("goldhen_list");
    if (!r.ok) { tb.innerHTML = `<tr><td colspan="8" class="empty-state">${esc(localizeError(r.error))}</td></tr>`; return; }
    goldhenCache = r.data.releases || [];
    renderGoldhenTable();
  }

  function renderGoldhenTable() {
    const tb = $("ghTbody");
    const myFw = (activeCon() && activeCon().firmware) || state.settings.myFirmware || "9.00";
    const list = goldhenFilterMyFw ? goldhenCache.filter(r => (r.supportedFws || []).includes(myFw)) : goldhenCache;
    if (!list.length) { tb.innerHTML = `<tr><td colspan="8" class="empty-state">${esc(t("msg_no_results"))}</td></tr>`; return; }
    tb.innerHTML = list.map(rel => {
      const isKofi = rel.source === "kofi";
      const fwsHtml = (rel.supportedFws || []).map(f => `<span class="lang-pill ${f === myFw ? "rus" : ""}">${esc(f)}</span>`).join(" ");
      const binsHtml = (rel.extractedBins || []).map(b => `
        <div class="gh-bin-chip">
          <b class="mono">${esc(b.firmware)}</b>
          <button class="btn xs primary" data-gh-inj="${esc(b.path)}">${esc(t("gh_send_btn"))}</button>
          <button class="btn xs" data-gh-exp="${esc(b.path)}">${esc(t("gh_save_bin"))}</button>
        </div>`).join("");
      return `<tr data-ghidx="${list.indexOf(rel)}" data-storm-tip="${esc(t("dblclick_send_hint"))}">
        <td class="c-center mono" data-label="${esc(t("col_ver"))}"><b>${esc(rel.version)}</b></td>
        <td class="c-center mono nowrap" data-label="${esc(t("col_date"))}">${esc(fmtDt(rel.publishedAt))}</td>
        <td class="c-center" data-label="${esc(t("col_cat"))}"><span class="badge xs ${rel.prerelease ? "amber" : "ok"}">${esc(rel.prerelease ? t("gh_beta") : t("gh_stable"))}</span></td>
        <td class="c-center" data-label="${esc(t("col_source"))}"><span class="badge xs ${isKofi ? "cyan" : ""}">${esc(isKofi ? t("gh_src_kofi") : t("gh_src_github"))}</span></td>
        <td class="c-center" data-label="${esc(t("gh_col_fws"))}"><div class="meta-strip" style="justify-content:center">${fwsHtml}</div></td>
        <td class="c-center mono nowrap" data-label="${esc(t("col_size"))}">${rel.assetSize > 0 ? fmtBytes(rel.assetSize) : "-"}</td>
        <td class="c-center" data-label="${esc(t("gh_col_payloads"))}">${binsHtml ? `<div class="gh-bins">${binsHtml}</div>` : `<span class="muted">-</span>`}</td>
        <td class="c-center nowrap" data-label="${esc(t("col_actions"))}">
          <button class="btn sm ${isKofi ? "warn" : "primary"}" data-gh-dl="${esc(rel.tag)}" data-gh-src="${esc(rel.source || "github")}" data-gh-url="${esc(rel.downloadUrl || rel.htmlUrl)}" data-gh-name="${esc(rel.assetName)}" data-storm-tip="${isKofi ? esc(t("gh_kofi_popup_tip")) : ""}">${SVG.dl} ${esc(isKofi ? "Ko-fi" : t("gh_dl_btn"))}</button>
          <button class="btn sm" data-gh-ext="${esc(rel.htmlUrl)}" data-storm-tip="${esc(t("tip_open_ext"))}">${SVG.ext}</button>
        </td>
      </tr>`;
    }).join("");
    const injectGhBin = async path => {
      const port = Number(state.settings.manualPayloadPort || 9090);
      await runGuardedAction(`ghinj:${path}`, async () => {
        const r = await ipc("goldhen_inject", { path, port });
        toast(r.ok ? "ok" : "err", r.ok ? `Payload -> ${port} (${r.data.bytesSent} ${t("unit_b")})` : r.error);
      });
    };
    tb.querySelectorAll("[data-gh-ext]").forEach(b => b.onclick = () => ipc("open_external", { url: b.dataset.ghExt }));
    tb.querySelectorAll("[data-gh-dl]").forEach(b => b.onclick = async () => {
      if (b.dataset.ghSrc === "kofi") {
        await ipc("goldhen_open_kofi_download", { tag: b.dataset.ghDl, url: b.dataset.ghUrl });
        toast("ok", t("gh_kofi_popup_tip"));
        return;
      }
      b.disabled = true;
      const r = await ipc("goldhen_download", { tag: b.dataset.ghDl, downloadUrl: b.dataset.ghUrl, assetName: b.dataset.ghName });
      b.disabled = false;
      if (r.ok) {
        toast("ok", `${t("gh_downloaded")} (${r.data.version}) SHA-256: ${String(r.data.sha256 || "").slice(0, 12)}...`);
        loadGoldhenReleases();
      } else toast("err", r.error);
    });
    tb.querySelectorAll("[data-gh-inj]").forEach(b => b.onclick = () => injectGhBin(b.dataset.ghInj));
    tb.querySelectorAll("[data-gh-exp]").forEach(b => b.onclick = async () => {
      const r = await ipc("goldhen_export_bin", { path: b.dataset.ghExp, destDir: "" });
      toast(r.ok ? "ok" : "err", r.ok ? r.data.outputPath : r.error);
    });
    tb.querySelectorAll("tr[data-ghidx]").forEach(row => {
      const rel = list[Number(row.dataset.ghidx)];
      bindDoubleAction(row, () => {
        tb.querySelectorAll("tr.row-selected").forEach(r => r.classList.remove("row-selected"));
        row.classList.add("row-selected");
      }, async () => {
        if (!rel) return;
        const bins = rel.extractedBins || [];
        const matchBin = bins.find(b => b.firmware === myFw) || bins[0];
        if (matchBin) { await injectGhBin(matchBin.path); return; }
        const dlBtn = row.querySelector("[data-gh-dl]");
        if (dlBtn) dlBtn.click();
      });
    });
  }

  async function loadGhHubAll(force = false) {
    await Promise.allSettled([
      loadGhRepo(force),
      loadGhConfig(force),
      loadGhPlugins(force),
      loadStormBgDaemonStatus(),
    ]);
  }

  async function loadGhRepo(force = false) {
    const tb = $("ghRepoTbody");
    if (!tb) return;
    if (!force && ghRepoCache.length > 0 && (ghRepoLoadedKind === "all" || ghRepoLoadedKind === ghRepoKind)) {
      renderGhRepo();
      return;
    }
    tb.innerHTML = `<tr><td colspan="6" class="empty-state">${esc(t("msg_loading_portal"))}</td></tr>`;
    const r = await ipc("goldhen_patches_cheats_list", { kind: ghRepoKind, query: $("ghRepoSearch").value.trim(), force: !!force });
    if (!r.ok) { tb.innerHTML = `<tr><td colspan="6" class="empty-state">${esc(r.error)}</td></tr>`; return; }
    ghRepoCache = r.data || [];
    ghRepoLoadedKind = ghRepoKind;
    renderGhRepo();
  }

  function buildTidTitleMap() {
    const map = Object.create(null);
    const put = (tid, name) => {
      const k = String(tid || "").trim().toUpperCase();
      const v = String(name || "").trim();
      if (!k || !v || v.toUpperCase() === k || /^CUSA\d{5}$/i.test(v)) return;
      if (!map[k]) map[k] = v;
    };
    (state.installedApps || []).forEach(a => put(a.titleId, a.title));
    (state.queue || []).forEach(q => put(q.titleId, q.alias || q.title));
    Object.entries(state.patchesCache || {}).forEach(([tid, p]) => put(tid, p && (p.title || p.name)));
    return map;
  }

  function resolveGhGameTitle(item, titleByTid) {
    const tid = String(item.titleId || "").trim().toUpperCase();
    const raw = String(item.gameName || "").trim();
    const looksLikeTid = !raw || raw.toUpperCase() === tid || /^CUSA\d{5}(?:[_ -].*)?$/i.test(raw);
    if (!looksLikeTid) return raw;
    if (tid && titleByTid[tid]) return titleByTid[tid];
    const slug = String(item.fileName || "")
      .replace(/\.(xml|json|shn)$/i, "")
      .replace(/CUSA\d{5}/ig, "")
      .replace(/-Orbis$/i, "")
      .replace(/[_-]+/g, " ")
      .replace(/\b\d{2}\.\d{2}\b/g, "")
      .trim();
    return slug || raw || item.fileName || "-";
  }

  function renderGhRepo() {
    const tb = $("ghRepoTbody");
    const q = ($("ghRepoSearch").value || "").trim().toLowerCase();
    const titleByTid = buildTidTitleMap();
    const enriched = ghRepoCache.map(x => ({ ...x, _resolvedTitle: resolveGhGameTitle(x, titleByTid) }));
    const list = enriched.filter(x => {
      if (ghRepoKind !== "all" && x.kind !== ghRepoKind) return false;
      if (!q) return true;
      return `${x._resolvedTitle} ${x.gameName} ${x.titleId} ${x.fileName}`.toLowerCase().includes(q);
    });
    if (!list.length) { tb.innerHTML = `<tr><td colspan="6" class="empty-state">${esc(t("msg_no_results"))}</td></tr>`; return; }
    const shown = list;
    tb.innerHTML = shown.map((x, i) => `<tr data-ghridx="${i}" data-storm-tip="${esc(t("dblclick_send_hint"))}">
      <td class="c-center" data-label="${esc(t("col_cat"))}"><span class="badge xs ${x.kind === "patch" ? "cyan" : "amber"}">${esc(x.kind === "patch" ? t("gh_kind_patch") : t("gh_kind_cheat"))}</span></td>
      <td class="col-title" data-label="${esc(t("col_game"))}"><b>${esc(x._resolvedTitle)}</b>${x.has60fpsHint ? ' <span class="badge xs ok">60 FPS</span>' : ""}${x.fileName && x._resolvedTitle !== x.fileName ? `<div class="muted mono" style="font-size:10.2px">${esc(x.fileName)}</div>` : ""}</td>
      <td class="c-center mono" data-label="${esc(t("col_tid_only"))}">${esc(x.titleId || "-")}</td>
      <td class="c-center mono" data-label="${esc(t("col_ver"))}">${esc(x.versionHint || "-")}</td>
      <td class="c-center" data-label="${esc(t("col_status"))}">${x.matchedInstalled ? `<span class="badge xs ok">${esc(t("adv_installed"))}</span>` : x.matchedQueue ? `<span class="badge xs cyan">${esc(t("st_QUEUED"))}</span>` : "-"}</td>
      <td class="c-center" data-label="${esc(t("col_actions"))}"><button class="btn xs primary" data-ghri="${i}">${esc(t("install"))}</button></td>
    </tr>`).join("");
    const installGhRepoItem = async it => {
      if (!it) return;
      await runGuardedAction(`ghrepo:${it.remotePath}`, async () => {
        const r = await ipc("goldhen_patch_cheat_install", { downloadUrl: it.downloadUrl, remotePath: it.remotePath });
        toast(r.ok ? "ok" : "err", r.ok ? `${t("gh_installed_item")}: ${it.fileName}` : r.error);
      });
    };
    tb.querySelectorAll("[data-ghri]").forEach(b => b.onclick = () => installGhRepoItem(shown[Number(b.dataset.ghri)]));
    tb.querySelectorAll("tr[data-ghridx]").forEach(row => {
      const it = shown[Number(row.dataset.ghridx)];
      bindDoubleAction(row, () => {
        tb.querySelectorAll("tr.row-selected").forEach(r => r.classList.remove("row-selected"));
        row.classList.add("row-selected");
      }, () => installGhRepoItem(it));
    });
  }

  const GH_CFG_KEYS = [
    ["FTPServer", "gh_cfg_ftp"],
    ["BinLoaderServer", "gh_cfg_binloader"],
    ["FPSCounter", "gh_cfg_fps"],
    ["KLogServer", "gh_cfg_klog"],
    ["Scanlines", "gh_cfg_scanlines"],
    ["ShowMessage", "gh_cfg_autostart"],
  ];

  async function loadGhConfig(force = false) {
    const form = $("ghCfgForm");
    if (!form) return;
    if (!force && ghConfigLoaded && form.children.length > 0) return;
    const r = await ipc("goldhen_config_read");
    const vals = (r.ok && r.data && r.data.values) || {};
    ghConfigLoaded = !!r.ok;
    form.innerHTML = GH_CFG_KEYS.map(([k, i18nKey]) => {
      const checked = String(vals[k] || "0") === "1" || String(vals[k] || "").toLowerCase() === "true";
      return `<label class="hyp-switch-card"><span class="hyp-sw-copy"><b>${esc(t(i18nKey))}</b></span><input type="checkbox" class="hv-switch-input gh-cfg-chk" data-cfgk="${k}" ${checked ? "checked" : ""}/></label>`;
    }).join("");
  }

  function renderGhPluginsList(list) {
    const box = $("ghPluginsList");
    if (!box) return;
    box.innerHTML = list.map((p, i) => `<button class="btn xs" data-plgi="${i}" data-storm-tip="${esc(p.description || p.fileName)}">${esc(t("gh_plg_install"))}: ${esc(p.fileName)}</button>`).join("");
    box.querySelectorAll("[data-plgi]").forEach(b => b.onclick = async () => {
      const p = list[Number(b.dataset.plgi)];
      if (!p) return;
      const enableInIni = !!($("chkGhPlgAutoIni") && $("chkGhPlgAutoIni").checked);
      await runGuardedAction(`ghplg:${p.fileName}`, async () => {
        const res = await ipc("goldhen_plugin_install", {
          fileName: p.fileName,
          downloadUrl: p.downloadUrl,
          enableInIni,
          section: "default",
        });
        toast(res.ok ? "ok" : "err", res.ok ? `${p.fileName} (${res.data.bytes} B)` : res.error);
        if (res.ok && enableInIni) {
          const iniRes = await ipc("goldhen_plugins_ini_read");
          if (iniRes.ok && iniRes.data && $("ghPluginsIniText")) {
            $("ghPluginsIniText").value = iniRes.data.raw || "";
            ghPluginsIniLoaded = true;
          }
        }
      });
    });
  }

  async function loadGhPlugins(force = false) {
    const box = $("ghPluginsList");
    if (box) {
      if (!force && ghPluginsCache.length > 0) {
        renderGhPluginsList(ghPluginsCache);
      } else {
        const r = await ipc("goldhen_plugins_list", { force: !!force });
        if (r.ok) {
          ghPluginsCache = r.data || [];
          renderGhPluginsList(ghPluginsCache);
        } else if (!ghPluginsCache.length) {
          box.innerHTML = `<span class="muted" style="font-size:11.2px">${esc(r.error || t("msg_no_results"))}</span>`;
        }
      }
    }
    if (force || !ghPluginsIniLoaded || ($("ghPluginsIniText") && !$("ghPluginsIniText").value.trim())) {
      const iniRes = await ipc("goldhen_plugins_ini_read");
      if (iniRes.ok && iniRes.data && $("ghPluginsIniText")) {
        $("ghPluginsIniText").value = iniRes.data.raw || "";
        ghPluginsIniLoaded = true;
      }
    }
  }

  function renderStormBgSectionDropdown() {
    renderDropdown("ddStormBgSectionWrap", [
      { value: "NPXS20001", label: "[NPXS20001] SceShellUI" },
      { value: "SceShellUI", label: "[SceShellUI]" },
      { value: "default", label: "[default]" },
    ], stormBgSection, v => { stormBgSection = v || "NPXS20001"; }, t("gh_storm_bg_title"));
  }

  async function loadStormBgDaemonStatus() {
    const badge = $("stormBgStatusBadge");
    const meta = $("stormBgDaemonMeta");
    const toggleBtn = $("btnStormBgToggle");
    renderStormBgSectionDropdown();
    if (!badge) return;
    const r = await ipc("storm_bg_daemon_status");
    if (!r.ok || !r.data) {
      badge.className = "badge xs";
      delete badge.dataset.i18n;
      badge.textContent = "-";
      if (meta) meta.textContent = (r && r.error) ? r.error : "-";
      return;
    }
    const d = r.data;
    const running = !!(d.running || d.active);
    const installed = !!d.installed;
    const enabled = !!(d.enabledInIni !== undefined ? d.enabledInIni : d.enabled);
    stormBgEnabled = enabled || running;
    if (running) {
      badge.className = "badge xs ok";
      badge.dataset.i18n = "gh_storm_bg_running";
      badge.textContent = t("gh_storm_bg_running");
    } else if (installed && enabled) {
      badge.className = "badge xs cyan";
      badge.dataset.i18n = "gh_storm_bg_enabled";
      badge.textContent = t("gh_storm_bg_enabled");
    } else if (installed && !enabled) {
      badge.className = "badge xs amber";
      badge.dataset.i18n = "gh_storm_bg_disabled";
      badge.textContent = t("gh_storm_bg_disabled");
    } else {
      badge.className = "badge xs";
      badge.dataset.i18n = "gh_storm_bg_not_installed";
      badge.textContent = t("gh_storm_bg_not_installed");
    }
    if (d.section === "NPXS20001" || d.section === "SceShellUI" || d.section === "default") {
      stormBgSection = d.section;
      renderStormBgSectionDropdown();
    }
    if (toggleBtn) {
      const lblKey = stormBgEnabled ? "gh_storm_bg_disable" : "gh_storm_bg_enable";
      toggleBtn.dataset.i18n = lblKey;
      toggleBtn.textContent = t(lblKey);
    }
    if (meta) {
      const sz = d.sizeBytes || d.size;
      const parts = [
        d.version ? String(d.version).replace(/^v/i, "") : "",
        sz ? fmtBytes(sz) : "",
        d.remotePath || d.path || "",
      ].filter(Boolean);
      const metaText = parts.join(" | ") || "-";
      if (installed && enabled && d.pluginLoaderEnabled === false) {
        meta.innerHTML = `${esc(metaText)} <span class="badge xs amber">PluginLoader: ${esc(t("gh_storm_bg_disabled"))}</span>`;
      } else {
        meta.textContent = metaText;
      }
    }
  }

  function renderKlog() {
    const pre = $("klogPre");
    if (!pre) return;
    const list = klogFilter === "ALL" ? klogLines : klogLines.filter(l => (l.tag || "") === klogFilter || (l.text || "").toUpperCase().includes(klogFilter.toUpperCase()));
    pre.textContent = list.slice(-500).map(l => `[${l.ts || "--:--"}] [${l.tag || "LOG"}] ${l.text || ""}`).join("\n");
    pre.parentElement.scrollTop = pre.parentElement.scrollHeight;
  }

  // ---------- Dual-Panel FTP Explorer (Full File Manager) ----------
  function closeFtpCtxMenu() {
    if (ftpCtxEl && ftpCtxEl.parentNode) ftpCtxEl.parentNode.removeChild(ftpCtxEl);
    ftpCtxEl = null;
  }

  function updateFtpClipboardBadges() {
    const bLoc = $("ftpClipBadgeLocal");
    const bRem = $("ftpClipBadgeRemote");
    const has = ftpClipboard && Array.isArray(ftpClipboard.items) && ftpClipboard.items.length > 0;
    const text = has
      ? `${ftpClipboard.mode === "cut" ? "Вырезано" : "Скопировано"}: ${ftpClipboard.items.length} (${ftpClipboard.pane === "local" ? "ПК" : "PS4"})`
      : "";
    [bLoc, bRem].forEach(b => {
      if (!b) return;
      b.textContent = text;
      b.classList.toggle("hidden", !has);
    });
  }

  function setFtpActivePane(pane) {
    ftpActivePane = pane;
    if ($("localFtpPane")) $("localFtpPane").classList.toggle("ftp-active-pane", pane === "local");
    if ($("remoteFtpPane")) $("remoteFtpPane").classList.toggle("ftp-active-pane", pane === "remote");
  }

  function getSelectedFtpItems(pane) {
    if (pane === "local") {
      return localEntriesCache.filter(e => localSelectedPaths.has(e.path));
    }
    const q = ftpFilterQuery.trim().toLowerCase();
    const list = q ? remoteEntriesCache.filter(e => String(e.name || "").toLowerCase().includes(q)) : remoteEntriesCache;
    return list.filter(e => remoteSelectedPaths.has(e.path));
  }

  function syncFtpRowSelectionClasses(pane) {
    const tb = $(pane === "local" ? "localFtpTbody" : "ftpTbody");
    if (!tb) return;
    const set = pane === "local" ? localSelectedPaths : remoteSelectedPaths;
    tb.querySelectorAll("tr[data-fpath]").forEach(tr => {
      tr.classList.toggle("row-selected", set.has(tr.dataset.fpath));
    });
  }

  function setFtpClipboard(mode, pane) {
    const items = getSelectedFtpItems(pane).map(e => ({ path: e.path, name: e.name, isDir: !!e.isDir }));
    if (!items.length) { toast("info", "Сначала выберите файл или папку"); return; }
    ftpClipboard = { mode, pane, items };
    updateFtpClipboardBadges();
    toast("info", `${mode === "cut" ? "Вырезано" : "Скопировано"}: ${items.length}`);
  }

  async function pasteFtpClipboard(targetPane) {
    if (!ftpClipboard || !ftpClipboard.items.length) { toast("info", "Буфер обмена пуст"); return; }
    const { mode, pane: srcPane, items } = ftpClipboard;
    if (srcPane === "local" && targetPane === "local") {
      const cmd = mode === "cut" ? "local_fs_move" : "local_fs_copy";
      const r = await ipc(cmd, { sources: items.map(x => x.path), destDir: localCurrentPath });
      toast(r.ok ? "ok" : "err", r.ok ? `Готово: ${items.length}` : r.error);
      if (r.ok && mode === "cut") { ftpClipboard = null; updateFtpClipboardBadges(); }
      loadLocalFs(localCurrentPath);
    } else if (srcPane === "remote" && targetPane === "remote") {
      const r = mode === "cut"
        ? await ipc("ftp_move", { sources: items.map(x => x.path), destDir: remoteCurrentPath })
        : await ipc("ftp_copy", { items, destDir: remoteCurrentPath });
      toast(r.ok ? "ok" : "err", r.ok ? `Готово: ${items.length}` : r.error);
      if (r.ok && mode === "cut") { ftpClipboard = null; updateFtpClipboardBadges(); }
      loadFtp(remoteCurrentPath);
    } else if (srcPane === "local" && targetPane === "remote") {
      const r = await ipc("ftp_batch_transfer", { direction: "upload", items, destDir: remoteCurrentPath });
      if (r.ok && mode === "cut") {
        await ipc("local_fs_delete", { paths: items.map(x => x.path) });
        ftpClipboard = null; updateFtpClipboardBadges();
        loadLocalFs(localCurrentPath);
      }
      toast(r.ok ? "ok" : "err", r.ok ? `Загружено на PS4: ${r.data.count}` : r.error);
      if (r.ok) loadFtp(remoteCurrentPath);
    } else if (srcPane === "remote" && targetPane === "local") {
      const r = await ipc("ftp_batch_transfer", { direction: "download", items, destDir: localCurrentPath });
      if (r.ok && mode === "cut") {
        await ipc("ftp_batch_delete", { items });
        ftpClipboard = null; updateFtpClipboardBadges();
        loadFtp(remoteCurrentPath);
      }
      toast(r.ok ? "ok" : "err", r.ok ? `Скачано на ПК: ${r.data.count}` : r.error);
      if (r.ok) loadLocalFs(localCurrentPath);
    }
  }

  function promptFtpRename(pane) {
    const items = getSelectedFtpItems(pane);
    if (!items.length) { toast("info", "Выберите элемент для переименования"); return; }
    const target = items[0];
    openModal("Переименовать", `<input class="input" id="ftpRenameVal" value="${esc(target.name)}"/>`, [
      { label: t("cancel"), onClick: closeModal },
      { label: t("save"), cls: "primary", onClick: async () => {
        const newName = ($("ftpRenameVal") && $("ftpRenameVal").value.trim()) || "";
        if (!newName || newName === target.name) { closeModal(); return; }
        if (pane === "local") {
          const r = await ipc("local_fs_rename", { path: target.path, newName });
          toast(r.ok ? "ok" : "err", r.ok ? newName : r.error);
          if (r.ok) { closeModal(); loadLocalFs(localCurrentPath); }
        } else {
          const parent = target.path.replace(/\/$/, "").replace(/\/[^/]+$/, "") || "";
          const newPath = `${parent}/${newName}`;
          const r = await ipc("ftp_rename", { path: target.path, newPath });
          toast(r.ok ? "ok" : "err", r.ok ? newName : r.error);
          if (r.ok) { closeModal(); loadFtp(remoteCurrentPath); }
        }
      } },
    ]);
    setTimeout(() => { const inp = $("ftpRenameVal"); if (inp) { inp.focus(); inp.select(); } }, 20);
  }

  function promptFtpMkdir(pane) {
    openModal("Новая папка", `<input class="input" id="ftpMkDirVal" placeholder="${esc(t("folder_name_ph"))}"/>`, [
      { label: t("cancel"), onClick: closeModal },
      { label: t("btn_add"), cls: "primary", onClick: async () => {
        const name = ($("ftpMkDirVal") && $("ftpMkDirVal").value.trim()) || "";
        if (!name) return;
        if (pane === "local") {
          const r = await ipc("local_fs_mkdir", { path: joinPath(localCurrentPath, name) });
          toast(r.ok ? "ok" : "err", r.ok ? name : r.error);
          if (r.ok) { closeModal(); loadLocalFs(localCurrentPath); }
        } else {
          const r = await ipc("ftp_mkdir", { path: `${remoteCurrentPath.replace(/\/$/, "")}/${name}` });
          toast(r.ok ? "ok" : "err", r.ok ? name : r.error);
          if (r.ok) { closeModal(); loadFtp(remoteCurrentPath); }
        }
      } },
    ]);
    setTimeout(() => { const inp = $("ftpMkDirVal"); if (inp) inp.focus(); }, 20);
  }

  function promptFtpMove(pane) {
    const items = getSelectedFtpItems(pane);
    if (!items.length) { toast("info", "Выберите элементы для перемещения"); return; }
    const defDst = pane === "local" ? localCurrentPath : remoteCurrentPath;
    openModal(`Переместить (${items.length})`, `<div class="muted" style="font-size:11.6px;margin-bottom:6px">Папка назначения (${pane === "local" ? "ПК" : "PS4"}):</div><input class="input" id="ftpMoveDst" value="${esc(defDst)}"/>`, [
      { label: t("cancel"), onClick: closeModal },
      { label: "Переместить", cls: "primary", onClick: async () => {
        const dst = ($("ftpMoveDst") && $("ftpMoveDst").value.trim()) || "";
        if (!dst) return;
        if (pane === "local") {
          const r = await ipc("local_fs_move", { sources: items.map(x => x.path), destDir: dst });
          toast(r.ok ? "ok" : "err", r.ok ? `Перемещено: ${r.data.moved}` : r.error);
          if (r.ok) { closeModal(); loadLocalFs(localCurrentPath); }
        } else {
          const r = await ipc("ftp_move", { sources: items.map(x => x.path), destDir: dst });
          toast(r.ok ? "ok" : "err", r.ok ? `Перемещено: ${r.data.moved}` : r.error);
          if (r.ok) { closeModal(); loadFtp(remoteCurrentPath); }
        }
      } },
    ]);
  }

  function promptFtpDelete(pane) {
    const items = getSelectedFtpItems(pane);
    if (!items.length) { toast("info", "Выберите элементы для удаления"); return; }
    const preview = items.slice(0, 6).map(x => `<li>${esc(x.name)}${x.isDir ? " /" : ""}</li>`).join("");
    const more = items.length > 6 ? `<div class="muted">... и еще ${items.length - 6}</div>` : "";
    openModal(`Удалить (${items.length})`, `<div class="muted" style="font-size:12px">Удалить выбранные элементы (${pane === "local" ? "на ПК" : "на PS4"})?</div><ul style="margin:8px 0 0 18px;font-size:12px">${preview}</ul>${more}`, [
      { label: t("cancel"), onClick: closeModal },
      { label: t("btn_delete"), cls: "danger", onClick: async () => {
        if (pane === "local") {
          const r = await ipc("local_fs_delete", { paths: items.map(x => x.path) });
          toast(r.ok ? "ok" : "err", r.ok ? `Удалено: ${r.data.deleted}` : r.error);
          if (r.ok) { localSelectedPaths.clear(); closeModal(); loadLocalFs(localCurrentPath); }
        } else {
          const r = await ipc("ftp_batch_delete", { items: items.map(x => ({ path: x.path, isDir: !!x.isDir })) });
          toast(r.ok ? "ok" : "err", r.ok ? `Удалено: ${r.data.deleted}` : r.error);
          if (r.ok) { remoteSelectedPaths.clear(); closeModal(); loadFtp(remoteCurrentPath); }
        }
      } },
    ]);
  }

  async function transferSelectedFtp(pane) {
    const items = getSelectedFtpItems(pane);
    if (!items.length) { toast("info", "Выберите элементы для передачи"); return; }
    const direction = pane === "local" ? "upload" : "download";
    const destDir = pane === "local" ? remoteCurrentPath : localCurrentPath;
    const r = await ipc("ftp_batch_transfer", {
      direction,
      items: items.map(x => ({ path: x.path, name: x.name, isDir: !!x.isDir })),
      destDir,
    });
    toast(r.ok ? "ok" : "err", r.ok ? `${direction === "upload" ? "Отправлено на PS4" : "Скачано на ПК"}: ${r.data.count}` : r.error);
    if (r.ok) {
      if (direction === "upload") loadFtp(remoteCurrentPath);
      else loadLocalFs(localCurrentPath);
    }
  }

  function showFtpContextMenu(e, pane, entry) {
    e.preventDefault();
    e.stopPropagation();
    if (typeof e.stopImmediatePropagation === "function") e.stopImmediatePropagation();
    closeFtpCtxMenu();
    setFtpActivePane(pane);
    const selSet = pane === "local" ? localSelectedPaths : remoteSelectedPaths;
    if (entry && !selSet.has(entry.path)) {
      selSet.clear();
      selSet.add(entry.path);
      syncFtpRowSelectionClasses(pane);
    }
    const selCount = getSelectedFtpItems(pane).length;
    const isPkgLocal = pane === "local" && entry && !entry.isDir && /\.pkg$/i.test(entry.name);
    const hasClip = !!(ftpClipboard && ftpClipboard.items && ftpClipboard.items.length);

    const menu = document.createElement("div");
    menu.className = "ftp-ctx-menu";
    menu.id = "ftpCtxMenu";
    const actions = [];
    if (entry) {
      actions.push({ label: "Открыть", hint: "Enter", fn: () => {
        if (entry.isDir) { pane === "local" ? loadLocalFs(entry.path) : loadFtp(entry.path); }
        else if (/\.(png|jpe?g|webp|gif|bmp)$/i.test(entry.name)) { previewImage(entry.path, pane === "remote"); }
        else { transferSelectedFtp(pane); }
      } });
      actions.push({ label: pane === "local" ? "Отправить на PS4" : "Скачать на ПК", hint: "", fn: () => transferSelectedFtp(pane) });
      if (isPkgLocal) {
        actions.push({ label: "В очередь PKG", hint: "", fn: () => {
          ipc("add_and_send_pkg", { path: entry.path, transport: state.settings.transportMode || "auto", deleteAfter: !!state.settings.autoDeleteAfterInstall });
          switchPage("sender");
        } });
      }
      actions.push({ sep: true });
    }
    actions.push({ label: "Вырезать", hint: "Ctrl+X", disabled: selCount === 0, fn: () => setFtpClipboard("cut", pane) });
    actions.push({ label: "Копировать", hint: "Ctrl+C", disabled: selCount === 0, fn: () => setFtpClipboard("copy", pane) });
    actions.push({ label: hasClip ? `Вставить (${ftpClipboard.items.length})` : "Вставить", hint: "Ctrl+V", disabled: !hasClip, fn: () => pasteFtpClipboard(pane) });
    actions.push({ label: "Переместить в...", hint: "", disabled: selCount === 0, fn: () => promptFtpMove(pane) });
    actions.push({ sep: true });
    actions.push({ label: "Переименовать", hint: "F2", disabled: selCount !== 1, fn: () => promptFtpRename(pane) });
    actions.push({ label: "Новая папка", hint: "F7", fn: () => promptFtpMkdir(pane) });
    actions.push({ label: "Удалить", hint: "Del", cls: "danger", disabled: selCount === 0, fn: () => promptFtpDelete(pane) });
    actions.push({ sep: true });
    if (entry) {
      actions.push({ label: "Копировать путь", hint: "", fn: () => { ipc("copy_text", { text: entry.path }); toast("ok", t("copied_ok")); } });
      if (pane === "local") {
        actions.push({ label: "Показать в Проводнике", hint: "", fn: () => ipc("show_in_folder", { path: entry.path }) });
      }
    }
    actions.push({ label: "Обновить", hint: "F5", fn: () => pane === "local" ? loadLocalFs(localCurrentPath) : loadFtp(remoteCurrentPath) });

    menu.innerHTML = actions.map((a, idx) => a.sep
      ? `<div class="ftp-ctx-sep"></div>`
      : `<button type="button" data-fctx="${idx}" class="${a.cls || ""}" ${a.disabled ? "disabled" : ""}><span>${esc(a.label)}</span>${a.hint ? `<span class="ftp-ctx-hint">${esc(a.hint)}</span>` : ""}</button>`
    ).join("");
    menu.querySelectorAll("button[data-fctx]").forEach(btn => {
      btn.onclick = () => {
        const act = actions[Number(btn.dataset.fctx)];
        closeFtpCtxMenu();
        if (act && !act.disabled && act.fn) act.fn();
      };
    });
    document.body.appendChild(menu);
    const mw = menu.offsetWidth || 228;
    const mh = menu.offsetHeight || 300;
    menu.style.left = `${Math.max(8, Math.min(window.innerWidth - mw - 8, e.clientX))}px`;
    menu.style.top = `${Math.max(8, Math.min(window.innerHeight - mh - 8, e.clientY))}px`;
    ftpCtxEl = menu;
  }

  async function initDualFtp() {
    const dr = await ipc("local_fs_drives");
    const rawDr = dr.ok ? dr.data : [];
    const drives = Array.isArray(rawDr) ? rawDr : (Array.isArray(rawDr && rawDr.drives) ? rawDr.drives : []);
    const curDrive = drives[0] || "";
    renderDropdown("ddLocalDriveWrap", drives.map(d => ({ value: d, label: d })), curDrive, v => loadLocalFs(v));
    setFtpActivePane("local");
    loadLocalFs(state.settings.downloadDir || curDrive);
  }

  async function loadLocalFs(path) {
    const r = await ipc("local_fs_list", { path });
    if (!r.ok || !r.data) return;
    localCurrentPath = String(r.data.path || "");
    localEntriesCache = Array.isArray(r.data.entries) ? r.data.entries : [];
    localSelectedPaths.clear();
    localLastClickedIdx = -1;
    $("localPathInput").value = localCurrentPath;
    const tb = $("localFtpTbody");
    tb.innerHTML = localEntriesCache.map((e, idx) => {
      const isImg = /\.(png|jpe?g|webp|gif|bmp)$/i.test(e.name);
      const isPkg = !e.isDir && /\.pkg$/i.test(e.name);
      const ico = e.isDir ? SVG.folder : isPkg ? SVG.pkg : SVG.file;
      const hint = (e.isDir || isImg) ? t("dblclick_open_hint") : t("dblclick_send_hint");
      return `<tr data-lidx="${idx}" data-fpath="${esc(e.path)}" draggable="true" data-storm-tip="${esc(hint)}">
        <td class="col-title" data-label="${esc(t("col_name"))}"><span style="display:inline-flex;align-items:center;gap:6px">${ico}<b>${esc(e.name)}</b></span></td>
        <td class="c-center mono nowrap" data-label="${esc(t("col_size"))}">${e.isDir ? "-" : fmtBytes(e.size)}</td>
        <td class="c-center nowrap" data-label="${esc(t("col_actions"))}"><div class="act-row">
          ${e.isDir ? `<button class="btn xs" data-lopen="${esc(e.path)}">${esc(t("btn_open"))}</button>` : ""}
          ${isImg ? `<button class="btn xs" data-limg="${esc(e.path)}">${esc(t("ftp_preview"))}</button>` : ""}
          ${isPkg ? `<button class="btn xs ok" data-lpkg="${esc(e.path)}" data-storm-tip="${esc(t("dblclick_send_hint"))}">PKG</button>` : ""}
          ${!e.isDir ? `<button class="icon-btn xs" data-lup="${esc(e.path)}" data-storm-tip="PS4">${SVG.arrowRight}</button>` : ""}
        </div></td>
      </tr>`;
    }).join("") || `<tr><td colspan="3" class="empty-state">${esc(t("msg_no_results"))}</td></tr>`;
    const uploadLocal = async filePath => {
      await runGuardedAction(`lup:${filePath}`, async () => {
        const fn = filePath.split(/[\\/]/).pop();
        const dst = `${remoteCurrentPath.replace(/\/$/, "")}/${fn}`;
        const r2 = await ipc("ftp_upload", { localPath: filePath, remotePath: dst, isDir: false });
        toast(r2.ok ? "ok" : "err", r2.ok ? `${fn} -> PS4` : r2.error);
        if (r2.ok) loadFtp(remoteCurrentPath);
      });
    };
    const sendLocalPkg = async filePath => {
      await runGuardedAction(`lpkg:${filePath}`, async () => {
        ensureAndroidBgService();
        const r2 = await ipc("add_and_send_pkg", {
          path: filePath,
          transport: state.settings.transportMode || "auto",
          deleteAfter: !!state.settings.autoDeleteAfterInstall,
        });
        toast(r2.ok ? "ok" : "err", r2.ok ? `${filePath.split(/[\\/]/).pop()} -> PS4` : r2.error);
      });
    };
    tb.querySelectorAll("[data-lopen]").forEach(b => b.onclick = () => loadLocalFs(b.dataset.lopen));
    tb.querySelectorAll("[data-limg]").forEach(b => b.onclick = () => previewImage(b.dataset.limg, false));
    tb.querySelectorAll("[data-lpkg]").forEach(b => b.onclick = () => sendLocalPkg(b.dataset.lpkg));
    tb.querySelectorAll("[data-lup]").forEach(b => b.onclick = () => uploadLocal(b.dataset.lup));
    tb.querySelectorAll("tr[data-lidx]").forEach(row => {
      const idx = Number(row.dataset.lidx);
      const e = localEntriesCache[idx];
      if (!e) return;
      const isImg = /\.(png|jpe?g|webp|gif|bmp)$/i.test(e.name);
      const isPkg = !e.isDir && /\.pkg$/i.test(e.name);
      row.addEventListener("dragstart", ev => {
        if (!localSelectedPaths.has(e.path)) {
          localSelectedPaths.clear(); localSelectedPaths.add(e.path); syncFtpRowSelectionClasses("local");
        }
        const items = getSelectedFtpItems("local").map(x => ({ path: x.path, name: x.name, isDir: !!x.isDir }));
        ev.dataTransfer.setData("application/x-storm-ftp", JSON.stringify({ pane: "local", items }));
      });
      row.onclick = ev => {
        if (ev.target && ev.target.closest("button")) return;
        setFtpActivePane("local");
        if (ev.shiftKey && localLastClickedIdx >= 0) {
          const [a, b] = [Math.min(localLastClickedIdx, idx), Math.max(localLastClickedIdx, idx)];
          localSelectedPaths.clear();
          for (let k = a; k <= b; k++) { if (localEntriesCache[k]) localSelectedPaths.add(localEntriesCache[k].path); }
        } else if (ev.ctrlKey || ev.metaKey) {
          if (localSelectedPaths.has(e.path)) localSelectedPaths.delete(e.path); else localSelectedPaths.add(e.path);
          localLastClickedIdx = idx;
        } else {
          localSelectedPaths.clear(); localSelectedPaths.add(e.path); localLastClickedIdx = idx;
        }
        syncFtpRowSelectionClasses("local");
      };
      row.ondblclick = ev => {
        if (ev.target && ev.target.closest("button")) return;
        if (e.isDir) loadLocalFs(e.path);
        else if (isPkg) sendLocalPkg(e.path);
        else if (isImg) previewImage(e.path, false);
        else uploadLocal(e.path);
      };
    });
  }

  function renderRemoteFtpTable() {
    const tb = $("ftpTbody");
    if (!tb) return;
    const q = ftpFilterQuery.trim().toLowerCase();
    const list = q
      ? remoteEntriesCache.filter(e => String(e.name || "").toLowerCase().includes(q))
      : remoteEntriesCache;
    tb.innerHTML = list.map((e, idx) => {
      const isImg = /\.(png|jpe?g|webp|gif|bmp)$/i.test(e.name);
      const ico = e.isDir ? SVG.folder : /\.pkg$/i.test(e.name) ? SVG.pkg : SVG.file;
      return `<tr data-fidx="${idx}" data-fpath="${esc(e.path)}" draggable="true" data-storm-tip="${esc(t("dblclick_open_hint"))}">
        <td class="col-title" data-label="${esc(t("col_name"))}"><span style="display:inline-flex;align-items:center;gap:6px">${ico}<b>${esc(e.name)}</b></span></td>
        <td class="c-center mono nowrap" data-label="${esc(t("col_size"))}">${e.isDir ? "-" : fmtBytes(e.size)}</td>
        <td class="c-center nowrap" data-label="${esc(t("col_actions"))}"><div class="act-row">
          ${e.isDir ? `<button class="btn xs" data-fopen="${esc(e.path)}">${esc(t("btn_open"))}</button>` : ""}
          ${isImg ? `<button class="btn xs" data-fimg="${esc(e.path)}">${esc(t("ftp_preview"))}</button>` : ""}
          ${!e.isDir ? `<button class="icon-btn xs" data-fdl="${esc(e.path)}" data-storm-tip="PC">${SVG.arrowLeft}</button>` : ""}
          <button class="icon-btn xs del" data-fdel="${esc(e.path)}" data-fdir="${e.isDir}" data-storm-tip="${esc(t("btn_delete"))}">${SVG.x}</button>
        </div></td>
      </tr>`;
    }).join("") || `<tr><td colspan="3" class="empty-state">${esc(t("msg_no_results"))}</td></tr>`;
    const dlRemote = async remotePath => {
      await runGuardedAction(`fdl:${remotePath}`, async () => {
        const fn = remotePath.split("/").pop();
        const dst = joinPath(localCurrentPath, fn);
        const r2 = await ipc("ftp_download", { localPath: dst, remotePath, isDir: false });
        toast(r2.ok ? "ok" : "err", r2.ok ? `${fn} -> PC` : r2.error);
        if (r2.ok) loadLocalFs(localCurrentPath);
      });
    };
    tb.querySelectorAll("[data-fopen]").forEach(b => b.onclick = () => loadFtp(b.dataset.fopen));
    tb.querySelectorAll("[data-fimg]").forEach(b => b.onclick = () => previewImage(b.dataset.fimg, true));
    tb.querySelectorAll("[data-fdl]").forEach(b => b.onclick = () => dlRemote(b.dataset.fdl));
    tb.querySelectorAll("[data-fdel]").forEach(b => b.onclick = () => {
      remoteSelectedPaths.clear(); remoteSelectedPaths.add(b.dataset.fdel);
      syncFtpRowSelectionClasses("remote");
      promptFtpDelete("remote");
    });
    tb.querySelectorAll("tr[data-fidx]").forEach(row => {
      const idx = Number(row.dataset.fidx);
      const e = list[idx];
      if (!e) return;
      const isImg = /\.(png|jpe?g|webp|gif|bmp)$/i.test(e.name);
      row.addEventListener("dragstart", ev => {
        if (!remoteSelectedPaths.has(e.path)) {
          remoteSelectedPaths.clear(); remoteSelectedPaths.add(e.path); syncFtpRowSelectionClasses("remote");
        }
        const items = getSelectedFtpItems("remote").map(x => ({ path: x.path, name: x.name, isDir: !!x.isDir }));
        ev.dataTransfer.setData("application/x-storm-ftp", JSON.stringify({ pane: "remote", items }));
      });
      row.onclick = ev => {
        if (ev.target && ev.target.closest("button")) return;
        setFtpActivePane("remote");
        if (ev.shiftKey && remoteLastClickedIdx >= 0) {
          const [a, b] = [Math.min(remoteLastClickedIdx, idx), Math.max(remoteLastClickedIdx, idx)];
          remoteSelectedPaths.clear();
          for (let k = a; k <= b; k++) { if (list[k]) remoteSelectedPaths.add(list[k].path); }
        } else if (ev.ctrlKey || ev.metaKey) {
          if (remoteSelectedPaths.has(e.path)) remoteSelectedPaths.delete(e.path); else remoteSelectedPaths.add(e.path);
          remoteLastClickedIdx = idx;
        } else {
          remoteSelectedPaths.clear(); remoteSelectedPaths.add(e.path); remoteLastClickedIdx = idx;
        }
        syncFtpRowSelectionClasses("remote");
      };
      row.ondblclick = ev => {
        if (ev.target && ev.target.closest("button")) return;
        if (e.isDir) loadFtp(e.path);
        else if (isImg) previewImage(e.path, true);
        else dlRemote(e.path);
      };
    });
    syncFtpRowSelectionClasses("remote");
  }

  async function loadFtp(path) {
    remoteCurrentPath = path || "/";
    $("ftpPathInput").value = remoteCurrentPath;
    remoteSelectedPaths.clear();
    remoteLastClickedIdx = -1;
    const tb = $("ftpTbody");
    const r = await ipc("ftp_list", { path: remoteCurrentPath });
    if (!r.ok) { tb.innerHTML = `<tr><td colspan="3" class="empty-state">${esc(r.error)}</td></tr>`; return; }
    remoteEntriesCache = Array.isArray(r.data) ? r.data : [];
    renderRemoteFtpTable();
  }

  async function previewImage(path, isRemote) {
    const r = await ipc("ftp_preview_image", { path, isRemote });
    if (!r.ok) { toast("err", r.error); return; }
    const name = path.split(/[\\/]/).pop() || "Image";
    openScreenshotLightbox([r.data.dataUrl], 0, name);
  }

  // ---------- RuTracker / Portals / FPKGi ----------
  async function triggerRtDownload(h) {
    if (!h) return;
    await runGuardedAction(`rtdl:${h.topicId || h.title}`, async () => {
      ensureAndroidBgService();
      const del = !!state.settings.autoDeleteAfterInstall;
      if (h.infoHash && h.infoHash.length === 40) {
        const mag = `magnet:?xt=urn:btih:${h.infoHash}&dn=${encodeURIComponent(h.title)}`;
        await ipc("start_pipeline", { title: h.title, source: "rutracker", url: mag, kind: "magnet", deleteAfter: del, autoInstall: true });
        switchPage("downloads");
        return;
      }
      const info = await ipc("rutracker_topic", { topicId: h.topicId });
      if (!info.ok || info.data.needsBrowser) {
        toast("err", t("err_cloudflare"));
        ipc("open_auth_browser", { site: "rutracker", url: `${state.settings.rutrackerMirror || "https://rutracker.org"}/forum/viewtopic.php?t=${h.topicId}` });
        return;
      }
      if (info.data.magnet) {
        await ipc("start_pipeline", { title: h.title, source: "rutracker", url: info.data.magnet, kind: "magnet", deleteAfter: del, autoInstall: true });
        switchPage("downloads");
      } else if ((info.data.clouds || []).length) {
        await ipc("start_pipeline", { title: h.title, source: "rutracker", url: info.data.clouds[0].url, kind: "cloud", deleteAfter: del, autoInstall: true });
        switchPage("downloads");
      } else {
        ipc("open_external", { url: `${state.settings.rutrackerMirror || "https://rutracker.org"}/forum/viewtopic.php?t=${h.topicId}` });
      }
    });
  }

  function bindRtActionButtons(rootEl, slice) {
    rootEl.querySelectorAll("[data-rt-open]").forEach(b => b.onclick = e => {
      e.stopPropagation();
      ipc("open_external", { url: b.dataset.rtOpen });
    });
    rootEl.querySelectorAll("[data-rt-st]").forEach(b => b.onclick = async e => {
      e.stopPropagation();
      const h = slice[Number(b.dataset.rtSt)];
      if (!h) return;
      const r2 = await ipc("storm_torrent_add", { topicId: h.topicId, infoHash: h.infoHash || "", title: h.title, url: "", source: "rutracker" });
      if (r2.ok) { toast("ok", `${t("rt_send_st")}: ${h.title}`); switchPage("downloads"); }
      else toast("err", r2.error);
    });
    rootEl.querySelectorAll("[data-rt-dl]").forEach(b => b.onclick = e => {
      e.stopPropagation();
      triggerRtDownload(slice[Number(b.dataset.rtDl)]);
    });
    rootEl.querySelectorAll("[data-rt-info]").forEach(b => b.onclick = e => {
      e.stopPropagation();
      const h = slice[Number(b.dataset.rtInfo)];
      if (h) openRuTrackerDetail(h);
    });
    rootEl.querySelectorAll("[data-rtidx]").forEach(el => {
      const h = slice[Number(el.dataset.rtidx)];
      bindDoubleAction(el, () => {
        rootEl.querySelectorAll(".row-selected").forEach(x => x.classList.remove("row-selected"));
        el.classList.add("row-selected");
        if (h) openRuTrackerDetail(h);
      }, () => triggerRtDownload(h));
    });
  }

  function renderRuTrackerPage() {
    const tb = $("rtTbody");
    const grid = $("rtGrid");
    const tableWrap = $("rtTableWrap");
    const isGrid = rtViewMode === "grid";
    if (grid) grid.classList.toggle("hidden", !isGrid);
    if (tableWrap) tableWrap.classList.toggle("hidden", isGrid);
    if ($("btnRtViewGrid")) $("btnRtViewGrid").classList.toggle("active", isGrid);
    if ($("btnRtViewTable")) $("btnRtViewTable").classList.toggle("active", !isGrid);

    const badge = $("rtStatusBadge");
    if (badge) {
      const cnt = Number(rtIndexTotal || state.rutrackerIndexCount || 0);
      const cntFmt = String(cnt).replace(/\B(?=(\d{3})+(?!\d))/g, " ");
      const pvcFmt = String(rtPvcTotal).replace(/\B(?=(\d{3})+(?!\d))/g, " ");
      if (rtIsLive) {
        badge.textContent = t("rt_status_live");
        badge.removeAttribute("data-storm-tip");
      } else if (rtPvcTotal > cnt) {
        badge.textContent = `${t("rt_status_index")}: ${cntFmt} / ${pvcFmt}`;
        badge.setAttribute("data-storm-tip", `В разделе PS4 (f=973) ${pvcFmt} раздач. Нажмите «Войти» и затем «Обновить (CF)», чтобы загрузить весь каталог.`);
      } else {
        badge.textContent = `${t("rt_status_index")}: ${cntFmt}`;
        badge.removeAttribute("data-storm-tip");
      }
      badge.className = `badge xs ${rtIsLive ? "ok" : "cyan"}`;
    }
    const pageSize = getRtPageSize();
    const total = rtHitsCache.length;
    const totalPages = Math.max(1, Math.ceil(total / pageSize));
    if (rtPage > totalPages) rtPage = totalPages;
    if (rtPage < 1) rtPage = 1;
    const slice = rtHitsCache.slice((rtPage - 1) * pageSize, rtPage * pageSize);

    if (isGrid && grid) {
      if (!slice.length) {
        grid.innerHTML = `<div class="empty-state" style="grid-column:1/-1">${esc(t("msg_no_results"))}</div>`;
      } else {
        grid.innerHTML = slice.map((h, i) => {
          const ver = cleanVerBadge(h.version);
          return `
        <div class="game-card rt-card" data-rtidx="${i}" data-storm-tip="${esc(h.title)}">
          <img class="game-cover" src="${esc(rtCoverUrl(h))}" loading="lazy" decoding="async" onerror="this.onerror=null;this.src='/assets/icon_128.png'"/>
          <div class="game-body">
            <div class="game-title">${esc(h.title)}</div>
            <div class="game-meta">
              ${h.titleId ? `<span class="badge xs mono">${esc(h.titleId)}</span>` : ""}
              ${ver ? `<span class="badge xs amber mono">${esc(ver)}</span>` : ""}
              ${h.firmware ? `<span class="badge xs cyan mono">FW ${esc(h.firmware)}</span>` : ""}
              ${h.region ? `<span class="badge xs">${esc(h.region)}</span>` : ""}
              ${(h.hasRus || h.language === "RUS") ? '<span class="badge xs ok">RUS</span>' : h.language ? `<span class="badge xs">${esc(h.language)}</span>` : ""}
              ${(h.sizeText || h.sizeBytes) ? `<span class="badge xs">${esc(h.sizeText || fmtBytes(h.sizeBytes))}</span>` : ""}
              <span class="badge xs">${esc(t("rt_col_seeds"))}: ${h.seeds || 0}</span>
            </div>
            <div class="rt-card-actions">
              <button class="btn xs primary" data-rt-st="${i}" data-storm-tip="${esc(t("rt_send_st"))}" aria-label="${esc(t("rt_send_st"))}">${SVG.bolt}</button>
              <button class="btn xs grow" data-rt-dl="${i}">${esc(t("download"))}</button>
              <button class="icon-btn xs" data-rt-info="${i}" data-storm-tip="${esc(t("btn_open"))}">${SVG.info}</button>
              <button class="icon-btn xs" data-rt-open="${esc(h.url)}" data-storm-tip="${esc(t("tip_open_ext"))}">${SVG.ext}</button>
            </div>
          </div>
        </div>`;
        }).join("");
        bindRtActionButtons(grid, slice);
      }
    } else if (tb) {
      if (!slice.length) {
        tb.innerHTML = `<tr><td colspan="8" class="empty-state">${esc(t("msg_no_results"))}</td></tr>`;
      } else {
        tb.innerHTML = slice.map((h, i) => {
          const ver = cleanVerBadge(h.version);
          return `
        <tr data-rtidx="${i}" data-storm-tip="${esc(h.title)}">
          <td class="col-title" data-label="${esc(t("col_title"))}"><b>${esc(h.title)}</b>${h.region ? ` <span class="badge xs">${esc(h.region)}</span>` : ""}${h.source === "live" ? ` <span class="badge xs ok">${esc(t("rt_status_live"))}</span>` : ""}</td>
          <td class="c-center mono" data-label="${esc(t("col_tid_only"))}">${esc(h.titleId || "-")}</td>
          <td class="c-center mono" data-label="${esc(t("col_ver"))}">${esc(ver || "-")}</td>
          <td class="c-center mono" data-label="${esc(t("col_fw"))}">${esc(h.firmware || "-")}</td>
          <td class="c-center" data-label="${esc(t("col_lang"))}">${(h.hasRus || h.language === "RUS") ? '<span class="badge ok">RUS</span>' : h.language ? `<span class="badge">${esc(h.language)}</span>` : '<span class="muted">-</span>'}</td>
          <td class="c-center mono nowrap" data-label="${esc(t("col_size"))}">${esc(h.sizeText || (h.sizeBytes ? fmtBytes(h.sizeBytes) : "-"))}</td>
          <td class="c-center mono" data-label="${esc(t("rt_col_seeds"))}">${h.seeds || 0}</td>
          <td class="c-center nowrap" data-label="${esc(t("col_actions"))}"><div class="act-row">
            <button class="btn xs primary" data-rt-st="${i}" data-storm-tip="${esc(t("rt_send_st"))}" aria-label="${esc(t("rt_send_st"))}">${SVG.bolt}</button>
            <button class="btn xs" data-rt-dl="${i}">${esc(t("download"))}</button>
            <button class="icon-btn xs" data-rt-info="${i}" data-storm-tip="${esc(t("btn_open"))}">${SVG.info}</button>
            <button class="icon-btn xs" data-rt-open="${esc(h.url)}" data-storm-tip="${esc(t("tip_open_ext"))}">${SVG.ext}</button>
          </div></td>
        </tr>`;
        }).join("");
        bindRtActionButtons(tb, slice);
      }
    }
    renderPaginationBar("rtPaginationBar", rtPage, totalPages, total, false, p => {
      rtPage = p;
      renderRuTrackerPage();
      if (isGrid && grid) grid.scrollTop = 0;
      else if (tableWrap) tableWrap.scrollTop = 0;
    }, false, pageSize);
    if (isGrid && rtPage < totalPages) {
      const nextSlice = rtHitsCache.slice(rtPage * pageSize, (rtPage + 1) * pageSize);
      prewarmImages(nextSlice.map(h => rtCoverUrl(h)));
    }
  }

  function renderRuTrackerRows(hits, isLive, fallbackReason, indexTotal, pvcTotal) {
    rtHitsCache = Array.isArray(hits) ? hits : [];
    rtIsLive = !!isLive;
    rtIndexTotal = Number(indexTotal || state.rutrackerIndexCount || 0);
    if (Number(pvcTotal || 0) > 0) rtPvcTotal = Number(pvcTotal);
    rtPage = 1;
    renderRuTrackerPage();
  }

  async function runRuTrackerInstant() {
    const seq = ++rtLoadSeq;
    const q = $("rtSearchInput").value.trim();
    const rusOnly = !!($("chkRtRusOnly") && $("chkRtRusOnly").checked);
    const r = await ipc("rutracker_instant_search", { query: q, rusOnly, limit: 20000 });
    if (seq !== rtLoadSeq) return;
    if (r.ok && r.data) {
      rtLastQuery = q;
      rtLastRusOnly = rusOnly;
      renderRuTrackerRows(r.data.hits || [], false, "", r.data.indexTotal, r.data.pvcTotal);
    }
  }

  async function runRuTrackerSearch() {
    const seq = ++rtLoadSeq;
    const q = $("rtSearchInput").value.trim();
    const rusOnly = !!($("chkRtRusOnly") && $("chkRtRusOnly").checked);
    const tb = $("rtTbody");
    const grid = $("rtGrid");
    if (tb) tb.innerHTML = `<tr><td colspan="8" class="empty-state">${esc(t("msg_loading_rt"))}</td></tr>`;
    if (grid) grid.innerHTML = `<div class="empty-state" style="grid-column:1/-1">${esc(t("msg_loading_rt"))}</div>`;
    const r = await ipc("rutracker_search", { query: q, rusOnly });
    if (seq !== rtLoadSeq) return;
    if (!r.ok) {
      const errTxt = esc(localizeError(r.error));
      if (tb) tb.innerHTML = `<tr><td colspan="8" class="empty-state">${errTxt}</td></tr>`;
      if (grid) grid.innerHTML = `<div class="empty-state" style="grid-column:1/-1">${errTxt}</div>`;
      return;
    }
    rtLastQuery = q;
    rtLastRusOnly = rusOnly;
    renderRuTrackerRows(r.data.hits || [], !!r.data.live, r.data.fallbackReason || "", r.data.indexTotal, r.data.pvcTotal);
    if (!r.data.live && r.data.needsBrowser) {
      toast("info", t("err_cloudflare"));
    }
  }

  function showRuTrackerLoginModal() {
    openModal(t("rt_login_title"), `
      <input class="input" id="rtUserIn" placeholder="${esc(t("lbl_qbit_user_ph"))}"/>
      <input class="input" id="rtPassIn" type="password" placeholder="${esc(t("lbl_qbit_pass_ph"))}"/>
      <div class="muted" style="font-size:11px;margin-top:4px">${esc(t("rt_cookie_ph"))}</div>
      <input class="input mono" id="rtCookieIn" placeholder="${esc(t("rt_cookie_ph"))}"/>
    `, [
      { label: t("cancel"), onClick: closeModal },
      { label: t("btn_auth_cf"), onClick: () => ipc("open_auth_browser", { site: "rutracker", url: `${state.settings.rutrackerMirror || "https://rutracker.org"}/forum/viewforum.php?f=973` }) },
      { label: t("login_btn"), cls: "primary", onClick: async () => {
        const ck = $("rtCookieIn").value.trim();
        if (ck) {
          const rc = await ipc("save_site_cookies", { site: "rutracker", cookie: ck, userAgent: navigator.userAgent });
          if (rc.ok) { closeModal(); runRuTrackerSearch(); }
          else toast("err", rc.error);
          return;
        }
        const r = await ipc("rutracker_login", { username: $("rtUserIn").value.trim(), password: $("rtPassIn").value });
        if (r.ok) { toast("ok", t("st_online")); closeModal(); runRuTrackerSearch(); }
        else toast("err", r.error);
      } },
    ]);
  }

  function showPshomeAuthModal() {
    openModal(t("auth_title"), `
      <div class="muted">${esc(t("auth_hint"))}</div>
      <input class="input" id="pshomeUser" placeholder="pshome.org"/>
      <input class="input" id="pshomePass" type="password" placeholder="${esc(t("lbl_qbit_pass_ph"))}"/>
    `, [
      { label: t("cancel"), onClick: closeModal },
      { label: t("open_site"), onClick: () => ipc("open_auth_browser", { site: "pshome", url: "https://pshome.org/for-ps4/" }) },
      { label: t("login_btn"), cls: "primary", onClick: async () => {
        const r = await ipc("pshome_login", { username: $("pshomeUser").value.trim(), password: $("pshomePass").value });
        if (r.ok) { toast("ok", t("status_online")); closeModal(); loadPortal(); }
        else toast("err", r.error);
      } },
    ]);
  }

  function getFilteredFpkgiItems() {
    const q = fpkgiSearchQuery.trim().toLowerCase();
    return fpkgiCache.filter(g => {
      if (fpkgiCatFilter !== "ALL" && String(g.category || "").toUpperCase() !== fpkgiCatFilter) return false;
      if (q) {
        const hay = `${g.title || ""} ${g.titleId || ""} ${g.category || ""}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });
  }

  function renderFpkgiGrid(items) {
    const grid = $("portalGrid");
    const pageSize = getPortalPageSize();
    const list = Array.isArray(items) ? items : getFilteredFpkgiItems();
    const total = list.length;
    const totalPages = Math.max(1, Math.ceil(total / pageSize));
    if (fpkgiPage > totalPages) fpkgiPage = totalPages;
    if (fpkgiPage < 1) fpkgiPage = 1;
    const slice = list.slice((fpkgiPage - 1) * pageSize, fpkgiPage * pageSize);
    if (!slice.length) {
      grid.innerHTML = `<div class="empty-state" style="grid-column:1/-1">${esc(t("fpkgi_empty"))}</div>`;
    } else {
      grid.innerHTML = slice.map((g, i) => `
      <div class="game-card" data-fpi="${i}" data-storm-tip="${esc(g.title)}">
        <img class="game-cover" src="${esc(proxyCover("fpkgi", g.coverUrl, g.title, g.titleId))}" loading="lazy" decoding="async" onerror="this.onerror=null;this.src='/assets/icon_128.png'"/>
        <div class="game-body">
          <div class="game-title">${esc(g.title)}</div>
          <div class="game-meta">
            ${g.titleId ? `<span class="badge xs mono">${esc(g.titleId)}</span>` : ""}
            ${g.version ? `<span class="badge xs amber mono">${esc(cleanVerBadge(g.version))}</span>` : ""}
            ${g.minFw ? `<span class="badge xs cyan mono">FW ${esc(g.minFw)}</span>` : ""}
            ${g.sizeBytes ? `<span class="badge xs">${esc(fmtBytes(g.sizeBytes))}</span>` : ""}
          </div>
          <div style="display:flex;gap:5px;min-width:0">
            <button class="btn xs primary grow" data-fp-stream="${i}" data-storm-tip="${esc(t("fpkgi_stream"))}" style="min-width:0;padding-inline:6px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${esc(t("fpkgi_stream").replace(/\s+(?:напрямую|напряму|наўпрост|direct|diretto|direto|directo)/i, ""))}</button>
            <button class="btn xs" data-fp-dl="${i}" style="flex-shrink:0;padding-inline:7px">${esc(t("download"))}</button>
            <button class="icon-btn xs" data-fp-info="${i}" style="flex-shrink:0" data-storm-tip="${esc(t("btn_open"))}">${SVG.info}</button>
          </div>
        </div>
      </div>`).join("");
      const streamFpkgi = async (it, sendNow) => {
        if (!it) return;
        await runGuardedAction(`fpkgi:${it.pkgUrl}`, async () => {
          ensureAndroidBgService();
          const r = await ipc("add_proxy_pkg_url", { url: it.pkgUrl, title: it.title, titleId: it.titleId, category: it.category, size: it.sizeBytes });
          if (r.ok) {
            if (sendNow && r.data && r.data.id) {
              const rs = await ipc("send_single", { id: r.data.id, transport: state.settings.transportMode || "auto", deleteAfter: !!state.settings.autoDeleteAfterInstall });
              if (!rs.ok) toast("err", rs.error);
            } else {
              toast("ok", `${t("fpkgi_queue")}: ${it.title}`);
            }
            switchPage("sender");
          } else toast("err", r.error);
        });
      };
      grid.querySelectorAll("[data-fp-stream]").forEach(b => b.onclick = e => {
        e.stopPropagation();
        streamFpkgi(slice[Number(b.dataset.fpStream)], false);
      });
      grid.querySelectorAll("[data-fp-dl]").forEach(b => b.onclick = async e => {
        e.stopPropagation();
        const it = slice[Number(b.dataset.fpDl)];
        ensureAndroidBgService();
        await ipc("start_pipeline", { title: it.title, source: "fpkgi", url: it.pkgUrl, kind: "direct", deleteAfter: !!state.settings.autoDeleteAfterInstall, autoInstall: true });
        switchPage("downloads");
      });
      grid.querySelectorAll("[data-fp-info]").forEach(b => b.onclick = e => {
        e.stopPropagation();
        const it = slice[Number(b.dataset.fpInfo)];
        if (it) openFpkgiDetail(it);
      });
      grid.querySelectorAll("[data-fpi]").forEach(card => {
        const it = slice[Number(card.dataset.fpi)];
        bindDoubleAction(card, () => {
          grid.querySelectorAll(".row-selected").forEach(x => x.classList.remove("row-selected"));
          card.classList.add("row-selected");
          if (it) openFpkgiDetail(it);
        }, () => streamFpkgi(it, true));
      });
    }
    renderPaginationBar("portalPaginationBar", fpkgiPage, totalPages, total, false, p => {
      fpkgiPage = p;
      renderFpkgiGrid(list);
      grid.scrollTop = 0;
    }, false, pageSize);
    if (fpkgiPage < totalPages) {
      const nextSlice = list.slice(fpkgiPage * pageSize, (fpkgiPage + 1) * pageSize);
      prewarmImages(nextSlice.map(g => proxyCover("fpkgi", g.coverUrl, g.title, g.titleId)));
    }
  }

  async function loadFpkgiFeed(forceRefresh = false) {
    const inp = $("fpkgiSourceInput");
    let src = (inp && inp.value.trim()) || "builtin://storm-ps4-homebrew";
    if (inp && !inp.value.trim()) inp.value = src;
    const grid = $("portalGrid");
    grid.innerHTML = `<div class="empty-state" style="grid-column:1/-1">${esc(t("msg_loading_portal"))}</div>`;
    const r = await ipc("fpkgi_load", { source: src, forceRefresh: !!forceRefresh });
    if (!r.ok) { grid.innerHTML = `<div class="empty-state" style="grid-column:1/-1">${esc(localizeError(r.error))}</div>`; return; }
    fpkgiCache = r.data || [];
    fpkgiPage = 1;
    if (src && !src.startsWith("builtin://")) {
      const prevUrls = Array.isArray(state.settings.fpkgiFeedUrls) ? state.settings.fpkgiFeedUrls.filter(x => x && x !== src) : [];
      state.settings.fpkgiFeedUrls = [src].concat(prevUrls).slice(0, 10);
      ipc("save_settings", { fpkgiFeedUrls: state.settings.fpkgiFeedUrls });
    }
    toast("ok", `${t("fpkgi_loaded")} ${fpkgiCache.length}`);
    renderFpkgiGrid(getFilteredFpkgiItems());
  }

  function renderPortalBufferPage() {
    const grid = $("portalGrid");
    const pageSize = getPortalPageSize();
    const slice = Array.isArray(portalPageMap[portalUiPage])
      ? portalPageMap[portalUiPage]
      : portalGamesBuffer.slice((portalUiPage - 1) * pageSize, portalUiPage * pageSize);
    const totalPages = Math.max(1, portalTotalPages || Math.ceil(Math.max(portalTotalItems, portalGamesBuffer.length, slice.length) / pageSize));
    const totalItems = Math.max(portalTotalItems, portalGamesBuffer.length, slice.length);
    if (!slice.length) {
      grid.innerHTML = `<div class="empty-state" style="grid-column:1/-1">${esc(t("msg_no_results"))}</div>`;
    } else {
      grid.innerHTML = slice.map((g, i) => {
        const ver = cleanVerBadge(g.version);
        return `
      <div class="game-card" data-purl="${esc(g.url)}" data-ptitle="${esc(g.title)}" data-pidx="${i}" data-storm-tip="${esc(g.title)}">
        <img class="game-cover" src="${esc(proxyCover(activePortal, g.coverUrl, g.title, g.titleId))}" loading="lazy" decoding="async" onerror="this.onerror=null;this.src='/assets/icon_128.png'"/>
        <div class="game-body">
          <div class="game-title">${esc(g.title)}</div>
          <div class="game-meta">
            ${g.titleId ? `<span class="badge xs mono">${esc(g.titleId)}</span>` : ""}
            ${ver ? `<span class="badge xs amber mono">${esc(ver)}</span>` : ""}
            ${g.firmware ? `<span class="badge xs cyan mono">FW ${esc(g.firmware)}+</span>` : ""}
            ${g.region ? `<span class="badge xs">${esc(g.region)}</span>` : ""}
            ${g.hasRus ? `<span class="badge xs ok">RUS</span>` : ""}
            ${g.sizeText ? `<span class="badge xs">${esc(g.sizeText)}</span>` : ""}
            <button type="button" class="btn xs" data-popen="${i}" style="margin-inline-start:auto">${esc(t("btn_open"))}</button>
          </div>
        </div>
      </div>`;
      }).join("");
      grid.querySelectorAll("[data-popen]").forEach(b => b.onclick = e => {
        e.stopPropagation();
        const g = slice[Number(b.dataset.popen)];
        if (g) openPortalDetail(g.url, g.title, g);
      });
      grid.querySelectorAll("[data-purl]").forEach(card => {
        const g = slice[Number(card.dataset.pidx)];
        bindDoubleAction(card, () => {
          grid.querySelectorAll(".row-selected").forEach(x => x.classList.remove("row-selected"));
          card.classList.add("row-selected");
        }, () => openPortalDetail(card.dataset.purl, card.dataset.ptitle, g));
      });
    }
    const isApprox = portalHasMore && !portalTotalKnown;
    renderPaginationBar("portalPaginationBar", portalUiPage, totalPages, totalItems, isApprox, p => {
      goToPortalUiPage(p);
    }, false, pageSize);
    const nextSlice = portalPageMap[portalUiPage + 1];
    if (Array.isArray(nextSlice) && nextSlice.length) {
      prewarmImages(nextSlice.map(g => proxyCover(activePortal, g.coverUrl, g.title, g.titleId)));
    }
  }

  async function goToPortalUiPage(targetPage) {
    if (portalLoading) return;
    const seq = ++portalLoadSeq;
    const callSite = activePortal;
    const pageSize = getPortalPageSize();
    const p = Math.max(1, Number(targetPage || 1));
    const q = $("portalSearchInput").value.trim();
    const subCat = callSite === "pshome" ? pshomeSubCat : "";
    const grid = $("portalGrid");

    if (Array.isArray(portalPageMap[p]) && portalPageMap[p].length > 0) {
      portalUiPage = p;
      portalGamesBuffer = portalPageMap[p];
      renderPortalBufferPage();
      saveCurrentPortalState(callSite);
      grid.scrollTop = 0;
      return;
    }

    portalLoading = true;
    try {
      grid.innerHTML = `<div class="empty-state" style="grid-column:1/-1">${esc(t("msg_loading_portal"))}</div>`;
      renderPaginationBar("portalPaginationBar", portalUiPage, Math.max(1, portalTotalPages), portalTotalItems, portalHasMore && !portalTotalKnown, np => goToPortalUiPage(np), true, pageSize);
      const r = await ipc("portal_browse", { site: callSite, query: q, page: p, pageSize, subCat });
      if (seq !== portalLoadSeq || activePortal !== callSite) return;
      if (!r.ok) {
        grid.innerHTML = `<div class="empty-state" style="grid-column:1/-1">${esc(localizeError(r.error))}</div>`;
        renderPaginationBar("portalPaginationBar", portalUiPage, Math.max(1, portalTotalPages), portalTotalItems, false, np => goToPortalUiPage(np), false, pageSize);
        return;
      }
      if (r.data.needsAuth) {
        portalHasMore = false;
        grid.innerHTML = `<div class="empty-state" style="grid-column:1/-1">${esc(t("auth_title"))}</div>`;
        showPshomeAuthModal();
        return;
      }
      const games = Array.isArray(r.data.games) ? r.data.games : [];
      portalPageMap[p] = games;
      portalGamesBuffer = games;
      portalUiPage = Number(r.data.page || p);
      if (Number(r.data.totalPages || 0) > 0) {
        portalTotalPages = Number(r.data.totalPages);
      }
      portalTotalKnown = !(r.data.hasMore && Number(r.data.totalPages || 1) <= Number(r.data.page || p));
      if (Number(r.data.totalItems || 0) > 0) portalTotalItems = Number(r.data.totalItems);
      else if (Number(r.data.cachedTotal || 0) > 0) portalTotalItems = Math.max(portalTotalItems, Number(r.data.cachedTotal));
      portalHasMore = !!r.data.hasMore;
      games.forEach(g => {
        const key = g.url || `${g.site}:${g.id}:${g.title}`;
        portalSeenUrls.add(key);
      });
      renderPortalBufferPage();
      saveCurrentPortalState(callSite);
      grid.scrollTop = 0;

      // Silent background prefetch of next page for instant navigation
      if (portalUiPage < portalTotalPages && !portalPageMap[portalUiPage + 1] && !q) {
        const np = portalUiPage + 1;
        ipc("portal_browse", { site: callSite, query: "", page: np, pageSize, subCat }).then(pr => {
          if (seq !== portalLoadSeq || activePortal !== callSite) return;
          if (pr.ok && pr.data && Array.isArray(pr.data.games) && pr.data.games.length) {
            portalPageMap[np] = pr.data.games;
            if (Number(pr.data.totalPages || 0) > portalTotalPages) portalTotalPages = Number(pr.data.totalPages);
            if (Number(pr.data.totalItems || 0) > portalTotalItems) portalTotalItems = Number(pr.data.totalItems);
            prewarmImages(pr.data.games.map(g => proxyCover(callSite, g.coverUrl, g.title, g.titleId)));
          }
        }).catch(() => {});
      }
    } finally {
      if (seq === portalLoadSeq) portalLoading = false;
    }
  }

  async function loadPortal(reset = true) {
    const callSeq = ++portalLoadSeq;
    const callSite = activePortal;
    portalLoading = false;
    const isFpkgi = callSite === "fpkgi";
    $("portalNormalBar").classList.toggle("hidden", isFpkgi);
    $("fpkgiBar").classList.toggle("hidden", !isFpkgi);
    if ($("pshomeSubCats")) $("pshomeSubCats").classList.toggle("hidden", callSite !== "pshome");
    if (isFpkgi) {
      const inp = $("fpkgiSourceInput");
      if (inp && !inp.value.trim()) {
        inp.value = (Array.isArray(state.settings.fpkgiFeedUrls) && state.settings.fpkgiFeedUrls[0]) || "builtin://storm-ps4-homebrew";
      }
      if (!fpkgiCache.length && !fpkgiAutoLoadedOnce) {
        fpkgiAutoLoadedOnce = true;
        await loadFpkgiFeed(false);
        return;
      }
      renderFpkgiGrid(getFilteredFpkgiItems());
      return;
    }
    $("btnPshomeLogout").classList.toggle("hidden", !(callSite === "pshome" && state.pshomeLoggedIn));
    const q = $("portalSearchInput").value.trim();
    const curSubCat = callSite === "pshome" ? pshomeSubCat : "";
    const cached = !reset ? portalSiteCache[callSite] : null;
    if (cached && cached.query === q && cached.subCat === curSubCat && cached.pageMap && Object.keys(cached.pageMap).length > 0) {
      portalPageMap = Object.assign(Object.create(null), cached.pageMap);
      portalGamesBuffer = cached.buffer ? cached.buffer.slice() : (portalPageMap[cached.uiPage] || []);
      portalSeenUrls = new Set(cached.seenUrls || []);
      portalTotalPages = Number(cached.totalPages || 1);
      portalTotalKnown = cached.totalKnown !== undefined ? !!cached.totalKnown : !(cached.hasMore && portalTotalPages <= Number(cached.uiPage || 1));
      portalTotalItems = Number(cached.totalItems || portalGamesBuffer.length);
      portalRemotePage = cached.remotePage || 1;
      portalHasMore = !!cached.hasMore;
      portalUiPage = cached.uiPage || 1;
      portalLastQuery = cached.query;
      renderPortalBufferPage();
      return;
    }
    portalGamesBuffer = [];
    portalPageMap = Object.create(null);
    portalSeenUrls = new Set();
    portalTotalPages = 1;
    portalTotalKnown = false;
    portalTotalItems = 0;
    portalUiPage = 1;
    portalRemotePage = 1;
    portalHasMore = false;
    portalLastQuery = q;
    if (reset) delete portalSiteCache[callSite];
    await goToPortalUiPage(1);
    if (callSeq === portalLoadSeq && activePortal === callSite) {
      saveCurrentPortalState(callSite);
    }
  }

  let gdLightboxEl = null;
  let gdLightboxKeyHandler = null;
  function closeScreenshotLightbox() {
    if (gdLightboxKeyHandler) {
      document.removeEventListener("keydown", gdLightboxKeyHandler);
      gdLightboxKeyHandler = null;
    }
    if (gdLightboxEl && gdLightboxEl.parentNode) gdLightboxEl.parentNode.removeChild(gdLightboxEl);
    gdLightboxEl = null;
    if (window.StormModalStack && typeof window.StormModalStack.remove === "function") {
      window.StormModalStack.remove("storm-screenshot-lightbox");
    }
  }

  function openScreenshotLightbox(shots, startIdx = 0, title = "") {
    if (!Array.isArray(shots) || !shots.length) return;
    closeScreenshotLightbox();
    let idx = Math.max(0, Math.min(shots.length - 1, Number(startIdx) || 0));
    let zoomed = false;
    const back = document.createElement("div");
    back.className = "gd-lightbox-backdrop";
    back.setAttribute("role", "dialog");
    back.setAttribute("aria-modal", "true");
    back.innerHTML = `
      <div class="gd-lightbox-window">
        <div class="gd-lightbox-head">
          <span class="gd-lightbox-title">${esc(title || "Screenshot")}</span>
          <span class="badge xs mono muted" data-lb-res="1">-</span>
          <span class="badge xs cyan mono" data-lb-counter="1">${idx + 1} / ${shots.length}</span>
          <button type="button" class="btn xs" data-lb-zoom="1">100%</button>
          <button type="button" class="btn xs" data-lb-close="1">${esc(t("close"))}</button>
        </div>
        <div class="gd-lightbox-body">
          ${shots.length > 1 ? `<button type="button" class="gd-shot-nav prev" data-lb-prev="1" aria-label="Prev">&#8249;</button>` : ""}
          <div class="gd-lightbox-stage" data-lb-stage="1">
            <img class="gd-lightbox-img" src="${esc(shots[idx])}" alt="${esc(title)}"/>
          </div>
          ${shots.length > 1 ? `<button type="button" class="gd-shot-nav next" data-lb-next="1" aria-label="Next">&#8250;</button>` : ""}
        </div>
        ${shots.length > 1 ? `<div class="gd-lightbox-thumbs">${shots.map((u, ti) => `<button type="button" class="gd-lightbox-thumb ${ti === idx ? "active" : ""}" data-lb-thumb="${ti}"><img src="${esc(u)}" alt=""/></button>`).join("")}</div>` : ""}
      </div>`;
    const stageEl = back.querySelector("[data-lb-stage]");
    const imgEl = back.querySelector(".gd-lightbox-img");
    const cntEl = back.querySelector("[data-lb-counter]");
    const resEl = back.querySelector("[data-lb-res]");
    const zoomBtn = back.querySelector("[data-lb-zoom]");
    const thumbBtns = Array.from(back.querySelectorAll("[data-lb-thumb]"));
    const updateRes = () => {
      if (resEl && imgEl.naturalWidth) resEl.textContent = `${imgEl.naturalWidth}x${imgEl.naturalHeight}`;
    };
    const setZoom = z => {
      zoomed = !!z;
      imgEl.classList.toggle("is-zoomed", zoomed);
      stageEl.classList.toggle("is-zoomed", zoomed);
      if (zoomBtn) zoomBtn.textContent = zoomed ? "Вписать" : "100%";
    };
    imgEl.onload = updateRes;
    if (imgEl.complete) updateRes();
    imgEl.onclick = e => { e.stopPropagation(); setZoom(!zoomed); };
    if (zoomBtn) zoomBtn.onclick = e => { e.stopPropagation(); setZoom(!zoomed); };
    const step = delta => {
      idx = (idx + delta + shots.length) % shots.length;
      setZoom(false);
      if (resEl) resEl.textContent = "-";
      imgEl.src = shots[idx];
      if (cntEl) cntEl.textContent = `${idx + 1} / ${shots.length}`;
      thumbBtns.forEach((b, ti) => b.classList.toggle("active", ti === idx));
    };
    const prevBtn = back.querySelector("[data-lb-prev]");
    const nextBtn = back.querySelector("[data-lb-next]");
    if (prevBtn) prevBtn.onclick = e => { e.stopPropagation(); step(-1); };
    if (nextBtn) nextBtn.onclick = e => { e.stopPropagation(); step(1); };
    thumbBtns.forEach(b => b.onclick = e => { e.stopPropagation(); const ti = Number(b.dataset.lbThumb); if (ti !== idx) step(ti - idx); });
    back.querySelector("[data-lb-close]").onclick = closeScreenshotLightbox;
    back.addEventListener("click", e => { if (e.target === back) closeScreenshotLightbox(); });
    const onKey = e => {
      if (!gdLightboxEl) { closeScreenshotLightbox(); return; }
      if (e.code === "ArrowLeft") { e.preventDefault(); step(-1); }
      else if (e.code === "ArrowRight") { e.preventDefault(); step(1); }
    };
    gdLightboxKeyHandler = onKey;
    document.addEventListener("keydown", onKey);
    document.body.appendChild(back);
    gdLightboxEl = back;
    if (window.StormModalStack && typeof window.StormModalStack.push === "function") {
      window.StormModalStack.push("storm-screenshot-lightbox", () => {
        closeScreenshotLightbox();
        return true;
      });
    }
  }

  function openGameDetailModal(detail, opts = {}) {
    const d = detail || {};
    const site = String(d.site || opts.site || activePortal || "ps4");
    const title = String(d.title || opts.fallbackTitle || "PS4");
    const posterUrl = d.coverUrl
      ? proxyCover(site, d.coverUrl, title, d.titleId)
      : (opts.fallbackCover ? opts.fallbackCover : rtCoverUrl({ titleId: d.titleId || "", title }));
    const rawShots = Array.isArray(d.screenshots) ? d.screenshots.filter(Boolean) : [];
    const proxiedShots = rawShots.map(u => proxyCover(site, u, title, d.titleId));
    const ver = cleanVerBadge(d.version);
    const delDefault = !!state.settings.autoDeleteAfterInstall;
    const allLinks = Array.isArray(d.links) ? d.links : [];
    const groupsMap = new Map();
    let hasMultiParts = false;
    allLinks.forEach((l, i) => {
      const gname = l.group || l.provider || "Mirrors";
      if (!groupsMap.has(gname)) groupsMap.set(gname, []);
      groupsMap.get(gname).push({ l, i });
      if (l.partRole === "part" || l.kind === "multipart" || l.kind === "archive" || Number(l.partIndex || 0) > 1) hasMultiParts = true;
    });

    const roleBadge = role => {
      if (!role) return "";
      const up = String(role).toUpperCase();
      const cls = up === "BASE" ? "ok" : up === "UPDATE" ? "cyan" : up === "DLC" ? "amber" : up === "BACKPORT" ? "cyan" : "";
      return `<span class="badge xs ${cls}">${esc(up)}</span>`;
    };
    const kindBadge = kind => {
      const k = String(kind || "direct").toUpperCase();
      const cls = (k === "TORRENT" || k === "MAGNET") ? "ok" : (k === "PKG") ? "cyan" : (k === "ARCHIVE" || k === "MULTIPART") ? "amber" : "";
      return `<span class="badge xs ${cls}">${esc(k)}</span>`;
    };

    const specs = [
      ["Код игры (Title ID)", d.titleId || "-", true],
      ["Версия игры", ver || "-", true],
      ["Прошивка PS4", d.firmware ? `FW ${d.firmware}+` : "-", true],
      ["Бэкпорт", d.backportFw ? `FW ${d.backportFw}` : "-", true],
      ["Регион", d.region || "-", false],
      ["Язык", d.languages || "-", false],
      ["Озвучка / субтитры", [d.voiceLang, d.subLang].filter(Boolean).join(" / ") || "-", false],
      ["Размер", d.sizeText || "-", true],
      ["Жанр", d.genre || "-", false],
      ["Разработчик", d.developer || "-", false],
      ["Дата выхода", d.releaseDate || "-", false],
      ["Источник", site.toUpperCase() + (d.topicId ? ` (#${d.topicId})` : ""), true],
    ].filter(([, v]) => v && v !== "-");

    const specsHtml = specs.length
      ? `<div class="gd-specs-grid">${specs.map(([k, v, mono]) => `<div class="gd-spec-item"><span class="gd-spec-lbl">${esc(k)}</span><span class="gd-spec-val${mono ? " mono" : ""}">${esc(v)}</span></div>`).join("")}</div>`
      : "";

    const galleryHtml = proxiedShots.length
      ? `<div class="gd-gallery">
          <div class="gd-section-title"><span>Скриншоты (${proxiedShots.length})</span><span class="badge xs">${esc("Нажмите для увеличения")}</span></div>
          <div class="gd-shot-main-wrap">
            ${proxiedShots.length > 1 ? `<button type="button" class="gd-shot-nav prev" data-gd-prev="1" aria-label="Prev">&#8249;</button>` : ""}
            <img class="gd-shot-main" id="gdShotMain" src="${esc(proxiedShots[0])}" loading="lazy" alt="${esc(title)}"/>
            ${proxiedShots.length > 1 ? `<button type="button" class="gd-shot-nav next" data-gd-next="1" aria-label="Next">&#8250;</button>` : ""}
          </div>
          ${proxiedShots.length > 1 ? `<div class="gd-shot-thumbs">${proxiedShots.map((su, si) => `<button type="button" class="gd-shot-thumb ${si === 0 ? "active" : ""}" data-gd-thumb="${si}"><img src="${esc(su)}" loading="lazy" alt="${si + 1}"/></button>`).join("")}</div>` : ""}
        </div>`
      : "";

    const groupsHtml = Array.from(groupsMap.entries()).map(([gname, entries], gIdx) => {
      const dlCount = entries.filter(x => x.l.kind !== "page").length;
      const rows = entries.map(({ l, i }) => {
        const isTorrent = l.kind === "magnet" || l.kind === "torrent";
        const isPage = l.kind === "page";
        return `<div class="portal-link-row" data-plrow="${i}" data-storm-tip="${esc(t("dblclick_send_hint"))}">
          <div class="portal-link-copy" style="flex:1;min-width:0;display:flex;align-items:flex-start;gap:8px;cursor:pointer">
            ${isPage ? "" : `<input type="checkbox" class="pl-chk" data-plidx="${i}" data-gidx="${gIdx}" checked style="margin-top:2px"/>`}
            <div style="min-width:0;flex:1">
              <div style="font-weight:700;word-break:break-word">${esc(l.label)}</div>
              <div class="meta-strip">
                <span class="muted mono" style="font-size:10.3px">${esc(l.provider || "")}</span>
                ${kindBadge(l.kind)}
                ${roleBadge(l.partRole)}
                ${l.sizeHint ? `<span class="badge xs">${esc(l.sizeHint)}</span>` : ""}
              </div>
            </div>
          </div>
          <div style="display:flex;gap:6px;flex-shrink:0">
            ${isTorrent ? `<button class="btn sm ok" data-st-idx="${i}" data-storm-tip="${esc(t("rt_send_st"))}">STORM TORRENT</button>` : ""}
            <button class="btn sm primary" data-dl-idx="${i}">${esc(t("download"))}</button>
            <button class="icon-btn" data-ext-idx="${i}" data-storm-tip="${esc(t("tip_open_ext"))}">${SVG.ext}</button>
          </div>
        </div>`;
      }).join("");
      return `<div class="portal-src-group">
        <div class="portal-src-head">
          <div class="tb-group"><b>${esc(gname)}</b><span class="badge xs">${entries.length}</span></div>
          ${dlCount >= 2 ? `<button class="btn xs primary" data-dl-group="${gIdx}">${esc(t("portal_dl_source"))} (${dlCount})</button>` : ""}
        </div>
        ${rows}
      </div>`;
    }).join("") || `<div class="empty-state">${esc(t("msg_no_results"))}</div>`;

    const groupsArr = Array.from(groupsMap.values());
    const buttons = [];
    if (allLinks.some(l => l.kind !== "page")) {
      buttons.push({
        label: t("portal_dl_selected"),
        cls: "primary",
        onClick: async () => {
          const scope = $("modalBody") || document;
          const picked = Array.from(scope.querySelectorAll(".pl-chk:checked"))
            .map(ch => allLinks[Number(ch.dataset.plidx)])
            .filter(l => l && l.kind !== "page")
            .map(l => ({ url: l.url, kind: l.kind, label: l.label }));
          if (!picked.length) { toast("err", t("msg_select_pkg")); return; }
          await ipc("start_pipeline", { title, source: site, items: picked, deleteAfter: delDefault, autoInstall: true });
          closeModal();
          switchPage("downloads");
        },
      });
    }
    if (opts.onPrimaryTorrent) {
      buttons.push({ label: "STORM TORRENT", cls: "ok", onClick: opts.onPrimaryTorrent });
    }
    if (d.url && /^https?:\/\//i.test(d.url)) {
      buttons.push({ label: t("open_site"), onClick: () => ipc("open_auth_browser", { site, url: d.url }) });
    }
    buttons.push({ label: t("close"), onClick: closeModal });

    const html = `
      <div class="gd-wrap">
        <div class="gd-hero">
          <div class="gd-hero-bg" id="gdHeroBg"></div>
          <img class="gd-poster" id="gdPosterImg" src="${esc(posterUrl)}" alt="${esc(title)}"/>
          <div class="gd-hero-info">
            <h2 class="gd-title">${esc(title)}</h2>
            <div class="gd-badges">
              ${d.titleId ? `<span class="badge mono">${esc(d.titleId)}</span>` : ""}
              ${ver ? `<span class="badge amber mono">Версия ${esc(ver)}</span>` : ""}
              ${d.firmware ? `<span class="badge cyan mono">FW ${esc(d.firmware)}+</span>` : ""}
              ${d.backportFw ? `<span class="badge ok mono">Бэкпорт ${esc(d.backportFw)}</span>` : ""}
              ${d.region ? `<span class="badge">${esc(d.region)}</span>` : ""}
              ${d.languages ? `<span class="badge ok">${esc(d.languages)}</span>` : ""}
              ${d.sizeText ? `<span class="badge mono">${esc(d.sizeText)}</span>` : ""}
              ${Number(d.seeds || 0) > 0 ? `<span class="badge ok">Сиды: ${d.seeds}</span>` : ""}
            </div>
            ${specsHtml}
          </div>
        </div>
        ${galleryHtml}
        ${d.description ? `<div class="gd-desc">${esc(d.description)}</div>` : ""}
        ${hasMultiParts ? `<div class="muted" style="font-size:11.2px;padding:4px 8px;border-radius:6px;background:rgba(var(--accent-rgb),.12);border:1px solid var(--border)">${esc(t("portal_parts_hint"))}</div>` : ""}
        ${groupsHtml}
      </div>`;

    openModal(title, html, buttons, "game-detail-modal");
    const mBody = $("modalBody") || document;

    // Bind safe hero background + error fallbacks (no inline JS/CSS injection)
    const heroBgEl = mBody.querySelector("#gdHeroBg");
    if (heroBgEl && isSafeLocalOrRasterData(posterUrl)) {
      heroBgEl.style.backgroundImage = `url("${posterUrl.replace(/["\\]/g, "")}")`;
    }
    const posterImgEl = mBody.querySelector("#gdPosterImg");
    if (posterImgEl) {
      posterImgEl.addEventListener("error", () => { posterImgEl.src = "/assets/icon_128.png"; }, { once: true });
    }
    // Bind screenshot gallery + Lightbox
    let activeShot = 0;
    const mainShotEl = mBody.querySelector("#gdShotMain");
    if (mainShotEl) {
      mainShotEl.addEventListener("error", () => {
        mainShotEl.src = isSafeLocalOrRasterData(posterUrl) ? posterUrl : "/assets/icon_128.png";
      }, { once: true });
    }
    const thumbs = Array.from(mBody.querySelectorAll("[data-gd-thumb]"));
    const selectShot = idx => {
      if (!proxiedShots.length) return;
      activeShot = (idx + proxiedShots.length) % proxiedShots.length;
      if (mainShotEl) mainShotEl.src = proxiedShots[activeShot];
      thumbs.forEach((tb, ti) => tb.classList.toggle("active", ti === activeShot));
    };
    thumbs.forEach(tb => tb.onclick = () => selectShot(Number(tb.dataset.gdThumb)));
    const prevS = mBody.querySelector("[data-gd-prev]");
    const nextS = mBody.querySelector("[data-gd-next]");
    if (prevS) prevS.onclick = () => selectShot(activeShot - 1);
    if (nextS) nextS.onclick = () => selectShot(activeShot + 1);
    if (mainShotEl) mainShotEl.onclick = () => openScreenshotLightbox(proxiedShots, activeShot, title);
    const posterImg = mBody.querySelector("#gdPosterImg");
    if (posterImg) posterImg.onclick = () => openScreenshotLightbox([posterUrl].concat(proxiedShots), 0, title);

    mBody.querySelectorAll("[data-ext-idx]").forEach(b => b.onclick = () => ipc("open_external", { url: allLinks[Number(b.dataset.extIdx)].url }));
    mBody.querySelectorAll("[data-st-idx]").forEach(b => b.onclick = async () => {
      const l = allLinks[Number(b.dataset.stIdx)];
      const r2 = await ipc("storm_torrent_add", { url: l.url, title, source: site, topicId: d.topicId || "", infoHash: d.infoHash || "" });
      if (r2.ok) { toast("ok", `${t("rt_send_st")}: ${title}`); closeModal(); switchPage("downloads"); }
      else toast("err", r2.error);
    });
    const launchPortalLink = async idx => {
      const l = allLinks[idx];
      if (!l) return;
      if (l.kind === "page") { ipc("open_auth_browser", { site, url: l.url }); return; }
      ensureAndroidBgService();
      await ipc("start_pipeline", { title, source: site, items: [{ url: l.url, kind: l.kind, label: l.label }], deleteAfter: delDefault, autoInstall: true });
      closeModal();
      switchPage("downloads");
    };
    mBody.querySelectorAll("[data-dl-idx]").forEach(b => b.onclick = () => launchPortalLink(Number(b.dataset.dlIdx)));
    mBody.querySelectorAll("[data-plrow]").forEach(row => {
      bindDoubleAction(row, null, () => launchPortalLink(Number(row.dataset.plrow)));
    });
    mBody.querySelectorAll("[data-dl-group]").forEach(b => b.onclick = async () => {
      const entries = groupsArr[Number(b.dataset.dlGroup)] || [];
      const items = entries.map(x => x.l).filter(l => l.kind !== "page").map(l => ({ url: l.url, kind: l.kind, label: l.label }));
      if (!items.length) return;
      await ipc("start_pipeline", { title, source: site, items, deleteAfter: delDefault, autoInstall: true });
      closeModal();
      switchPage("downloads");
    });
  }

  function cacheGameDetail(key, val) {
    if (!key || !val) return;
    if (gameDetailCache.size >= 120) {
      const oldest = gameDetailCache.keys().next().value;
      if (oldest) gameDetailCache.delete(oldest);
    }
    gameDetailCache.set(key, val);
  }

  async function openRuTrackerDetail(h) {
    if (!h) return;
    const seq = ++portalDetailSeq;
    const cacheKey = `rt:${h.topicId}`;
    let detail = gameDetailCache.get(cacheKey);
    if (!detail) {
      openModal(h.title || "RuTracker PS4", `<div class="storm-skeleton" style="height:180px;margin-bottom:10px;border-radius:8px"></div><div class="muted">${esc(t("msg_loading_rt"))}</div>`, [], "game-detail-modal");
      const r = await ipc("rutracker_detail", { topicId: h.topicId });
      const modalBack = $("modalBackdrop");
      if (seq !== portalDetailSeq || (modalBack && modalBack.classList.contains("hidden"))) return;
      detail = (r.ok && r.data) ? r.data : {
        site: "rutracker",
        title: h.title,
        url: h.url,
        coverUrl: "",
        titleId: h.titleId || "",
        version: h.version || "",
        region: h.region || "",
        firmware: h.firmware || "",
        languages: h.hasRus ? "RUS" : (h.language || ""),
        sizeText: h.sizeText || (h.sizeBytes ? fmtBytes(h.sizeBytes) : ""),
        seeds: h.seeds || 0,
        topicId: h.topicId || "",
        infoHash: h.infoHash || "",
        screenshots: [],
        description: "",
        links: [],
      };
      if (r.ok && r.data) cacheGameDetail(cacheKey, detail);
    }
    openGameDetailModal(detail, {
      site: "rutracker",
      fallbackTitle: h.title,
      fallbackCover: rtCoverUrl(h),
      onPrimaryTorrent: async () => {
        const r2 = await ipc("storm_torrent_add", { topicId: h.topicId, infoHash: h.infoHash || "", title: h.title, url: "", source: "rutracker" });
        if (r2.ok) { toast("ok", `${t("rt_send_st")}: ${h.title}`); closeModal(); switchPage("downloads"); }
        else toast("err", r2.error);
      },
    });
  }

  async function openFpkgiDetail(g) {
    if (!g) return;
    const seq = ++portalDetailSeq;
    openModal(g.title || "FPKGi", `<div class="storm-skeleton" style="height:180px;margin-bottom:10px;border-radius:8px"></div><div class="muted">${esc(t("msg_loading_portal"))}</div>`, [], "game-detail-modal");
    const r = await ipc("fpkgi_detail", {
      title: g.title,
      titleId: g.titleId || "",
      version: g.version || "",
      minFw: g.minFw || "",
      coverUrl: g.coverUrl || "",
      pkgUrl: g.pkgUrl || "",
      sizeBytes: g.sizeBytes || 0,
    });
    const modalBack = $("modalBackdrop");
    if (seq !== portalDetailSeq || (modalBack && modalBack.classList.contains("hidden"))) return;
    openGameDetailModal((r.ok && r.data) ? r.data : {
      site: "fpkgi",
      title: g.title,
      url: g.pkgUrl || "",
      coverUrl: g.coverUrl || "",
      titleId: g.titleId || "",
      version: g.version || "",
      firmware: g.minFw || "",
      sizeText: g.sizeBytes ? fmtBytes(g.sizeBytes) : "",
      screenshots: [],
      links: g.pkgUrl ? [{ label: g.title, url: g.pkgUrl, kind: "pkg", provider: "FPKGi", group: "FPKGi JSON", partRole: "base" }] : [],
    }, { site: "fpkgi", fallbackTitle: g.title });
  }

  async function openPortalDetail(url, gameTitle = "", cardMeta = null) {
    const seq = ++portalDetailSeq;
    const cacheKey = `pt:${activePortal}:${url}`;
    let d = gameDetailCache.get(cacheKey);
    if (!d) {
      openModal(gameTitle || t("msg_loading_portal"), `<div class="storm-skeleton" style="height:180px;margin-bottom:10px;border-radius:8px"></div><div class="muted">${esc(t("msg_loading_portal"))}</div>`, [], "game-detail-modal");
      const r = await ipc("portal_detail", { site: activePortal, url });
      const modalBack = $("modalBackdrop");
      if (seq !== portalDetailSeq || (modalBack && modalBack.classList.contains("hidden"))) return;
      if (!r.ok) { openModal(t("st_ERROR"), `<div style="color:var(--err)">${esc(localizeError(r.error))}</div>`); return; }
      d = r.data;
      if (d.needsAuth) { closeModal(); showPshomeAuthModal(); return; }
      cacheGameDetail(cacheKey, d);
    }
    if (cardMeta) {
      if (!d.titleId && cardMeta.titleId) d.titleId = cardMeta.titleId;
      if (!d.version && cardMeta.version) d.version = cardMeta.version;
      if (!d.firmware && cardMeta.firmware) d.firmware = cardMeta.firmware;
      if (!d.region && cardMeta.region) d.region = cardMeta.region;
      if (!d.sizeText && cardMeta.sizeText) d.sizeText = cardMeta.sizeText;
      if (!d.coverUrl && cardMeta.coverUrl) d.coverUrl = cardMeta.coverUrl;
    }
    openGameDetailModal(d, { site: activePortal, fallbackTitle: gameTitle });
  }

  // ---------- Saves & Trophies (9 columns incl. Keystone) ----------
  function renderSavesTable() {
    const tb = $("savesTbody");
    if (!tb) return;
    if (!savesCache.length) { tb.innerHTML = `<tr><td colspan="9" class="empty-state">${esc(t("empty_saves"))}</td></tr>`; return; }
    tb.innerHTML = savesCache.map((s, i) => `
      <tr data-sidx="${i}" data-storm-tip="${esc(t("dblclick_open_hint"))}">
        <td class="c-center"><input type="checkbox" class="s-chk" data-idx="${i}"/></td>
        <td class="c-center" data-label="${esc(t("col_cover"))}"><img class="pkg-icon" src="${esc(s.iconUrl)}" decoding="async" onerror="this.src='/assets/icon_128.png'"/></td>
        <td class="col-title" data-label="${esc(t("col_game"))}"><b>${esc(s.gameTitle)}</b></td>
        <td class="c-center mono" data-label="${esc(t("col_tid_only"))}">${esc(s.titleId)}</td>
        <td class="c-center" data-label="${esc(t("col_user"))}"><b>${esc(s.username)}</b><div class="muted mono" style="font-size:10.5px">${esc(s.accountId || "-")} (${esc(s.userId)})</div></td>
        <td class="c-center" data-label="${esc(t("col_keystone"))}">${s.hasKeystone ? `<span class="badge xs ok" data-storm-tip="${esc(s.keystoneSha256 || "")}">${esc(t("ks_present"))}</span>` : `<span class="badge xs amber">${esc(t("ks_missing"))}</span>`}</td>
        <td class="c-center mono" data-label="${esc(t("col_files"))}">${s.fileCount}</td>
        <td class="c-center mono" data-label="${esc(t("col_size"))}">${fmtBytes(s.sizeBytes)}</td>
        <td class="c-center mono nowrap" data-label="${esc(t("col_date"))}">${esc(fmtDt(s.modified))}</td>
      </tr>`).join("");
    tb.querySelectorAll("tr[data-sidx]").forEach(row => {
      const idx = Number(row.dataset.sidx);
      const sv = savesCache[idx];
      bindDoubleAction(row, () => {
        const ch = row.querySelector(".s-chk");
        if (ch) ch.checked = !ch.checked;
        row.classList.toggle("row-selected", !!(ch && ch.checked));
      }, async () => {
        if (!sv) return;
        await runGuardedAction(`savebkp:${sv.titleId}:${sv.userId}`, async () => {
          const r2 = await ipc("saves_backup", { saves: [sv], asZip: true, includeTrophies: $("chkIncludeTrophies").checked });
          toast(r2.ok ? "ok" : "err", r2.ok ? r2.data.path : r2.error);
        });
      });
    });
  }

  async function loadSaves() {
    const tb = $("savesTbody");
    tb.innerHTML = `<tr><td colspan="9" class="empty-state">${esc(t("msg_loading_saves"))}</td></tr>`;
    const r = await ipc("saves_list", {});
    if (!r.ok) { tb.innerHTML = `<tr><td colspan="9" class="empty-state">${esc(r.error)}</td></tr>`; return; }
    savesCache = r.data || [];
    renderSavesTable();
  }

  function selectedSaves(all = false) {
    if (all) return savesCache;
    return Array.from(document.querySelectorAll(".s-chk:checked")).map(c => savesCache[Number(c.dataset.idx)]).filter(Boolean);
  }

  // ---------- Console, PC+PS4 Diagnostics Strip, Power, Notify, Blocker, USB ----------
  function renderConsoleDiagStrip(diagOverride = null) {
    if (diagOverride) lastDiagData = diagOverride;
    const grid = $("consoleDiagGrid");
    const fwBtn = $("btnFixFirewall");
    if (!grid) return;
    const d = lastDiagData;
    const con = activeCon();
    const httpPort = state.httpServerPort || telemetry.httpServerPort || 8899;

    if (!d && !con) {
      grid.innerHTML = `<span class="muted" style="grid-column:1/-1;font-size:11.4px">${esc(t("console_hint"))}</span>`;
      if (fwBtn) fwBtn.classList.add("hidden");
      return;
    }

    const pcLan = (d && d.pcLanIp) || "";
    const pcPort = (d && d.pcHttpPort) || httpPort;
    const pcHttpDisp = pcLan ? `${pcLan}:${pcPort}` : `${t("diag_untested")} (:${pcPort})`;
    const fw = d && d.firewall;
    const fwNeedsFix = !!(fw && fw.supported && (!fw.rulesPresent || !fw.publicProfileCovered));
    if (fwBtn) fwBtn.classList.toggle("hidden", state.platform === "android" || !fwNeedsFix);

    const fwBadge = !fw
      ? `<span class="badge xs">${esc(t("diag_untested"))}</span>`
      : (!fw.supported
        ? `<span class="badge xs">N/A</span>`
        : (fwNeedsFix
          ? `<span class="badge xs amber" data-storm-tip="${esc(fw.summary || "")}">${esc(t("diag_fw_warn"))}</span>`
          : `<span class="badge xs ok" data-storm-tip="${esc(fw.summary || "")}">${esc(t("diag_fw_ok"))}</span>`));

    const probe = d && d.ps4ToPcProbe;
    const probeBadge = !probe
      ? `<span class="badge xs">${esc(t("diag_untested"))}</span>`
      : (probe.reachable
        ? `<span class="badge xs ok">${esc(t("diag_reachable"))} (${probe.rttMs || 0} ms)</span>`
        : (!probe.supported
          ? `<span class="badge xs">${esc(t("diag_untested"))}</span>`
          : `<span class="badge xs err" data-storm-tip="${esc(probe.targetUrl || "")}">${esc(t("diag_blocked"))}</span>`));

    const healthParts = [];
    if (d && typeof d.hasGraphics === "boolean") {
      healthParts.push(`<span class="badge xs ${d.hasGraphics ? "ok" : "err"}">${esc(d.hasGraphics ? t("diag_gfx_ok") : t("diag_gfx_err"))}</span>`);
    }
    if (d && typeof d.sandboxed === "boolean") {
      healthParts.push(`<span class="badge xs ${d.sandboxed ? "amber" : "ok"}">${esc(d.sandboxed ? t("diag_sandboxed") : (d.jailbreakMethod ? `${t("diag_escaped")} (${d.jailbreakMethod})` : t("diag_escaped")))}</span>`);
    }
    if (d && typeof d.storageReadable === "boolean") {
      healthParts.push(`<span class="badge xs ${d.storageReadable ? "ok" : "amber"}">${esc(d.storageReadable ? t("diag_storage_ok") : t("diag_storage_err"))}</span>`);
    }
    if (!healthParts.length) {
      const activeSvcPort = con ? (con.stormActive ? 12813 : con.pkgflowActive ? 12801 : con.rpiActive ? 12800 : 0) : 0;
      const fallbackLbl = activeSvcPort > 0
        ? `${portLabel(con.bestTransport, state.settings.manualPort)}:${activeSvcPort}`
        : t("diag_untested");
      healthParts.push(`<span class="badge xs">${esc(fallbackLbl)}</span>`);
    }

    grid.innerHTML = `
      <div class="diag-kv"><span class="k">${esc(t("diag_pc_http"))}</span><span class="v mono tabular">${esc(pcHttpDisp)}</span></div>
      <div class="diag-kv"><span class="k">${esc(t("diag_firewall"))}</span><span class="v">${fwBadge}</span></div>
      <div class="diag-kv"><span class="k">${esc(t("diag_ps4_to_pc"))}</span><span class="v">${probeBadge}</span></div>
      <div class="diag-kv"><span class="k">${esc(t("diag_installer_health"))}</span><span class="v">${healthParts.join("")}</span></div>
    `;
  }

  async function refreshConsoleDiagnostics(silent = false) {
    const r = await ipc("run_diagnostics");
    if (!r.ok) {
      if (!silent) toast("err", r.error);
      return null;
    }
    renderConsoleDiagStrip(r.data);
    return r.data;
  }

  async function runRepairFirewall() {
    const r = await ipc("repair_firewall");
    if (r.ok) {
      toast("ok", (r.data && r.data.message) || t("diag_fw_ok"));
      refreshConsoleDiagnostics(true);
    } else {
      toast("err", r.error);
    }
  }

  async function discoverPs4() {
    const grid = $("consoleDiagGrid");
    if (grid) grid.innerHTML = `<span class="muted" style="grid-column:1/-1;font-size:11.4px">${esc(t("msg_scanning"))}</span>`;
    const r = await ipc("discover_consoles", {});
    if (!r.ok || !(r.data || []).length) {
      if (grid) grid.innerHTML = `<span style="grid-column:1/-1;color:var(--amber);font-size:11.4px">${esc(t("msg_no_ps4"))}</span>`;
      return;
    }
    const first = r.data[0];
    toast("ok", `${first.model || "PS4"} (${first.ip}) - ${first.latencyMs} ms`);
    renderVolumesBox();
    await refreshConsoleDiagnostics(true);
    loadConsoleApps();
  }

  function renderConsoleApps(apps) {
    const tb = $("appsTbody");
    if (!tb) return;
    const list = Array.isArray(apps) ? apps : [];
    tb.innerHTML = list.map(a => {
      const tid = a.titleId || a.title_id || "";
      return `<tr data-atid="${esc(tid)}" data-storm-tip="${esc(t("dblclick_open_hint"))}">
        <td class="col-title" data-label="${esc(t("col_game"))}"><b>${esc(a.title)}</b>${a.hasPatch ? ` <span class="badge xs cyan">PATCH</span>` : ""}</td>
        <td class="c-center mono" data-label="${esc(t("col_tid_only"))}">${esc(tid)}</td>
        <td class="c-center mono" data-label="${esc(t("col_ver"))}">${esc(a.version || "1.00")}</td>
        <td class="c-center" data-label="${esc(t("col_storage"))}"><span class="badge">${esc(a.storage || "internal")}</span></td>
        <td class="c-center mono" data-label="${esc(t("col_size"))}">${fmtBytes(a.sizeBytes || a.size || 0)}</td>
        <td class="c-center nowrap" data-label="${esc(t("col_actions"))}"><div class="act-row">
          <button class="btn xs ok" data-claunch="${esc(tid)}">${esc(t("btn_launch"))}</button>
          <button class="btn xs warn" data-ckill="${esc(tid)}">${esc(t("btn_kill_app"))}</button>
          <button class="btn xs" data-cdump="${esc(tid)}">${esc(t("btn_dump_app"))}</button>
          <button class="btn xs" data-cren="${esc(tid)}" data-cname="${esc(a.title)}">${esc(t("rename_game"))}</button>
          <button class="btn xs danger" data-cdel="${esc(tid)}">${esc(t("btn_delete"))}</button>
        </div></td>
      </tr>`;
    }).join("") || `<tr><td colspan="6" class="empty-state">${esc(t("empty_apps"))}</td></tr>`;
    const launchApp = async tid => {
      if (!tid) return;
      await runGuardedAction(`launch:${tid}`, async () => {
        const r2 = await ipc("console_launch_app", { titleId: tid });
        toast(r2.ok ? "ok" : "err", r2.ok ? `${t("msg_launched")} ${tid}` : r2.error);
      });
    };
    tb.querySelectorAll("[data-claunch]").forEach(b => b.onclick = () => launchApp(b.dataset.claunch));
    tb.querySelectorAll("tr[data-atid]").forEach(row => {
      bindDoubleAction(row, () => {
        tb.querySelectorAll("tr.row-selected").forEach(r => r.classList.remove("row-selected"));
        row.classList.add("row-selected");
      }, () => launchApp(row.dataset.atid));
    });
    tb.querySelectorAll("[data-ckill]").forEach(b => b.onclick = async () => {
      const r2 = await ipc("console_kill_app", { titleId: b.dataset.ckill });
      toast(r2.ok ? "ok" : "err", r2.ok ? `${t("app_killed")} ${b.dataset.ckill}` : r2.error);
    });
    tb.querySelectorAll("[data-cdump]").forEach(b => b.onclick = async () => {
      toast("ok", `${t("dump_started")} ${b.dataset.cdump}`);
      const r2 = await ipc("console_dump_app", { titleId: b.dataset.cdump, includePatch: true, includeDlc: true });
      toast(r2.ok ? "ok" : "err", r2.ok ? `${r2.data.path} (${r2.data.files})` : r2.error);
    });
    tb.querySelectorAll("[data-cren]").forEach(b => b.onclick = () => {
      openModal(t("rename_game"), `<input class="input" id="cRenVal" value="${esc(b.dataset.cname)}"/>`, [
        { label: t("cancel"), onClick: closeModal },
        { label: t("apply"), cls: "primary", onClick: async () => {
          const r2 = await ipc("rename_console_game", { titleId: b.dataset.cren, newTitle: $("cRenVal").value.trim() });
          if (r2.ok) { toast("ok", t("msg_renamed")); closeModal(); loadConsoleApps(); }
          else toast("err", r2.error);
        } },
      ]);
    });
    tb.querySelectorAll("[data-cdel]").forEach(b => b.onclick = async () => {
      await ipc("console_remove_component", { titleId: b.dataset.cdel, kind: "game", componentId: b.dataset.cdel });
      loadConsoleApps();
    });
  }

  async function loadConsoleApps() {
    const tb = $("appsTbody");
    const r = await ipc("console_apps", {});
    if (!r.ok) { tb.innerHTML = `<tr><td colspan="6" class="empty-state">${esc(r.error)}</td></tr>`; return; }
    const apps = (r.data && r.data.apps) || [];
    state.installedApps = apps;
    consoleAppsLoadedAt = Date.now();
    renderConsoleApps(apps);
  }

  function confirmPower(mode, msgKey) {
    openModal(t("nav_console"), `<div style="text-align:center;font-size:13.2px">${esc(t(msgKey))}</div>`, [
      { label: t("cancel"), onClick: closeModal },
      { label: t(`power_${mode}`), cls: mode === "shutdown" ? "danger" : "warn", onClick: async () => {
        const r = await ipc("console_power", { mode });
        toast(r.ok ? "ok" : "err", r.ok ? mode : r.error);
        closeModal();
      } },
    ]);
  }

  async function refreshUsbDrives() {
    const box = $("usbDrivesList");
    if (!box) return;
    const r = await ipc("usb_list_drives");
    usbDrivesCache = r.ok ? (r.data || []) : [];
    if (!usbDrivesCache.length) {
      box.innerHTML = `<span class="muted">${esc(t("usb_no_drives"))}</span>`;
      selectedUsbDrive = "";
      return;
    }
    if (!selectedUsbDrive || !usbDrivesCache.some(d => d.path === selectedUsbDrive)) {
      selectedUsbDrive = usbDrivesCache[0].path;
    }
    box.innerHTML = usbDrivesCache.map(d => `<button type="button" class="hyp-opt-btn ${d.path === selectedUsbDrive ? "active" : ""}" data-usb="${esc(d.path)}" data-storm-tip="${esc(t("dblclick_open_hint"))}">${esc(d.path)} ${esc(d.label || "")} (${esc(d.fsType)} | ${fmtBytes(d.freeBytes)})</button>`).join("");
    box.querySelectorAll("[data-usb]").forEach(b => {
      bindDoubleAction(b, () => {
        selectedUsbDrive = b.dataset.usb;
        box.querySelectorAll("[data-usb]").forEach(el => el.classList.toggle("active", el.dataset.usb === selectedUsbDrive));
      }, () => {
        selectedUsbDrive = b.dataset.usb;
        box.querySelectorAll("[data-usb]").forEach(el => el.classList.toggle("active", el.dataset.usb === selectedUsbDrive));
        ipc("open_path", { path: b.dataset.usb });
      }, true);
    });
  }

  // ---------- Canonical Update Modal (STORM LIMITS 1-to-1) ----------
  function selectLocalizedReleaseNotes(md, code) {
    const text = String(md || "");
    const lObj = window.StormI18n.LANGS.find(l => l.code === code);
    const endo = lObj ? lObj.name : "English";
    const re = new RegExp(`<details>\\s*<summary>\\s*<b>\\s*${endo.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}\\s*<\\/b>\\s*<\\/summary>([\\s\\S]*?)<\\/details>`, "i");
    const m = text.match(re);
    if (m && m[1]) return m[1].trim();
    return text.replace(/<details>[\s\S]*?<\/details>/gi, "").trim() || text;
  }

  function renderReleaseMd(md, code) {
    const raw = selectLocalizedReleaseNotes(md, code).slice(0, 2400);
    const lines = raw.replace(/\r\n/g, "\n").split("\n");
    const out = [];
    let inList = false;
    const inline = txt => esc(txt).replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>").replace(/`([^`]+)`/g, "<code>$1</code>");
    const closeList = () => { if (inList) { out.push("</ul>"); inList = false; } };
    for (const rl of lines) {
      const line = rl.trim();
      if (!line || line === "---") { closeList(); continue; }
      if (/^>\s*/.test(line)) { closeList(); out.push(`<p style="margin:4px 0;font-style:italic">${inline(line.replace(/^>\s*/, ""))}</p>`); }
      else if (/^#{1,4}\s+/.test(line)) { closeList(); out.push(`<h4>${inline(line.replace(/^#{1,4}\s+/, ""))}</h4>`); }
      else if (/^[-*]\s+/.test(line)) {
        if (!inList) { out.push("<ul>"); inList = true; }
        out.push(`<li>${inline(line.replace(/^[-*]\s+/, ""))}</li>`);
      } else { closeList(); out.push(`<p style="margin:4px 0">${inline(line)}</p>`); }
    }
    closeList();
    return out.join("") || "-";
  }

  function showUpdateModal(u) {
    const mirror = u.mirror || state.settings.updateMirror || "github";
    const meta = [
      u.mirror ? `<span class="badge">${esc(t("upd_mirror"))}: ${esc(u.mirror === "sgw" ? "STORM GAMES WORLD" : "GitHub")}</span>` : "",
      u.sizeBytes ? `<span class="badge cyan">${fmtBytes(u.sizeBytes)}</span>` : "",
      u.publishedAt ? `<span class="badge">${esc(fmtDt(u.publishedAt))}</span>` : "",
    ].filter(Boolean).join("");
    openModal(t("upd_available"), `
      <div class="storm-upd-head">
        <div class="storm-upd-ico"><img src="/assets/icon_128.png" style="width:26px;height:26px;border-radius:6px"/></div>
        <div><b>${esc(t("upd_available"))}</b><div class="muted" style="font-size:11px">STORM PS4 PKG SENDER</div></div>
      </div>
      <div class="storm-upd-ver-card">
        <div class="c-center"><div class="muted" style="font-size:10px">${esc(t("upd_current"))}</div><b class="mono" style="font-size:16px">${esc(u.currentVersion)}</b></div>
        <span style="font-size:18px;color:var(--accent)">-></span>
        <div class="c-center"><div class="muted" style="font-size:10px">${esc(t("upd_new"))}</div><b class="mono" style="font-size:16px;color:var(--ok)">${esc(u.latestVersion)}</b></div>
      </div>
      <div class="upd-meta-chips">${meta}</div>
      <div class="upd-md">${renderReleaseMd(u.releaseNotes || "", lang())}</div>
      <div class="storm-upd-mirrors">
        <button class="btn sm ${mirror === "github" ? "active-toggle" : ""}" id="updMirGh">GitHub</button>
        <button class="btn sm ${mirror === "sgw" ? "active-toggle" : ""}" id="updMirSgw">STORM GAMES WORLD</button>
      </div>
      <div class="storm-upd-prog hidden" id="updProgWrap">
        <div class="storm-upd-prog-track"><div class="storm-upd-prog-fill" id="updProgFill"></div></div>
        <div class="storm-upd-prog-txt" id="updProgText">0%</div>
      </div>
      <div class="storm-upd-actions">
        <button class="btn primary" style="height:40px" id="updBtnGo">${esc(t("update"))}</button>
        <div class="storm-upd-row2">
          <button class="btn sm" id="updBtnLater">${esc(t("later"))}</button>
          <button class="btn sm" id="updBtnSkip">${esc(t("skip_ver"))}</button>
        </div>
        <div style="text-align:center"><button class="btn xs" id="updBtnPage">${esc(t("upd_open_release"))}</button></div>
      </div>
    `, [], "storm-upd-modal");
    $("modalFoot").innerHTML = "";
    $("updMirGh").onclick = () => { ipc("save_settings", { updateMirror: "github" }); ipc("check_updates", { mirror: "github", manual: true }); };
    $("updMirSgw").onclick = () => { ipc("save_settings", { updateMirror: "sgw" }); ipc("check_updates", { mirror: "sgw", manual: true }); };
    $("updBtnGo").onclick = () => {
      $("updBtnGo").disabled = true;
      if ($("updProgWrap")) $("updProgWrap").classList.remove("hidden");
      ipc("download_update", { url: u.downloadUrl, assetName: u.assetName, sha256: u.sha256 || "" });
    };
    $("updBtnLater").onclick = closeModal;
    $("updBtnSkip").onclick = () => { ipc("save_settings", { skippedVersion: u.latestVersion }); closeModal(); };
    $("updBtnPage").onclick = () => ipc("open_external", { url: u.htmlUrl });
  }

  // ---------- Canonical Settings & About (STORM PRISM - Law 66 KPI Grid) ----------
  function renderAboutTab() {
    const ver = String(state.version || "2.8.0").replace(/^[vV]+(?=\d)/, "");
    const isAndroid = state.platform === "android";
    const modeLabel = (state.isPortable || telemetry.isPortable) ? t("ft_portable") : t("ft_installed");
    const platKey = isAndroid ? "android" : "windows";
    const platIconHtml = (window.StormPlatformIcons && typeof window.StormPlatformIcons.renderPlatformIcon === "function")
      ? window.StormPlatformIcons.renderPlatformIcon(platKey, 16)
      : ((window.StormPlatformIcons && typeof window.StormPlatformIcons.render === "function")
        ? window.StormPlatformIcons.render(platKey, 16)
        : (window.StormPlatformIcons && typeof window.StormPlatformIcons.svg === "function" ? window.StormPlatformIcons.svg(platKey, 16) : ""));
    $("aboutVer").textContent = ver;
    $("aboutSysGrid").innerHTML = [
      [t("about_version"), ver, true, false, ""],
      [t("about_platform"), isAndroid ? "Android" : "Windows x64", false, false, platIconHtml],
      [t("about_engine"), isAndroid ? "Rust + Android WebView" : "Rust + WebView2", false, false, ""],
      [t("about_mode"), modeLabel, false, false, ""],
      [t("about_security"), isAndroid ? "Android Sandbox + .bak" : "Windows DPAPI + .bak", false, false, ""],
      [tr("about_design_system", "Design system"), "STORM PRISM", false, false, ""],
      [t("ft_http"), `${state.httpServerPort || telemetry.httpServerPort || 0} (${telemetry.ramMb ? `${telemetry.ramMb} ${t("unit_mb")}` : "-"})`, true, true, ""],
    ].map(([k, v, mono, full, iconPrefix]) => `<div class="about-sys-row hv-facet-field"${full ? ' style="grid-column:1 / -1"' : ""}><span class="about-sys-lbl hv-field-label">${esc(k)}</span><span class="about-sys-val${mono ? " mono" : ""}" style="display:inline-flex;align-items:center;gap:6px">${iconPrefix || ""}${esc(v)}</span></div>`).join("");
  }

  function renderSenderDropdowns() {
    const s = state.settings || {};
    renderDropdown("ddTransportWrap", [
      { value: "auto", label: t("auto_transport") },
      { value: "storm", label: "STORM (12813)" },
      { value: "pkgflow", label: "PackageFlow (12801)" },
      { value: "rpi", label: "RPI (12800)" },
      { value: "payload", label: "Payload (9090)" },
      { value: "manual", label: t("manual_transport") },
    ], s.transportMode || "auto", v => { state.settings.transportMode = v; renderQueue(); ipc("save_settings", { transportMode: v }); });

    renderDropdown("ddPostQueueWrap", [
      { value: "none", label: t("pq_none") },
      { value: "notify_tv", label: t("pq_notify_tv") },
      { value: "ps4_rest", label: t("pq_ps4_rest") },
      { value: "pc_sleep", label: t("pq_pc_sleep") },
    ], s.postQueueAction || "none", v => { state.settings.postQueueAction = v; ipc("save_settings", { postQueueAction: v }); });

    renderDropdown("ddSortWrap", [
      { value: "default", label: t("sort_default") }, { value: "title", label: t("sort_title") },
      { value: "size", label: t("sort_size") }, { value: "type", label: t("sort_type") },
      { value: "fw", label: t("sort_fw") }, { value: "status", label: t("sort_status") },
    ], sortField, v => { sortField = v; renderQueue(); });
  }

  function renderSettingsControls() {
    const s = state.settings;
    const osCode = detectOsLangFromState();
    const osPack = window.StormI18n.LANGS.find(l => l.code === osCode);
    const autoLabel = osPack ? `${t("lang_auto")} - ${osPack.name}` : t("lang_auto");
    const flagFn = (window.StormLanguageFlags && typeof window.StormLanguageFlags.renderLanguageFlag === "function")
      ? code => window.StormLanguageFlags.renderLanguageFlag(code, 18, 12)
      : (window.StormLanguageFlags && typeof window.StormLanguageFlags.svg === "function" ? code => window.StormLanguageFlags.svg(code) : () => "");
    const langOpts = [{ value: "auto", label: autoLabel, iconHtml: flagFn("auto") }].concat(window.StormI18n.LANGS.map(l => ({
      value: l.code,
      label: l.name,
      iconHtml: flagFn(l.code),
    })));
    renderDropdown("setLang", langOpts, s.language || "auto", v => {
      state.settings.language = v;
      applyThemeSettings(); renderQueue(); renderPipeline(); renderSettingsControls();
      if (activePage === "rutracker" && rtHitsCache.length > 0) renderRuTrackerPage();
      if (activePage === "portals") {
        if (activePortal === "fpkgi") renderFpkgiGrid(getFilteredFpkgiItems());
        else if (portalGamesBuffer.length > 0) renderPortalBufferPage();
      }
      if (Array.isArray(state.installedApps) && state.installedApps.length > 0) renderConsoleApps(state.installedApps);
      if (savesCache.length > 0) renderSavesTable();
      if (goldhenCache.length > 0) renderGoldhenTable();
      if (ghRepoCache.length > 0) renderGhRepo();
      renderStormBgSectionDropdown();
      if (activePage === "console" && activeConsoleTab === "ghhub") loadStormBgDaemonStatus();
      ipc("save_settings", { language: v });
      if (window.StormTour && window.StormTour.isActive()) window.StormTour.renderStep();
    }, "", "", {
      onPreview: v => updateAppearancePreview(v == null ? null : { language: v === "auto" ? detectOsLangFromState() : v }),
    });

    const scaleOpts = [
      { value: "auto", label: t("scale_auto") },
      { value: "75", label: "75%" }, { value: "85", label: "85%" }, { value: "100", label: "100%" },
      { value: "115", label: "115%" }, { value: "125", label: "125%" }, { value: "150", label: "150%" },
      { value: "175", label: "175%" }, { value: "200", label: "200%" },
    ];
    const curScale = s.uiScaleMode === "auto" ? "auto" : String(s.uiScale || 100);
    renderDropdown("setScale", scaleOpts, curScale, v => {
      if (v === "auto") { state.settings.uiScaleMode = "auto"; state.settings.uiScale = 100; }
      else { state.settings.uiScaleMode = "manual"; state.settings.uiScale = Number(v); }
      applyThemeSettings();
      ipc("save_settings", { uiScaleMode: state.settings.uiScaleMode, uiScale: state.settings.uiScale });
    }, "", "", {
      onPreview: v => updateAppearancePreview(v == null ? null : { uiScale: v === "auto" ? "auto" : (Number(v) / 100) }),
    });

    // 13 canonical non-translatable ALL CAPS STORM PRISM theme tiles (Uniform 3-Line Auto-Sizing Grid)
    const tc = $("themeChips");
    const curTheme = normalizeTheme(s.theme);
    tc.innerHTML = THEMES.map(([id, label, pal]) => `<button type="button" class="hv-facet-field hv-icon-tile theme-chip ${curTheme === id ? "selected active" : ""}" data-theme="${id}"><span class="theme-swatch" style="background:${pal.bg2}"></span><span class="hv-icon-label-slot"><span class="hv-icon-label">${label}</span></span></button>`).join("");
    tc.querySelectorAll("[data-theme]").forEach(b => {
      b.onclick = () => { state.settings.theme = b.dataset.theme; applyThemeSettings(); renderSettingsControls(); ipc("save_settings", { theme: state.settings.theme }); };
      b.onpointerenter = () => updateAppearancePreview({ theme: b.dataset.theme });
      b.onfocus = () => updateAppearancePreview({ theme: b.dataset.theme });
      b.onpointerleave = () => updateAppearancePreview(null);
      b.onblur = () => updateAppearancePreview(null);
    });
    if (window.StormUniformIconGrid) {
      window.StormUniformIconGrid.sync(tc, { maxLines: 3, minContentWidth: 88 });
      if (!tc._hvObserved) { tc._hvObserved = true; window.StormUniformIconGrid.observe(tc, { maxLines: 3, minContentWidth: 88 }); }
    }

    // 13 circular accent dots with live preview
    const ad = $("accentDots");
    const curAcc = normalizeAccent(s.accent);
    ad.innerHTML = ACCENTS.map(c => `<button type="button" class="accent-dot ${curAcc === c ? "active" : ""}" style="background:${c}" data-acc="${c}" data-storm-tip="${c}"></button>`).join("");
    ad.querySelectorAll("[data-acc]").forEach(el => {
      el.onclick = () => { state.settings.accent = el.dataset.acc; applyThemeSettings(); renderSettingsControls(); ipc("save_settings", { accent: state.settings.accent }); };
      el.onpointerenter = () => updateAppearancePreview({ accent: el.dataset.acc });
      el.onfocus = () => updateAppearancePreview({ accent: el.dataset.acc });
      el.onpointerleave = () => updateAppearancePreview(null);
      el.onblur = () => updateAppearancePreview(null);
    });

    // 11 canonical font tiles (Uniform 3-Line Auto-Sizing Grid)
    const fp = $("fontPills");
    const activeFontId = normalizeFont(s.font);
    fp.innerHTML = FONTS.map(f => `<button type="button" class="hv-facet-field hv-icon-tile font-pill ${activeFontId === f.id ? "selected active" : ""}" style="font-family:${esc(f.family)}" data-font="${esc(f.id)}"><span class="hv-icon-label-slot"><span class="hv-icon-label" style="font-family:${esc(f.family)}">${esc(f.label)}</span></span></button>`).join("");
    fp.querySelectorAll("[data-font]").forEach(b => {
      b.onclick = () => { state.settings.font = b.dataset.font; applyThemeSettings(); renderSettingsControls(); ipc("save_settings", { font: state.settings.font }); };
      b.onpointerenter = () => updateAppearancePreview({ font: b.dataset.font });
      b.onfocus = () => updateAppearancePreview({ font: b.dataset.font });
      b.onpointerleave = () => updateAppearancePreview(null);
      b.onblur = () => updateAppearancePreview(null);
    });
    if (window.StormUniformIconGrid) {
      window.StormUniformIconGrid.sync(fp, { maxLines: 3, minContentWidth: 96 });
      if (!fp._hvObserved) { fp._hvObserved = true; window.StormUniformIconGrid.observe(fp, { maxLines: 3, minContentWidth: 96 }); }
    }

    // STORM PRISM: Navigation Structure (5), Layout View (4), Icon Pack (10) with live swatches & DEF-047 hover preview
    const lp = window.StormLivePreview;
    const nsEl = $("navStructureGrid");
    if (nsEl) {
      const curNs = normalizeNavStruct(s.navStructure);
      nsEl.innerHTML = NAV_STRUCTS.map(n => `<button type="button" class="hyp-opt-btn hyp-ns-card ${curNs === n.id ? "active" : ""}" data-ns="${n.id}">${(lp && lp.renderStructWireframe) ? lp.renderStructWireframe(n.id) : ""}<span>${esc(t(n.key))}</span></button>`).join("");
      nsEl.querySelectorAll("[data-ns]").forEach(b => {
        b.onclick = () => {
          state.settings.navStructure = b.dataset.ns;
          applyThemeSettings(); renderSettingsControls();
          ipc("save_settings", { navStructure: state.settings.navStructure });
        };
        b.onpointerenter = () => updateAppearancePreview({ navStructure: b.dataset.ns });
        b.onfocus = () => updateAppearancePreview({ navStructure: b.dataset.ns });
        b.onpointerleave = () => updateAppearancePreview(null);
        b.onblur = () => updateAppearancePreview(null);
      });
    }
    const lvEl = $("layoutViewGrid");
    if (lvEl) {
      const curLv = normalizeLayoutView(s.layoutView);
      lvEl.innerHTML = LAYOUT_VIEWS.map(v => `<button type="button" class="hyp-opt-btn hyp-lv-card ${curLv === v.id ? "active" : ""}" data-lv="${v.id}">${(lp && lp.renderViewWireframe) ? lp.renderViewWireframe(v.id) : ""}<span>${esc(t(v.key))}</span></button>`).join("");
      lvEl.querySelectorAll("[data-lv]").forEach(b => {
        b.onclick = () => {
          state.settings.layoutView = b.dataset.lv;
          applyThemeSettings(); renderSettingsControls();
          ipc("save_settings", { layoutView: state.settings.layoutView });
        };
        b.onpointerenter = () => updateAppearancePreview({ layoutView: b.dataset.lv });
        b.onfocus = () => updateAppearancePreview({ layoutView: b.dataset.lv });
        b.onpointerleave = () => updateAppearancePreview(null);
        b.onblur = () => updateAppearancePreview(null);
      });
    }
    const ipEl = $("iconPackGrid");
    if (ipEl) {
      const curIp = normalizeIconPack(s.iconPack);
      ipEl.innerHTML = ICON_PACKS.map((p, i) => `<button type="button" class="hyp-opt-btn hyp-ip-card ${curIp === p.id ? "active" : ""}" data-ip="${p.id}">${(lp && lp.renderPackSwatches) ? lp.renderPackSwatches(p.id, 18) : ""}<span class="hyp-ip-lbl">${esc(`${i + 1}. ${(lp && lp.PACK_LABELS && lp.PACK_LABELS[p.id]) ? lp.PACK_LABELS[p.id] : p.label}`)}</span></button>`).join("");
      ipEl.querySelectorAll("[data-ip]").forEach(b => {
        b.onclick = () => {
          state.settings.iconPack = b.dataset.ip;
          applyThemeSettings(); renderSettingsControls();
          ipc("save_settings", { iconPack: state.settings.iconPack });
        };
        b.onpointerenter = () => updateAppearancePreview({ iconPack: b.dataset.ip });
        b.onfocus = () => updateAppearancePreview({ iconPack: b.dataset.ip });
        b.onpointerleave = () => updateAppearancePreview(null);
        b.onblur = () => updateAppearancePreview(null);
      });
    }
    if ($("chkIconOnlyNav")) $("chkIconOnlyNav").checked = !!s.iconOnlyNav;
    if ($("chkReducedMotion")) $("chkReducedMotion").checked = !!s.reducedMotion;
    const rawBlur = s.glassBlur;
    const parsedBlur = (rawBlur === null || rawBlur === undefined || rawBlur === "") ? NaN : Number(rawBlur);
    const glassBlur = Math.max(0, Math.min(28, Number.isFinite(parsedBlur) ? Math.round(parsedBlur) : 18));
    if ($("setGlassEnabled")) $("setGlassEnabled").checked = s.glassEnabled !== false;
    if ($("setDotGridEnabled")) $("setDotGridEnabled").checked = s.dotGridEnabled !== false;

    renderSenderDropdowns();

    renderDropdown("ddProfileWrap", [
      { value: "turbo", label: t("prof_turbo") }, { value: "balanced", label: t("prof_balanced") }, { value: "eco", label: t("prof_eco") },
    ], s.extractProfile || "turbo", v => { state.settings.extractProfile = v; ipc("save_settings", { extractProfile: v }); });

    renderDropdown("ddUpdMirrorWrap", [
      { value: "github", label: "GitHub" }, { value: "sgw", label: "STORM GAMES WORLD" },
    ], s.updateMirror || "github", v => { state.settings.updateMirror = v; ipc("save_settings", { updateMirror: v }); });

    const fwOpts = (state.firmwares || []).map(f => ({ value: f, label: `${t("fw_short")} ${f}` }));
    renderDropdown("ddBpFwWrap", fwOpts, s.myFirmware || "9.00", v => { state.settings.myFirmware = v; ipc("save_settings", { myFirmware: v }); }, t("target_fw_lbl"), "", { cols: 3 });
    renderDropdown("ddMyFwWrap", fwOpts, s.myFirmware || "9.00", v => { state.settings.myFirmware = v; ipc("save_settings", { myFirmware: v }); }, t("fw_lbl"), "", { cols: 3 });
    renderDropdown("ddTorrentModeWrap", [
      { value: "auto", label: t("st_mode_auto") },
      { value: "storm_torrent", label: t("st_mode_st") },
      { value: "builtin", label: t("st_mode_builtin") },
      { value: "qbittorrent", label: t("st_mode_qbit") },
    ], s.torrentClientMode || "auto", v => { state.settings.torrentClientMode = v; ipc("save_settings", { torrentClientMode: v }); }, t("st_mode_lbl"));

    const myFws = new Set(s.myBackportFirmwares || ["5.05", "6.72", "9.00", "11.00"]);
    const allFws = (state.firmwares && state.firmwares.length) ? state.firmwares : ["5.05", "6.72", "7.02", "7.55", "9.00", "10.00", "11.00", "11.50", "12.00", "13.00", "14.00", "14.05"];
    const bpChips = $("bpMyListChips");
    bpChips.innerHTML = allFws
      .map(f => `<button class="fw-chip ${myFws.has(f) ? "active" : ""}" data-myfw="${f}">${f}</button>`).join("");
    bpChips.querySelectorAll("[data-myfw]").forEach(b => b.onclick = () => {
      if (myFws.has(b.dataset.myfw)) myFws.delete(b.dataset.myfw); else myFws.add(b.dataset.myfw);
      const arr = Array.from(myFws);
      state.settings.myBackportFirmwares = arr;
      renderSettingsControls();
      ipc("save_settings", { myBackportFirmwares: arr });
    });

    const setRangeSafe = (id, val, lblId, suffix = "") => {
      const el = $(id);
      if (!el || document.activeElement === el) return;
      el.value = String(val);
      updateRangePct(el);
      if (lblId && $(lblId)) $(lblId).textContent = `${val}${suffix}`;
    };
    setRangeSafe("setGlassBlur", glassBlur, "valGlassBlur", "px");
    setRangeSafe("rngFanThreshold", s.fanThresholdC || 70, "lblFanVal", " \u00b0C");
    setRangeSafe("rngConns", s.httpConnections || 16, "lblConnsVal");
    setRangeSafe("rngBpMaxMb", s.autoBackportMaxMb || 25, "lblBpMaxMbVal");
    setRangeSafe("rngConcurrent", s.concurrentInstalls || 1, "lblConcurrentVal");
    syncAllRangePcts();

    const setValSafe = (id, val) => {
      const el = $(id);
      if (el && document.activeElement !== el) el.value = val;
    };
    setValSafe("setManualPort", String(s.manualPort || 0));
    setValSafe("setFtpPort", String(s.manualFtpPort || 2121));
    setValSafe("setPayloadPort", String(s.manualPayloadPort || 9090));
    if ($("chkCloseToTray")) $("chkCloseToTray").checked = s.closeToTray !== false;
    if ($("chkAutoCheckUpdates")) $("chkAutoCheckUpdates").checked = s.autoCheckUpdates !== false;
    if ($("chkEcosystemSync")) $("chkEcosystemSync").checked = s.ecosystemSync !== false;
    if ($("chkAutoDeleteAfter")) $("chkAutoDeleteAfter").checked = !!s.autoDeleteAfterInstall;
    if ($("sysDataDirLine")) {
      const dd = state.dataDir || s.downloadDir || "";
      const modeLabel = (state.isPortable || telemetry.isPortable) ? t("ft_portable") : t("ft_installed");
      $("sysDataDirLine").textContent = `${t("about_data_dir")}: ${dd} (${modeLabel})`;
    }
    if ($("chkSetOverwrite")) $("chkSetOverwrite").checked = !!s.overwriteInstalled;
    if ($("chkHidePinned")) $("chkHidePinned").checked = !!s.hidePinned;
    if ($("chkSetAutoBp")) $("chkSetAutoBp").checked = s.autoBackportSmall !== false;
    if ($("chkAutoBackup")) $("chkAutoBackup").checked = !!s.autoBackupEnabled;
    setValSafe("autoBackupInterval", String(s.autoBackupIntervalMin || 60));
    setValSafe("setDlDir", s.downloadDir || "");
    setValSafe("setExDir", s.extractDir || "");
    setValSafe("setSavesDir", s.saveBackupDir || "");
    setValSafe("setRtMirror", s.rutrackerMirror || "https://rutracker.org");
    if ($("chkRtUseDoh")) $("chkRtUseDoh").checked = s.rutrackerUseDoh !== false;
    setValSafe("setRtProxy", s.rutrackerProxy || "");
    setValSafe("setStormTorrentUrl", s.stormTorrentUrl || "http://127.0.0.1:18090");
    setValSafe("setStormTorrentPin", s.stormTorrentPin || "");
    setValSafe("setStormTorrentUser", s.stormTorrentUser || "");
    if ($("chkStormTorrentAutoImport")) $("chkStormTorrentAutoImport").checked = s.stormTorrentAutoImport !== false;
    setValSafe("setQbitUrl", s.qbitUrl || "");
    setValSafe("setQbitUser", s.qbitUsername || "");
    setValSafe("setTorznabUrl", s.torznabUrl || "");
    setValSafe("setTorznabKey", s.torznabApiKey || "");
    if ($("logsPre")) $("logsPre").textContent = (state.logs || []).join("\n");
    if ($("ghBinPortBadge")) $("ghBinPortBadge").textContent = String(s.manualPayloadPort || 9090);
    updateSenderFlagsBadge();
    if (activeSettingsTab === "about") renderAboutTab();
  }

  function startTour() {
    window.StormTour.start({
      getLang: lang,
      switchPage,
      onComplete: () => { state.settings.tourCompleted = true; ipc("save_settings", { tourCompleted: true }); },
    });
  }

  function showQuickConnectWizard() {
    const complete = () => { state.settings.tourCompleted = true; ipc("save_settings", { tourCompleted: true }); };
    const body = `
      <div style="display:flex;flex-direction:column;gap:10px;font-size:13px">
        <div>${esc(t("console_hint"))}</div>
        <div class="muted" style="font-size:12px">STORM PS4 PKG INSTALLER: <b>TCP 12813</b> / <b>UDP 12814</b> | PackageFlow: <b>12801</b> | RPI: <b>12800</b></div>
      </div>`;
    openModal("STORM PS4 PKG SENDER", body, [
      { label: t("tour_skip"), onClick: () => { complete(); closeModal(); } },
      { label: t("guide_launch_tour"), onClick: () => { closeModal(); startTour(); } },
      { label: t("discover_ps4"), cls: "primary", onClick: () => { complete(); closeModal(); switchPage("console"); switchConsoleTab("apps"); discoverPs4(); } },
    ]);
  }

  let lastSettingsSig = "";
  let pendingStateRaf = null;
  let queuedNewState = null;

  function applyStateImmediate(newState) {
    if (!newState || typeof newState !== "object" || !newState.settings) return;
    const prevChecked = new Set(Array.from(document.querySelectorAll(".q-chk:checked")).map(c => c.dataset.id));
    state = newState;
    if (state.settings.glassBlur === undefined || state.settings.glassBlur === null) state.settings.glassBlur = 18;
    else {
      const gb = Number(state.settings.glassBlur);
      state.settings.glassBlur = Math.max(0, Math.min(28, Number.isFinite(gb) ? Math.round(gb) : 18));
    }
    if (typeof state.settings.glassEnabled !== "boolean") state.settings.glassEnabled = true;
    if (typeof state.settings.dotGridEnabled !== "boolean") state.settings.dotGridEnabled = true;
    if (typeof state.settings.groupByGame === "boolean") groupByGame = state.settings.groupByGame;
    const settingsAppearanceOnly = { ...state.settings, consoles: undefined };
    const settingsSig = JSON.stringify([
      settingsAppearanceOnly,
      state.resolvedLanguage,
      state.osLanguage,
      state.pshomeLoggedIn,
      state.rutrackerHasAuth,
    ]);
    const settingsChanged = settingsSig !== lastSettingsSig;
    if (settingsChanged) {
      lastSettingsSig = settingsSig;
      applyThemeSettings();
      renderSenderDropdowns();
      if (activePage === "settings") {
        settingsDomDirty = false;
        renderSettingsControls();
      } else {
        settingsDomDirty = true;
      }
    } else {
      if ($("logsPre")) $("logsPre").textContent = (state.logs || []).join("\n");
      if ($("rtStatusBadge") && !rtIsLive) {
        const cnt = Number(rtIndexTotal || state.rutrackerIndexCount || 0);
        const cntFmt = String(cnt).replace(/\B(?=(\d{3})+(?!\d))/g, " ");
        const pvcFmt = String(rtPvcTotal).replace(/\B(?=(\d{3})+(?!\d))/g, " ");
        $("rtStatusBadge").textContent = rtPvcTotal > cnt ? `${t("rt_status_index")}: ${cntFmt} / ${pvcFmt}` : `${t("rt_status_index")}: ${cntFmt}`;
      }
    }
    renderQueue();
    if (prevChecked.size > 0) {
      document.querySelectorAll(".q-chk").forEach(c => {
        if (prevChecked.has(c.dataset.id)) c.checked = true;
      });
    }
    renderPipeline();
    renderVolumesBox();
    if (activePage === "console" && activeConsoleTab === "apps") renderConsoleDiagStrip();
    drawSpeedChart();
    if (window.StormRemotePlay) window.StormRemotePlay.onStateUpdate(state);
    if (!autoTourPrompted && state.settings && state.settings.tourCompleted === false) {
      autoTourPrompted = true;
      setTimeout(showQuickConnectWizard, 450);
    }
  }

  function applyState(newState) {
    queuedNewState = newState;
    if (pendingStateRaf !== null) return;
    pendingStateRaf = requestAnimationFrame(() => {
      pendingStateRaf = null;
      const st = queuedNewState;
      queuedNewState = null;
      if (st) applyStateImmediate(st);
    });
  }

  // ---------- Event Wiring ----------
  const SB_MIN_W = 224;
  const SB_DEF_W = 268;
  const SB_MAX_W = 420;
  function setSidebarWidth(px, persist) {
    const clamped = Math.max(SB_MIN_W, Math.min(SB_MAX_W, Math.round(Number(px) || SB_DEF_W)));
    document.documentElement.style.setProperty("--sb-w", `${clamped}px`);
    if (persist) {
      try {
        localStorage.setItem("storm_sidebar_w", String(clamped));
      } catch (err) {
        console.debug("[App:sidebarWidthSave]", err);
      }
    }
    return clamped;
  }
  try {
    const savedW = Number(localStorage.getItem("storm_sidebar_w"));
    if (savedW >= SB_MIN_W && savedW <= SB_MAX_W) setSidebarWidth(savedW, false);
    else setSidebarWidth(SB_DEF_W, false);
  } catch (err) {
    console.debug("[App:sidebarWidthLoad]", err);
  }
  const sbResizer = $("sidebarResizer");
  if (sbResizer) {
    let dragging = false;
    let startX = 0;
    let startW = SB_DEF_W;
    sbResizer.addEventListener("pointerdown", ev => {
      if (ev.button !== 0 || document.body.classList.contains("sidebar-collapsed")) return;
      const sb = $("sidebar");
      if (!sb) return;
      dragging = true;
      startX = ev.clientX;
      startW = sb.getBoundingClientRect().width;
      document.body.classList.add("sidebar-resizing");
      try {
        sbResizer.setPointerCapture(ev.pointerId);
      } catch (err) {
        console.debug("[App:sidebarPointerCapture]", err);
      }
      ev.preventDefault();
    });
    window.addEventListener("pointermove", ev => {
      if (!dragging) return;
      const rtl = getComputedStyle(document.body).direction === "rtl";
      const dx = rtl ? (startX - ev.clientX) : (ev.clientX - startX);
      setSidebarWidth(startW + dx, false);
    });
    window.addEventListener("pointerup", () => {
      if (!dragging) return;
      dragging = false;
      document.body.classList.remove("sidebar-resizing");
      const sb = $("sidebar");
      if (sb) setSidebarWidth(sb.getBoundingClientRect().width, true);
      drawSpeedChart();
    });
    sbResizer.addEventListener("dblclick", () => {
      setSidebarWidth(SB_DEF_W, true);
      drawSpeedChart();
    });
  }
  $("btnToggleSidebar").onclick = () => {
    if (window.innerWidth <= 860) {
      setMobileDrawer(!mobileDrawerOpen);
      renderMobileBottomNav();
      return;
    }
    if (state.settings.iconOnlyNav) {
      state.settings.iconOnlyNav = false;
      state.settings.sidebarCollapsed = false;
      if ($("chkIconOnlyNav")) $("chkIconOnlyNav").checked = false;
    } else {
      state.settings.sidebarCollapsed = !state.settings.sidebarCollapsed;
    }
    document.body.classList.toggle("sidebar-collapsed", !!(state.settings.sidebarCollapsed || state.settings.iconOnlyNav));
    ipc("save_settings", { sidebarCollapsed: state.settings.sidebarCollapsed, iconOnlyNav: !!state.settings.iconOnlyNav });
    setTimeout(() => {
      drawSpeedChart();
      syncSnapMaxRect();
      if (activePage === "rutracker") renderRuTrackerPage();
      if (activePage === "portals") {
        if (activePortal === "fpkgi") renderFpkgiGrid(getFilteredFpkgiItems());
        else renderPortalBufferPage();
      }
    }, 30);
  };
  if ($("sidebarScrim")) $("sidebarScrim").onclick = () => { setMobileDrawer(false); renderMobileBottomNav(); };
  if ($("btnCmdPalette")) $("btnCmdPalette").onclick = openCmdPalette;
  if ($("cmdPaletteOverlay")) $("cmdPaletteOverlay").onclick = e => { if (e.target === $("cmdPaletteOverlay")) closeCmdPalette(); };
  if ($("cmdPaletteInput")) {
    $("cmdPaletteInput").oninput = () => { cmdPaletteSelectedIdx = 0; renderCmdPalette(); };
    $("cmdPaletteInput").onkeydown = e => {
      const items = getCmdPaletteItems($("cmdPaletteInput").value);
      if (e.key === "ArrowDown") { e.preventDefault(); cmdPaletteSelectedIdx = (cmdPaletteSelectedIdx + 1) % Math.max(1, items.length); renderCmdPalette(); }
      else if (e.key === "ArrowUp") { e.preventDefault(); cmdPaletteSelectedIdx = (cmdPaletteSelectedIdx - 1 + Math.max(1, items.length)) % Math.max(1, items.length); renderCmdPalette(); }
      else if (e.key === "Enter" && items[cmdPaletteSelectedIdx]) { e.preventDefault(); const fn = items[cmdPaletteSelectedIdx].run; closeCmdPalette(); if (fn) fn(); }
    };
  }
  if ($("senderActiveFlagsBadge")) $("senderActiveFlagsBadge").onclick = () => { switchPage("settings"); switchSettingsTab("network"); };
  if ($("ghBinPortBadge")) $("ghBinPortBadge").onclick = () => { switchPage("settings"); switchSettingsTab("network"); };
  window.addEventListener("resize", () => {
    if (window.innerWidth > 860 && mobileDrawerOpen) setMobileDrawer(false);
    syncSnapMaxRect();
  });
  window.addEventListener("dragover", e => { e.preventDefault(); });
  window.addEventListener("drop", e => { e.preventDefault(); });
  $("tbDrag").onmousedown = () => sendWindowCmd("drag");
  document.querySelectorAll("[data-resize]").forEach(el => el.onmousedown = () => sendWindowCmd(el.dataset.resize));
  $("btnMin").onclick = () => sendWindowCmd("minimize");
  $("btnMax").onclick = () => sendWindowCmd("maximize");
  $("btnClose").onclick = () => sendWindowCmd("close");
  if ($("btnStartTour")) $("btnStartTour").onclick = startTour;

  $("btnSyncInstalled").onclick = async () => {
    const r = await ipc("sync_installed_apps");
    toast(r.ok ? "ok" : "err", r.ok ? `${t("msg_synced")} ${r.data.count}` : r.error);
  };
  $("btnCheckPatches").onclick = async () => {
    const r = await ipc("check_queue_versions");
    toast(r.ok ? "ok" : "err", r.ok ? `${t("msg_patches_checked")} ${r.data.checked}` : r.error);
  };
  $("btnAddStreamUrl").onclick = openStreamUrlModal;

  $("btnAddPkg").onclick = () => ipc("pick_files", { mode: "pkg" });
  $("btnAddFolder").onclick = () => ipc("pick_folder", { target: "pkgs" });
  $("queueSearchInput").oninput = debounce(e => { queueSearch = e.target.value; renderQueue(); }, 120);
  $("btnToggleGroup").onclick = () => {
    groupByGame = !groupByGame; state.settings.groupByGame = groupByGame;
    applyThemeSettings(); renderQueue(); ipc("save_settings", { groupByGame });
  };
  $("btnCollapseAll").onclick = () => { (state.queue || []).forEach(it => { if (it.titleId) collapsedGroups.add(it.titleId); }); renderQueue(); };
  $("btnExpandAll").onclick = () => { collapsedGroups.clear(); renderQueue(); };
  $("btnSortDir").onclick = () => { sortAsc = !sortAsc; applyThemeSettings(); renderQueue(); };
  $("chkHidePinned").onchange = e => { state.settings.hidePinned = e.target.checked; renderQueue(); ipc("save_settings", { hidePinned: e.target.checked }); };
  $("btnColumnsModal").onclick = openColumnsModal;
  if ($("chkSetOverwrite")) $("chkSetOverwrite").onchange = e => { state.settings.overwriteInstalled = e.target.checked; updateSenderFlagsBadge(); ipc("save_settings", { overwriteInstalled: e.target.checked }); };
  if ($("chkSetAutoBp")) $("chkSetAutoBp").onchange = e => { state.settings.autoBackportSmall = e.target.checked; updateSenderFlagsBadge(); ipc("save_settings", { autoBackportSmall: e.target.checked }); };
  if ($("chkAutoDeleteAfter")) $("chkAutoDeleteAfter").onchange = e => { state.settings.autoDeleteAfterInstall = e.target.checked; updateSenderFlagsBadge(); ipc("save_settings", { autoDeleteAfterInstall: e.target.checked }); };
  if ($("chkIconOnlyNav")) $("chkIconOnlyNav").onchange = e => { state.settings.iconOnlyNav = e.target.checked; applyThemeSettings(); ipc("save_settings", { iconOnlyNav: e.target.checked }); };
  if ($("chkReducedMotion")) $("chkReducedMotion").onchange = e => { state.settings.reducedMotion = e.target.checked; applyThemeSettings(); ipc("save_settings", { reducedMotion: e.target.checked }); };
  if ($("setGlassBlur")) {
    $("setGlassBlur").addEventListener("input", e => {
      updateRangePct(e.target);
      const raw = Number(e.target.value);
      const val = Math.max(0, Math.min(28, Number.isFinite(raw) ? Math.round(raw) : 18));
      state.settings.glassBlur = val;
      if ($("valGlassBlur")) $("valGlassBlur").textContent = `${val}px`;
      const enabled = state.settings.glassEnabled !== false;
      document.documentElement.style.setProperty("--st-glass-blur", `${enabled ? val : 0}px`);
    });
    $("setGlassBlur").addEventListener("change", e => {
      updateRangePct(e.target);
      const raw = Number(e.target.value);
      const val = Math.max(0, Math.min(28, Number.isFinite(raw) ? Math.round(raw) : 18));
      state.settings.glassBlur = val;
      applyThemeSettings();
      ipc("save_settings", { glassBlur: val });
    });
  }
  if ($("setGlassEnabled")) {
    $("setGlassEnabled").addEventListener("change", e => {
      state.settings.glassEnabled = !!e.target.checked;
      applyThemeSettings();
      ipc("save_settings", { glassEnabled: state.settings.glassEnabled });
    });
  }
  if ($("setDotGridEnabled")) {
    $("setDotGridEnabled").addEventListener("change", e => {
      state.settings.dotGridEnabled = !!e.target.checked;
      applyThemeSettings();
      ipc("save_settings", { dotGridEnabled: state.settings.dotGridEnabled });
    });
  }
  $("btnSendSelected").onclick = () => {
    const ids = Array.from(document.querySelectorAll(".q-chk:checked")).map(c => c.dataset.id);
    if (!ids.length) { toast("err", t("msg_select_pkg")); return; }
    ensureAndroidBgService();
    ipc("send_selected", { ids, transport: state.settings.transportMode || "auto", deleteAfter: !!state.settings.autoDeleteAfterInstall });
  };
  $("btnSendAll").onclick = () => {
    ensureAndroidBgService();
    ipc("send_all", { transport: state.settings.transportMode || "auto", deleteAfter: !!state.settings.autoDeleteAfterInstall });
  };
  $("btnPauseAll").onclick = async () => { await ipc("pause_all"); toast("ok", t("msg_paused")); };
  $("btnResumeAll").onclick = async () => { await ipc("resume_all"); toast("ok", t("msg_resumed")); };
  $("btnCancelAll").onclick = async () => { await ipc("cancel_all"); toast("ok", t("msg_cancelled")); };
  $("btnClearQueue").onclick = () => ipc("queue_clear");

  $("btnRtSearch").onclick = runRuTrackerSearch;
  $("rtSearchInput").onkeydown = e => { if (e.key === "Enter") runRuTrackerSearch(); };
  $("rtSearchInput").oninput = debounce(runRuTrackerInstant, 120);
  if ($("chkRtRusOnly")) $("chkRtRusOnly").onchange = runRuTrackerInstant;
  if ($("btnRtViewGrid")) $("btnRtViewGrid").onclick = () => {
    rtViewMode = "grid";
    try {
      localStorage.setItem("storm_rt_view", rtViewMode);
    } catch (err) {
      console.debug("[App:rtViewSave]", err);
    }
    renderRuTrackerPage();
  };
  if ($("btnRtViewTable")) $("btnRtViewTable").onclick = () => {
    rtViewMode = "table";
    try {
      localStorage.setItem("storm_rt_view", rtViewMode);
    } catch (err) {
      console.debug("[App:rtViewSave]", err);
    }
    renderRuTrackerPage();
  };
  if (typeof ResizeObserver !== "undefined") {
    const roLastSize = new WeakMap();
    let roLastViewportW = Math.round(window.innerWidth || 0);
    let roLastViewportH = Math.round(window.innerHeight || 0);
    const roRefresh = debounce(() => {
      if (activePage === "rutracker") renderRuTrackerPage();
      else if (activePage === "portals") {
        if (activePortal === "fpkgi") renderFpkgiGrid(getFilteredFpkgiItems());
        else renderPortalBufferPage();
      }
    }, 80);
    const ro = new ResizeObserver(entries => {
      const vw = Math.round(window.innerWidth || 0);
      const vh = Math.round(window.innerHeight || 0);
      const viewportChanged = Math.abs(vw - roLastViewportW) >= 4 || Math.abs(vh - roLastViewportH) >= 4;
      if (viewportChanged) {
        roLastViewportW = vw;
        roLastViewportH = vh;
      }
      const mobileUnconstrained = vw <= 860;
      let changed = viewportChanged;
      for (const entry of entries) {
        const el = entry.target;
        const rect = entry.contentRect || el.getBoundingClientRect();
        const w = Math.round(rect.width || 0);
        const h = Math.round(rect.height || 0);
        if (w < 120 || h < 120) continue;
        const prev = roLastSize.get(el);
        const wChanged = !prev || Math.abs(w - prev.w) >= 4;
        const hChanged = !prev || Math.abs(h - prev.h) >= 4;
        if (wChanged || (!mobileUnconstrained && hChanged)) {
          roLastSize.set(el, { w, h });
          changed = true;
        } else if (mobileUnconstrained && hChanged) {
          roLastSize.set(el, { w, h });
        }
      }
      if (changed) roRefresh();
    });
    if ($("rtGrid")) ro.observe($("rtGrid"));
    if ($("rtTableWrap")) ro.observe($("rtTableWrap"));
    if ($("portalGrid")) ro.observe($("portalGrid"));
    if ($("page-rutracker")) ro.observe($("page-rutracker"));
    if ($("page-portals")) ro.observe($("page-portals"));
  }
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) {
      if (stPollTimer) { clearInterval(stPollTimer); stPollTimer = null; }
      if (telemetryTimer) { clearInterval(telemetryTimer); telemetryTimer = null; }
    } else {
      if (activePage === "downloads") {
        loadStormTorrentState();
        startStPollTimer();
      }
      pollTelemetry();
      startTelemetryTimer();
    }
  });
  if ($("btnRtRefreshIndex")) $("btnRtRefreshIndex").onclick = async () => {
    $("btnRtRefreshIndex").disabled = true;
    const r = await ipc("rutracker_refresh_index");
    $("btnRtRefreshIndex").disabled = false;
    if (r.ok) {
      if (Number(r.data.pvcTotal || 0) > 0) rtPvcTotal = Number(r.data.pvcTotal);
      toast("ok", `${t("rt_status_index")}: ${r.data.total}${r.data.crawled ? ` (+${r.data.crawled})` : ""}`);
      runRuTrackerInstant();
    }
    else toast("err", r.error);
  };
  if ($("btnRtLogin")) $("btnRtLogin").onclick = showRuTrackerLoginModal;
  if ($("btnStFilterPs4")) $("btnStFilterPs4").onclick = () => { stFilterPs4 = true; $("btnStFilterPs4").classList.add("active-toggle"); $("btnStFilterAll").classList.remove("active-toggle"); loadStormTorrentState(); };
  if ($("btnStFilterAll")) $("btnStFilterAll").onclick = () => { stFilterPs4 = false; $("btnStFilterAll").classList.add("active-toggle"); $("btnStFilterPs4").classList.remove("active-toggle"); loadStormTorrentState(); };
  if ($("btnStRefresh")) $("btnStRefresh").onclick = loadStormTorrentState;
  if ($("btnStOpen")) $("btnStOpen").onclick = () => ipc("storm_torrent_open");

  document.querySelectorAll(".portal-tab").forEach(btn => btn.onclick = () => {
    saveCurrentPortalState(activePortal);
    document.querySelectorAll(".portal-tab").forEach(x => x.classList.remove("active"));
    btn.classList.add("active");
    activePortal = btn.dataset.site;
    const cached = portalSiteCache[activePortal];
    if ($("portalSearchInput")) $("portalSearchInput").value = cached ? (cached.query || "") : "";
    if (activePortal === "pshome") {
      pshomeSubCat = cached ? (cached.subCat || "") : "";
      document.querySelectorAll("#pshomeSubCats [data-psub]").forEach(x => x.classList.toggle("active-toggle", (x.dataset.psub || "") === pshomeSubCat));
    }
    portalPage = 1;
    fpkgiPage = 1;
    loadPortal(false);
  });
  document.querySelectorAll("#pshomeSubCats [data-psub]").forEach(btn => btn.onclick = () => {
    pshomeSubCat = btn.dataset.psub || "";
    document.querySelectorAll("#pshomeSubCats [data-psub]").forEach(x => x.classList.toggle("active-toggle", x === btn));
    loadPortal(true);
  });
  $("btnPortalSearch").onclick = () => { portalPage = 1; loadPortal(true); };
  $("portalSearchInput").onkeydown = e => { if (e.key === "Enter") { portalPage = 1; loadPortal(true); } };
  $("btnPshomeLogout").onclick = async () => { await ipc("pshome_logout"); loadPortal(true); };
  $("btnFpkgiPick").onclick = () => ipc("pick_files", { mode: "fpkgi" });
  $("btnFpkgiLoad").onclick = () => loadFpkgiFeed(false);
  if ($("btnFpkgiBuiltin")) $("btnFpkgiBuiltin").onclick = () => { if ($("fpkgiSourceInput")) $("fpkgiSourceInput").value = "builtin://storm-ps4-homebrew"; loadFpkgiFeed(false); };
  if ($("btnFpkgiRefresh")) $("btnFpkgiRefresh").onclick = () => loadFpkgiFeed(true);
  document.querySelectorAll("#fpkgiCatFilters [data-fpcat]").forEach(b => b.onclick = () => {
    fpkgiCatFilter = b.dataset.fpcat || "ALL";
    fpkgiPage = 1;
    document.querySelectorAll("#fpkgiCatFilters [data-fpcat]").forEach(x => x.classList.toggle("active-toggle", x === b));
    renderFpkgiGrid(getFilteredFpkgiItems());
  });
  if ($("fpkgiSearchInput")) $("fpkgiSearchInput").oninput = debounce(e => {
    fpkgiSearchQuery = e.target.value || "";
    fpkgiPage = 1;
    renderFpkgiGrid(getFilteredFpkgiItems());
  }, 120);

  $("btnStartDirect").onclick = () => {
    const u = $("dlDirectUrl").value.trim();
    if (!u) return;
    ensureAndroidBgService();
    ipc("start_pipeline", { title: u.split("/").pop().slice(0, 60), source: "direct", url: u, kind: u.startsWith("magnet:") ? "magnet" : u.endsWith(".torrent") ? "torrent" : "direct", deleteAfter: !!state.settings.autoDeleteAfterInstall, autoInstall: true });
  };
  $("btnFastExtract").onclick = () => ipc("pick_files", { mode: "archive" });
  $("btnRefreshQbit").onclick = async () => {
    const r = await ipc("qbit_list");
    if (!r.ok) { toast("err", r.error); return; }
    const list = Array.isArray(r.data) ? r.data : [];
    const rows = list.slice(0, 120).map(x => {
      const name = x.name || x.title || "-";
      const prog = Number(x.progress || 0);
      const pct = prog <= 1 && prog > 0 ? prog * 100 : prog;
      return `<tr>
        <td class="col-title" data-label="${esc(t("col_title"))}"><b>${esc(name)}</b></td>
        <td class="c-center mono" data-label="${esc(t("col_progress"))}">${fmtNum(pct, 1)}%</td>
        <td class="c-center" data-label="${esc(t("col_status"))}">${esc(x.state || "-")}</td>
        <td class="c-center mono nowrap" data-label="${esc(t("col_size"))}">${fmtBytes(x.size_bytes || x.sizeBytes || x.total_bytes || x.totalBytes || 0)}</td>
      </tr>`;
    }).join("") || `<tr><td colspan="4" class="empty-state">${esc(t("msg_no_results"))}</td></tr>`;
    openModal(t("qbit_modal_title"), `<div class="table-wrap" style="max-height:56vh"><table class="data-table"><thead><tr><th>${esc(t("col_title"))}</th><th>${esc(t("col_progress"))}</th><th>${esc(t("col_status"))}</th><th>${esc(t("col_size"))}</th></tr></thead><tbody>${rows}</tbody></table></div>`);
  };
  $("btnTorznabSearch").onclick = async () => {
    const initQ = $("dlDirectUrl").value.trim() || "PS4";
    const renderTz = async query => {
      const r = await ipc("torznab_search", { query });
      if (!r.ok) { toast("err", r.error); return; }
      const list = Array.isArray(r.data) ? r.data : [];
      const rows = list.slice(0, 100).map((x, i) => `<tr>
        <td class="col-title" data-label="${esc(t("col_title"))}"><b>${esc(x.title)}</b></td>
        <td class="c-center mono nowrap" data-label="${esc(t("col_size"))}">${x.sizeBytes ? fmtBytes(x.sizeBytes) : `${fmtNum(x.sizeGb || 0, 2)} ${t("unit_gb")}`}</td>
        <td class="c-center mono" data-label="${esc(t("rt_col_seeds"))}">${x.seeds || 0} / ${x.peers || 0}</td>
        <td class="c-center nowrap" data-label="${esc(t("col_actions"))}"><button class="btn xs primary" data-tz-dl="${i}">${esc(t("download"))}</button></td>
      </tr>`).join("") || `<tr><td colspan="4" class="empty-state">${esc(t("msg_no_results"))}</td></tr>`;
      openModal(t("torznab_modal_title"), `
        <div class="toolbar"><input class="input grow" id="tzModalQ" value="${esc(query)}"/><button class="btn sm primary" id="tzModalGo">${esc(t("search"))}</button></div>
        <div class="table-wrap" style="max-height:52vh"><table class="data-table"><thead><tr><th>${esc(t("col_title"))}</th><th>${esc(t("col_size"))}</th><th>${esc(t("rt_col_seeds"))}</th><th>${esc(t("col_actions"))}</th></tr></thead><tbody>${rows}</tbody></table></div>
      `);
      $("tzModalGo").onclick = () => renderTz($("tzModalQ").value.trim() || "PS4");
      $("tzModalQ").onkeydown = ev => { if (ev.key === "Enter") renderTz($("tzModalQ").value.trim() || "PS4"); };
      document.querySelectorAll("[data-tz-dl]").forEach(b => b.onclick = async () => {
        const it = list[Number(b.dataset.tzDl)];
        const u = it.downloadUrl || "";
        await ipc("start_pipeline", { title: it.title, source: "torznab", url: u, kind: u.startsWith("magnet:") ? "magnet" : "torrent", deleteAfter: !!state.settings.autoDeleteAfterInstall, autoInstall: true });
        closeModal();
        switchPage("downloads");
      });
    };
    renderTz(initQ);
  };

  // Saves
  $("btnLoadSaves").onclick = loadSaves;
  $("chkSavesAll").onchange = e => document.querySelectorAll(".s-chk").forEach(c => c.checked = e.target.checked);
  $("chkAutoBackup").onchange = e => ipc("save_settings", { autoBackupEnabled: e.target.checked, autoBackupIntervalMin: Number($("autoBackupInterval").value || 60) });
  $("autoBackupInterval").onchange = e => ipc("save_settings", { autoBackupIntervalMin: Number(e.target.value || 60) });
  $("btnBackupSelSaves").onclick = async () => {
    const sel = selectedSaves(false);
    if (!sel.length) { toast("err", t("msg_select_save")); return; }
    const r = await ipc("saves_backup", { saves: sel, asZip: true, includeTrophies: $("chkIncludeTrophies").checked });
    toast(r.ok ? "ok" : "err", r.ok ? r.data.path : r.error);
  };
  $("btnBackupAllSaves").onclick = async () => {
    if (!savesCache.length) await loadSaves();
    const r = await ipc("saves_backup", { saves: savesCache, asZip: true, includeTrophies: $("chkIncludeTrophies").checked });
    toast(r.ok ? "ok" : "err", r.ok ? r.data.path : r.error);
  };
  $("btnRestoreSave").onclick = () => ipc("pick_files", { mode: "backup" });
  $("btnTransferSaves").onclick = () => {
    const sel = selectedSaves(false);
    if (!sel.length) { toast("err", t("msg_select_save")); return; }
    openModal(t("transfer_ps4"), `
      <input class="input" id="trTargetIp" placeholder="192.168.1.60"/>
      <input class="input" id="trTargetUid" placeholder="10000000"/>
      <label class="chk-pill"><input type="checkbox" id="trApollo"/><span>Apollo Save Tool (/data/apollo/)</span></label>
      <label class="chk-pill"><input type="checkbox" id="trInjectKs"/><span>${esc(t("inject_ks_lbl"))}</span></label>
    `, [
      { label: t("cancel"), onClick: closeModal },
      { label: t("transfer_ps4"), cls: "primary", onClick: async () => {
        const r = await ipc("saves_transfer", {
          targetIp: $("trTargetIp").value.trim(),
          targetUserId: $("trTargetUid").value.trim(),
          apolloStaging: $("trApollo").checked,
          injectKeystone: $("trInjectKs").checked,
          includeTrophies: $("chkIncludeTrophies").checked,
          saves: sel,
        });
        if (r.ok) { toast("ok", `${r.data.transferred} ${r.data.warning || ""}`); closeModal(); }
        else toast("err", r.error);
      } },
    ]);
  };

  // Console 5 tabs
  document.querySelectorAll("#consoleSubTabs .sub-tab").forEach(b => b.onclick = () => switchConsoleTab(b.dataset.ctab));
  if ($("btnBannerFixFirewall")) $("btnBannerFixFirewall").onclick = runRepairFirewall;
  if ($("btnFixFirewall")) $("btnFixFirewall").onclick = runRepairFirewall;
  if ($("btnDiagQuickRefresh")) $("btnDiagQuickRefresh").onclick = () => refreshConsoleDiagnostics(false);
  $("btnAddConsole").onclick = async () => {
    const ip = $("manualIpInput").value.trim();
    const customPort = Number(state.settings.manualPort || 0);
    if (!ip) return;
    const r = await ipc("add_console_manual", { ip, customPort });
    toast(r.ok ? "ok" : "err", r.ok ? `${ip} (${portLabel(r.data.bestTransport, customPort)}:${r.data.bestPort})` : r.error);
    if (r.ok) {
      refreshConsoleDiagnostics(true);
      loadConsoleApps();
    }
  };
  $("btnDiagnostics").onclick = async () => {
    const data = await refreshConsoleDiagnostics(false);
    if (!data) return;
    const adv = data.networkAdvice;
    const fw = data.firewall;
    const probe = data.ps4ToPcProbe;
    const fwBad = !!(fw && fw.supported && (!fw.rulesPresent || !fw.publicProfileCovered));
    const advHtml = adv ? `<div class="card" style="border-color:${adv.tier === "fast_lan" ? "var(--ok)" : adv.tier === "bottleneck" ? "var(--err)" : "var(--amber)"}"><b>${esc(fmtNum(adv.speedMbps, 1))} ${esc(t("unit_mbs"))} (${esc(adv.tier)})</b><div class="muted" style="font-size:11.6px;margin-top:3px">${esc(adv.recommendation)}</div></div>` : "";
    const summaryHtml = `
      <div class="kv-grid">
        <div class="kv-item"><div class="k">${esc(t("diag_pc_http"))}</div><div class="v mono">${esc(data.pcLanIp || "-")}:${esc(data.pcHttpPort || 0)}</div></div>
        <div class="kv-item"><div class="k">${esc(t("diag_firewall"))}</div><div class="v">${esc((fw && fw.summary) || "-")}</div></div>
        <div class="kv-item"><div class="k">${esc(t("diag_ps4_to_pc"))}</div><div class="v">${probe ? (probe.reachable ? `${esc(t("diag_reachable"))} (${probe.rttMs} ms)` : esc(t("diag_blocked"))) : esc(t("diag_untested"))}</div></div>
        <div class="kv-item"><div class="k">${esc(t("diag_installer_health"))}</div><div class="v mono">${esc(data.jailbreakMethod || "-")} | gfx:${String(data.hasGraphics ?? "-")} | storage:${String(data.storageReadable ?? "-")}</div></div>
      </div>`;
    const modalBtns = [];
    if (fwBad && state.platform !== "android") {
      modalBtns.push({ label: t("btn_fix_firewall"), cls: "primary", onClick: async () => { await runRepairFirewall(); closeModal(); } });
    }
    modalBtns.push({ label: t("close"), onClick: closeModal });
    openModal(t("diag_btn"), `${summaryHtml}${advHtml}<pre class="mono" style="font-size:11.2px">${esc(JSON.stringify(data, null, 2))}</pre>`, modalBtns);
  };
  $("btnSendPayload").onclick = () => ipc("pick_files", { mode: "payload" });
  $("btnRefreshApps").onclick = loadConsoleApps;
  $("btnPowerNotify").onclick = () => {
    openModal(t("notify_tv_title"), `<input class="input" id="tvMsgVal" placeholder="${esc(t("notify_tv_ph"))}"/>`, [
      { label: t("cancel"), onClick: closeModal },
      { label: t("btn_notify_tv"), cls: "primary", onClick: async () => {
        const msg = $("tvMsgVal").value.trim();
        if (!msg) return;
        const r = await ipc("console_notify", { message: msg });
        toast(r.ok ? "ok" : "err", r.ok ? t("notify_sent") : r.error);
        if (r.ok) closeModal();
      } },
    ]);
  };
  $("btnClearRemoteTasks").onclick = async () => {
    const r = await ipc("console_clear_tasks");
    toast(r.ok ? "ok" : "err", r.ok ? t("clear_remote_done") : r.error);
  };
  $("btnPowerRest").onclick = () => confirmPower("rest", "power_confirm_rest");
  $("btnPowerReboot").onclick = () => confirmPower("reboot", "power_confirm_reboot");
  $("btnPowerShutdown").onclick = () => confirmPower("shutdown", "power_confirm_shutdown");
  $("rngFanThreshold").oninput = e => { updateRangePct(e.target); $("lblFanVal").textContent = `${e.target.value} \u00b0C`; };
  $("btnApplyFan").onclick = async () => {
    const v = String($("rngFanThreshold").value || 70);
    const r = await ipc("goldhen_config_save", { values: { fan_threshold: v } });
    toast(r.ok ? "ok" : "err", r.ok ? `${t("gh_cfg_saved")} (${v} C)` : r.error);
  };
  $("btnCheckBlocker").onclick = async () => {
    const r = await ipc("update_blocker_check");
    if (r.ok) $("updateBlockerLbl").textContent = `${r.data.blocked ? t("ub_active") : t("ub_inactive")} (${r.data.note})`;
    else toast("err", r.error);
  };
  $("btnInstallBlocker").onclick = async () => {
    const r = await ipc("update_blocker_install");
    if (r.ok) { $("updateBlockerLbl").textContent = t("ub_active"); toast("ok", t("ub_installed")); }
    else toast("err", r.error);
  };

  // GoldHEN Releases & Hub
  $("btnGhRefresh").onclick = loadGoldhenReleases;
  if ($("btnGhImport")) $("btnGhImport").onclick = () => ipc("pick_files", { mode: "goldhen" });
  $("btnGhKofi").onclick = () => ipc("open_external", { url: "https://ko-fi.com/sistro/shop" });
  $("btnGhRepo").onclick = () => ipc("open_external", { url: "https://github.com/GoldHEN/GoldHEN/releases" });
  $("btnGhFilterAll").onclick = () => { goldhenFilterMyFw = false; $("btnGhFilterAll").classList.add("active-toggle"); $("btnGhFilterMyFw").classList.remove("active-toggle"); renderGoldhenTable(); };
  $("btnGhFilterMyFw").onclick = () => { goldhenFilterMyFw = true; $("btnGhFilterMyFw").classList.add("active-toggle"); $("btnGhFilterAll").classList.remove("active-toggle"); renderGoldhenTable(); };
  $("ghRepoSearch").oninput = debounce(renderGhRepo, 120);
  $("btnGhRepoLoad").onclick = () => loadGhRepo(true);
  [["btnGhKindAll", "all"], ["btnGhKindPatch", "patch"], ["btnGhKindCheat", "cheat"]].forEach(([id, k]) => {
    $(id).onclick = () => {
      ghRepoKind = k;
      ["btnGhKindAll", "btnGhKindPatch", "btnGhKindCheat"].forEach(x => $(x).classList.toggle("active-toggle", x === id));
      if (ghRepoCache.length > 0 && (ghRepoLoadedKind === "all" || ghRepoLoadedKind === ghRepoKind)) renderGhRepo();
      else loadGhRepo(false);
    };
  });
  $("btnGhCfgLoad").onclick = () => loadGhConfig(true);
  $("btnGhCfgSave").onclick = async () => {
    const values = {};
    document.querySelectorAll(".gh-cfg-chk").forEach(ch => { values[ch.dataset.cfgk] = ch.checked ? "1" : "0"; });
    const r = await ipc("goldhen_config_save", { values });
    toast(r.ok ? "ok" : "err", r.ok ? t("gh_cfg_saved") : r.error);
  };
  $("btnGhPlgLoad").onclick = () => loadGhPlugins(true);
  $("btnGhPlgSave").onclick = async () => {
    const r = await ipc("goldhen_plugins_ini_save", { raw: $("ghPluginsIniText").value });
    toast(r.ok ? "ok" : "err", r.ok ? t("gh_plg_saved") : r.error);
  };
  if ($("btnStormBgRefresh")) $("btnStormBgRefresh").onclick = loadStormBgDaemonStatus;
  if ($("btnStormBgInstall")) $("btnStormBgInstall").onclick = async () => {
    const section = stormBgSection || "NPXS20001";
    await runGuardedAction("stormBg:install", async () => {
      const r = await ipc("storm_bg_daemon_install", { section });
      toast(r.ok ? "ok" : "err", r.ok ? t("gh_storm_bg_enabled") : r.error);
      await loadStormBgDaemonStatus();
      if (r.ok) {
        const iniRes = await ipc("goldhen_plugins_ini_read");
        if (iniRes.ok && iniRes.data && $("ghPluginsIniText")) {
          $("ghPluginsIniText").value = iniRes.data.raw || "";
          ghPluginsIniLoaded = true;
        }
      }
    });
  };
  if ($("btnStormBgToggle")) $("btnStormBgToggle").onclick = async () => {
    const section = stormBgSection || "NPXS20001";
    const nextEnabled = !stormBgEnabled;
    await runGuardedAction("stormBg:toggle", async () => {
      const r = await ipc("storm_bg_daemon_toggle", { enabled: nextEnabled, section });
      toast(r.ok ? "ok" : "err", r.ok ? t(nextEnabled ? "gh_storm_bg_enabled" : "gh_storm_bg_disabled") : r.error);
      await loadStormBgDaemonStatus();
      if (r.ok) {
        const iniRes = await ipc("goldhen_plugins_ini_read");
        if (iniRes.ok && iniRes.data && $("ghPluginsIniText")) {
          $("ghPluginsIniText").value = iniRes.data.raw || "";
          ghPluginsIniLoaded = true;
        }
      }
    });
  };
  if ($("btnStormBgPick")) $("btnStormBgPick").onclick = async () => {
    const curSec = stormBgSection || "NPXS20001";
    const installPickedPrx = async localPath => {
      if (!localPath) return;
      const r = await ipc("storm_bg_daemon_install", { section: curSec, localPath, path: localPath });
      toast(r.ok ? "ok" : "err", r.ok ? t("gh_storm_bg_enabled") : r.error);
      if (r.ok) {
        closeModal();
        await loadStormBgDaemonStatus();
        const iniRes = await ipc("goldhen_plugins_ini_read");
        if (iniRes.ok && iniRes.data && $("ghPluginsIniText")) {
          $("ghPluginsIniText").value = iniRes.data.raw || "";
          ghPluginsIniLoaded = true;
        }
      }
    };
    if (state.platform !== "android") {
      const pickRes = await ipc("storm_bg_daemon_pick");
      if (pickRes.ok) {
        const picked = pickRes.data && pickRes.data.path;
        if (picked) await installPickedPrx(picked);
        return;
      }
    }
    openModal(t("gh_storm_bg_pick"), `
      <div class="muted" style="font-size:11.4px;margin-bottom:6px">${esc(t("gh_storm_bg_desc"))}</div>
      <input class="input mono" id="stormBgLocalPrxInput" placeholder="C:\\path\\to\\storm_bg_daemon.prx"/>
    `, [
      { label: t("cancel"), onClick: closeModal },
      { label: t("gh_storm_bg_install"), cls: "primary", onClick: async () => {
        const localPath = ($("stormBgLocalPrxInput") && $("stormBgLocalPrxInput").value || "").trim();
        await installPickedPrx(localPath);
      } },
    ]);
  };

  // Klog & Error Decoder
  $("btnKlogStart").onclick = async () => {
    const r = await ipc("klog_start");
    toast(r.ok ? "ok" : "err", r.ok ? t("klog_running") : r.error);
  };
  $("btnKlogStop").onclick = async () => { await ipc("klog_stop"); toast("ok", t("klog_stopped")); };
  $("btnKlogClear").onclick = () => { klogLines = []; renderKlog(); };
  $("btnKlogCopy").onclick = async () => {
    await ipc("copy_text", { text: $("klogPre").textContent || "" });
    toast("ok", t("copied_ok"));
  };
  document.querySelectorAll("#klogFilters [data-kf]").forEach(b => b.onclick = () => {
    klogFilter = b.dataset.kf;
    document.querySelectorAll("#klogFilters [data-kf]").forEach(x => x.classList.toggle("active-toggle", x === b));
    renderKlog();
  });
  $("btnErrLookup").onclick = async () => {
    const code = $("errLookupInput").value.trim();
    const box = $("errDecodedCard");
    const r = await ipc("decode_error", { code });
    box.classList.remove("hidden");
    const info = r.ok && r.data ? r.data.match : null;
    if (!info) { box.innerHTML = `<span class="muted">${esc(t("err_unknown"))}: <b class="mono">${esc(code)}</b></span>`; return; }
    box.innerHTML = `<b>${esc(info.code)} (${esc(info.category)}) - ${esc(info.title)}</b><div class="muted" style="font-size:11.6px;margin-top:3px">${esc(info.cause)}</div><div style="color:var(--ok);font-size:11.6px;margin-top:3px">${esc(info.fix)}</div>`;
  };

  // DB Backup & Restore
  $("btnDbBackup").onclick = async () => {
    const r = await ipc("db_backup");
    if (r.ok) { $("dbStatus").textContent = `${t("db_backed_up")} ${r.data.dir} (${(r.data.files || []).join(", ")})`; toast("ok", t("db_backed_up")); }
    else toast("err", r.error);
  };
  $("btnDbRestore").onclick = () => ipc("pick_folder", { target: "dbRestore" });

  // Dual FTP
  $("btnLocalUp").onclick = () => {
    const parent = localCurrentPath.replace(/[\\/][^\\/]+[\\/]?$/, "");
    loadLocalFs(parent || (localCurrentPath.startsWith("/") ? "/" : localCurrentPath));
  };
  $("btnLocalGo").onclick = () => loadLocalFs($("localPathInput").value.trim());
  $("btnLocalToQueue").onclick = () => {
    const pkgs = localEntriesCache.filter(e => !e.isDir && e.name.toLowerCase().endsWith(".pkg")).map(e => e.path);
    if (!pkgs.length) { toast("err", t("msg_no_results")); return; }
    ipc("add_paths", { paths: pkgs });
    switchPage("sender");
  };
  document.querySelectorAll("[data-ftp]").forEach(b => b.onclick = () => loadFtp(b.dataset.ftp));
  $("btnFtpUp").onclick = () => {
    const p = remoteCurrentPath.replace(/\/$/, "").replace(/\/[^/]+$/, "") || "/";
    loadFtp(p.endsWith("/") ? p : `${p}/`);
  };
  $("btnFtpGo").onclick = () => loadFtp($("ftpPathInput").value.trim());
  if ($("ftpSearchInput")) {
    $("ftpSearchInput").oninput = debounce(e => {
      ftpFilterQuery = e.target.value || "";
      renderRemoteFtpTable();
    }, 120);
    $("ftpSearchInput").onkeydown = e => {
      if (e.key === "Enter" && $("btnFtpSearch")) $("btnFtpSearch").click();
    };
  }
  $("btnFtpSearch").onclick = async () => {
    const pat = $("ftpSearchInput").value.trim();
    if (!pat) {
      ftpFilterQuery = "";
      renderRemoteFtpTable();
      return;
    }
    const r = await ipc("ftp_search", { path: remoteCurrentPath, pattern: pat });
    toast(r.ok ? "ok" : "err", r.ok ? `${t("msg_hits")} ${(r.data || []).length}` : r.error);
  };
  $("btnFtpMkdir").onclick = () => promptFtpMkdir("remote");
  if ($("btnLocalMkdir")) $("btnLocalMkdir").onclick = () => promptFtpMkdir("local");
  if ($("btnLocalCut")) $("btnLocalCut").onclick = () => setFtpClipboard("cut", "local");
  if ($("btnLocalCopy")) $("btnLocalCopy").onclick = () => setFtpClipboard("copy", "local");
  if ($("btnLocalPaste")) $("btnLocalPaste").onclick = () => pasteFtpClipboard("local");
  if ($("btnLocalRename")) $("btnLocalRename").onclick = () => promptFtpRename("local");
  if ($("btnLocalMove")) $("btnLocalMove").onclick = () => promptFtpMove("local");
  if ($("btnLocalDelete")) $("btnLocalDelete").onclick = () => promptFtpDelete("local");
  if ($("btnLocalUploadSel")) $("btnLocalUploadSel").onclick = () => transferSelectedFtp("local");
  if ($("btnLocalRefresh")) $("btnLocalRefresh").onclick = () => loadLocalFs(localCurrentPath);
  if ($("btnFtpCut")) $("btnFtpCut").onclick = () => setFtpClipboard("cut", "remote");
  if ($("btnFtpCopy")) $("btnFtpCopy").onclick = () => setFtpClipboard("copy", "remote");
  if ($("btnFtpPaste")) $("btnFtpPaste").onclick = () => pasteFtpClipboard("remote");
  if ($("btnFtpRename")) $("btnFtpRename").onclick = () => promptFtpRename("remote");
  if ($("btnFtpMove")) $("btnFtpMove").onclick = () => promptFtpMove("remote");
  if ($("btnFtpDelete")) $("btnFtpDelete").onclick = () => promptFtpDelete("remote");
  if ($("btnFtpDownloadSel")) $("btnFtpDownloadSel").onclick = () => transferSelectedFtp("remote");
  if ($("btnFtpRefresh")) $("btnFtpRefresh").onclick = () => loadFtp(remoteCurrentPath);

  // Dedicated capture-phase context menu on FTP Explorer (overrides generic StormSiteShield table menu!)
  const ftpPageEl = $("page-ftp");
  if (ftpPageEl) {
    ftpPageEl.addEventListener("contextmenu", e => {
      const localPane = e.target.closest("#localFtpPane");
      const remotePane = e.target.closest("#remoteFtpPane");
      if (!localPane && !remotePane) return;
      const pane = localPane ? "local" : "remote";
      const row = e.target.closest("tr[data-fpath]");
      let entry = null;
      if (row) {
        const fp = row.dataset.fpath;
        entry = pane === "local"
          ? localEntriesCache.find(x => x.path === fp)
          : remoteEntriesCache.find(x => x.path === fp);
      }
      showFtpContextMenu(e, pane, entry || null);
    }, true);
    document.addEventListener("mousedown", e => {
      if (ftpCtxEl && !ftpCtxEl.contains(e.target)) closeFtpCtxMenu();
    }, true);
    document.addEventListener("keydown", e => {
      if (e.key === "Escape" && ftpCtxEl) { closeFtpCtxMenu(); e.stopPropagation(); return; }
      if (activePage !== "ftp") return;
      const el = document.activeElement;
      const tag = (el && el.tagName) || "";
      if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || (el && el.isContentEditable)) return;
      if ($("modalBackdrop") && !$("modalBackdrop").classList.contains("hidden")) return;
      if (e.key === "F2") { e.preventDefault(); promptFtpRename(ftpActivePane); }
      else if (e.key === "F5") { e.preventDefault(); ftpActivePane === "local" ? loadLocalFs(localCurrentPath) : loadFtp(remoteCurrentPath); }
      else if (e.key === "F7") { e.preventDefault(); promptFtpMkdir(ftpActivePane); }
      else if (e.key === "Delete") { e.preventDefault(); promptFtpDelete(ftpActivePane); }
      else if (e.key === "Backspace") {
        e.preventDefault();
        if (ftpActivePane === "local" && $("btnLocalUp")) $("btnLocalUp").click();
        else if (ftpActivePane === "remote" && $("btnFtpUp")) $("btnFtpUp").click();
      } else if (e.key === "Enter") {
        const sel = getSelectedFtpItems(ftpActivePane);
        if (sel.length === 1) {
          if (sel[0].isDir) {
            e.preventDefault();
            ftpActivePane === "local" ? loadLocalFs(sel[0].path) : loadFtp(sel[0].path);
          } else if (/\.(png|jpe?g|webp|gif|bmp)$/i.test(sel[0].name)) {
            e.preventDefault();
            previewImage(sel[0].path, ftpActivePane === "remote");
          }
        }
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "x") {
        e.preventDefault(); setFtpClipboard("cut", ftpActivePane);
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "c") {
        e.preventDefault(); setFtpClipboard("copy", ftpActivePane);
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "v") {
        e.preventDefault(); pasteFtpClipboard(ftpActivePane);
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "a") {
        e.preventDefault();
        if (ftpActivePane === "local") {
          localSelectedPaths = new Set(localEntriesCache.map(x => x.path));
        } else {
          const q = ftpFilterQuery.trim().toLowerCase();
          const list = q ? remoteEntriesCache.filter(x => String(x.name || "").toLowerCase().includes(q)) : remoteEntriesCache;
          remoteSelectedPaths = new Set(list.map(x => x.path));
        }
        syncFtpRowSelectionClasses(ftpActivePane);
      }
    });
    const bindDropZone = (wrapId, targetPane) => {
      const w = $(wrapId);
      if (!w) return;
      w.addEventListener("dragover", e => {
        if (!e.dataTransfer.types.includes("application/x-storm-ftp")) return;
        e.preventDefault();
        w.classList.add("ftp-drag-over");
      });
      w.addEventListener("dragleave", () => w.classList.remove("ftp-drag-over"));
      w.addEventListener("drop", async e => {
        w.classList.remove("ftp-drag-over");
        const raw = e.dataTransfer.getData("application/x-storm-ftp");
        if (!raw) return;
        e.preventDefault();
        try {
          const payload = JSON.parse(raw);
          if (!payload || !Array.isArray(payload.items) || payload.pane === targetPane) return;
          const direction = payload.pane === "local" ? "upload" : "download";
          const destDir = targetPane === "remote" ? remoteCurrentPath : localCurrentPath;
          const r = await ipc("ftp_batch_transfer", { direction, items: payload.items, destDir });
          toast(r.ok ? "ok" : "err", r.ok ? `${direction === "upload" ? "-> PS4" : "<- ПК"}: ${r.data.count}` : r.error);
          if (r.ok) targetPane === "remote" ? loadFtp(remoteCurrentPath) : loadLocalFs(localCurrentPath);
        } catch (err) { console.debug("[FTP:drop]", err); }
      });
    };
    bindDropZone("localFtpDropWrap", "local");
    bindDropZone("remoteFtpDropWrap", "remote");
  }

  // Backport, Extract/Build/Modify, Remarry, Keystone, USB & Full Interactive SFO Editor
  async function refreshBpToolsStatus() {
    const bar = $("bpToolsBar");
    if (!bar) return;
    const r = await ipc("tools_status");
    if (!r.ok || !Array.isArray(r.data)) return;
    bar.innerHTML = r.data.map(tinfo => `<span class="badge xs ${tinfo.available ? "ok" : "err"} mono" data-storm-tip="${esc(tinfo.path || tinfo.role)}">${esc(tinfo.name.replace(/\.exe$/i, ""))}</span>`).join("");
  }
  if ($("btnBpToolsRefresh")) $("btnBpToolsRefresh").onclick = refreshBpToolsStatus;
  if ($("btnPkgExtractFull")) $("btnPkgExtractFull").onclick = async () => {
    const p = $("bpPkgPath").value.trim();
    if (!p) { toast("err", t("msg_select_pkg")); return; }
    if ($("pkgExtractStatus")) $("pkgExtractStatus").textContent = "Извлечение PKG...";
    const r = await ipc("pkg_extract_full", { path: p, passcode: $("bpPasscode").value.trim() });
    if ($("pkgExtractStatus")) $("pkgExtractStatus").textContent = r.ok ? `Готово: ${r.data.outputDir} (${r.data.fileCount} файлов)` : r.error;
    toast(r.ok ? "ok" : "err", r.ok ? `Извлечено ${r.data.fileCount} файлов` : r.error);
  };
  if ($("btnPkgExtractAssets")) $("btnPkgExtractAssets").onclick = async () => {
    const p = $("bpPkgPath").value.trim();
    if (!p) { toast("err", t("msg_select_pkg")); return; }
    const r = await ipc("pkg_extract_assets", { path: p });
    if ($("pkgExtractStatus")) $("pkgExtractStatus").textContent = r.ok ? `${r.data.outputDir}: ${(r.data.files || []).join(", ")}` : r.error;
    toast(r.ok ? "ok" : "err", r.ok ? `Извлечено: ${(r.data.files || []).length}` : r.error);
  };
  if ($("btnPkgListEntries")) $("btnPkgListEntries").onclick = async () => {
    const p = $("bpPkgPath").value.trim();
    if (!p) { toast("err", t("msg_select_pkg")); return; }
    const r = await ipc("pkg_list_entries", { path: p, passcode: $("bpPasscode").value.trim() });
    const box = $("pkgEntriesWrap");
    if (!box) return;
    box.classList.remove("hidden");
    if (!r.ok) { box.innerHTML = `<div style="color:var(--err)">${esc(r.error)}</div>`; return; }
    const rows = Array.isArray(r.data) ? r.data : [];
    box.innerHTML = `<table class="data-table"><thead><tr><th class="col-title">Файл / Запись</th><th style="width:76px">ID</th><th style="width:86px">Размер</th></tr></thead><tbody>${rows.map(it => `<tr><td class="col-title mono" style="font-size:11px">${esc(it.name)}${it.encrypted ? ' <span class="badge xs err">ENC</span>' : ""}</td><td class="c-center mono">${esc(it.id)}</td><td class="c-center mono">${it.size ? fmtBytes(it.size) : "-"}</td></tr>`).join("")}</tbody></table>`;
    if ($("pkgExtractStatus")) $("pkgExtractStatus").textContent = `Записей: ${rows.length}`;
  };
  if ($("btnUnfself")) $("btnUnfself").onclick = () => ipc("pick_files", { mode: "elf" });
  if ($("btnPkgBuildPickSrc")) $("btnPkgBuildPickSrc").onclick = () => ipc("pick_folder", { target: "pkgBuildSrc" });
  if ($("btnPkgAssetPick")) $("btnPkgAssetPick").onclick = () => ipc("pick_files", { mode: "asset" });
  if ($("btnPkgBuildRun")) $("btnPkgBuildRun").onclick = async () => {
    const srcDir = ($("pkgBuildSrcDir") && $("pkgBuildSrcDir").value.trim()) || "";
    if (!srcDir) { toast("err", "Выберите папку с исходниками"); return; }
    if ($("pkgBuildStatus")) $("pkgBuildStatus").textContent = "Сборка PKG...";
    const r = await ipc("pkg_build_from_dir", {
      srcDir,
      contentId: ($("pkgBuildCid") && $("pkgBuildCid").value.trim()) || "",
      pkgType: ($("pkgBuildType") && $("pkgBuildType").value) || "gd",
      passcode: $("bpPasscode").value.trim(),
    });
    if ($("pkgBuildStatus")) $("pkgBuildStatus").textContent = r.ok ? `Готово: ${r.data.outputPath}` : r.error;
    toast(r.ok ? "ok" : "err", r.ok ? `PKG собран: ${r.data.outputPath}` : r.error);
  };
  if ($("btnPkgAssetReplace")) $("btnPkgAssetReplace").onclick = async () => {
    const pkgPath = $("bpPkgPath").value.trim();
    const assetPath = ($("pkgAssetPath") && $("pkgAssetPath").value.trim()) || "";
    const entryName = ($("pkgAssetSlot") && $("pkgAssetSlot").value.trim()) || "";
    if (!pkgPath || !assetPath || !entryName) { toast("err", "Укажите PKG, файл замены и путь внутри PKG"); return; }
    if ($("pkgBuildStatus")) $("pkgBuildStatus").textContent = "Внедрение файла в PKG...";
    const r = await ipc("pkg_replace_asset", { pkgPath, entryName, assetPath, passcode: $("bpPasscode").value.trim() });
    if ($("pkgBuildStatus")) $("pkgBuildStatus").textContent = r.ok ? `Готово: ${r.data.outputPath}` : r.error;
    toast(r.ok ? "ok" : "err", r.ok ? "Файл внедрен в PKG" : r.error);
  };
  function startBpProgress() {
    bpStartTs = Date.now();
    const wrap = $("bpProgressWrap");
    if (wrap) wrap.classList.remove("hidden");
    if ($("bpPostActions")) { $("bpPostActions").classList.add("hidden"); $("bpPostActions").innerHTML = ""; }
    if ($("bpProgFill")) $("bpProgFill").style.width = "5%";
    if ($("bpProgStage")) $("bpProgStage").textContent = t("bp_stage_extracting");
    if (bpTimer) clearInterval(bpTimer);
    bpTimer = setInterval(() => {
      const sec = Math.max(0, Math.floor((Date.now() - bpStartTs) / 1000));
      if ($("bpProgElapsed")) $("bpProgElapsed").textContent = `${sec}s`;
    }, 500);
  }
  function stopBpProgress(ok, outputs = []) {
    if (bpTimer) { clearInterval(bpTimer); bpTimer = null; }
    if ($("bpProgFill")) $("bpProgFill").style.width = ok ? "100%" : "0%";
    if ($("bpProgStage")) $("bpProgStage").textContent = ok ? t("bp_stage_done") : t("st_ERROR");
    const box = $("bpPostActions");
    if (box && ok && outputs.length) {
      box.classList.remove("hidden");
      box.innerHTML = `<button class="btn xs primary" id="bpBtnQueue">${esc(t("bp_add_to_queue"))}</button><button class="btn xs" id="bpBtnFolder">${esc(t("tip_folder"))}</button>`;
      $("bpBtnQueue").onclick = () => { ipc("add_paths", { paths: outputs }); switchPage("sender"); };
      $("bpBtnFolder").onclick = () => ipc("show_in_folder", { path: outputs[0] });
    }
  }
  function renderSfoEditorRows() {
    const wrap = $("sfoEditTableWrap");
    if (!wrap) return;
    wrap.innerHTML = `<table class="sfo-edit-table"><thead><tr><th>${esc(t("sfo_key"))}</th><th>${esc(t("sfo_val"))}</th><th class="sfo-del-col">Тип</th><th class="sfo-del-col"></th></tr></thead><tbody>${sfoCurrentEntries.map((row, i) => `<tr><td class="col-title mono"><b>${esc(row.key)}</b></td><td><input class="input sfo-field" data-sfoi="${i}" data-sfok="${esc(row.key)}" value="${esc(row.value)}"/></td><td class="c-center mono">${row.isInt ? "INT" : "STR"}</td><td class="c-center"><button type="button" class="icon-btn xs del" data-sfodel="${i}">${SVG.x}</button></td></tr>`).join("")}</tbody></table>`;
    wrap.querySelectorAll(".sfo-field").forEach(inp => inp.oninput = () => {
      const idx = Number(inp.dataset.sfoi);
      if (sfoCurrentEntries[idx]) sfoCurrentEntries[idx].value = inp.value;
    });
    wrap.querySelectorAll("[data-sfodel]").forEach(btn => btn.onclick = () => {
      const idx = Number(btn.dataset.sfodel);
      sfoCurrentEntries.splice(idx, 1);
      renderSfoEditorRows();
    });
  }
  function renderSfoEditor(path, meta, entries = null, kind = "pkg") {
    sfoCurrentPath = path;
    sfoCurrentKind = kind || (String(path || "").toLowerCase().endsWith(".sfo") ? "sfo" : "pkg");
    if (Array.isArray(entries) && entries.length) {
      sfoCurrentEntries = entries.map(x => ({ key: String(x.key || ""), value: String(x.value ?? ""), isInt: !!x.isInt }));
    } else if (meta) {
      sfoCurrentEntries = [
        { key: "TITLE", value: meta.title || "", isInt: false },
        { key: "TITLE_ID", value: meta.titleId || "", isInt: false },
        { key: "APP_VER", value: meta.appVer || meta.version || "", isInt: false },
        { key: "VERSION", value: meta.version || "", isInt: false },
        { key: "MIN_FW", value: meta.minFw || "", isInt: false },
        { key: "SDK_VER", value: meta.sdkVer || "", isInt: false },
        { key: "CATEGORY", value: meta.sfoCategory || "", isInt: false },
      ];
    }
    renderSfoEditorRows();
    if ($("sfoOut")) {
      $("sfoOut").textContent = meta
        ? `${meta.fileName || path} | ${meta.isFpkg ? "FPKG" : "RETAIL"} | ${fmtBytes(meta.sizeBytes || 0)} | Ключей: ${sfoCurrentEntries.length}`
        : `${path} | PARAM.SFO | Ключей: ${sfoCurrentEntries.length}`;
    }
  }
  if ($("btnSfoOpenFile")) $("btnSfoOpenFile").onclick = () => ipc("pick_files", { mode: "sfoOrPkg" });
  if ($("btnSfoAddKey")) $("btnSfoAddKey").onclick = () => {
    openModal("Добавить ключ param.sfo", `
      <div class="set-field"><span class="set-label">Ключ</span><input class="input mono" id="sfoNewKey" placeholder="TITLE_01"/></div>
      <div class="set-field"><span class="set-label">Значение</span><input class="input mono" id="sfoNewVal"/></div>
      <label class="chk-pill"><input type="checkbox" id="sfoNewInt"/><span>Целое число (INT32)</span></label>
    `, [
      { label: t("cancel"), onClick: closeModal },
      { label: t("btn_add"), cls: "primary", onClick: () => {
        const k = ($("sfoNewKey") && $("sfoNewKey").value.trim()) || "";
        const v = ($("sfoNewVal") && $("sfoNewVal").value) || "";
        const isInt = !!($("sfoNewInt") && $("sfoNewInt").checked);
        if (!k) return;
        const existing = sfoCurrentEntries.find(x => x.key === k);
        if (existing) { existing.value = v; existing.isInt = isInt; }
        else sfoCurrentEntries.push({ key: k, value: v, isInt });
        renderSfoEditorRows();
        closeModal();
      } },
    ]);
  };
  if ($("btnSfoExport")) $("btnSfoExport").onclick = async () => {
    const p = sfoCurrentPath || $("bpPkgPath").value.trim();
    if (!p) { toast("err", t("msg_select_pkg")); return; }
    const r = await ipc("sfo_export_file", { path: p });
    toast(r.ok ? "ok" : "err", r.ok ? `Экспортировано: ${r.data.outputPath}` : r.error);
  };

  $("btnBpPickPkg").onclick = () => ipc("pick_files", { mode: "backportPkg" });
  if ($("btnRmPickBase")) $("btnRmPickBase").onclick = () => ipc("pick_files", { mode: "remarryBase" });
  if ($("btnRmPickUpdate")) $("btnRmPickUpdate").onclick = () => ipc("pick_files", { mode: "remarryUpdate" });
  if ($("btnBpPresetHen")) $("btnBpPresetHen").onclick = () => {
    state.settings.myBackportFirmwares = [
      "5.05", "6.72", "7.00", "7.02", "7.50", "7.51", "7.55",
      "9.00", "9.03", "9.04", "9.60",
      "10.00", "10.01", "10.50", "10.70", "10.71",
      "11.00", "11.02", "11.50", "11.52",
      "12.00", "12.02", "12.50", "12.52",
    ];
    renderSettingsControls(); ipc("save_settings", { myBackportFirmwares: state.settings.myBackportFirmwares });
  };
  if ($("btnBpPresetAll")) $("btnBpPresetAll").onclick = () => {
    state.settings.myBackportFirmwares = (state.firmwares || []).slice();
    renderSettingsControls(); ipc("save_settings", { myBackportFirmwares: state.settings.myBackportFirmwares });
  };
  if ($("btnBpPresetClear")) $("btnBpPresetClear").onclick = () => {
    state.settings.myBackportFirmwares = [];
    renderSettingsControls(); ipc("save_settings", { myBackportFirmwares: [] });
  };
  if ($("btnSfoValidate")) $("btnSfoValidate").onclick = async () => {
    const p = sfoCurrentPath || $("bpPkgPath").value.trim();
    if (!p) { toast("err", t("msg_select_pkg")); return; }
    const r = await ipc("validate_pkg_deep", { path: p });
    const box = $("sfoValidateOut");
    if (!box) return;
    box.classList.remove("hidden");
    if (r.ok) {
      const rep = r.data;
      box.innerHTML = `<div class="card" style="border-color:${rep.valid ? "var(--ok)" : "var(--err)"}"><b>${esc(rep.valid ? t("validator_ok") : t("validator_fail"))}</b> | FPKG: ${rep.isFpkg} | SFO: ${rep.sfoOk} | Digests: ${rep.digestsChecked} (fail: ${rep.digestsFailed})</div>`;
    } else box.innerHTML = `<div style="color:var(--err)">${esc(localizeError(r.error))}</div>`;
  };
  if ($("btnSfoSaveInplace")) $("btnSfoSaveInplace").onclick = async () => {
    const p = sfoCurrentPath || $("bpPkgPath").value.trim();
    if (!p) { toast("err", t("msg_select_pkg")); return; }
    if (sfoCurrentKind === "sfo" || p.toLowerCase().endsWith(".sfo")) {
      const r = await ipc("sfo_save_file", { path: p, entries: sfoCurrentEntries });
      toast(r.ok ? "ok" : "err", r.ok ? t("sfo_saved_ok") : r.error);
      return;
    }
    const updates = sfoCurrentEntries
      .filter(x => x.key && x.key !== "MIN_FW" && x.key !== "SDK_VER")
      .map(x => ({ key: x.key, value: x.value }));
    const r = await ipc("save_pkg_sfo_inplace", { path: p, updates });
    toast(r.ok ? "ok" : "err", r.ok ? t("sfo_saved_ok") : r.error);
  };
  $("btnBpExtractPass").onclick = async () => {
    const p = $("bpPkgPath").value.trim();
    if (!p) { toast("err", t("msg_select_pkg")); return; }
    const r = await ipc("extract_passcode", { path: p });
    if (r.ok) { $("bpPasscode").value = r.data.passcode; toast("ok", t("msg_passcode_ok")); }
    else toast("err", r.error);
  };
  $("btnRunBackport").onclick = async () => {
    const p = $("bpPkgPath").value.trim();
    if (!p) { toast("err", t("msg_select_pkg")); return; }
    startBpProgress();
    $("bpStatus").textContent = t("st_BACKPORTING");
    const r = await ipc("backport_pkg", { path: p, targetFw: state.settings.myFirmware || "9.00", passcode: $("bpPasscode").value.trim(), newTitle: $("bpNewTitle").value.trim() });
    stopBpProgress(r.ok, r.ok ? [r.data.outputPath] : []);
    $("bpStatus").textContent = r.ok ? `${r.data.outputPath} (ELF/SELF: ${r.data.elfPatches ?? 0})` : localizeError(r.error);
  };
  $("btnRunBackportMulti").onclick = async () => {
    const p = $("bpPkgPath").value.trim();
    const fws = state.settings.myBackportFirmwares || [];
    if (!p || !fws.length) { toast("err", t("msg_select_pkg")); return; }
    startBpProgress();
    $("bpStatus").textContent = t("st_BACKPORTING");
    const r = await ipc("backport_pkg_multi", { path: p, targetFws: fws, passcode: $("bpPasscode").value.trim(), newTitle: $("bpNewTitle").value.trim() });
    const outs = r.ok ? (r.data.results || []).map(x => x.outputPath) : [];
    stopBpProgress(r.ok, outs);
    $("bpStatus").textContent = r.ok ? `${t("msg_bp_done")} ${outs.length}` : localizeError(r.error);
  };
  $("btnRunRemarry").onclick = async () => {
    const r = await ipc("remarry_update_pkg", {
      basePath: $("rmBasePath").value.trim(),
      updatePath: $("rmUpdatePath").value.trim(),
      passcode: $("bpPasscode").value.trim(),
    });
    $("rmStatus").textContent = r.ok ? r.data.outputPath : r.error;
  };
  $("btnKsExtract").onclick = async () => {
    const p = $("rmBasePath").value.trim() || $("bpPkgPath").value.trim();
    if (!p) { toast("err", t("msg_select_pkg")); return; }
    const r = await ipc("extract_keystone", { path: p });
    $("rmStatus").textContent = r.ok ? r.data.outputPath : r.error;
  };
  $("btnKsInject").onclick = () => {
    openModal(t("ks_inject"), `
      <div class="set-field"><span class="set-label">PKG</span><div style="display:flex;gap:6px"><input class="input grow" id="ksiPkg" value="${esc($("rmBasePath").value.trim() || $("bpPkgPath").value.trim())}"/><button type="button" class="btn sm" id="btnKsiPickPkg">${esc(t("browse"))}</button></div></div>
      <div class="set-field"><span class="set-label">Keystone</span><div style="display:flex;gap:6px"><input class="input grow" id="ksiFile" placeholder="C:\\path\\keystone"/><button type="button" class="btn sm" id="btnKsiPickFile">${esc(t("browse"))}</button></div></div>
    `, [
      { label: t("cancel"), onClick: closeModal },
      { label: t("ks_inject"), cls: "primary", onClick: async () => {
        const r = await ipc("inject_keystone", { pkgPath: $("ksiPkg").value.trim(), keystonePath: $("ksiFile").value.trim() });
        toast(r.ok ? "ok" : "err", r.ok ? t("ks_present") : r.error);
        if (r.ok) closeModal();
      } },
    ]);
    if ($("btnKsiPickPkg")) $("btnKsiPickPkg").onclick = () => ipc("pick_files", { mode: "ksiPkg" });
    if ($("btnKsiPickFile")) $("btnKsiPickFile").onclick = () => ipc("pick_files", { mode: "keystone" });
  };
  $("btnUsbRefresh").onclick = refreshUsbDrives;
  $("btnUsbPrepare").onclick = async () => {
    if (!selectedUsbDrive) { toast("err", t("usb_no_drives")); return; }
    const r = await ipc("usb_prepare", { drive: selectedUsbDrive, pkgPaths: [] });
    toast(r.ok ? "ok" : "err", r.ok ? `${t("usb_prepared")} ${selectedUsbDrive}` : r.error);
    if (r.ok) refreshUsbDrives();
  };

  // Settings
  document.querySelectorAll("#settingsSubTabs .sub-tab").forEach(b => b.onclick = () => switchSettingsTab(b.dataset.stab));
  $("rngConns").oninput = e => { updateRangePct(e.target); $("lblConnsVal").textContent = e.target.value; };
  $("rngBpMaxMb").oninput = e => { updateRangePct(e.target); $("lblBpMaxMbVal").textContent = e.target.value; };
  $("rngConcurrent").oninput = e => { updateRangePct(e.target); $("lblConcurrentVal").textContent = e.target.value; };
  $("chkCloseToTray").onchange = e => ipc("save_settings", { closeToTray: e.target.checked });
  if ($("chkAutoCheckUpdates")) $("chkAutoCheckUpdates").onchange = e => ipc("save_settings", { autoCheckUpdates: e.target.checked });
  if ($("chkEcosystemSync")) $("chkEcosystemSync").onchange = e => ipc("save_settings", { ecosystemSync: e.target.checked });
  // GPU Radial Energy Ripple on velvet buttons (respects prefers-reduced-motion)
  document.addEventListener("pointerdown", e => {
    const btn = e.target && e.target.closest ? e.target.closest(".btn, .hv-btn") : null;
    if (!btn || btn.disabled) return;
    if (window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const rect = btn.getBoundingClientRect();
    const d = Math.max(rect.width, rect.height);
    const rip = document.createElement("span");
    rip.className = "hv-ripple";
    rip.style.width = `${d}px`;
    rip.style.height = `${d}px`;
    rip.style.left = `${e.clientX - rect.left - d / 2}px`;
    rip.style.top = `${e.clientY - rect.top - d / 2}px`;
    btn.appendChild(rip);
    setTimeout(() => rip.remove(), 440);
  });
  if ($("btnOpenDataDir")) $("btnOpenDataDir").onclick = () => ipc("show_in_folder", { path: state.dataDir || state.settings.downloadDir || "" });
  if ($("btnProbeStormTorrent")) $("btnProbeStormTorrent").onclick = async () => {
    await ipc("save_settings", {
      stormTorrentUrl: $("setStormTorrentUrl").value.trim(),
      stormTorrentPin: $("setStormTorrentPin").value.trim(),
      stormTorrentUser: $("setStormTorrentUser").value.trim(),
      stormTorrentPass: $("setStormTorrentPass").value,
    });
    const r = await ipc("storm_torrent_probe");
    const b = $("stProbeStatus");
    if (r.ok && r.data && r.data.online) {
      if (b) { b.textContent = `${t("st_online")} ${r.data.version}`; b.className = "badge xs ok"; }
      toast("ok", `${r.data.app} ${r.data.version}`);
    } else {
      if (b) { b.textContent = t("st_offline"); b.className = "badge xs err"; }
      toast("err", t("err_st_offline"));
    }
  };
  $("btnPickDlDir").onclick = () => ipc("pick_folder", { target: "downloads" });
  $("btnPickExDir").onclick = () => ipc("pick_folder", { target: "extract" });
  $("btnPickSavesDir").onclick = () => ipc("pick_folder", { target: "saves" });
  $("btnCheckUpdates").onclick = () => ipc("check_updates", { manual: true, mirror: state.settings.updateMirror || "github" });
  $("btnOpenSgw").onclick = () => ipc("open_external", { url: "https://stormgamesworld.ru/programs?repo=STORM_PS4_PKG_SENDER" });
  $("btnOpenGithub").onclick = () => ipc("open_external", { url: "https://github.com/ReiKatari/STORM_PS4_PKG_SENDER" });

  $("btnSaveNetSettings").onclick = async () => {
    const mp = Math.max(0, Math.min(65535, Number($("setManualPort").value || 0)));
    await ipc("save_settings", {
      manualPort: mp,
      manualFtpPort: Number($("setFtpPort").value || 2121),
      manualPayloadPort: Number($("setPayloadPort").value || 9090),
      concurrentInstalls: Number($("rngConcurrent").value || 1),
      overwriteInstalled: $("chkSetOverwrite").checked,
    });
    toast("ok", t("msg_saved"));
  };
  $("btnSaveSettings").onclick = async () => {
    await ipc("save_settings", {
      httpConnections: Number($("rngConns").value),
      autoBackportSmall: $("chkSetAutoBp").checked,
      autoDeleteAfterInstall: $("chkAutoDeleteAfter") ? $("chkAutoDeleteAfter").checked : !!state.settings.autoDeleteAfterInstall,
      autoBackportMaxMb: Number($("rngBpMaxMb").value),
      downloadDir: $("setDlDir").value.trim(),
      extractDir: $("setExDir").value.trim(),
      saveBackupDir: $("setSavesDir").value.trim(),
      rutrackerMirror: $("setRtMirror").value.trim(),
      rutrackerUseDoh: $("chkRtUseDoh") ? $("chkRtUseDoh").checked : true,
      rutrackerProxy: $("setRtProxy") ? $("setRtProxy").value.trim() : "",
      stormTorrentUrl: $("setStormTorrentUrl") ? $("setStormTorrentUrl").value.trim() : "http://127.0.0.1:18090",
      stormTorrentPin: $("setStormTorrentPin") ? $("setStormTorrentPin").value.trim() : "",
      stormTorrentUser: $("setStormTorrentUser") ? $("setStormTorrentUser").value.trim() : "",
      stormTorrentPass: $("setStormTorrentPass") ? $("setStormTorrentPass").value : "",
      stormTorrentAutoImport: $("chkStormTorrentAutoImport") ? $("chkStormTorrentAutoImport").checked : true,
      qbitUrl: $("setQbitUrl").value.trim(),
      qbitUsername: $("setQbitUser").value.trim(),
      qbitPassword: $("setQbitPass").value,
      torznabUrl: $("setTorznabUrl").value.trim(),
      torznabApiKey: $("setTorznabKey").value.trim(),
    });
    toast("ok", t("msg_saved"));
  };

  function startTelemetryTimer() {
    if (telemetryTimer) { clearInterval(telemetryTimer); telemetryTimer = null; }
    if (!document.hidden) {
      telemetryTimer = setInterval(pollTelemetry, 5000);
    }
  }

  async function pollTelemetry() {
    try {
      const r = await ipc("app_telemetry");
      if (r.ok) { telemetry = r.data; renderFooter(); if (activeSettingsTab === "about") renderAboutTab(); }
    } catch (err) {
      console.debug("[App:telemetry]", err);
    }
  }

  let esConnectedOnce = false;
  const es = new EventSource(`/api/events${TOKEN ? "?token=" + encodeURIComponent(TOKEN) : ""}`);
  es.onerror = err => {
    console.debug("[App:sseError]", err);
  };
  window.addEventListener("pagehide", () => { try { es.close(); } catch (err) { console.debug("[App:sseClose]", err); } });
  window.addEventListener("beforeunload", () => { try { es.close(); } catch (err) { console.debug("[App:sseClose]", err); } });
  es.onopen = () => {
    if (esConnectedOnce) {
      ipc("get_state").then(r => { if (r.ok) applyState(r.data); }).catch(err => {
        console.debug("[App:sseReconnectState]", err);
      });
    }
    esConnectedOnce = true;
  };
  es.onmessage = ev => {
    try {
      const msg = JSON.parse(ev.data);
      if (msg.event === "state") applyState(msg.payload);
      else if (msg.event === "toast") toast(msg.payload.kind, msg.payload.text);
      else if (msg.event === "klog_line") {
        klogLines.push(msg.payload);
        if (klogLines.length > 500) klogLines.shift();
        if (activePage === "console" && activeConsoleTab === "klog" && !klogRenderPending) {
          klogRenderPending = true;
          requestAnimationFrame(() => {
            klogRenderPending = false;
            if (activePage === "console" && activeConsoleTab === "klog") renderKlog();
          });
        }
      } else if (msg.event === "open_about") {
        switchPage("settings");
        switchSettingsTab("about");
      } else if (msg.event === "picked" && String(msg.payload).startsWith("open_tab:")) {
        const targetTab = String(msg.payload).slice("open_tab:".length).trim();
        if (targetTab) switchPage(targetTab);
      } else if (msg.event === "goldhen_updated") {
        loadGoldhenReleases();
      } else if (msg.event === "catalog_sync" && msg.payload) {
        const synSite = String(msg.payload.site || "");
        const synTotal = Number(msg.payload.total || 0);
        if (synSite === "rutracker") {
          rtIndexTotal = synTotal || rtIndexTotal;
          state.rutrackerIndexCount = rtIndexTotal;
          if (activePage === "rutracker" && !rtIsLive) {
            const q = $("rtSearchInput") ? $("rtSearchInput").value.trim() : "";
            const rusOnly = !!($("chkRtRusOnly") && $("chkRtRusOnly").checked);
            const seq = ++rtLoadSeq;
            ipc("rutracker_instant_search", { query: q, rusOnly, limit: 20000 }).then(r => {
              if (seq !== rtLoadSeq) return;
              if (r.ok && r.data) {
                rtHitsCache = r.data.hits || [];
                rtIndexTotal = Number(r.data.indexTotal || rtIndexTotal);
                rtLastQuery = q;
                rtLastRusOnly = rusOnly;
                renderRuTrackerPage();
              }
            });
          }
        } else if (activePage === "portals" && synSite === activePortal && !($("portalSearchInput") && $("portalSearchInput").value.trim())) {
          const seq = portalLoadSeq;
          ipc("portal_browse", { site: activePortal, query: "", page: 1, pageSize: getPortalPageSize(), subCat: activePortal === "pshome" ? pshomeSubCat : "" }).then(r => {
            if (seq !== portalLoadSeq || !r.ok || !r.data || !Array.isArray(r.data.games)) return;
            const fresh = [];
            r.data.games.forEach(g => {
              const key = g.url || `${g.site}:${g.id}:${g.title}`;
              if (!portalSeenUrls.has(key)) {
                portalSeenUrls.add(key);
                fresh.push(g);
              }
            });
            if (fresh.length) {
              portalGamesBuffer = fresh.concat(portalGamesBuffer);
              if (portalUiPage === 1) {
                portalPageMap[1] = portalGamesBuffer.slice(0, getPortalPageSize());
              } else {
                portalPageMap = Object.create(null);
              }
              renderPortalBufferPage();
            }
          });
        }
      } else if (msg.event === "backport_progress") {
        const pct = Number(msg.payload.percent || 0);
        const stg = String(msg.payload.stage || "");
        if ($("bpProgFill")) $("bpProgFill").style.width = `${Math.min(100, pct)}%`;
        const sk = `bp_stage_${stg}`;
        const label = window.StormI18n.t(lang(), sk);
        if ($("bpProgStage")) $("bpProgStage").textContent = label !== sk ? label : stg;
      } else if (msg.event === "confirm_exit") showExitConfirm();
      else if (msg.event === "update_checked") {
        if (msg.payload && msg.payload.hasUpdate) showUpdateModal(msg.payload);
      } else if (msg.event === "update_download") {
        const pWrap = $("updProgWrap");
        const pFill = $("updProgFill");
        const pTxt = $("updProgText");
        if (pWrap) pWrap.classList.remove("hidden");
        const pct = Math.max(0, Math.min(100, Number(msg.payload && msg.payload.percent || 0)));
        if (pFill) pFill.style.width = `${pct.toFixed(1)}%`;
        if (pTxt) pTxt.textContent = `${pct.toFixed(0)}% (${fmtBytes(msg.payload.downloaded || 0)} / ${fmtBytes(msg.payload.total || 0)})`;
      } else if (msg.event === "action" && window.StormAndroid && typeof window.StormAndroid.onAction === "function") {
        window.StormAndroid.onAction(JSON.stringify(msg.payload));
      } else if (msg.event === "picked") {
        const parts = String(msg.payload).split(":");
        const mode = parts[1], path = parts.slice(2).join(":");
        if (mode === "backportPkg") {
          $("bpPkgPath").value = path;
          ipc("sfo_load_any", { path }).then(r => {
            if (r.ok) renderSfoEditor(path, r.data.meta || null, r.data.entries || null, r.data.kind || "pkg");
            else ipc("inspect_pkg", { path }).then(r2 => { if (r2.ok) renderSfoEditor(path, r2.data); });
          });
        } else if (mode === "sfoOrPkg") {
          ipc("sfo_load_any", { path }).then(r => {
            if (r.ok) renderSfoEditor(path, r.data.meta || null, r.data.entries || null, r.data.kind || "sfo");
            else toast("err", r.error);
          });
        } else if (mode === "elf") {
          const fw = state.settings.myFirmware || "";
          ipc("elf_unfself", { path, targetFw: fw }).then(r => {
            if ($("pkgExtractStatus")) $("pkgExtractStatus").textContent = r.ok ? `ELF: ${r.data.outputPath} (патчей: ${r.data.elfPatches})` : r.error;
            toast(r.ok ? "ok" : "err", r.ok ? `SELF -> ELF готово` : r.error);
          });
        } else if (mode === "asset") {
          if ($("pkgAssetPath")) $("pkgAssetPath").value = path;
          const base = path.split(/[\\/]/).pop() || "";
          if ($("pkgAssetSlot") && base) $("pkgAssetSlot").value = base;
        } else if (mode === "pkgBuildSrc") {
          if ($("pkgBuildSrcDir")) $("pkgBuildSrcDir").value = path;
        } else if (mode === "ksiPkg") {
          if ($("ksiPkg")) $("ksiPkg").value = path;
        } else if (mode === "keystone") {
          if ($("ksiFile")) $("ksiFile").value = path;
        } else if (mode === "remarryBase") {
          if ($("rmBasePath")) $("rmBasePath").value = path;
        } else if (mode === "remarryUpdate") {
          if ($("rmUpdatePath")) $("rmUpdatePath").value = path;
        } else if (mode === "goldhen") {
          ipc("goldhen_import_archive", { tag: "", path }).then(r => {
            if (r.ok) { toast("ok", `GoldHEN ${r.data.version} SHA-256: ${String(r.data.sha256 || "").slice(0, 12)}...`); loadGoldhenReleases(); }
            else toast("err", r.error);
          });
        } else if (mode === "fpkgi") {
          $("fpkgiSourceInput").value = path;
          loadFpkgiFeed();
        } else if (mode === "dbRestore") {
          ipc("db_restore", { dir: path }).then(r => {
            if (r.ok) { $("dbStatus").textContent = `${t("db_restored")} ${(r.data.restored || []).join(", ")}`; toast("ok", t("db_restored")); }
            else toast("err", r.error);
          });
        } else if (mode === "archive") {
          ipc("extract_archive", { path, deleteAfter: false }).then(r => toast(r.ok ? "ok" : "err", r.ok ? String(r.data.files.length) : r.error));
        } else if (mode === "payload") {
          const port = Number(state.settings.manualPayloadPort || 9090);
          ipc("inject_payload", { path, port }).then(r => toast(r.ok ? "ok" : "err", r.ok ? `${r.data.bytesSent} ${t("unit_b")}` : r.error));
        } else if (mode === "backup") {
          openModal(t("restore"), `
            <input class="input" id="resUid" value="10000000" placeholder="${esc(t("uid_ps4_ph"))}"/>
            <label class="chk-pill"><input type="checkbox" id="resInjectKs"/><span>${esc(t("inject_ks_lbl"))}</span></label>
          `, [
            { label: t("cancel"), onClick: closeModal },
            { label: t("restore"), cls: "primary", onClick: async () => {
              const uid = $("resUid").value.trim();
              if (!uid) return;
              const r = await ipc("saves_restore", { backupPath: path, targetUserId: uid, injectKeystone: $("resInjectKs").checked });
              toast(r.ok ? "ok" : "err", r.ok ? `${r.data.restored} ${r.data.warning || ""}` : r.error);
              closeModal();
            } },
          ]);
        }
      }
    } catch (err) {
      console.debug("[App:sseMessage]", err);
    }
  };

  // STORM PRISM (5.0.0, Law 82 / G-UNIVERSAL-THEMED-CONTEXT-MENUS / DEF-034)
  // Universal 13-theme right-click context menu engine using flat multicolor var(--ico-*) SVGs
  const StormContextMenu = (function () {
    const ICONS = {
      get copy() { return monolithIcon("copy", 16); },
      get paste() { return monolithIcon("paste", 16); },
      get selectAll() { return monolithIcon("grid", 16); },
      get refresh() { return monolithIcon("refresh", 16); },
      get theme() { return monolithIcon("palette", 16); },
      get settings() { return monolithIcon("settings", 16); },
      get hotkeys() { return monolithIcon("hotkeys", 16); },
      get fullscreen() { return monolithIcon("fullscreen", 16); },
      get layout() { return monolithIcon("layout", 16); },
      get add() { return monolithIcon("plus", 16); },
      get send() { return monolithIcon("send", 16); },
      get table() { return monolithIcon("table", 16); },
      get stats() { return monolithIcon("chart", 16); },
      get info() { return monolithIcon("info", 16); },
      get close() { return monolithIcon("close", 16); },
      get trash() { return monolithIcon("trash", 16); },
    };

    function createContextMenu(opts) {
      const cfg = opts || {};
      const hostEl = cfg.hostEl || document.body;
      let menuEl = hostEl.querySelector(":scope > .storm-ctx-menu");
      if (!menuEl) {
        menuEl = document.createElement("div");
        menuEl.className = "storm-ctx-menu";
        menuEl.setAttribute("role", "menu");
        menuEl.setAttribute("aria-label", tr("ctx_menu_aria", "Context menu"));
        menuEl.hidden = true;
        hostEl.appendChild(menuEl);
      }
      let lastTriggerEl = null;

      function isOpen() {
        return !menuEl.hidden;
      }

      function getButtons() {
        return Array.from(menuEl.querySelectorAll("button.storm-ctx-item:not(:disabled)"));
      }

      function close() {
        if (menuEl.hidden) return;
        menuEl.hidden = true;
        menuEl.innerHTML = "";
        if (typeof cfg.onClose === "function") cfg.onClose();
        if (lastTriggerEl && typeof lastTriggerEl.focus === "function" && lastTriggerEl.isConnected) {
          try {
            lastTriggerEl.focus({ preventScroll: true });
          } catch (err) {
            console.debug("[App:StormContextMenu:focus]", err);
          }
        }
        lastTriggerEl = null;
      }

      function openAt(x, y, spec) {
        const payload = spec && Array.isArray(spec.items) ? spec : { header: "STORM PRISM", items: [] };
        menuEl.setAttribute("aria-label", tr("ctx_menu_aria", "Context menu"));
        menuEl.innerHTML = "";
        if (payload.header) {
          const hd = document.createElement("div");
          hd.className = "storm-ctx-header";
          hd.textContent = String(payload.header);
          menuEl.appendChild(hd);
        }
        for (const it of payload.items) {
          if (!it) continue;
          if (it.sep) {
            const sp = document.createElement("div");
            sp.className = "storm-ctx-sep";
            sp.setAttribute("role", "separator");
            menuEl.appendChild(sp);
            continue;
          }
          const btn = document.createElement("button");
          btn.type = "button";
          btn.className = "storm-ctx-item" + (it.danger ? " is-danger" : "");
          btn.setAttribute("role", "menuitem");
          if (it.disabled) btn.disabled = true;
          const ico = document.createElement("span");
          ico.className = "storm-ctx-ico";
          ico.innerHTML = ICONS[it.icon] || ICONS.info;
          const lbl = document.createElement("span");
          lbl.className = "storm-ctx-lbl";
          lbl.textContent = String(it.label || "");
          btn.appendChild(ico);
          btn.appendChild(lbl);
          if (it.kbd) {
            const kbd = document.createElement("span");
            kbd.className = "storm-ctx-kbd";
            kbd.textContent = String(it.kbd);
            btn.appendChild(kbd);
          }
          btn.addEventListener("click", ev => {
            ev.stopPropagation();
            close();
            if (typeof it.action === "function") {
              try {
                it.action();
              } catch (err) {
                console.debug("[App:StormContextMenu:action]", err);
              }
            }
          });
          menuEl.appendChild(btn);
        }
        menuEl.hidden = false;
        menuEl.style.left = "0px";
        menuEl.style.top = "0px";
        const r = menuEl.getBoundingClientRect();
        const vw = window.innerWidth;
        const vh = window.innerHeight;
        const clampedX = Math.max(8, Math.min(Math.round(x), Math.max(8, Math.round(vw - r.width - 8))));
        const clampedY = Math.max(8, Math.min(Math.round(y), Math.max(8, Math.round(vh - r.height - 8))));
        menuEl.style.left = clampedX + "px";
        menuEl.style.top = clampedY + "px";
        if (typeof cfg.onOpen === "function") cfg.onOpen(payload);
      }

      function handleContextMenu(e) {
        lastTriggerEl = document.activeElement;
        const resolved = typeof cfg.resolve === "function" ? cfg.resolve(e.target, e) : null;
        if (resolved && resolved.skip) return;
        if (!resolved || !Array.isArray(resolved.items) || !resolved.items.length) return;
        e.preventDefault();
        e.stopPropagation();
        const ptX = (e.clientX || e.clientY) ? e.clientX : Math.round(window.innerWidth * 0.25);
        const ptY = (e.clientX || e.clientY) ? e.clientY : Math.round(window.innerHeight * 0.25);
        openAt(ptX, ptY, resolved);
      }

      function handleKeyDown(e) {
        if (menuEl.hidden) return;
        if (e.key === "Escape") {
          e.preventDefault();
          e.stopPropagation();
          close();
          return;
        }
        const btns = getButtons();
        if (!btns.length) return;
        const idx = btns.indexOf(document.activeElement);
        if (e.key === "ArrowDown") {
          e.preventDefault();
          btns[(idx + 1 + btns.length) % btns.length].focus();
        } else if (e.key === "ArrowUp") {
          e.preventDefault();
          btns[(idx - 1 + btns.length) % btns.length].focus();
        } else if (e.key === "Home") {
          e.preventDefault();
          btns[0].focus();
        } else if (e.key === "End") {
          e.preventDefault();
          btns[btns.length - 1].focus();
        } else if (e.key === "Enter" || e.key === " ") {
          if (idx >= 0) {
            e.preventDefault();
            btns[idx].click();
          }
        }
      }

      function handleOutsidePointer(e) {
        if (!menuEl.hidden && !menuEl.contains(e.target)) close();
      }

      const listenTarget = cfg.listenTarget || document;
      listenTarget.addEventListener("contextmenu", handleContextMenu);
      document.addEventListener("mousedown", handleOutsidePointer, true);
      document.addEventListener("keydown", handleKeyDown, true);
      window.addEventListener("resize", close);
      window.addEventListener("blur", close);
      window.addEventListener("scroll", close, true);

      return {
        element: menuEl,
        isOpen,
        openAt,
        close,
        destroy: () => {
          listenTarget.removeEventListener("contextmenu", handleContextMenu);
          document.removeEventListener("mousedown", handleOutsidePointer, true);
          document.removeEventListener("keydown", handleKeyDown, true);
          window.removeEventListener("resize", close);
          window.removeEventListener("blur", close);
          window.removeEventListener("scroll", close, true);
        }
      };
    }

    return { ICONS, createContextMenu, bindUniversalContextMenus: createContextMenu };
  })();

  function cyclePrismTheme() {
    const cur = normalizeTheme(state && state.settings && state.settings.theme);
    const list = THEMES.map(t => t[0]);
    const idx = list.indexOf(cur);
    const next = list[(idx + 1 + list.length) % list.length] || "midnight";
    state.settings.theme = next;
    applyThemeSettings();
    if (activePage === "settings") renderSettingsControls();
    ipc("save_settings", { theme: next });
  }

  function resolveContextMenu(target) {
    const el = target && target.nodeType === 1 ? target : null;
    if (el && el.closest(".storm-ctx-menu")) return { skip: true };
    // Zone 1: Inputs / textareas / selects
    if (el && el.closest("input, textarea, select, [contenteditable='true']")) {
      const inp = el.closest("input, textarea, select, [contenteditable='true']");
      const writable = inp.tagName !== "SELECT" && !inp.readOnly && !inp.disabled;
      return {
        header: tr("ctx_zone_input", "Input field"),
        items: [
          { label: tr("ctx_copy_text", "Copy text"), icon: "copy", kbd: "Ctrl+C", action: () => copyToClipboard(inp.value || inp.textContent || "") },
          {
            label: tr("ctx_paste", "Paste"),
            icon: "paste",
            kbd: "Ctrl+V",
            disabled: !writable,
            action: () => {
              if (!writable || !navigator.clipboard || !navigator.clipboard.readText) return;
              navigator.clipboard.readText().then(txt => {
                if ("value" in inp && typeof txt === "string") {
                  inp.value = txt;
                  inp.dispatchEvent(new Event("input", { bubbles: true }));
                }
              }).catch(err => {
                console.debug("[App:StormContextMenu:paste]", err);
              });
            }
          },
          { label: tr("ctx_select_all", "Select all"), icon: "selectAll", kbd: "Ctrl+A", action: () => { if (typeof inp.select === "function") inp.select(); } },
          { sep: true },
          {
            label: tr("ctx_clear_field", "Clear field"),
            icon: "trash",
            danger: true,
            disabled: !writable,
            action: () => {
              if ("value" in inp) {
                inp.value = "";
                inp.dispatchEvent(new Event("input", { bubbles: true }));
              }
            }
          }
        ]
      };
    }
    // Zone 2: Tables & game cards
    if (el && el.closest("thead, th, table, .data-table, .game-card, tr[data-qid], tr[data-rtidx], tr[data-lidx], tr[data-fidx], tr[data-ghridx], tr[data-ghidx], tr[data-sidx], tr[data-atid], tr[data-pidx], tr[data-stidx]")) {
      const cell = el.closest("td, th");
      const row = el.closest("tr, .game-card");
      const cellTxt = cell ? cell.innerText.trim() : "";
      const rowTxt = row ? row.innerText.replace(/\s+/g, " ").trim() : "";
      const qRow = el.closest("tr[data-qid]");
      const lFtpRow = el.closest("tr[data-lidx]");
      const rFtpRow = el.closest("tr[data-fidx]");
      const items = [
        { label: tr("ctx_copy_cell", "Copy cell"), icon: "copy", disabled: !cellTxt, action: () => copyToClipboard(cellTxt) },
        { label: tr("ctx_copy_row", "Copy row"), icon: "table", disabled: !rowTxt, action: () => copyToClipboard(rowTxt) },
        { sep: true }
      ];
      if (qRow) {
        const qid = qRow.dataset.qid;
        items.push({
          label: tr("ctx_send_ps4", "Send to PS4"),
          icon: "send",
          action: () => {
            ensureAndroidBgService();
            ipc("send_single", { id: qid, transport: state.settings.transportMode || "auto", deleteAfter: !!state.settings.autoDeleteAfterInstall });
          }
        });
        items.push({
          label: tr("ctx_remove_item", "Remove"),
          icon: "trash",
          danger: true,
          action: () => ipc("queue_remove", { id: qid })
        });
      } else if (lFtpRow) {
        const lEntry = localEntriesCache[Number(lFtpRow.dataset.lidx)];
        if (lEntry && !lEntry.isDir) {
          items.push({
            label: tr("ctx_send_ps4", "Send to PS4"),
            icon: "send",
            action: () => {
              if (/\.pkg$/i.test(lEntry.name)) {
                ensureAndroidBgService();
                ipc("add_and_send_pkg", { path: lEntry.path, transport: state.settings.transportMode || "auto", deleteAfter: !!state.settings.autoDeleteAfterInstall });
              } else {
                const fn = lEntry.path.split(/[\\/]/).pop();
                const dst = `${remoteCurrentPath.replace(/\/$/, "")}/${fn}`;
                ipc("ftp_upload", { localPath: lEntry.path, remotePath: dst, isDir: false }).then(r2 => {
                  toast(r2.ok ? "ok" : "err", r2.ok ? `${fn} -> PS4` : r2.error);
                  if (r2.ok) loadFtp(remoteCurrentPath);
                });
              }
            }
          });
        }
      } else if (rFtpRow) {
        const delBtn = rFtpRow.querySelector("[data-fdel]");
        if (delBtn) {
          items.push({
            label: tr("ctx_remove_item", "Remove"),
            icon: "trash",
            danger: true,
            action: () => delBtn.click()
          });
        }
      } else if (row) {
        const sendTrigger = row.querySelector("[data-fp-stream], [data-rt-dl], [data-ghri], [data-gh-inj], [data-claunch]");
        if (sendTrigger) {
          items.push({
            label: tr("ctx_send_ps4", "Send to PS4"),
            icon: "send",
            action: () => sendTrigger.click()
          });
        }
      }
      items.push({ label: tr("ctx_refresh_view", "Refresh view"), icon: "refresh", kbd: "F5", action: () => refreshActiveView() });
      return {
        header: tr("ctx_zone_table", "Table"),
        items
      };
    }
    // Zone 3: Navigation / sidebar / toolbar / titlebar
    if (el && el.closest(".sidebar, .nav-item, .toolbar, .titlebar, #btnToggleSidebar, .sidebar-status-card")) {
      return {
        header: tr("ctx_zone_nav", "Navigation"),
        items: [
          { label: tr("ctx_toggle_sidebar", "Toggle sidebar"), icon: "layout", kbd: "Ctrl+B", action: () => { if ($("btnToggleSidebar")) $("btnToggleSidebar").click(); } },
          { label: tr("ctx_add_pkg", "Add PKG"), icon: "add", action: () => ipc("pick_files", { mode: "pkg" }) },
          { label: tr("ctx_open_settings", "Open settings"), icon: "settings", kbd: "Ctrl+,", action: () => { switchPage("settings"); switchSettingsTab("appearance"); } },
          { sep: true },
          { label: tr("ctx_switch_theme", "Switch theme"), icon: "theme", action: () => cyclePrismTheme() }
        ]
      };
    }
    // Zone 4: Tabs
    if (el && el.closest(".portal-tab, .sub-tab, .stab, .mob-nav-btn, [role='tab']")) {
      return {
        header: tr("ctx_zone_tab", "Tab"),
        items: [
          { label: tr("ctx_open_settings", "Open settings"), icon: "settings", kbd: "Ctrl+,", action: () => { switchPage("settings"); switchSettingsTab("appearance"); } },
          { label: tr("ctx_open_guide", "Open guide"), icon: "hotkeys", kbd: "F1", action: () => openGuidePage() },
          { sep: true },
          { label: tr("ctx_refresh_view", "Refresh view"), icon: "refresh", kbd: "F5", action: () => refreshActiveView() }
        ]
      };
    }
    // Zone 5: Settings & toggle cards
    if (el && el.closest(".hyp-switch-card, .st-toggle-card, .settings-section-card")) {
      const card = el.closest(".hyp-switch-card, .st-toggle-card, .settings-section-card") || el;
      const labelTxt = String(card.innerText || card.textContent || "").replace(/\s+/g, " ").trim().slice(0, 160);
      return {
        header: tr("ctx_zone_settings", "Settings"),
        items: [
          { label: tr("ctx_copy_text", "Copy text"), icon: "copy", disabled: !labelTxt, action: () => copyToClipboard(labelTxt) },
          { label: tr("ctx_switch_theme", "Switch theme"), icon: "theme", action: () => cyclePrismTheme() },
          { label: tr("ctx_hotkeys", "Hotkeys"), icon: "hotkeys", kbd: "F1", action: () => openHotkeyMapModal() },
          { sep: true },
          { label: tr("ctx_reset_focus", "Clear focus"), icon: "close", kbd: "Esc", action: () => { if (document.activeElement && document.activeElement.blur) document.activeElement.blur(); } }
        ]
      };
    }
    // Zone 6: About & Workspace
    const isAbout = Boolean(el && el.closest("#stab-about, #aboutSysGrid, .about-ack-card, .about-header"));
    const sel = String(window.getSelection ? window.getSelection() : "").trim();
    return {
      header: isAbout ? tr("ctx_zone_about", "About") : tr("ctx_zone_workspace", "STORM PRISM"),
      items: [
        { label: tr("ctx_copy_selection", "Copy selection"), icon: "copy", kbd: "Ctrl+C", disabled: !sel, action: () => copyToClipboard(sel) },
        { label: tr("ctx_add_pkg", "Add PKG"), icon: "add", action: () => ipc("pick_files", { mode: "pkg" }) },
        { label: tr("ctx_open_settings", "Open settings"), icon: "settings", kbd: "Ctrl+,", action: () => { switchPage("settings"); switchSettingsTab("appearance"); } },
        { sep: true },
        { label: tr("ctx_fullscreen", "Fullscreen"), icon: "fullscreen", kbd: "F11", disabled: state.platform === "android", action: () => sendWindowCmd("toggle_fullscreen") },
        { label: tr("ctx_hotkeys", "Hotkeys"), icon: "hotkeys", kbd: "F1", action: () => openHotkeyMapModal() },
        { label: tr("ctx_open_guide", "Open guide"), icon: "info", kbd: "F1", action: () => openGuidePage() }
      ]
    };
  }

  stormUniversalCtx = StormContextMenu.createContextMenu({
    hostEl: document.body,
    listenTarget: document,
    resolve: resolveContextMenu,
    onOpen: () => {
      if (window.StormModalStack && typeof window.StormModalStack.push === "function") {
        window.StormModalStack.push("storm-context-menu", () => {
          if (stormUniversalCtx && stormUniversalCtx.isOpen()) { stormUniversalCtx.close(); return true; }
          return false;
        });
      }
      syncWinMaxSnapRect(true);
    },
    onClose: () => {
      if (window.StormModalStack && typeof window.StormModalStack.remove === "function") {
        window.StormModalStack.remove("storm-context-menu");
      }
      syncWinMaxSnapRect(false);
    }
  });
  stormUniversalCtx.ICONS = StormContextMenu.ICONS;
  stormUniversalCtx.createContextMenu = StormContextMenu.createContextMenu;
  window.StormContextMenu = stormUniversalCtx;

  if (window.StormCrashShield && typeof window.StormCrashShield.install === "function") {
    window.StormCrashShield.install();
  }
  if (window.StormTooltip && typeof window.StormTooltip.bind === "function") {
    window.StormTooltip.bind(document);
  } else if (window.StormTooltip && typeof window.StormTooltip.bindDelegated === "function") {
    window.StormTooltip.bindDelegated(document);
  }
  document.addEventListener("pointerover", ev => {
    const el = ev.target && ev.target.closest ? ev.target.closest("[data-storm-tip]") : null;
    if (!el || !el.dataset.stormTip) return;
    if (window.StormTooltip && typeof window.StormTooltip.show === "function") {
      window.StormTooltip.show(el, el.dataset.stormTip);
    }
  }, { passive: true });
  document.addEventListener("pointerout", ev => {
    const el = ev.target && ev.target.closest ? ev.target.closest("[data-storm-tip]") : null;
    if (!el) return;
    if (window.StormTooltip && typeof window.StormTooltip.hide === "function") {
      window.StormTooltip.hide();
    }
  }, { passive: true });

  if (window.StormPrismIcons && typeof window.StormPrismIcons.hydrateDom === "function") {
    window.StormPrismIcons.hydrateDom(document, activeIconPack());
  }

  // STORM PRISM 5.0.0 - Law 84 / DEF-046 / DEF-049: Legal Footer, Cookie Consent (dual LS+cookie) & SiteShield
  function openLegalModal(kind) {
    const k = String(kind || "privacy").toLowerCase();
    const isCookies = k === "cookies";
    const isTerms = k === "terms";
    const title = isCookies
      ? "Политика Cookie и локального хранилища"
      : (isTerms ? "Условия использования STORM TEAM" : "Политика конфиденциальности STORM TEAM");
    const bodyText = isCookies
      ? "Приложение и локальный веб-интерфейс используют только обязательные cookie и локальное хранилище (localStorage / IndexedDB) для сохранения темы, языка, шрифта, масштаба и комплекта иконок."
      : (isTerms
        ? "Интерфейс, иконки и модули STORM PRISM разработаны STORM TEAM. Все права защищены. Копирование оформления без разрешения запрещено; загрузка, скачивание и работа с файлами доступны без ограничений."
        : "STORM PS4 PKG SENDER хранит настройки темы, языка, шрифта, масштаба, комплекта иконок и конфигурации локально на вашем устройстве. Передача персональных данных третьим лицам не выполняется.");
    const buttons = [];
    if (isCookies && stormCookieApi) {
      buttons.push({ label: "Сбросить выбор", onClick: () => { stormCookieApi.clearConsent(); closeModal(); stormCookieApi.open(); } });
    }
    buttons.push({ label: t("close"), cls: "primary", onClick: closeModal });
    openModal(title, `<div style="font-size:13.5px;line-height:1.6;padding:6px 2px">${esc(bodyText)}</div>`, buttons);
  }

  let stormCookieApi = null;
  if (window.StormCookieConsent && typeof window.StormCookieConsent.mount === "function") {
    stormCookieApi = window.StormCookieConsent.mount({
      hostEl: document.body,
      siteName: "STORM PS4 PKG SENDER",
      autoShow: false,
      onOpenLegal: openLegalModal,
    });
  }
  const legalFooterEl = $("stormLegalFooter");
  if (legalFooterEl) {
    legalFooterEl.querySelectorAll("[data-legal-action]").forEach(btn => {
      btn.addEventListener("click", () => {
        const act = btn.getAttribute("data-legal-action");
        if (act === "cookies") {
          if (stormCookieApi && typeof stormCookieApi.open === "function") stormCookieApi.open();
          else openLegalModal("cookies");
        } else {
          openLegalModal(act);
        }
      });
    });
  }
  if (window.StormSiteShield && typeof window.StormSiteShield.enable === "function") {
    window.StormSiteShield.enable({
      hostEl: document.documentElement,
      blockBulkCopy: true,
      blockSaveShortcut: false,
      blockViewSource: false,
      allowDevtools: true,
      allowAppSave: true,
    });
  }
  if (window.StormRemotePlay) {
    window.StormRemotePlay.init({
      t,
      esc,
      ipc,
      toast,
      openModal,
      closeModal,
      renderDropdown,
      updateRangePct,
      bindDoubleAction,
      monolithIcon,
      getState: () => state,
      getToken: () => TOKEN,
    });
  }
  syncAllRangePcts();
  updateSpeedMeter(0);
  ipc("get_state").then(r => {
    if (r.ok) { applyState(r.data); pollTelemetry(); }
    notifyUiReady();
  }).catch(err => {
    console.debug("[App:initGetState]", err);
    notifyUiReady();
  });
  setTimeout(notifyUiReady, 220);
  startTelemetryTimer();
})();
