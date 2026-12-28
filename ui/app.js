// STORM PS4 PKG SENDER 2.5.0 - Unified Frontend Controller (STORM HYPER VELVET 2.0.0, ASCII '-' only)
(function () {
  const qs = new URLSearchParams(location.search);
  const TOKEN = qs.get("token") || "";
  let state = {
    version: "2.5.0",
    platform: "windows",
    httpServerPort: 8899,
    isPortable: false,
    resolvedLanguage: "en",
    rutrackerIndexCount: 0,
    patchesCache: {},
    settings: {
      language: "auto", theme: "midnight", accent: "#8B5CF6", font: "Century Gothic",
      uiScale: 100, uiScaleMode: "auto", ecosystemSync: true, postQueueAction: "none", fanThresholdC: 70,
      myFirmware: "9.00", manualPort: 0, manualFtpPort: 2121,
      manualPayloadPort: 9090, overwriteInstalled: false, hidePinned: false,
      concurrentInstalls: 1, sidebarCollapsed: false, autoBackportSmall: true,
      autoBackportMaxMb: 25, groupByGame: true, tourCompleted: true,
      autoCheckUpdates: true, rutrackerUseDoh: true, rutrackerProxy: "",
      torrentClientMode: "auto", stormTorrentUrl: "http://127.0.0.1:18090",
      stormTorrentPin: "", stormTorrentUser: "", stormTorrentPass: "", stormTorrentAutoImport: true,
      hiddenColumns: [], myBackportFirmwares: ["5.05", "6.72", "9.00", "11.00"],
      updateMirror: "github", skippedVersion: "", fpkgiFeedUrls: [], consoles: [],
    },
    queue: [], pipelineJobs: [], installedApps: [], firmwares: [], logs: [], pshomeLoggedIn: false,
  };

  const DEFAULT_PAGE_SIZE = 20;
  let rtViewMode = (typeof localStorage !== "undefined" && localStorage.getItem("storm_rt_view")) || "grid";
  let stFilterPs4 = true;
  let stPollTimer = null;
  let rtSearchTimer = null;
  let rtHitsCache = [];
  let rtPage = 1;
  let rtIsLive = false;
  let rtIndexTotal = 0;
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
  let portalUiPage = 1;
  let portalRemotePage = 1;
  let portalHasMore = true;
  let portalLastQuery = "";
  let portalLoading = false;
  let portalLoadSeq = 0;
  let pshomeSubCat = "";
  let fpkgiPage = 1;
  let savesCache = [];
  let goldhenCache = [];
  let goldhenFilterMyFw = false;
  let ghRepoCache = [];
  let ghRepoKind = "all";
  let fpkgiCache = [];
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
  let modalDownOnBackdrop = false;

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
  // Canonical STORM HYPER VELVET 2.0.0 WCAG AA (>=4.5:1) deep jewel button gradients with uniform #ffffff text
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

  const SVG = {
    play: '<svg class="storm-ico" viewBox="0 0 24 24" fill="none"><polygon points="6 4 20 12 6 20 6 4" fill="var(--ico-emerald)" fill-opacity="0.32" stroke="var(--ico-emerald)" stroke-width="2" stroke-linejoin="round"/></svg>',
    pause: '<svg class="storm-ico" viewBox="0 0 24 24" fill="none"><rect x="6" y="4" width="4" height="16" rx="1" fill="var(--ico-amber)" fill-opacity="0.32" stroke="var(--ico-amber)" stroke-width="1.9"/><rect x="14" y="4" width="4" height="16" rx="1" fill="var(--ico-orange)" fill-opacity="0.32" stroke="var(--ico-orange)" stroke-width="1.9"/></svg>',
    stop: '<svg class="storm-ico" viewBox="0 0 24 24" fill="none"><rect x="6" y="6" width="12" height="12" rx="1.8" fill="var(--ico-rose)" fill-opacity="0.30" stroke="var(--ico-rose)" stroke-width="2"/></svg>',
    info: '<svg class="storm-ico" viewBox="0 0 24 24" fill="none" stroke-width="2" stroke-linecap="round"><circle cx="12" cy="12" r="9" fill="var(--ico-sky)" fill-opacity="0.20" stroke="var(--ico-sky)"/><line x1="12" y1="11" x2="12" y2="16" stroke="var(--ico-cyan)"/><circle cx="12" cy="7.5" r="0.9" fill="var(--ico-violet)" stroke="none"/></svg>',
    edit: '<svg class="storm-ico" viewBox="0 0 24 24" fill="none" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 20h9" stroke="var(--ico-sky)"/><path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4L16.5 3.5z" fill="var(--ico-amber)" fill-opacity="0.24" stroke="var(--ico-amber)"/></svg>',
    more: '<svg class="storm-ico" viewBox="0 0 24 24" fill="none"><circle cx="5" cy="12" r="1.8" fill="var(--ico-sky)"/><circle cx="12" cy="12" r="1.8" fill="var(--ico-violet)"/><circle cx="19" cy="12" r="1.8" fill="var(--ico-cyan)"/></svg>',
    x: '<svg class="storm-ico" viewBox="0 0 24 24" fill="none" stroke-width="2.1" stroke-linecap="round"><line x1="18" y1="6" x2="6" y2="18" stroke="var(--ico-rose)"/><line x1="6" y1="6" x2="18" y2="18" stroke="var(--ico-pink)"/></svg>',
    chev: '<svg class="storm-ico" viewBox="0 0 24 24" style="width:12px;height:12px" fill="none"><polyline points="9 18 15 12 9 6" stroke="var(--ico-cyan)" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/></svg>',
    dl: '<svg class="storm-ico" viewBox="0 0 24 24" fill="none" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3v12" stroke="var(--ico-emerald)"/><path d="M7 10l5 5 5-5" stroke="var(--ico-emerald)"/><path d="M5 21h14" stroke="var(--ico-cyan)"/></svg>',
  };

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

  const detectOsLangFromState = () => {
    const raw = String(state.osLanguage || state.resolvedLanguage || (typeof navigator !== "undefined" && navigator.language) || "en").toLowerCase().replace("_", "-");
    if (raw.startsWith("pt")) return "pt-BR";
    if (raw.startsWith("zh")) return "zh";
    const two = raw.split("-")[0];
    return window.StormI18n.LANGS.some(l => l.code === two) ? two : "en";
  };
  const lang = () => window.StormI18n.resolveLang(state.settings && state.settings.language, state.osLanguage || state.resolvedLanguage);
  const t = k => window.StormI18n.t(lang(), k);
  const fmtDt = raw => window.StormI18n.fmtDateTime(lang(), raw);
  const esc = s => String(s == null ? "" : s).replace(/[&<>"']/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
  const $ = id => document.getElementById(id);
  // STORM HYPER VELVET 2.0.0: All harmonized semantic/primary jewel buttons strictly use #ffffff text (WCAG AA >= 4.5:1)
  const accentFgFor = () => "#ffffff";
  const tempCls = c => c > 80 ? "temp-hot" : c >= 75 ? "temp-warn" : "temp-ok";
  const themeDef = id => THEMES.find(x => x[0] === id) || THEMES[0];

  const fmtBytes = b => {
    const n = Number(b || 0);
    if (n >= 1073741824) return (n / 1073741824).toFixed(2) + " " + t("unit_gb");
    if (n >= 1048576) return (n / 1048576).toFixed(1) + " " + t("unit_mb");
    if (n >= 1024) return (n / 1024).toFixed(0) + " " + t("unit_kb");
    return n + " " + t("unit_b");
  };
  const activeCon = () => (state.settings.consoles || []).find(c => c.id === state.settings.activeConsoleId) || (state.settings.consoles || [])[0] || null;
  const colHidden = k => (state.settings.hiddenColumns || []).includes(k);
  const catLabel = c => t(`cat_${c || "GAME"}`);
  const stLabel = s => t(`st_${s || "IDLE"}`);
  const stageLabel = s => t(`stage_${s || "queued"}`);
  const portLabel = (m, mp) => {
    const p = Number(mp || 0);
    if (p > 0) return `${p} (${t("port_manual")})`;
    if (!m || m === "auto") return t("port_auto");
    return m.toUpperCase();
  };
  const imgOrigin = () => (location.hostname === "127.0.0.1" && location.port) ? `http://localhost:${location.port}` : "";
  const proxyCover = (site, url) => {
    if (!url) return "/assets/icon_128.png";
    if (url.startsWith("/") || url.startsWith("data:")) return url;
    return `${imgOrigin()}/api/img-proxy?site=${encodeURIComponent(site || "")}&url=${encodeURIComponent(url)}&token=${encodeURIComponent(TOKEN)}`;
  };
  const rtCoverUrl = h => `${imgOrigin()}/api/title-cover?tid=${encodeURIComponent(h.titleId || "")}&title=${encodeURIComponent(h.title || "")}&token=${encodeURIComponent(TOKEN)}`;
  function getGridPageSize(gridEl, minW = 175, estH = 290, chromeH = 112) {
    if (!gridEl) return DEFAULT_PAGE_SIZE;
    const cs = getComputedStyle(gridEl);
    const padX = (parseFloat(cs.paddingLeft) || 0) + (parseFloat(cs.paddingRight) || 0);
    const w = Math.max(0, gridEl.clientWidth - padX);
    const h = gridEl.clientHeight;
    if (w < 120 || h < 120) return DEFAULT_PAGE_SIZE;
    const gap = parseFloat(cs.columnGap) || 10;
    const rowGap = parseFloat(cs.rowGap) || 10;
    const cols = Math.max(1, Math.floor((w + gap) / (minW + gap)));
    const rows = Math.max(2, Math.round((h + rowGap) / (estH + rowGap)));
    const idealCardH = Math.floor((h - (rows - 1) * rowGap) / rows);
    const coverH = Math.max(136, Math.min(212, idealCardH - chromeH));
    gridEl.style.setProperty("--grid-cover-h", `${coverH}px`);
    return Math.min(80, cols * rows);
  }
  function getTablePageSize(wrapEl, rowH = 34) {
    if (!wrapEl) return DEFAULT_PAGE_SIZE;
    const h = wrapEl.clientHeight;
    if (h < 120) return DEFAULT_PAGE_SIZE;
    return Math.min(80, Math.max(14, Math.ceil((h - 34) / rowH)));
  }
  function getRtPageSize() {
    return rtViewMode === "grid"
      ? getGridPageSize($("rtGrid"), 175, 290, 118)
      : getTablePageSize($("rtTableWrap"), 34);
  }
  function getPortalPageSize() {
    return getGridPageSize($("portalGrid"), 175, activePortal === "fpkgi" ? 298 : 268, activePortal === "fpkgi" ? 124 : 94);
  }
  function sendWindowCmd(action) {
    if (window.ipc && typeof window.ipc.postMessage === "function") {
      try {
        window.ipc.postMessage(JSON.stringify({ cmd: "window_cmd", action }));
        return;
      } catch (_) {}
    }
    ipc("window_cmd", { action });
  }
  const fwNum = s => {
    const m = String(s || "0").match(/(\d+)\.(\d+)/);
    return m ? Number(m[1]) * 100 + Number(m[2].padEnd(2, "0").slice(0, 2)) : 0;
  };
  const updateRangePct = el => {
    if (!el) return;
    const min = Number(el.min || 0), max = Number(el.max || 100), val = Number(el.value || 0);
    const pct = max > min ? ((val - min) / (max - min)) * 100 : 0;
    el.style.setProperty("--range-pct", `${pct.toFixed(1)}%`);
  };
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
    return r.json();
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
  }

  function closeModal() { $("modalBackdrop").classList.add("hidden"); }

  const backdrop = $("modalBackdrop");
  backdrop.addEventListener("pointerdown", e => { modalDownOnBackdrop = (e.target === backdrop); });
  backdrop.addEventListener("click", e => {
    if (e.target === backdrop && modalDownOnBackdrop) closeModal();
    modalDownOnBackdrop = false;
  });

  function showExitConfirm() {
    openModal("STORM PS4 PKG SENDER", `<div style="text-align:center;font-size:13.4px">${esc(t("exit_confirm"))}</div>`, [
      { label: t("cancel"), onClick: closeModal },
      { label: t("exit_btn"), cls: "danger", onClick: () => ipc("force_quit") },
    ]);
  }

  function openGuidePage() {
    switchPage("guide");
  }

  window.__stormBack = function () {
    if (window.StormTour && window.StormTour.isActive()) { window.StormTour.stop(); return true; }
    if (activePage === "remoteplay" && window.StormRemotePlay && window.StormRemotePlay.isStreaming()) {
      window.StormRemotePlay.disconnect();
      return true;
    }
    if (document.querySelector(".ss-portal")) { closeDropdownPortal(); return true; }
    if (!backdrop.classList.contains("hidden")) { closeModal(); return true; }
    if (document.querySelector(".s-dd-menu:not(.hidden)")) {
      document.querySelectorAll(".s-dd-menu").forEach(m => m.classList.add("hidden"));
      return true;
    }
    if (activePage !== "sender") { switchPage("sender"); return true; }
    showExitConfirm();
    return true;
  };
  document.addEventListener("keydown", e => {
    if (e.key === "F1") {
      if (e.target && (e.target.tagName === "INPUT" || e.target.tagName === "TEXTAREA")) return;
      e.preventDefault();
      openGuidePage();
      return;
    }
    if (e.key === "Escape") {
      if (window.StormTour && window.StormTour.isActive()) window.StormTour.stop();
      else if (document.querySelector(".ss-portal")) closeDropdownPortal();
      else if (!backdrop.classList.contains("hidden")) closeModal();
      else if (document.querySelector(".s-dd-menu:not(.hidden)")) {
        document.querySelectorAll(".s-dd-menu").forEach(m => m.classList.add("hidden"));
      }
    }
  });

  function closeDropdownPortal() {
    document.querySelectorAll(".ss-portal").forEach(el => el.remove());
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
    const cur = options.find(o => o.value === currentVal) || options[0] || { value: "", label: "-" };
    wrap.innerHTML = `<button type="button" class="storm-select-trigger"><span class="ss-trig-left">${ico}<span class="ss-trig-label">${esc(cur.label)}</span></span><svg class="ss-chev" viewBox="0 0 24 24" fill="none" stroke="var(--ico-sky)" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><polyline points="6 9 12 15 18 9"/></svg></button>`;
    const btn = wrap.querySelector(".storm-select-trigger");
    btn.onclick = e => {
      e.stopPropagation();
      closeDropdownPortal();
      const portal = document.createElement("div");
      portal.className = "ss-portal";
      const menu = document.createElement("div");
      menu.className = `ss-menu${cols === 3 ? " ss-cols-3" : ""}`;
      if (resolvedTitle) {
        const hd = document.createElement("div");
        hd.className = "ss-head";
        hd.innerHTML = `<span class="ss-head-title">${ico}<span>${esc(resolvedTitle)}</span></span>`;
        menu.appendChild(hd);
      }
      const list = document.createElement("div");
      list.className = `ss-list${cols === 3 ? " ss-cols-3" : ""}`;
      options.forEach(opt => {
        const item = document.createElement("button");
        item.type = "button";
        item.className = `ss-item ${opt.value === currentVal ? "selected" : ""}`;
        item.innerHTML = `<span class="ss-mark"></span><span>${esc(opt.label)}</span>`;
        item.onclick = ev => {
          ev.stopPropagation();
          closeDropdownPortal();
          onChange(opt.value);
        };
        list.appendChild(item);
      });
      menu.appendChild(list);
      portal.appendChild(menu);
      let downOnPortal = false;
      portal.addEventListener("pointerdown", ev => { downOnPortal = (ev.target === portal); });
      portal.addEventListener("click", ev => {
        if (ev.target === portal && downOnPortal) closeDropdownPortal();
        downOnPortal = false;
      });
      document.body.appendChild(portal);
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
        <button type="button" class="pg-btn" data-pg="1" ${canPrev ? "" : "disabled"} title="1">&laquo;</button>
        <button type="button" class="pg-btn pg-nav" data-pg="${cp - 1}" ${canPrev ? "" : "disabled"}>&lsaquo; ${esc(t("pg_prev"))}</button>
        ${pages.map(p => p === "..."
          ? `<span class="pg-ellipsis">...</span>`
          : `<button type="button" class="pg-btn ${p === cp ? "active" : ""}" data-pg="${p}">${p}</button>`
        ).join("")}
        <button type="button" class="pg-btn pg-nav" data-pg="${cp + 1}" ${canNext ? "" : "disabled"}>${nextLbl}</button>
        <button type="button" class="pg-btn" data-pg="${tp}" ${(!hasMoreRemote && cp < tp) ? "" : "disabled"} title="${tp}">&raquo;</button>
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

  // Live Appearance Preview updater (STORM HYPER VELVET 2.0.0)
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
    if (badge) {
      const prefix = t(overrides ? "prev_state_preview" : "prev_state_saved");
      badge.textContent = `${prefix}: ${td[1]} - ${String(acc).toUpperCase()} - ${fObj.label}`;
      badge.className = `preview-state-badge${overrides ? " is-hovering" : ""}`;
    }
  }

  function applyThemeSettings() {
    const s = state.settings;
    const activeLang = lang();
    const normTheme = normalizeTheme(s.theme);
    const acc = normalizeAccent(s.accent);
    const [btnTop, btnBot] = accentBtnPair(acc);
    const fObj = fontEntry(s.font);
    s.theme = normTheme;
    s.accent = acc;
    s.font = fObj.id;
    document.body.className = `theme-${normTheme.replace(/_/g, "-")}${s.sidebarCollapsed ? " sidebar-collapsed" : ""}`;
    document.documentElement.style.setProperty("--accent", acc);
    document.documentElement.style.setProperty("--accent-rgb", hexToRgb(acc));
    document.documentElement.style.setProperty("--accent-fg", "#ffffff");
    document.documentElement.style.setProperty("--s-btn-top", btnTop);
    document.documentElement.style.setProperty("--s-btn-bot", btnBot);
    document.documentElement.style.setProperty("--font-family", fObj.family);
    const effectiveScale = s.uiScaleMode === "auto" ? 100 : Number(s.uiScale || 100);
    document.documentElement.style.setProperty("--ui-scale", String(effectiveScale / 100));
    document.documentElement.lang = activeLang;
    document.documentElement.dir = window.StormI18n.isRtl(activeLang) ? "rtl" : "ltr";
    document.querySelectorAll("[data-i18n]").forEach(el => { el.textContent = t(el.dataset.i18n); });
    document.querySelectorAll("[data-i18n-ph]").forEach(el => { el.placeholder = t(el.dataset.i18nPh); });
    document.querySelectorAll("[data-i18n-title]").forEach(el => { el.title = t(el.dataset.i18nTitle); });
    $("tbVersion").textContent = state.version || "";
    $("btnToggleGroup").classList.toggle("active-toggle", groupByGame);
    $("btnSortDir").textContent = sortAsc ? "▲" : "▼";
    updateAppearancePreview(null);
    renderSidebar();
    renderFooter();
    if (activePage === "guide" && window.StormGuide) {
      window.StormGuide.render($("guideShell"), activeLang, startTour);
    }
  }

  // Sidebar with Hamburger toggle + Rich PS4 Status Card (IP, port, FW, APU/SoC temps, volumes, services)
  function renderSidebar() {
    const nav = $("sidebar");
    nav.innerHTML = "";
    NAV.forEach(item => {
      const btn = document.createElement("button");
      btn.className = `nav-item ${activePage === item.id ? "active" : ""}`;
      btn.dataset.nav = item.id;
      btn.title = t(item.key);
      btn.innerHTML = `<span class="nav-ico nav-ico-multi"><svg class="storm-ico" viewBox="0 0 24 24" fill="none" stroke="var(--ico-sky)" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${item.svg}</svg></span><span class="nav-lbl">${esc(t(item.key))}</span>`;
      btn.onclick = () => switchPage(item.id);
      nav.appendChild(btn);
    });
    const sp = document.createElement("div");
    sp.className = "nav-spacer";
    nav.appendChild(sp);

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
      ? `<div class="sidebar-status-row"><span>${esc(t("temp_apu"))} / ${esc(t("temp_soc"))}</span><b class="mono tabular"><span class="${hasCpu ? tempCls(con.cpuTempC) : ""}">${hasCpu ? con.cpuTempC + "C" : "-"}</span> / <span class="${hasSoc ? tempCls(con.socTempC) : ""}">${hasSoc ? con.socTempC + "C" : "-"}</span></b></div>`
      : "";
    const volRow = (con && Array.isArray(con.volumes) && con.volumes.length > 0)
      ? con.volumes.map(v => `<div class="sidebar-status-row"><span>${esc(String(v.name || "").includes("ext") ? t("vol_extended") : t("vol_internal"))}</span><b class="mono tabular">${esc(`${Number(v.freeGb || 0).toFixed(0)} / ${Number(v.totalGb || 0).toFixed(0)} ${t("unit_gb")}`)}</b></div>`).join("")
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
        ${!(con && Array.isArray(con.volumes) && con.volumes.length > 0) && con && con.storageTotalGb > 0 ? `<div class="sidebar-status-row"><span>${esc(t("ssc_free"))}</span><b class="mono tabular">${esc(freeStr)}</b></div>` : ""}
        ${tempRow}
        ${volRow}
        <div class="ssc-ports">
          <span class="svc-pill ${con && con.stormActive ? "on" : ""}">12813</span>
          <span class="svc-pill ${con && con.pkgflowActive ? "on" : ""}">12801</span>
          <span class="svc-pill ${con && con.rpiActive ? "on" : ""}">12800</span>
          <span class="svc-pill ${con && con.ftpActive ? "on" : ""}">FTP</span>
          <span class="svc-pill ${con && con.payloadActive ? "on" : ""}">9090</span>
        </div>
        <div class="ssc-actions">
          <button class="btn xs primary" id="sscFind">${esc(t("discover_ps4"))}</button>
          <button class="btn xs" id="sscEdit">${esc(t("configure_ps4"))}</button>
        </div>
      </div>
    `;
    nav.appendChild(footer);
    footer.querySelector("#sscFind").onclick = () => { switchPage("console"); switchConsoleTab("apps"); discoverPs4(); };
    footer.querySelector("#sscEdit").onclick = openConsoleEditModal;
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
      const total = Math.max(0.01, Number(v.totalGb || 0));
      const free = Number(v.freeGb || 0);
      const usedPct = Math.min(100, Math.max(0, ((total - free) / total) * 100));
      const lbl = String(v.name || "").includes("ext") ? t("vol_extended") : t("vol_internal");
      return `<div style="display:flex;flex-direction:column;gap:4px">
        <div style="display:flex;justify-content:space-between;font-size:11.2px"><b>${esc(lbl)} (${esc(v.path || v.name)})</b><span class="mono">${free.toFixed(1)} ${esc(t("vol_free_of"))} ${total.toFixed(1)} ${esc(t("unit_gb"))}</span></div>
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
        if (r.ok) { toast("ok", t("msg_saved")); closeModal(); }
        else toast("err", r.error);
      } },
    ]);
  }

  function renderFooter() {
    const httpPort = state.httpServerPort || telemetry.httpServerPort || 0;
    $("sbDot").className = `dot ${httpPort > 0 ? "ok" : ""}`;
    $("sbBrand").textContent = `STORM PS4 PKG SENDER ${state.version || ""}`.trim();
    $("sbEngine").textContent = `${t("ft_http")}: ${httpPort > 0 ? httpPort : "-"}`;

    const q = state.queue || [];
    const totalSz = q.reduce((s, i) => s + (i.sizeBytes || 0), 0);
    const instCnt = q.filter(i => ["installed", "same_version", "older_patch", "newer_patch"].includes(i.installedStatus)).length;
    const updCnt = q.filter(i => i.latestPatchVer && fwNum(i.latestPatchVer) > fwNum(i.version)).length;
    const bpCnt = q.filter(i => i.backportHint === "needs_backport" || i.backportHint === "auto_backport").length;
    $("sbCenter").textContent = `${q.length} PKG | ${fmtBytes(totalSz)} | ${instCnt} ${t("ft_installed_short")} | ${window.StormI18n.pluralPatches(lang(), updCnt)} | ${window.StormI18n.pluralBackports(lang(), bpCnt)}`;

    const modeLbl = (state.isPortable || telemetry.isPortable) ? t("ft_portable") : t("ft_installed");
    const ram = telemetry.ramMb ? `${t("ft_ram")}: ${telemetry.ramMb} ${t("unit_mb")}` : "";
    const thr = telemetry.cpuThreads ? `${telemetry.cpuThreads} ${t("ft_threads")}` : "";
    $("sbRight").textContent = [ram, thr, modeLbl].filter(Boolean).join(" | ");
  }

  function switchPage(pageId) {
    activePage = pageId;
    document.querySelectorAll(".page").forEach(p => p.classList.remove("active"));
    const target = $(`page-${pageId}`);
    if (target) target.classList.add("active");
    if (stPollTimer) { clearInterval(stPollTimer); stPollTimer = null; }
    renderSidebar();
    if (pageId === "rutracker") { requestAnimationFrame(() => runRuTrackerInstant()); }
    if (pageId === "portals") { requestAnimationFrame(() => loadPortal()); }
    if (pageId === "downloads") {
      loadStormTorrentState();
      stPollTimer = setInterval(loadStormTorrentState, 2000);
    }
    if (pageId === "ftp" && !localEntriesCache.length) initDualFtp();
    if (pageId === "console") {
      renderVolumesBox();
      if (activeConsoleTab === "goldhen" && !goldhenCache.length) loadGoldhenReleases();
      if (activeConsoleTab === "ghhub" && !ghRepoCache.length) loadGhHubAll();
    }
    if (pageId === "backport" && !usbDrivesCache.length) refreshUsbDrives();
    if (pageId === "remoteplay" && window.StormRemotePlay) window.StormRemotePlay.onPageShow();
    if (pageId === "guide" && window.StormGuide) window.StormGuide.render($("guideShell"), lang(), startTour);
  }

  function switchConsoleTab(tab) {
    activeConsoleTab = tab;
    document.querySelectorAll("#consoleSubTabs .sub-tab").forEach(b => b.classList.toggle("active", b.dataset.ctab === tab));
    document.querySelectorAll(".ctab-pane").forEach(p => p.classList.toggle("hidden", p.id !== `ctab-${tab}`));
    if (tab === "apps") renderVolumesBox();
    if (tab === "goldhen" && !goldhenCache.length) loadGoldhenReleases();
    if (tab === "ghhub" && !ghRepoCache.length) loadGhHubAll();
  }

  function switchSettingsTab(tab) {
    activeSettingsTab = tab;
    document.querySelectorAll("#settingsSubTabs .sub-tab").forEach(b => b.classList.toggle("active", b.dataset.stab === tab));
    document.querySelectorAll(".stab-pane").forEach(p => p.classList.toggle("hidden", p.id !== `stab-${tab}`));
    if (tab === "about") renderAboutTab();
  }

  function sortItems(items) {
    const catRank = c => ({ GAME: 0, UPDATE: 1, DLC: 2, THEME: 3 }[c] ?? 4);
    const stRank = s => ({ INSTALLING: 0, BACKPORTING: 1, QUEUED: 2, PAUSED: 3, IDLE: 4, UNCONFIRMED: 5, ALREADY_INSTALLED: 6, INSTALLED: 7, CANCELLED: 8, ERROR: 9 }[s] ?? 10);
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
    const thead = $("queueThead");
    let h = `<tr><th style="width:34px"><input type="checkbox" id="chkQueueAll"/></th>`;
    QUEUE_COLS.forEach(c => {
      if (colHidden(c.key)) return;
      const cls = c.sort ? ` class="sortable"` : "";
      const ds = c.sort ? ` data-sort="${c.sort}"` : "";
      const st = c.w ? ` style="width:${c.w}"` : "";
      const arrow = c.sort && sortField === c.sort ? (sortAsc ? " ▲" : " ▼") : "";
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
    if (langs.length > 4) out.push(`<span class="lang-pill" title="${esc(langs.join(", "))}">+${langs.length - 4}</span>`);
    if (it.proEnhanced) out.push(`<span class="lang-pill pro">PRO</span>`);
    if (it.hdrSupport) out.push(`<span class="lang-pill hdr">HDR</span>`);
    if (it.vrSupport) out.push(`<span class="lang-pill vr">VR</span>`);
    if (it.sourceKind === "split") out.push(`<span class="lang-pill src">${esc(t("src_split"))}</span>`);
    else if (it.sourceKind === "zip_store") out.push(`<span class="lang-pill src">${esc(t("src_zip"))}</span>`);
    else if (it.sourceKind === "proxy_url") out.push(`<span class="lang-pill src">${esc(t("src_url"))}</span>`);

    if (it.installedStatus === "same_version") out.push(`<span class="badge xs ok" title="PS4: ${esc(it.installedVer)}">${esc(t("adv_same"))}</span>`);
    else if (it.installedStatus === "installed") out.push(`<span class="badge xs ok" title="PS4: ${esc(it.installedVer)}">${esc(t("adv_installed"))}</span>`);
    else if (it.installedStatus === "newer_patch") out.push(`<span class="badge xs cyan" title="PS4: ${esc(it.installedVer)}">${esc(t("adv_newer"))}</span>`);
    else if (it.installedStatus === "older_patch") out.push(`<span class="badge xs amber" title="PS4: ${esc(it.installedVer)}">${esc(t("adv_older"))}</span>`);
    else if (it.installedStatus === "missing_base") out.push(`<span class="badge xs err">${esc(t("adv_no_base"))}</span>`);

    if (it.marriageStatus === "ok") out.push(`<span class="badge xs ok" title="${esc(it.marriageNote || "")}">${esc(t("marriage_ok"))}</span>`);
    else if (it.marriageStatus === "mismatch") out.push(`<span class="badge xs err clickable" data-errcode="CE-36434-0" title="${esc(it.marriageNote || "")}">${esc(t("marriage_mismatch"))}</span>`);

    if (it.backportHint === "auto_backport") out.push(`<span class="badge xs cyan">${esc(t("adv_bp_auto"))}</span>`);
    else if (it.backportHint === "needs_backport") out.push(`<span class="badge xs amber">${esc(t("adv_bp_need"))}</span>`);
    else if (it.backportHint === "backported") out.push(`<span class="badge xs ok">${esc(t("adv_bp_ready"))}</span>`);
    else if (it.backportHint === "compatible") out.push(`<span class="badge xs ok">${esc(t("adv_bp_ok"))}</span>`);

    if (it.latestPatchVer) {
      if (fwNum(it.latestPatchVer) > fwNum(it.version)) {
        out.push(`<span class="badge xs amber" title="${esc(t("adv_patch_avail"))}: ${esc(it.latestPatchVer)} (${esc(t("fw_short"))} ${esc(it.latestPatchFw || "-")})">${esc(t("adv_patch_avail"))} ${esc(it.latestPatchVer)}</span>`);
      } else {
        out.push(`<span class="badge xs ok">${esc(t("adv_patch_latest"))}</span>`);
      }
    }
    (Array.isArray(it.queueWarnings) ? it.queueWarnings : []).forEach(w => {
      out.push(`<span class="badge xs amber" title="${esc(w)}">${esc(w)}</span>`);
    });
    return out.length ? `<div class="meta-strip">${out.join("")}</div>` : "";
  }

  function statusCellHtml(it) {
    const cls = (it.status === "INSTALLED" || it.status === "ALREADY_INSTALLED") ? "ok"
      : (it.status === "ERROR" || it.status === "CANCELLED") ? "err"
      : (it.status === "INSTALLING" || it.status === "BACKPORTING") ? "cyan"
      : (it.status === "PAUSED" || it.status === "UNCONFIRMED") ? "amber" : "";
    let extra = "";
    if (it.status === "INSTALLING" || it.status === "BACKPORTING") {
      const pct = Math.min(100, Number(it.progress || 0));
      extra = `<div class="prog-track"><div class="prog-fill" style="width:${pct}%"></div></div><div class="muted mono" style="font-size:9.8px;margin-top:2px">${pct.toFixed(0)}%${it.speedMbps > 0 ? ` | ${it.speedMbps.toFixed(1)} ${t("unit_mbs")}` : ""}</div>`;
    }
    if (it.errorCode) {
      extra += `<div style="margin-top:3px"><span class="badge xs err clickable" data-errcode="${esc(it.errorCode)}" title="${esc(it.errorHint || it.message || "")}">${esc(it.errorCode)}</span></div>`;
    }
    return `<span class="badge ${cls}" title="${esc(it.message || "")}">${esc(stLabel(it.status))}</span>${extra}`;
  }

  function catBadge(cat) {
    const cls = cat === "GAME" ? "" : cat === "UPDATE" ? "cyan" : cat === "DLC" ? "amber" : "";
    return `<span class="badge ${cls}">${esc(catLabel(cat))}</span>`;
  }

  function renderFileRow(it, isChild = false) {
    const pinMark = it.pinned ? `<span class="badge xs amber">PIN</span> ` : "";
    let row = `<tr class="${isChild ? "child-row" : ""}">`;
    row += `<td class="c-center"><input type="checkbox" class="q-chk" data-id="${esc(it.id)}"/></td>`;
    if (!colHidden("cover")) row += `<td class="c-center"><img class="pkg-icon ${isChild ? "sm" : ""}" src="/api/pkg-icon/${esc(it.id)}" onerror="this.src='/assets/icon_128.png'" alt=""/></td>`;
    if (!colHidden("title")) {
      row += `<td class="${isChild ? "child-indent" : ""}">
        <div style="font-weight:700">${pinMark}${esc(it.alias || it.title)}</div>
        <div class="muted mono" style="font-size:10px">${esc(it.fileName)}</div>
        ${advisoryBadgesHtml(it)}
      </td>`;
    }
    if (!colHidden("tid")) {
      row += `<td class="c-center mono nowrap">
        <div><b>${esc(it.titleId)}</b></div>
        <div class="meta-strip" style="justify-content:center">
          <span class="lang-pill">${esc(it.region || "-")}</span>
          <span class="lang-pill ${it.isFpkg ? "fpkg" : ""}">${it.isFpkg ? "FPKG" : "RETAIL"}</span>
        </div>
      </td>`;
    }
    if (!colHidden("ver")) {
      row += `<td class="c-center mono nowrap">
        <div><b>${esc(it.appVer || it.version || "-")}</b></div>
        ${it.installedVer ? `<div class="muted" style="font-size:9.8px">PS4: ${esc(it.installedVer)}</div>` : ""}
        ${it.latestPatchVer ? `<div style="font-size:9.8px;color:var(--cyan)">Sony: ${esc(it.latestPatchVer)}</div>` : ""}
      </td>`;
    }
    if (!colHidden("cat")) row += `<td class="c-center">${catBadge(it.category)}</td>`;
    if (!colHidden("fw")) {
      row += `<td class="c-center mono nowrap">
        <div><b>${esc(it.minFw || "-")}</b></div>
        ${it.sdkVer && it.sdkVer !== it.minFw ? `<div class="muted" style="font-size:9.5px">SDK ${esc(it.sdkVer)}</div>` : ""}
      </td>`;
    }
    if (!colHidden("size")) row += `<td class="c-center mono nowrap">${fmtBytes(it.sizeBytes)}</td>`;
    if (!colHidden("status")) row += `<td class="c-center">${statusCellHtml(it)}</td>`;
    if (!colHidden("actions")) {
      row += `<td class="c-center nowrap"><div class="act-row">
        <button class="icon-btn xs play" data-start="${esc(it.id)}" title="${esc(t("tip_start"))}">${SVG.play}</button>
        <button class="icon-btn xs pause" data-pause="${esc(it.id)}" title="${esc(t("tip_pause"))}">${SVG.pause}</button>
        <button class="icon-btn xs cancel" data-cancel="${esc(it.id)}" title="${esc(t("tip_cancel"))}">${SVG.stop}</button>
        <button class="icon-btn xs info" data-info="${esc(it.id)}" title="${esc(t("tip_info"))}">${SVG.info}</button>
        <button class="icon-btn xs edit" data-rename="${esc(it.id)}" title="${esc(t("tip_rename"))}">${SVG.edit}</button>
        <button class="icon-btn xs" data-more="${esc(it.id)}" title="${esc(t("col_actions"))}">${SVG.more}</button>
        <button class="icon-btn xs del" data-rm="${esc(it.id)}" title="${esc(t("tip_remove"))}">${SVG.x}</button>
      </div></td>`;
    }
    row += `</tr>`;
    return row;
  }

  function renderQueue() {
    renderQueueHeader();
    const tb = $("queueTbody");
    const rawQ = state.queue || [];
    const totalSz = rawQ.reduce((s, i) => s + (i.sizeBytes || 0), 0);
    const activeSpeed = rawQ.reduce((s, i) => s + (i.status === "INSTALLING" ? Number(i.speedMbps || 0) : 0), 0);
    if (activeSpeed > 0) {
      speedHistory.push(activeSpeed);
      if (speedHistory.length > 32) speedHistory.shift();
    }
    const hint = $("chartEmptyHint");
    if (hint) hint.classList.toggle("hidden", speedHistory.some(v => v > 0));

    $("statQueueCount").textContent = rawQ.length;
    $("statQueueSize").textContent = fmtBytes(totalSz);
    $("statSpeed").textContent = `${activeSpeed.toFixed(activeSpeed > 0 ? 1 : 0)} ${t("unit_mbs")}`;

    const con = activeCon();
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
          : sorted.every(x => x.status === "INSTALLED" || x.status === "ALREADY_INSTALLED") ? "INSTALLED"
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
        if (!colHidden("cover")) html += `<td class="c-center"><img class="pkg-icon" src="/api/pkg-icon/${esc(g.base.id)}" onerror="this.src='/assets/icon_128.png'" alt=""/></td>`;
        if (!colHidden("title")) html += `<td><div style="display:flex;align-items:center;gap:7px;flex-wrap:wrap"><span>${esc(g.base.alias || g.base.title)}</span><span class="badge">${esc(cntText)}</span>${g.base.hasRus ? '<span class="lang-pill rus">RUS</span>' : ""}${g.base.proEnhanced ? '<span class="lang-pill pro">PRO</span>' : ""}${g.base.hdrSupport ? '<span class="lang-pill hdr">HDR</span>' : ""}</div></td>`;
        if (!colHidden("tid")) html += `<td class="c-center mono nowrap">${esc(g.tid)}</td>`;
        if (!colHidden("ver")) html += `<td class="c-center mono nowrap">${esc(g.base.appVer || g.base.version || "-")}</td>`;
        if (!colHidden("cat")) html += `<td class="c-center">${catBadge(g.base.category)}</td>`;
        if (!colHidden("fw")) html += `<td class="c-center mono nowrap">${esc(g.maxFw || "-")}</td>`;
        if (!colHidden("size")) html += `<td class="c-center mono nowrap">${fmtBytes(g.sz)}</td>`;
        const gProg = Math.round(g.items.reduce((s, x) => s + Number(x.progress || (x.status === "INSTALLED" || x.status === "ALREADY_INSTALLED" ? 100 : 0)), 0) / Math.max(1, g.items.length));
        const gSpeed = g.items.reduce((s, x) => s + (x.status === "INSTALLING" ? Number(x.speedMbps || 0) : 0), 0);
        if (!colHidden("status")) html += `<td class="c-center">${statusCellHtml({ status: g.st, progress: gProg, speedMbps: gSpeed, message: "" })}</td>`;
        if (!colHidden("actions")) {
          html += `<td class="c-center nowrap"><div class="act-row">
            <button class="icon-btn xs play" data-gstart="${esc(g.tid)}" title="${esc(t("tip_start_group"))}">${SVG.play}</button>
            <button class="icon-btn xs pause" data-gpause="${esc(g.tid)}" title="${esc(t("tip_pause_group"))}">${SVG.pause}</button>
            <button class="icon-btn xs cancel" data-gcancel="${esc(g.tid)}" title="${esc(t("tip_cancel_group"))}">${SVG.stop}</button>
          </div></td>`;
        }
        html += `</tr>`;
        if (open) html += g.items.map(it => renderFileRow(it, true)).join("");
      }
      tb.innerHTML = html;
    }

    const delAfter = $("chkSenderDeleteAfter").checked;
    const tr = state.settings.transportMode || "auto";
    tb.querySelectorAll("[data-gtoggle]").forEach(b => b.onclick = () => {
      const k = b.dataset.gtoggle;
      if (collapsedGroups.has(k)) collapsedGroups.delete(k); else collapsedGroups.add(k);
      renderQueue();
    });
    tb.querySelectorAll("[data-errcode]").forEach(b => b.onclick = () => openErrorDecoderModal(b.dataset.errcode));
    tb.querySelectorAll("[data-gstart]").forEach(b => b.onclick = () => ipc("send_group", { titleId: b.dataset.gstart, transport: tr, deleteAfter: delAfter }));
    tb.querySelectorAll("[data-gpause]").forEach(b => b.onclick = () => ipc("pause_group", { titleId: b.dataset.gpause }));
    tb.querySelectorAll("[data-gcancel]").forEach(b => b.onclick = () => ipc("cancel_group", { titleId: b.dataset.gcancel }));
    tb.querySelectorAll("[data-start]").forEach(b => b.onclick = () => {
      const it = rawQ.find(x => x.id === b.dataset.start);
      if (it && it.status === "PAUSED") ipc("resume_item", { id: it.id });
      else ipc("send_single", { id: b.dataset.start, transport: tr, deleteAfter: delAfter });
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

  function renderPipeline() {
    const tb = $("pipelineTbody");
    const list = state.pipelineJobs || [];
    if (!list.length) { tb.innerHTML = `<tr><td colspan="6" class="empty-state">${esc(t("empty_pipeline"))}</td></tr>`; return; }
    tb.innerHTML = list.map(j => `
      <tr>
        <td><b>${esc(j.title)}</b>${j.error ? `<div style="color:var(--err);font-size:10.5px">${esc(j.error)}</div>` : ""}</td>
        <td class="c-center"><span class="badge">${esc(j.source)}</span></td>
        <td class="c-center"><span class="badge ${j.stage === "done" ? "ok" : j.stage === "error" ? "err" : "cyan"}">${esc(stageLabel(j.stage))}</span></td>
        <td style="width:190px"><div class="prog-track"><div class="prog-fill" style="width:${Math.min(100, j.progress || 0)}%"></div></div><div class="muted mono c-center" style="font-size:10px">${(j.progress || 0).toFixed(1)}% | ${fmtBytes(j.downloadedBytes)} / ${fmtBytes(j.totalBytes)}</div></td>
        <td class="c-center">${j.deleteAfter ? esc(t("yes")) : esc(t("no"))}</td>
        <td class="c-center"><button class="btn sm danger" data-cj="${esc(j.id)}">${esc(t("cancel"))}</button></td>
      </tr>`).join("");
    tb.querySelectorAll("[data-cj]").forEach(b => b.onclick = () => ipc("cancel_pipeline", { id: b.dataset.cj }));
  }

  function drawSpeedChart() {
    const canvas = $("speedChart");
    if (!canvas) return;
    const rect = canvas.parentElement.getBoundingClientRect();
    canvas.width = Math.max(300, rect.width);
    canvas.height = Math.max(36, rect.height);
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
      if (scope) scope.textContent = "";
      if (stats) stats.textContent = "";
      tb.innerHTML = `<tr><td colspan="5" class="empty-state">${esc(t("err_st_offline"))}</td></tr>`;
      return;
    }
    if (dot) dot.className = "dot ok";
    if (ver) ver.textContent = r.data.version ? `${r.data.version}` : t("st_online");
    const all = r.data.torrents || [];
    const ps4Cnt = Number(r.data.ps4Count != null ? r.data.ps4Count : all.filter(x => x.isPs4).length);
    const totCnt = Number(r.data.totalCount != null ? r.data.totalCount : all.length);
    if (scope) scope.textContent = `${t("st_scope_ps4")}: ${ps4Cnt} / ${totCnt}`;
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
      <tr>
        <td><b>${esc(it.name)}</b><div class="muted mono" style="font-size:10px">${esc(it.state)} | ${fmtBytes(it.downloadedBytes)} / ${fmtBytes(it.sizeBytes)}</div></td>
        <td><div class="prog-track"><div class="prog-fill" style="width:${Math.min(100, Number(it.progress || 0)).toFixed(1)}%"></div></div><div class="muted mono c-center" style="font-size:10px">${Number(it.progress || 0).toFixed(1)}%</div></td>
        <td class="c-center mono nowrap">${it.dlSpeed > 0 ? fmtBytes(it.dlSpeed) + "/s" : "-"}</td>
        <td class="c-center"><span class="badge xs">${esc(it.category || "-")}</span></td>
        <td class="c-center nowrap"><div class="act-row">
          <button class="icon-btn xs pause" data-sta="pause" data-sth="${esc(it.hash)}" title="${esc(t("tip_pause"))}">${SVG.pause}</button>
          <button class="icon-btn xs play" data-sta="resume" data-sth="${esc(it.hash)}" title="${esc(t("tip_start"))}">${SVG.play}</button>
          <button class="btn xs" data-sta="boost_trackers" data-sth="${esc(it.hash)}">${esc(t("st_boost"))}</button>
          <button class="btn xs ok" data-stimp="${i}">${esc(t("st_import_pkg"))}</button>
          <button class="icon-btn xs del" data-sta="delete" data-sth="${esc(it.hash)}" title="${esc(t("btn_delete"))}">${SVG.x}</button>
        </div></td>
      </tr>`).join("");
    tb.querySelectorAll("[data-sta]").forEach(b => b.onclick = async () => {
      await ipc("storm_torrent_action", { action: b.dataset.sta, hashes: [b.dataset.sth], deleteFiles: false });
      loadStormTorrentState();
    });
    tb.querySelectorAll("[data-stimp]").forEach(b => b.onclick = async () => {
      const it = shown[Number(b.dataset.stimp)];
      const r2 = await ipc("storm_torrent_import_pkg", {
        hash: it.hash, name: it.name, category: it.category, tags: it.tags || [],
        savePath: it.savePath, contentPath: it.contentPath, deleteAfter: false,
      });
      if (r2.ok) { toast("ok", `+${r2.data.added} PKG`); switchPage("sender"); }
      else toast("err", r2.error);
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
      return `<tr>
        <td class="c-center mono"><b>${esc(rel.version)}</b></td>
        <td class="c-center mono nowrap">${esc(fmtDt(rel.publishedAt))}</td>
        <td class="c-center"><span class="badge xs ${rel.prerelease ? "amber" : "ok"}">${esc(rel.prerelease ? t("gh_beta") : t("gh_stable"))}</span></td>
        <td class="c-center"><span class="badge xs ${isKofi ? "cyan" : ""}">${esc(isKofi ? t("gh_src_kofi") : t("gh_src_github"))}</span></td>
        <td class="c-center"><div class="meta-strip" style="justify-content:center">${fwsHtml}</div></td>
        <td class="c-center mono nowrap">${rel.assetSize > 0 ? fmtBytes(rel.assetSize) : "-"}</td>
        <td class="c-center">${binsHtml ? `<div class="gh-bins">${binsHtml}</div>` : `<span class="muted">-</span>`}</td>
        <td class="c-center nowrap">
          <button class="btn sm ${isKofi ? "warn" : "primary"}" data-gh-dl="${esc(rel.tag)}" data-gh-src="${esc(rel.source || "github")}" data-gh-url="${esc(rel.downloadUrl || rel.htmlUrl)}" data-gh-name="${esc(rel.assetName)}" title="${isKofi ? esc(t("gh_kofi_popup_tip")) : ""}">${SVG.dl} ${esc(isKofi ? "Ko-fi" : t("gh_dl_btn"))}</button>
          <button class="btn sm" data-gh-ext="${esc(rel.htmlUrl)}" title="${esc(t("tip_open_ext"))}">↗</button>
        </td>
      </tr>`;
    }).join("");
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
    tb.querySelectorAll("[data-gh-inj]").forEach(b => b.onclick = async () => {
      const port = Number($("ghBinPortInput").value || 9090);
      const r = await ipc("goldhen_inject", { path: b.dataset.ghInj, port });
      toast(r.ok ? "ok" : "err", r.ok ? `Payload -> ${port} (${r.data.bytesSent} ${t("unit_b")})` : r.error);
    });
    tb.querySelectorAll("[data-gh-exp]").forEach(b => b.onclick = async () => {
      const r = await ipc("goldhen_export_bin", { path: b.dataset.ghExp, destDir: "" });
      toast(r.ok ? "ok" : "err", r.ok ? r.data.outputPath : r.error);
    });
  }

  async function loadGhHubAll() {
    loadGhRepo();
    loadGhConfig();
    loadGhPlugins();
  }

  async function loadGhRepo() {
    const tb = $("ghRepoTbody");
    if (!tb) return;
    tb.innerHTML = `<tr><td colspan="6" class="empty-state">${esc(t("msg_loading_portal"))}</td></tr>`;
    const r = await ipc("goldhen_patches_cheats_list", { kind: ghRepoKind, query: $("ghRepoSearch").value.trim() });
    if (!r.ok) { tb.innerHTML = `<tr><td colspan="6" class="empty-state">${esc(r.error)}</td></tr>`; return; }
    ghRepoCache = r.data || [];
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
    const shown = list.slice(0, 150);
    tb.innerHTML = shown.map((x, i) => `<tr>
      <td class="c-center"><span class="badge xs ${x.kind === "patch" ? "cyan" : "amber"}">${esc(x.kind === "patch" ? t("gh_kind_patch") : t("gh_kind_cheat"))}</span></td>
      <td><b>${esc(x._resolvedTitle)}</b>${x.has60fpsHint ? ' <span class="badge xs ok">60 FPS</span>' : ""}${x.fileName && x._resolvedTitle !== x.fileName ? `<div class="muted mono" style="font-size:10.2px">${esc(x.fileName)}</div>` : ""}</td>
      <td class="c-center mono">${esc(x.titleId || "-")}</td>
      <td class="c-center mono">${esc(x.versionHint || "-")}</td>
      <td class="c-center">${x.matchedInstalled ? `<span class="badge xs ok">${esc(t("adv_installed"))}</span>` : x.matchedQueue ? `<span class="badge xs cyan">${esc(t("st_QUEUED"))}</span>` : "-"}</td>
      <td class="c-center"><button class="btn xs primary" data-ghri="${i}">${esc(t("install"))}</button></td>
    </tr>`).join("");
    tb.querySelectorAll("[data-ghri]").forEach(b => b.onclick = async () => {
      const it = shown[Number(b.dataset.ghri)];
      const r = await ipc("goldhen_patch_cheat_install", { downloadUrl: it.downloadUrl, remotePath: it.remotePath });
      toast(r.ok ? "ok" : "err", r.ok ? `${t("gh_installed_item")}: ${it.fileName}` : r.error);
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

  async function loadGhConfig() {
    const form = $("ghCfgForm");
    if (!form) return;
    const r = await ipc("goldhen_config_read");
    const vals = (r.ok && r.data && r.data.values) || {};
    form.innerHTML = GH_CFG_KEYS.map(([k, i18nKey]) => {
      const checked = String(vals[k] || "0") === "1" || String(vals[k] || "").toLowerCase() === "true";
      return `<label class="chk-pill"><input type="checkbox" class="gh-cfg-chk" data-cfgk="${k}" ${checked ? "checked" : ""}/><span>${esc(t(i18nKey))}</span></label>`;
    }).join("");
  }

  async function loadGhPlugins() {
    const box = $("ghPluginsList");
    if (box) {
      const r = await ipc("goldhen_plugins_list");
      const list = r.ok ? (r.data || []) : [];
      box.innerHTML = list.map((p, i) => `<button class="btn xs" data-plgi="${i}" title="${esc(p.description || p.fileName)}">${esc(t("gh_plg_install"))}: ${esc(p.fileName)}</button>`).join("");
      box.querySelectorAll("[data-plgi]").forEach(b => b.onclick = async () => {
        const p = list[Number(b.dataset.plgi)];
        const res = await ipc("goldhen_plugin_install", { fileName: p.fileName, downloadUrl: p.downloadUrl });
        toast(res.ok ? "ok" : "err", res.ok ? `${p.fileName} (${res.data.bytes} B)` : res.error);
      });
    }
    const iniRes = await ipc("goldhen_plugins_ini_read");
    if (iniRes.ok && iniRes.data && $("ghPluginsIniText")) {
      $("ghPluginsIniText").value = iniRes.data.raw || "";
    }
  }

  function renderKlog() {
    const pre = $("klogPre");
    if (!pre) return;
    const list = klogFilter === "ALL" ? klogLines : klogLines.filter(l => (l.tag || "") === klogFilter || (l.text || "").toUpperCase().includes(klogFilter.toUpperCase()));
    pre.textContent = list.slice(-500).map(l => `[${l.ts || "--:--"}] [${l.tag || "LOG"}] ${l.text || ""}`).join("\n");
    pre.parentElement.scrollTop = pre.parentElement.scrollHeight;
  }

  // ---------- Dual-Panel FTP ----------
  async function initDualFtp() {
    const dr = await ipc("local_fs_drives");
    const drives = dr.ok ? (dr.data || []) : [];
    const curDrive = drives[0] || "";
    renderDropdown("ddLocalDriveWrap", drives.map(d => ({ value: d, label: d })), curDrive, v => loadLocalFs(v));
    loadLocalFs(state.settings.downloadDir || curDrive);
  }

  async function loadLocalFs(path) {
    const r = await ipc("local_fs_list", { path });
    if (!r.ok || !r.data) return;
    localCurrentPath = String(r.data.path || "");
    localEntriesCache = Array.isArray(r.data.entries) ? r.data.entries : [];
    $("localPathInput").value = localCurrentPath;
    const tb = $("localFtpTbody");
    tb.innerHTML = localEntriesCache.map(e => {
      const isImg = /\.(png|jpe?g|webp|gif|bmp)$/i.test(e.name);
      return `<tr>
        <td><b>${e.isDir ? "📁 " : "📄 "}${esc(e.name)}</b></td>
        <td class="c-center mono nowrap">${e.isDir ? "-" : fmtBytes(e.size)}</td>
        <td class="c-center nowrap">
          ${e.isDir ? `<button class="btn xs" data-lopen="${esc(e.path)}">${esc(t("btn_open"))}</button>` : ""}
          ${isImg ? `<button class="btn xs" data-limg="${esc(e.path)}">${esc(t("ftp_preview"))}</button>` : ""}
          ${!e.isDir ? `<button class="btn xs primary" data-lup="${esc(e.path)}">→</button>` : ""}
        </td>
      </tr>`;
    }).join("") || `<tr><td colspan="3" class="empty-state">${esc(t("msg_no_results"))}</td></tr>`;
    tb.querySelectorAll("[data-lopen]").forEach(b => b.onclick = () => loadLocalFs(b.dataset.lopen));
    tb.querySelectorAll("[data-limg]").forEach(b => b.onclick = () => previewImage(b.dataset.limg, false));
    tb.querySelectorAll("[data-lup]").forEach(b => b.onclick = async () => {
      const fn = b.dataset.lup.split(/[\\/]/).pop();
      const dst = `${remoteCurrentPath.replace(/\/$/, "")}/${fn}`;
      const r2 = await ipc("ftp_upload", { localPath: b.dataset.lup, remotePath: dst, isDir: false });
      toast(r2.ok ? "ok" : "err", r2.ok ? `${fn} -> PS4` : r2.error);
      if (r2.ok) loadFtp(remoteCurrentPath);
    });
  }

  async function loadFtp(path) {
    remoteCurrentPath = path || "/";
    $("ftpPathInput").value = remoteCurrentPath;
    const tb = $("ftpTbody");
    const r = await ipc("ftp_list", { path: remoteCurrentPath });
    if (!r.ok) { tb.innerHTML = `<tr><td colspan="3" class="empty-state">${esc(r.error)}</td></tr>`; return; }
    const list = Array.isArray(r.data) ? r.data : [];
    tb.innerHTML = list.map(e => {
      const isImg = /\.(png|jpe?g|webp|gif|bmp)$/i.test(e.name);
      return `<tr>
        <td><b>${e.isDir ? "📁 " : "📄 "}${esc(e.name)}</b></td>
        <td class="c-center mono nowrap">${e.isDir ? "-" : fmtBytes(e.size)}</td>
        <td class="c-center nowrap">
          ${e.isDir ? `<button class="btn xs" data-fopen="${esc(e.path)}">${esc(t("btn_open"))}</button>` : ""}
          ${isImg ? `<button class="btn xs" data-fimg="${esc(e.path)}">${esc(t("ftp_preview"))}</button>` : ""}
          ${!e.isDir ? `<button class="btn xs primary" data-fdl="${esc(e.path)}">←</button>` : ""}
          <button class="btn xs danger" data-fdel="${esc(e.path)}" data-fdir="${e.isDir}">✕</button>
        </td>
      </tr>`;
    }).join("") || `<tr><td colspan="3" class="empty-state">${esc(t("msg_no_results"))}</td></tr>`;
    tb.querySelectorAll("[data-fopen]").forEach(b => b.onclick = () => loadFtp(b.dataset.fopen));
    tb.querySelectorAll("[data-fimg]").forEach(b => b.onclick = () => previewImage(b.dataset.fimg, true));
    tb.querySelectorAll("[data-fdl]").forEach(b => b.onclick = async () => {
      const fn = b.dataset.fdl.split("/").pop();
      const dst = joinPath(localCurrentPath, fn);
      const r2 = await ipc("ftp_download", { localPath: dst, remotePath: b.dataset.fdl, isDir: false });
      toast(r2.ok ? "ok" : "err", r2.ok ? `${fn} -> PC` : r2.error);
      if (r2.ok) loadLocalFs(localCurrentPath);
    });
    tb.querySelectorAll("[data-fdel]").forEach(b => b.onclick = async () => {
      await ipc("ftp_delete", { path: b.dataset.fdel, isDir: b.dataset.fdir === "true" });
      loadFtp(remoteCurrentPath);
    });
  }

  async function previewImage(path, isRemote) {
    const r = await ipc("ftp_preview_image", { path, isRemote });
    if (!r.ok) { toast("err", r.error); return; }
    openModal(path.split(/[\\/]/).pop(), `<div style="text-align:center"><img src="${r.data.dataUrl}" style="max-width:100%;max-height:65vh;border-radius:8px"/></div>`);
  }

  // ---------- RuTracker / Portals / FPKGi ----------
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
    rootEl.querySelectorAll("[data-rt-dl]").forEach(b => b.onclick = async e => {
      e.stopPropagation();
      const h = slice[Number(b.dataset.rtDl)];
      if (!h) return;
      const del = $("chkRtDeleteAfter").checked;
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
      badge.textContent = rtIsLive ? t("rt_status_live") : `${t("rt_status_index")}: ${cnt}`;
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
        grid.innerHTML = slice.map((h, i) => `
        <div class="game-card rt-card" data-rt-open="${esc(h.url)}">
          <img class="game-cover" src="${esc(rtCoverUrl(h))}" loading="lazy" onerror="this.onerror=null;this.src='/assets/icon_128.png'"/>
          <div class="game-body">
            <div class="game-title" title="${esc(h.title)}">${esc(h.title)}</div>
            <div class="game-meta">
              ${h.titleId ? `<span class="badge xs">${esc(h.titleId)}</span>` : ""}
              ${h.firmware ? `<span class="badge xs cyan">${esc(h.firmware)}</span>` : ""}
              ${(h.hasRus || h.language === "RUS") ? '<span class="badge xs ok">RUS</span>' : h.language ? `<span class="badge xs">${esc(h.language)}</span>` : ""}
              ${(h.sizeText || h.sizeBytes) ? `<span class="badge xs">${esc(h.sizeText || fmtBytes(h.sizeBytes))}</span>` : ""}
              <span class="badge xs">${h.seeds || 0} S</span>
            </div>
            <div class="rt-card-actions">
              <button class="btn xs primary" data-rt-st="${i}" title="${esc(t("rt_send_st"))}">ST</button>
              <button class="btn xs grow" data-rt-dl="${i}">${esc(t("download"))}</button>
              <button class="btn xs" data-rt-open="${esc(h.url)}" title="${esc(t("tip_open_ext"))}">↗</button>
            </div>
          </div>
        </div>`).join("");
        bindRtActionButtons(grid, slice);
      }
    } else if (tb) {
      if (!slice.length) {
        tb.innerHTML = `<tr><td colspan="7" class="empty-state">${esc(t("msg_no_results"))}</td></tr>`;
      } else {
        tb.innerHTML = slice.map((h, i) => `
        <tr>
          <td><b>${esc(h.title)}</b>${h.source === "live" ? ` <span class="badge xs ok">${esc(t("rt_status_live"))}</span>` : ""}</td>
          <td class="c-center mono">${esc(h.titleId || "-")}</td>
          <td class="c-center mono">${esc(h.firmware || "-")}</td>
          <td class="c-center">${(h.hasRus || h.language === "RUS") ? '<span class="badge ok">RUS</span>' : h.language ? `<span class="badge">${esc(h.language)}</span>` : '<span class="muted">-</span>'}</td>
          <td class="c-center mono nowrap">${esc(h.sizeText || (h.sizeBytes ? fmtBytes(h.sizeBytes) : "-"))}</td>
          <td class="c-center mono">${h.seeds || 0}</td>
          <td class="c-center nowrap"><div class="act-row">
            <button class="btn xs primary" data-rt-st="${i}" title="${esc(t("rt_send_st"))}">ST</button>
            <button class="btn xs" data-rt-dl="${i}">${esc(t("download"))}</button>
            <button class="btn xs" data-rt-open="${esc(h.url)}" title="${esc(t("tip_open_ext"))}">↗</button>
          </div></td>
        </tr>`).join("");
        bindRtActionButtons(tb, slice);
      }
    }
    renderPaginationBar("rtPaginationBar", rtPage, totalPages, total, false, p => {
      rtPage = p;
      renderRuTrackerPage();
      if (isGrid && grid) grid.scrollTop = 0;
      else if (tableWrap) tableWrap.scrollTop = 0;
    }, false, pageSize);
  }

  function renderRuTrackerRows(hits, isLive, fallbackReason, indexTotal) {
    rtHitsCache = Array.isArray(hits) ? hits : [];
    rtIsLive = !!isLive;
    rtIndexTotal = Number(indexTotal || state.rutrackerIndexCount || 0);
    rtPage = 1;
    renderRuTrackerPage();
  }

  async function runRuTrackerInstant() {
    const q = $("rtSearchInput").value.trim();
    const rusOnly = !!($("chkRtRusOnly") && $("chkRtRusOnly").checked);
    const r = await ipc("rutracker_instant_search", { query: q, rusOnly, limit: 5000 });
    if (r.ok && r.data) {
      renderRuTrackerRows(r.data.hits || [], false, "", r.data.indexTotal);
    }
  }

  async function runRuTrackerSearch() {
    const q = $("rtSearchInput").value.trim();
    const rusOnly = !!($("chkRtRusOnly") && $("chkRtRusOnly").checked);
    const tb = $("rtTbody");
    tb.innerHTML = `<tr><td colspan="7" class="empty-state">${esc(t("msg_loading_rt"))}</td></tr>`;
    const r = await ipc("rutracker_search", { query: q, rusOnly });
    if (!r.ok) { tb.innerHTML = `<tr><td colspan="7" class="empty-state">${esc(localizeError(r.error))}</td></tr>`; return; }
    renderRuTrackerRows(r.data.hits || [], !!r.data.live, r.data.fallbackReason || "", r.data.indexTotal);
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

  function renderFpkgiGrid(items) {
    const grid = $("portalGrid");
    const pageSize = getPortalPageSize();
    const total = items.length;
    const totalPages = Math.max(1, Math.ceil(total / pageSize));
    if (fpkgiPage > totalPages) fpkgiPage = totalPages;
    if (fpkgiPage < 1) fpkgiPage = 1;
    const slice = items.slice((fpkgiPage - 1) * pageSize, fpkgiPage * pageSize);
    if (!slice.length) {
      grid.innerHTML = `<div class="empty-state" style="grid-column:1/-1">${esc(t("fpkgi_empty"))}</div>`;
    } else {
      grid.innerHTML = slice.map((g, i) => `
      <div class="game-card" data-fpi="${i}">
        <img class="game-cover" src="${esc(proxyCover("fpkgi", g.coverUrl))}" loading="lazy" onerror="this.onerror=null;this.src='/assets/icon_128.png'"/>
        <div class="game-body">
          <div class="game-title">${esc(g.title)}</div>
          <div class="game-meta">
            ${g.titleId ? `<span class="badge xs">${esc(g.titleId)}</span>` : ""}
            ${g.version ? `<span class="badge xs cyan">${esc(g.version)}</span>` : ""}
            ${g.minFw ? `<span class="badge xs amber">${esc(g.minFw)}</span>` : ""}
            ${g.sizeBytes ? `<span class="badge xs">${esc(fmtBytes(g.sizeBytes))}</span>` : ""}
          </div>
          <div style="display:flex;gap:6px">
            <button class="btn xs primary grow" data-fp-stream="${i}">${esc(t("fpkgi_stream"))}</button>
            <button class="btn xs" data-fp-dl="${i}">${esc(t("download"))}</button>
          </div>
        </div>
      </div>`).join("");
      grid.querySelectorAll("[data-fp-stream]").forEach(b => b.onclick = async e => {
        e.stopPropagation();
        const it = slice[Number(b.dataset.fpStream)];
        const r = await ipc("add_proxy_pkg_url", { url: it.pkgUrl, title: it.title, titleId: it.titleId, category: it.category, size: it.sizeBytes });
        if (r.ok) { toast("ok", `${t("fpkgi_queue")}: ${it.title}`); switchPage("sender"); }
        else toast("err", r.error);
      });
      grid.querySelectorAll("[data-fp-dl]").forEach(b => b.onclick = async e => {
        e.stopPropagation();
        const it = slice[Number(b.dataset.fpDl)];
        await ipc("start_pipeline", { title: it.title, source: "fpkgi", url: it.pkgUrl, kind: "direct", deleteAfter: $("chkPortalDeleteAfter").checked, autoInstall: true });
        switchPage("downloads");
      });
    }
    renderPaginationBar("portalPaginationBar", fpkgiPage, totalPages, total, false, p => {
      fpkgiPage = p;
      renderFpkgiGrid(fpkgiCache);
      grid.scrollTop = 0;
    }, false, pageSize);
  }

  async function loadFpkgiFeed() {
    const src = $("fpkgiSourceInput").value.trim();
    if (!src) {
      toast("info", t("fpkgi_ph"));
      return;
    }
    const grid = $("portalGrid");
    grid.innerHTML = `<div class="empty-state" style="grid-column:1/-1">${esc(t("msg_loading_portal"))}</div>`;
    const r = await ipc("fpkgi_load", { source: src });
    if (!r.ok) { grid.innerHTML = `<div class="empty-state" style="grid-column:1/-1">${esc(localizeError(r.error))}</div>`; return; }
    fpkgiCache = r.data || [];
    fpkgiPage = 1;
    const prevUrls = Array.isArray(state.settings.fpkgiFeedUrls) ? state.settings.fpkgiFeedUrls.filter(x => x && x !== src) : [];
    state.settings.fpkgiFeedUrls = [src].concat(prevUrls).slice(0, 10);
    ipc("save_settings", { fpkgiFeedUrls: state.settings.fpkgiFeedUrls });
    toast("ok", `${t("fpkgi_loaded")} ${fpkgiCache.length}`);
    renderFpkgiGrid(fpkgiCache);
  }

  function renderPortalBufferPage() {
    const grid = $("portalGrid");
    const pageSize = getPortalPageSize();
    const total = portalGamesBuffer.length;
    const totalPages = Math.max(1, Math.ceil(total / pageSize));
    if (portalUiPage > totalPages) portalUiPage = totalPages;
    if (portalUiPage < 1) portalUiPage = 1;
    const slice = portalGamesBuffer.slice((portalUiPage - 1) * pageSize, portalUiPage * pageSize);
    if (!slice.length) {
      grid.innerHTML = `<div class="empty-state" style="grid-column:1/-1">${esc(t("msg_no_results"))}</div>`;
    } else {
      grid.innerHTML = slice.map((g, i) => `
      <div class="game-card" data-purl="${esc(g.url)}" data-ptitle="${esc(g.title)}">
        <img class="game-cover" src="${esc(proxyCover(activePortal, g.coverUrl))}" loading="lazy" onerror="this.onerror=null;this.src='/assets/icon_128.png'"/>
        <div class="game-body">
          <div class="game-title">${esc(g.title)}</div>
          <div class="game-meta">
            ${g.titleId ? `<span class="badge xs">${esc(g.titleId)}</span>` : ""}
            ${g.firmware ? `<span class="badge xs cyan">${esc(g.firmware)}+</span>` : ""}
            ${g.hasRus ? `<span class="badge xs ok">RUS</span>` : ""}
          </div>
        </div>
      </div>`).join("");
      grid.querySelectorAll("[data-purl]").forEach(card => card.onclick = () => openPortalDetail(card.dataset.purl, card.dataset.ptitle));
    }
    renderPaginationBar("portalPaginationBar", portalUiPage, totalPages, total, portalHasMore, p => {
      goToPortalUiPage(p);
    }, false, pageSize);
  }

  async function goToPortalUiPage(targetPage) {
    const seq = portalLoadSeq;
    const pageSize = getPortalPageSize();
    const p = Math.max(1, Number(targetPage || 1));
    const q = $("portalSearchInput").value.trim();
    const grid = $("portalGrid");
    const needCount = p * pageSize;
    if (portalGamesBuffer.length < needCount && portalHasMore) {
      portalLoading = true;
      if (!portalGamesBuffer.length) {
        grid.innerHTML = `<div class="empty-state" style="grid-column:1/-1">${esc(t("msg_loading_portal"))}</div>`;
      }
      renderPaginationBar("portalPaginationBar", portalUiPage, Math.max(1, Math.ceil(portalGamesBuffer.length / pageSize)), portalGamesBuffer.length, portalHasMore, np => goToPortalUiPage(np), true, pageSize);
      let fetches = 0;
      while (portalGamesBuffer.length < needCount && portalHasMore && fetches < 6) {
        const r = await ipc("portal_browse", { site: activePortal, query: q, page: portalRemotePage, pageSize, subCat: activePortal === "pshome" ? pshomeSubCat : "" });
        if (seq !== portalLoadSeq) return;
        fetches++;
        if (!r.ok) {
          portalLoading = false;
          if (!portalGamesBuffer.length) {
            grid.innerHTML = `<div class="empty-state" style="grid-column:1/-1">${esc(localizeError(r.error))}</div>`;
          }
          renderPaginationBar("portalPaginationBar", portalUiPage, Math.max(1, Math.ceil(portalGamesBuffer.length / pageSize)), portalGamesBuffer.length, false, np => goToPortalUiPage(np), false, pageSize);
          return;
        }
        if (r.data.needsAuth) {
          portalLoading = false;
          portalHasMore = false;
          grid.innerHTML = `<div class="empty-state" style="grid-column:1/-1">${esc(t("auth_title"))}</div>`;
          showPshomeAuthModal();
          return;
        }
        const batch = r.data.games || [];
        let added = 0;
        batch.forEach(g => {
          const key = g.url || `${g.site}:${g.id}:${g.title}`;
          if (!portalSeenUrls.has(key)) {
            portalSeenUrls.add(key);
            portalGamesBuffer.push(g);
            added++;
          }
        });
        portalRemotePage++;
        if (!batch.length || added === 0) portalHasMore = false;
      }
      portalLoading = false;
    }
    if (seq !== portalLoadSeq) return;
    portalUiPage = p;
    renderPortalBufferPage();
    grid.scrollTop = 0;
  }

  async function loadPortal(reset = true) {
    portalLoadSeq++;
    portalLoading = false;
    const isFpkgi = activePortal === "fpkgi";
    $("portalNormalBar").classList.toggle("hidden", isFpkgi);
    $("fpkgiBar").classList.toggle("hidden", !isFpkgi);
    if ($("pshomeSubCats")) $("pshomeSubCats").classList.toggle("hidden", activePortal !== "pshome");
    if (isFpkgi) {
      const inp = $("fpkgiSourceInput");
      if (inp && !inp.value.trim() && Array.isArray(state.settings.fpkgiFeedUrls) && state.settings.fpkgiFeedUrls[0]) {
        inp.value = state.settings.fpkgiFeedUrls[0];
      }
      renderFpkgiGrid(fpkgiCache);
      return;
    }
    $("btnPshomeLogout").classList.toggle("hidden", !(activePortal === "pshome" && state.pshomeLoggedIn));
    const q = $("portalSearchInput").value.trim();
    if (reset || q !== portalLastQuery) {
      portalGamesBuffer = [];
      portalSeenUrls = new Set();
      portalUiPage = 1;
      portalRemotePage = 1;
      portalHasMore = true;
      portalLastQuery = q;
    }
    await goToPortalUiPage(portalUiPage);
  }

  async function openPortalDetail(url, gameTitle = "") {
    openModal(gameTitle || t("msg_loading_portal"), `<div class="muted">${esc(t("msg_loading_portal"))}</div>`);
    const r = await ipc("portal_detail", { site: activePortal, url });
    if (!r.ok) { openModal(t("st_ERROR"), `<div style="color:var(--err)">${esc(localizeError(r.error))}</div>`); return; }
    const d = r.data;
    if (d.needsAuth) { closeModal(); showPshomeAuthModal(); return; }
    const delDefault = $("chkPortalDeleteAfter").checked;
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
    const groupsHtml = Array.from(groupsMap.entries()).map(([gname, entries], gIdx) => {
      const dlCount = entries.filter(x => x.l.kind !== "page").length;
      const rows = entries.map(({ l, i }) => {
        const isTorrent = l.kind === "magnet" || l.kind === "torrent";
        const isPage = l.kind === "page";
        return `<div class="portal-link-row">
          <label class="chk-pill" style="flex:1;min-width:0;align-items:flex-start;gap:8px">
            ${isPage ? "" : `<input type="checkbox" class="pl-chk" data-plidx="${i}" data-gidx="${gIdx}" checked style="margin-top:2px"/>`}
            <div style="min-width:0">
              <div style="font-weight:700;word-break:break-word">${esc(l.label)}</div>
              <div class="meta-strip">
                <span class="muted mono" style="font-size:10.3px">${esc(l.provider || "")}</span>
                ${kindBadge(l.kind)}
                ${roleBadge(l.partRole)}
                ${l.sizeHint ? `<span class="badge xs">${esc(l.sizeHint)}</span>` : ""}
              </div>
            </div>
          </label>
          <div style="display:flex;gap:5px;flex-shrink:0">
            ${isTorrent ? `<button class="btn sm ok" data-st-idx="${i}">ST</button>` : ""}
            <button class="btn sm primary" data-dl-idx="${i}">${esc(t("download"))}</button>
            <button class="btn sm" data-ext-idx="${i}">↗</button>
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
          const picked = Array.from(document.querySelectorAll(".pl-chk:checked"))
            .map(ch => allLinks[Number(ch.dataset.plidx)])
            .filter(l => l && l.kind !== "page")
            .map(l => ({ url: l.url, kind: l.kind, label: l.label }));
          if (!picked.length) { toast("err", t("msg_select_pkg")); return; }
          await ipc("start_pipeline", { title: d.title, source: activePortal, items: picked, deleteAfter: delDefault, autoInstall: true });
          closeModal();
          switchPage("downloads");
        },
      });
    }
    buttons.push({ label: t("open_site"), onClick: () => ipc("open_auth_browser", { site: activePortal, url }) });
    buttons.push({ label: t("close"), onClick: closeModal });
    openModal(d.title || "PS4", `
      <div style="display:flex;gap:12px">
        ${d.coverUrl ? `<img src="${esc(proxyCover(activePortal, d.coverUrl))}" style="width:105px;border-radius:8px;object-fit:cover"/>` : ""}
        <div style="display:flex;flex-direction:column;gap:5px">
          <div>${d.titleId ? `<span class="badge">${esc(d.titleId)}</span>` : ""} ${d.firmware ? `<span class="badge cyan">${esc(t("fw_short"))} ${esc(d.firmware)}+</span>` : ""} ${d.region ? `<span class="badge">${esc(d.region)}</span>` : ""}</div>
          <div class="muted" style="font-size:11.6px">${esc(d.languages)}</div>
          <div class="muted" style="font-size:11.2px">${esc(d.description)}</div>
        </div>
      </div>
      ${hasMultiParts ? `<div class="muted" style="font-size:11.2px;padding:4px 8px;border-radius:8px;background:rgba(var(--accent-rgb),.12);border:1px solid var(--border)">${esc(t("portal_parts_hint"))}</div>` : ""}
      ${groupsHtml}
    `, buttons);
    document.querySelectorAll("[data-ext-idx]").forEach(b => b.onclick = () => ipc("open_external", { url: allLinks[Number(b.dataset.extIdx)].url }));
    document.querySelectorAll("[data-st-idx]").forEach(b => b.onclick = async () => {
      const l = allLinks[Number(b.dataset.stIdx)];
      const r2 = await ipc("storm_torrent_add", { url: l.url, title: d.title, source: activePortal });
      if (r2.ok) { toast("ok", `${t("rt_send_st")}: ${d.title}`); closeModal(); switchPage("downloads"); }
      else toast("err", r2.error);
    });
    document.querySelectorAll("[data-dl-idx]").forEach(b => b.onclick = async () => {
      const l = allLinks[Number(b.dataset.dlIdx)];
      if (l.kind === "page") { ipc("open_auth_browser", { site: activePortal, url: l.url }); return; }
      await ipc("start_pipeline", { title: d.title, source: activePortal, items: [{ url: l.url, kind: l.kind, label: l.label }], deleteAfter: delDefault, autoInstall: true });
      closeModal();
      switchPage("downloads");
    });
    document.querySelectorAll("[data-dl-group]").forEach(b => b.onclick = async () => {
      const entries = groupsArr[Number(b.dataset.dlGroup)] || [];
      const items = entries.map(x => x.l).filter(l => l.kind !== "page").map(l => ({ url: l.url, kind: l.kind, label: l.label }));
      if (!items.length) return;
      await ipc("start_pipeline", { title: d.title, source: activePortal, items, deleteAfter: delDefault, autoInstall: true });
      closeModal();
      switchPage("downloads");
    });
  }

  // ---------- Saves & Trophies (9 columns incl. Keystone) ----------
  async function loadSaves() {
    const tb = $("savesTbody");
    tb.innerHTML = `<tr><td colspan="9" class="empty-state">${esc(t("msg_loading_saves"))}</td></tr>`;
    const r = await ipc("saves_list", {});
    if (!r.ok) { tb.innerHTML = `<tr><td colspan="9" class="empty-state">${esc(r.error)}</td></tr>`; return; }
    savesCache = r.data || [];
    if (!savesCache.length) { tb.innerHTML = `<tr><td colspan="9" class="empty-state">${esc(t("empty_saves"))}</td></tr>`; return; }
    tb.innerHTML = savesCache.map((s, i) => `
      <tr>
        <td class="c-center"><input type="checkbox" class="s-chk" data-idx="${i}"/></td>
        <td class="c-center"><img class="pkg-icon" src="${esc(s.iconUrl)}" onerror="this.src='/assets/icon_128.png'"/></td>
        <td><b>${esc(s.gameTitle)}</b></td>
        <td class="c-center mono">${esc(s.titleId)}</td>
        <td class="c-center"><b>${esc(s.username)}</b><div class="muted mono" style="font-size:10.5px">${esc(s.accountId || "-")} (${esc(s.userId)})</div></td>
        <td class="c-center">${s.hasKeystone ? `<span class="badge xs ok" title="${esc(s.keystoneSha256 || "")}">${esc(t("ks_present"))}</span>` : `<span class="badge xs amber">${esc(t("ks_missing"))}</span>`}</td>
        <td class="c-center mono">${s.fileCount}</td>
        <td class="c-center mono">${fmtBytes(s.sizeBytes)}</td>
        <td class="c-center mono nowrap">${esc(fmtDt(s.modified))}</td>
      </tr>`).join("");
  }

  function selectedSaves(all = false) {
    if (all) return savesCache;
    return Array.from(document.querySelectorAll(".s-chk:checked")).map(c => savesCache[Number(c.dataset.idx)]).filter(Boolean);
  }

  // ---------- Console, Power, Notify, Blocker, USB ----------
  async function discoverPs4() {
    const card = $("consoleInfoCard");
    card.innerHTML = `<span class="muted">${esc(t("msg_scanning"))}</span>`;
    const r = await ipc("discover_consoles", {});
    if (!r.ok || !(r.data || []).length) { card.innerHTML = `<span style="color:var(--amber)">${esc(t("msg_no_ps4"))}</span>`; return; }
    card.innerHTML = (r.data || []).map(c => `
      <div style="display:flex;align-items:center;justify-content:space-between;gap:10px;padding:3px 0;flex-wrap:wrap">
        <div>
          <b>${esc(c.model || "PS4")} | ${esc(c.ip)}</b>
          <span class="badge cyan">${esc(t("fw_short"))} ${esc(c.firmware || "-")}</span>
          <span class="badge ok">${esc(portLabel(c.bestTransport, 0))}:${c.bestPort}</span>
          ${c.cpuTempC >= 0 ? `<span class="badge ${tempCls(c.cpuTempC)}">${esc(t("temp_apu"))} ${c.cpuTempC}C</span>` : ""}
          ${c.ftpActive ? '<span class="badge">FTP 2121</span>' : ""}
          ${c.payloadActive ? '<span class="badge amber">9090</span>' : ""}
        </div>
        <div class="muted mono">${c.storageFreeGb} / ${c.storageTotalGb} ${esc(t("unit_gb"))} | ${c.latencyMs} ms</div>
      </div>`).join("");
    renderVolumesBox();
    loadConsoleApps();
  }

  async function loadConsoleApps() {
    const tb = $("appsTbody");
    const r = await ipc("console_apps", {});
    if (!r.ok) { tb.innerHTML = `<tr><td colspan="6" class="empty-state">${esc(r.error)}</td></tr>`; return; }
    const apps = (r.data && r.data.apps) || [];
    tb.innerHTML = apps.map(a => {
      const tid = a.titleId || a.title_id || "";
      return `<tr>
        <td><b>${esc(a.title)}</b>${a.hasPatch ? ` <span class="badge xs cyan">PATCH</span>` : ""}</td>
        <td class="c-center mono">${esc(tid)}</td>
        <td class="c-center mono">${esc(a.version || "1.00")}</td>
        <td class="c-center"><span class="badge">${esc(a.storage || "internal")}</span></td>
        <td class="c-center mono">${fmtBytes(a.sizeBytes || a.size || 0)}</td>
        <td class="c-center nowrap">
          <button class="btn xs ok" data-claunch="${esc(tid)}">${esc(t("btn_launch"))}</button>
          <button class="btn xs warn" data-ckill="${esc(tid)}">${esc(t("btn_kill_app"))}</button>
          <button class="btn xs" data-cdump="${esc(tid)}">${esc(t("btn_dump_app"))}</button>
          <button class="btn xs" data-cren="${esc(tid)}" data-cname="${esc(a.title)}">${esc(t("rename_game"))}</button>
          <button class="btn xs danger" data-cdel="${esc(tid)}">${esc(t("btn_delete"))}</button>
        </td>
      </tr>`;
    }).join("") || `<tr><td colspan="6" class="empty-state">${esc(t("empty_apps"))}</td></tr>`;
    tb.querySelectorAll("[data-claunch]").forEach(b => b.onclick = async () => {
      const r2 = await ipc("console_launch_app", { titleId: b.dataset.claunch });
      toast(r2.ok ? "ok" : "err", r2.ok ? `${t("msg_launched")} ${b.dataset.claunch}` : r2.error);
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
    box.innerHTML = usbDrivesCache.map(d => `<button class="btn xs ${d.path === selectedUsbDrive ? "active-toggle" : ""}" style="margin:2px" data-usb="${esc(d.path)}">${esc(d.path)} ${esc(d.label || "")} (${esc(d.fsType)} | ${fmtBytes(d.freeBytes)})</button>`).join("");
    box.querySelectorAll("[data-usb]").forEach(b => b.onclick = () => { selectedUsbDrive = b.dataset.usb; refreshUsbDrives(); });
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
      ipc("download_update", { url: u.downloadUrl, assetName: u.assetName });
    };
    $("updBtnLater").onclick = closeModal;
    $("updBtnSkip").onclick = () => { ipc("save_settings", { skippedVersion: u.latestVersion }); closeModal(); };
    $("updBtnPage").onclick = () => ipc("open_external", { url: u.htmlUrl });
  }

  // ---------- Canonical Settings & About (STORM HYPER VELVET 2.0.0 - Law 66 3x2 KPI Grid) ----------
  function renderAboutTab() {
    const ver = state.version || "2.5.0";
    const isAndroid = state.platform === "android";
    const modeLabel = (state.isPortable || telemetry.isPortable) ? t("ft_portable") : t("ft_installed");
    $("aboutVer").textContent = ver;
    $("aboutSysGrid").innerHTML = [
      [t("about_version"), ver, true],
      [t("about_platform"), isAndroid ? "Android" : "Windows x64", false],
      [t("about_engine"), isAndroid ? "Rust + Android WebView" : "Rust + WebView2", false],
      [t("about_mode"), modeLabel, false],
      [t("about_security"), isAndroid ? "Android Sandbox + .bak" : "Windows DPAPI + .bak", false],
      [t("ft_http"), `${state.httpServerPort || telemetry.httpServerPort || 0} (${telemetry.ramMb ? `${telemetry.ramMb} ${t("unit_mb")}` : "-"})`, true],
    ].map(([k, v, mono]) => `<div class="about-sys-row hv-facet-field"><span class="about-sys-lbl hv-field-label">${esc(k)}</span><span class="about-sys-val${mono ? " mono" : ""}">${esc(v)}</span></div>`).join("");
  }

  function renderSettingsControls() {
    const s = state.settings;
    const osCode = detectOsLangFromState();
    const osPack = window.StormI18n.LANGS.find(l => l.code === osCode);
    const autoLabel = osPack ? `${t("lang_auto")} - ${osPack.name}` : t("lang_auto");
    const langOpts = [{ value: "auto", label: autoLabel }].concat(window.StormI18n.LANGS.map(l => ({ value: l.code, label: l.name })));
    renderDropdown("setLang", langOpts, s.language || "auto", v => {
      s.language = v;
      applyThemeSettings(); renderQueue(); renderPipeline(); renderSettingsControls();
      ipc("save_settings", { language: v });
      if (window.StormTour && window.StormTour.isActive()) window.StormTour.renderStep();
    });

    const scaleOpts = [
      { value: "auto", label: t("scale_auto") },
      { value: "75", label: "75%" }, { value: "85", label: "85%" }, { value: "100", label: "100%" },
      { value: "115", label: "115%" }, { value: "125", label: "125%" }, { value: "150", label: "150%" },
      { value: "175", label: "175%" }, { value: "200", label: "200%" },
    ];
    const curScale = s.uiScaleMode === "auto" ? "auto" : String(s.uiScale || 100);
    renderDropdown("setScale", scaleOpts, curScale, v => {
      if (v === "auto") { s.uiScaleMode = "auto"; s.uiScale = 100; }
      else { s.uiScaleMode = "manual"; s.uiScale = Number(v); }
      applyThemeSettings();
      ipc("save_settings", { uiScaleMode: s.uiScaleMode, uiScale: s.uiScale });
    });

    // 13 canonical non-translatable ALL CAPS STORM HYPERION 2026 theme tiles (Uniform 3-Line Auto-Sizing Grid)
    const tc = $("themeChips");
    const curTheme = normalizeTheme(s.theme);
    tc.innerHTML = THEMES.map(([id, label, pal]) => `<button type="button" class="hv-facet-field hv-icon-tile theme-chip ${curTheme === id ? "selected active" : ""}" data-theme="${id}"><span class="theme-swatch" style="background:${pal.bg2}"></span><span class="hv-icon-label-slot"><span class="hv-icon-label">${label}</span></span></button>`).join("");
    tc.querySelectorAll("[data-theme]").forEach(b => {
      b.onclick = () => { s.theme = b.dataset.theme; applyThemeSettings(); renderSettingsControls(); ipc("save_settings", { theme: s.theme }); };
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
    ad.innerHTML = ACCENTS.map(c => `<button type="button" class="accent-dot ${curAcc === c ? "active" : ""}" style="background:${c}" data-acc="${c}" title="${c}"></button>`).join("");
    ad.querySelectorAll("[data-acc]").forEach(el => {
      el.onclick = () => { s.accent = el.dataset.acc; applyThemeSettings(); renderSettingsControls(); ipc("save_settings", { accent: s.accent }); };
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
      b.onclick = () => { s.font = b.dataset.font; applyThemeSettings(); renderSettingsControls(); ipc("save_settings", { font: s.font }); };
      b.onpointerenter = () => updateAppearancePreview({ font: b.dataset.font });
      b.onfocus = () => updateAppearancePreview({ font: b.dataset.font });
      b.onpointerleave = () => updateAppearancePreview(null);
      b.onblur = () => updateAppearancePreview(null);
    });
    if (window.StormUniformIconGrid) {
      window.StormUniformIconGrid.sync(fp, { maxLines: 3, minContentWidth: 96 });
      if (!fp._hvObserved) { fp._hvObserved = true; window.StormUniformIconGrid.observe(fp, { maxLines: 3, minContentWidth: 96 }); }
    }

    renderDropdown("ddTransportWrap", [
      { value: "auto", label: t("auto_transport") },
      { value: "storm", label: "STORM (12813)" },
      { value: "pkgflow", label: "PackageFlow (12801)" },
      { value: "rpi", label: "RPI (12800)" },
      { value: "payload", label: "Payload (9090)" },
      { value: "manual", label: t("manual_transport") },
    ], s.transportMode || "auto", v => { s.transportMode = v; renderQueue(); ipc("save_settings", { transportMode: v }); });

    renderDropdown("ddPostQueueWrap", [
      { value: "none", label: t("pq_none") },
      { value: "notify_tv", label: t("pq_notify_tv") },
      { value: "ps4_rest", label: t("pq_ps4_rest") },
      { value: "pc_sleep", label: t("pq_pc_sleep") },
    ], s.postQueueAction || "none", v => { s.postQueueAction = v; ipc("save_settings", { postQueueAction: v }); });

    renderDropdown("ddSortWrap", [
      { value: "default", label: t("sort_default") }, { value: "title", label: t("sort_title") },
      { value: "size", label: t("sort_size") }, { value: "type", label: t("sort_type") },
      { value: "fw", label: t("sort_fw") }, { value: "status", label: t("sort_status") },
    ], sortField, v => { sortField = v; renderQueue(); });

    renderDropdown("ddProfileWrap", [
      { value: "turbo", label: t("prof_turbo") }, { value: "balanced", label: t("prof_balanced") }, { value: "eco", label: t("prof_eco") },
    ], s.extractProfile || "turbo", v => { s.extractProfile = v; ipc("save_settings", { extractProfile: v }); });

    renderDropdown("ddUpdMirrorWrap", [
      { value: "github", label: "GitHub" }, { value: "sgw", label: "STORM GAMES WORLD" },
    ], s.updateMirror || "github", v => { s.updateMirror = v; ipc("save_settings", { updateMirror: v }); });

    const fwOpts = (state.firmwares || []).map(f => ({ value: f, label: `${t("fw_short")} ${f}` }));
    renderDropdown("ddBpFwWrap", fwOpts, s.myFirmware || "9.00", v => { s.myFirmware = v; ipc("save_settings", { myFirmware: v }); }, t("target_fw_lbl"), "", { cols: 3 });
    renderDropdown("ddMyFwWrap", fwOpts, s.myFirmware || "9.00", v => { s.myFirmware = v; ipc("save_settings", { myFirmware: v }); }, t("fw_lbl"), "", { cols: 3 });
    renderDropdown("ddTorrentModeWrap", [
      { value: "auto", label: t("st_mode_auto") },
      { value: "storm_torrent", label: t("st_mode_st") },
      { value: "builtin", label: t("st_mode_builtin") },
      { value: "qbittorrent", label: t("st_mode_qbit") },
    ], s.torrentClientMode || "auto", v => { s.torrentClientMode = v; ipc("save_settings", { torrentClientMode: v }); }, t("st_mode_lbl"));

    const myFws = new Set(s.myBackportFirmwares || ["5.05", "6.72", "9.00", "11.00"]);
    const allFws = (state.firmwares && state.firmwares.length) ? state.firmwares : ["5.05", "6.72", "7.02", "7.55", "9.00", "10.00", "11.00", "11.50", "12.00", "13.00", "14.00", "14.05"];
    const bpChips = $("bpMyListChips");
    bpChips.innerHTML = allFws
      .map(f => `<button class="fw-chip ${myFws.has(f) ? "active" : ""}" data-myfw="${f}">${f}</button>`).join("");
    bpChips.querySelectorAll("[data-myfw]").forEach(b => b.onclick = () => {
      if (myFws.has(b.dataset.myfw)) myFws.delete(b.dataset.myfw); else myFws.add(b.dataset.myfw);
      const arr = Array.from(myFws);
      s.myBackportFirmwares = arr;
      renderSettingsControls();
      ipc("save_settings", { myBackportFirmwares: arr });
    });

    const fanEl = $("rngFanThreshold");
    if (fanEl) { fanEl.value = s.fanThresholdC || 70; updateRangePct(fanEl); $("lblFanVal").textContent = `${s.fanThresholdC || 70} C`; }
    const connsEl = $("rngConns");
    connsEl.value = s.httpConnections || 16; updateRangePct(connsEl);
    $("lblConnsVal").textContent = String(s.httpConnections || 16);
    const bpEl = $("rngBpMaxMb");
    bpEl.value = s.autoBackportMaxMb || 25; updateRangePct(bpEl);
    $("lblBpMaxMbVal").textContent = String(s.autoBackportMaxMb || 25);
    const concEl = $("rngConcurrent");
    concEl.value = s.concurrentInstalls || 1; updateRangePct(concEl);
    $("lblConcurrentVal").textContent = String(s.concurrentInstalls || 1);

    const setValSafe = (id, val) => {
      const el = $(id);
      if (el && document.activeElement !== el) el.value = val;
    };
    setValSafe("manualPortInput", s.manualPort > 0 ? String(s.manualPort) : "");
    setValSafe("setManualPort", String(s.manualPort || 0));
    setValSafe("setFtpPort", String(s.manualFtpPort || 2121));
    setValSafe("setPayloadPort", String(s.manualPayloadPort || 9090));
    $("chkCloseToTray").checked = s.closeToTray !== false;
    if ($("chkAutoCheckUpdates")) $("chkAutoCheckUpdates").checked = s.autoCheckUpdates !== false;
    if ($("chkEcosystemSync")) $("chkEcosystemSync").checked = s.ecosystemSync !== false;
    if ($("sysDataDirLine")) {
      const dd = state.dataDir || s.downloadDir || "";
      const modeLabel = (state.isPortable || telemetry.isPortable) ? t("ft_portable") : t("ft_installed");
      $("sysDataDirLine").textContent = `${t("about_data_dir")}: ${dd} (${modeLabel})`;
    }
    $("chkOverwrite").checked = !!s.overwriteInstalled;
    $("chkSetOverwrite").checked = !!s.overwriteInstalled;
    $("chkHidePinned").checked = !!s.hidePinned;
    $("chkAutoBackport").checked = s.autoBackportSmall !== false;
    $("chkSetAutoBp").checked = s.autoBackportSmall !== false;
    $("chkAutoBackup").checked = !!s.autoBackupEnabled;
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
    $("logsPre").textContent = (state.logs || []).join("\n");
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
    const prevChecked = new Set(Array.from(document.querySelectorAll(".q-chk:checked")).map(c => c.dataset.id));
    state = newState;
    if (typeof state.settings.groupByGame === "boolean") groupByGame = state.settings.groupByGame;
    const settingsSig = JSON.stringify([
      state.settings,
      state.resolvedLanguage,
      state.osLanguage,
      state.pshomeLoggedIn,
      state.rutrackerHasAuth,
      state.rutrackerIndexCount,
    ]);
    const settingsChanged = settingsSig !== lastSettingsSig;
    if (settingsChanged) {
      lastSettingsSig = settingsSig;
      applyThemeSettings();
      renderSettingsControls();
    } else if ($("logsPre")) {
      $("logsPre").textContent = (state.logs || []).join("\n");
    }
    renderQueue();
    if (prevChecked.size > 0) {
      document.querySelectorAll(".q-chk").forEach(c => {
        if (prevChecked.has(c.dataset.id)) c.checked = true;
      });
    }
    renderPipeline();
    renderVolumesBox();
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
      try { localStorage.setItem("storm_sidebar_w", String(clamped)); } catch (_) {}
    }
    return clamped;
  }
  try {
    const savedW = Number(localStorage.getItem("storm_sidebar_w"));
    if (savedW >= SB_MIN_W && savedW <= SB_MAX_W) setSidebarWidth(savedW, false);
    else setSidebarWidth(SB_DEF_W, false);
  } catch (_) {}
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
      try { sbResizer.setPointerCapture(ev.pointerId); } catch (_) {}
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
    state.settings.sidebarCollapsed = !state.settings.sidebarCollapsed;
    document.body.classList.toggle("sidebar-collapsed", state.settings.sidebarCollapsed);
    ipc("save_settings", { sidebarCollapsed: state.settings.sidebarCollapsed });
    setTimeout(() => {
      drawSpeedChart();
      if (activePage === "rutracker") renderRuTrackerPage();
      if (activePage === "portals") {
        if (activePortal === "fpkgi") renderFpkgiGrid(fpkgiCache);
        else renderPortalBufferPage();
      }
    }, 30);
  };
  $("tbDrag").onmousedown = () => sendWindowCmd("drag");
  document.querySelectorAll("[data-resize]").forEach(el => el.onmousedown = () => sendWindowCmd(el.dataset.resize));
  $("btnMin").onclick = () => sendWindowCmd("minimize");
  $("btnMax").onclick = () => sendWindowCmd("maximize");
  $("btnClose").onclick = () => sendWindowCmd("close");
  $("btnStartTour").onclick = startTour;
  $("btnOpenRefGuide").onclick = openGuidePage;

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
  $("queueSearchInput").oninput = e => { queueSearch = e.target.value; renderQueue(); };
  $("btnToggleGroup").onclick = () => {
    groupByGame = !groupByGame; state.settings.groupByGame = groupByGame;
    applyThemeSettings(); renderQueue(); ipc("save_settings", { groupByGame });
  };
  $("btnCollapseAll").onclick = () => { (state.queue || []).forEach(it => { if (it.titleId) collapsedGroups.add(it.titleId); }); renderQueue(); };
  $("btnExpandAll").onclick = () => { collapsedGroups.clear(); renderQueue(); };
  $("btnSortDir").onclick = () => { sortAsc = !sortAsc; applyThemeSettings(); renderQueue(); };
  $("chkHidePinned").onchange = e => { state.settings.hidePinned = e.target.checked; renderQueue(); ipc("save_settings", { hidePinned: e.target.checked }); };
  $("btnColumnsModal").onclick = openColumnsModal;
  $("manualPortInput").onchange = e => {
    const val = Math.max(0, Math.min(65535, Number(e.target.value || 0)));
    state.settings.manualPort = val;
    if (val > 0) state.settings.transportMode = "manual";
    ipc("save_settings", { manualPort: val, transportMode: state.settings.transportMode });
  };
  $("chkOverwrite").onchange = e => { state.settings.overwriteInstalled = e.target.checked; $("chkSetOverwrite").checked = e.target.checked; ipc("save_settings", { overwriteInstalled: e.target.checked }); };
  $("chkSetOverwrite").onchange = e => { state.settings.overwriteInstalled = e.target.checked; $("chkOverwrite").checked = e.target.checked; ipc("save_settings", { overwriteInstalled: e.target.checked }); };
  $("chkAutoBackport").onchange = e => { state.settings.autoBackportSmall = e.target.checked; $("chkSetAutoBp").checked = e.target.checked; ipc("save_settings", { autoBackportSmall: e.target.checked }); };
  $("chkSetAutoBp").onchange = e => { state.settings.autoBackportSmall = e.target.checked; $("chkAutoBackport").checked = e.target.checked; ipc("save_settings", { autoBackportSmall: e.target.checked }); };

  $("btnSendSelected").onclick = () => {
    const ids = Array.from(document.querySelectorAll(".q-chk:checked")).map(c => c.dataset.id);
    if (!ids.length) { toast("err", t("msg_select_pkg")); return; }
    ipc("send_selected", { ids, transport: state.settings.transportMode || "auto", deleteAfter: $("chkSenderDeleteAfter").checked });
  };
  $("btnSendAll").onclick = () => ipc("send_all", { transport: state.settings.transportMode || "auto", deleteAfter: $("chkSenderDeleteAfter").checked });
  $("btnPauseAll").onclick = async () => { await ipc("pause_all"); toast("ok", t("msg_paused")); };
  $("btnResumeAll").onclick = async () => { await ipc("resume_all"); toast("ok", t("msg_resumed")); };
  $("btnCancelAll").onclick = async () => { await ipc("cancel_all"); toast("ok", t("msg_cancelled")); };
  $("btnClearQueue").onclick = () => ipc("queue_clear");

  $("btnRtSearch").onclick = runRuTrackerSearch;
  $("rtSearchInput").onkeydown = e => { if (e.key === "Enter") runRuTrackerSearch(); };
  $("rtSearchInput").oninput = () => {
    if (rtSearchTimer) clearTimeout(rtSearchTimer);
    rtSearchTimer = setTimeout(runRuTrackerInstant, 120);
  };
  if ($("chkRtRusOnly")) $("chkRtRusOnly").onchange = runRuTrackerInstant;
  if ($("btnRtViewGrid")) $("btnRtViewGrid").onclick = () => {
    rtViewMode = "grid";
    try { localStorage.setItem("storm_rt_view", rtViewMode); } catch (_) {}
    renderRuTrackerPage();
  };
  if ($("btnRtViewTable")) $("btnRtViewTable").onclick = () => {
    rtViewMode = "table";
    try { localStorage.setItem("storm_rt_view", rtViewMode); } catch (_) {}
    renderRuTrackerPage();
  };
  if (typeof ResizeObserver !== "undefined") {
    let adaptTimer = null;
    const ro = new ResizeObserver(() => {
      if (adaptTimer) clearTimeout(adaptTimer);
      adaptTimer = setTimeout(() => {
        if (activePage === "rutracker") renderRuTrackerPage();
        else if (activePage === "portals") {
          if (activePortal === "fpkgi") renderFpkgiGrid(fpkgiCache);
          else renderPortalBufferPage();
        }
      }, 140);
    });
    if ($("rtGrid")) ro.observe($("rtGrid"));
    if ($("rtTableWrap")) ro.observe($("rtTableWrap"));
    if ($("portalGrid")) ro.observe($("portalGrid"));
    if ($("page-rutracker")) ro.observe($("page-rutracker"));
    if ($("page-portals")) ro.observe($("page-portals"));
  }
  if ($("btnRtRefreshIndex")) $("btnRtRefreshIndex").onclick = async () => {
    $("btnRtRefreshIndex").disabled = true;
    const r = await ipc("rutracker_refresh_index");
    $("btnRtRefreshIndex").disabled = false;
    if (r.ok) { toast("ok", `${t("rt_status_index")}: ${r.data.total}`); runRuTrackerInstant(); }
    else toast("err", r.error);
  };
  if ($("btnRtLogin")) $("btnRtLogin").onclick = showRuTrackerLoginModal;
  if ($("btnStFilterPs4")) $("btnStFilterPs4").onclick = () => { stFilterPs4 = true; $("btnStFilterPs4").classList.add("active-toggle"); $("btnStFilterAll").classList.remove("active-toggle"); loadStormTorrentState(); };
  if ($("btnStFilterAll")) $("btnStFilterAll").onclick = () => { stFilterPs4 = false; $("btnStFilterAll").classList.add("active-toggle"); $("btnStFilterPs4").classList.remove("active-toggle"); loadStormTorrentState(); };
  if ($("btnStRefresh")) $("btnStRefresh").onclick = loadStormTorrentState;
  if ($("btnStOpen")) $("btnStOpen").onclick = () => ipc("storm_torrent_open");

  document.querySelectorAll(".portal-tab").forEach(btn => btn.onclick = () => {
    document.querySelectorAll(".portal-tab").forEach(x => x.classList.remove("active"));
    btn.classList.add("active"); activePortal = btn.dataset.site; portalPage = 1; fpkgiPage = 1; loadPortal(true);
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
  $("btnFpkgiLoad").onclick = loadFpkgiFeed;

  $("btnStartDirect").onclick = () => {
    const u = $("dlDirectUrl").value.trim();
    if (!u) return;
    ipc("start_pipeline", { title: u.split("/").pop().slice(0, 60), source: "direct", url: u, kind: u.startsWith("magnet:") ? "magnet" : u.endsWith(".torrent") ? "torrent" : "direct", deleteAfter: $("chkPortalDeleteAfter").checked, autoInstall: true });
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
        <td><b>${esc(name)}</b></td>
        <td class="c-center mono">${pct.toFixed(1)}%</td>
        <td class="c-center">${esc(x.state || "-")}</td>
        <td class="c-center mono nowrap">${fmtBytes(x.size_bytes || x.sizeBytes || x.total_bytes || x.totalBytes || 0)}</td>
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
        <td><b>${esc(x.title)}</b></td>
        <td class="c-center mono nowrap">${x.sizeBytes ? fmtBytes(x.sizeBytes) : `${Number(x.sizeGb || 0).toFixed(2)} ${t("unit_gb")}`}</td>
        <td class="c-center mono">${x.seeds || 0} / ${x.peers || 0}</td>
        <td class="c-center nowrap"><button class="btn xs primary" data-tz-dl="${i}">${esc(t("download"))}</button></td>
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
        await ipc("start_pipeline", { title: it.title, source: "torznab", url: u, kind: u.startsWith("magnet:") ? "magnet" : "torrent", deleteAfter: $("chkPortalDeleteAfter").checked, autoInstall: true });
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
  $("btnDiscoverPs4").onclick = discoverPs4;
  $("btnAddConsole").onclick = async () => {
    const ip = $("manualIpInput").value.trim();
    const customPort = Number($("consolePortInput").value || 0);
    if (!ip) return;
    const r = await ipc("add_console_manual", { ip, customPort });
    toast(r.ok ? "ok" : "err", r.ok ? `${ip} (${portLabel(r.data.bestTransport, customPort)}:${r.data.bestPort})` : r.error);
    if (r.ok) loadConsoleApps();
  };
  $("btnDiagnostics").onclick = async () => {
    const r = await ipc("run_diagnostics");
    if (!r.ok) { toast("err", r.error); return; }
    const adv = r.data.networkAdvice;
    const advHtml = adv ? `<div class="card" style="border-color:${adv.tier === "fast_lan" ? "var(--ok)" : adv.tier === "bottleneck" ? "var(--err)" : "var(--amber)"}"><b>${esc(adv.speedMbps.toFixed(1))} ${esc(t("unit_mbs"))} (${esc(adv.tier)})</b><div class="muted" style="font-size:11.6px;margin-top:3px">${esc(adv.recommendation)}</div></div>` : "";
    openModal(t("diag_btn"), `${advHtml}<pre class="mono" style="font-size:11.2px">${esc(JSON.stringify(r.data, null, 2))}</pre>`);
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
  $("rngFanThreshold").oninput = e => { updateRangePct(e.target); $("lblFanVal").textContent = `${e.target.value} C`; };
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
  $("ghRepoSearch").oninput = renderGhRepo;
  $("btnGhRepoLoad").onclick = loadGhRepo;
  [["btnGhKindAll", "all"], ["btnGhKindPatch", "patch"], ["btnGhKindCheat", "cheat"]].forEach(([id, k]) => {
    $(id).onclick = () => {
      ghRepoKind = k;
      ["btnGhKindAll", "btnGhKindPatch", "btnGhKindCheat"].forEach(x => $(x).classList.toggle("active-toggle", x === id));
      loadGhRepo();
    };
  });
  $("btnGhCfgLoad").onclick = loadGhConfig;
  $("btnGhCfgSave").onclick = async () => {
    const values = {};
    document.querySelectorAll(".gh-cfg-chk").forEach(ch => { values[ch.dataset.cfgk] = ch.checked ? "1" : "0"; });
    const r = await ipc("goldhen_config_save", { values });
    toast(r.ok ? "ok" : "err", r.ok ? t("gh_cfg_saved") : r.error);
  };
  $("btnGhPlgLoad").onclick = loadGhPlugins;
  $("btnGhPlgSave").onclick = async () => {
    const r = await ipc("goldhen_plugins_ini_save", { raw: $("ghPluginsIniText").value });
    toast(r.ok ? "ok" : "err", r.ok ? t("gh_plg_saved") : r.error);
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
    loadLocalFs(parent || localCurrentPath);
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
  $("btnFtpSearch").onclick = async () => {
    const pat = $("ftpSearchInput").value.trim();
    if (!pat) return;
    const r = await ipc("ftp_search", { path: remoteCurrentPath, pattern: pat });
    toast(r.ok ? "ok" : "err", r.ok ? `${t("msg_hits")} ${(r.data || []).length}` : r.error);
  };
  $("btnFtpMkdir").onclick = () => {
    openModal(t("btn_mkdir"), `<input class="input" id="mkDirVal" placeholder="${esc(t("folder_name_ph"))}"/>`, [
      { label: t("cancel"), onClick: closeModal },
      { label: t("btn_add"), cls: "primary", onClick: async () => {
        const name = $("mkDirVal").value.trim();
        if (!name) return;
        await ipc("ftp_mkdir", { path: `${remoteCurrentPath.replace(/\/$/, "")}/${name}` });
        closeModal(); loadFtp(remoteCurrentPath);
      } },
    ]);
  };

  // Backport, Remarry, Keystone, USB & Interactive SFO Editor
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
  function renderSfoEditor(path, meta) {
    sfoCurrentPath = path;
    const wrap = $("sfoEditTableWrap");
    if (!wrap || !meta) return;
    const fields = [
      ["TITLE", meta.title || ""],
      ["TITLE_ID", meta.titleId || ""],
      ["APP_VER", meta.appVer || meta.version || ""],
      ["VERSION", meta.version || ""],
      ["MIN_FW", meta.minFw || ""],
      ["SDK_VER", meta.sdkVer || ""],
      ["CATEGORY", meta.sfoCategory || ""],
    ];
    wrap.innerHTML = `<table class="sfo-edit-table"><thead><tr><th>${esc(t("sfo_key"))}</th><th>${esc(t("sfo_val"))}</th></tr></thead><tbody>${fields.map(([k, v]) => `<tr><td class="mono"><b>${esc(k)}</b></td><td><input class="input sfo-field" data-sfok="${esc(k)}" value="${esc(v)}"/></td></tr>`).join("")}</tbody></table>`;
    if ($("sfoOut")) $("sfoOut").textContent = `${meta.fileName || path} | ${meta.isFpkg ? "FPKG" : "RETAIL"} | ${fmtBytes(meta.sizeBytes || 0)}`;
  }

  $("btnBpPickPkg").onclick = () => ipc("pick_files", { mode: "backportPkg" });
  if ($("btnRmPickBase")) $("btnRmPickBase").onclick = () => ipc("pick_files", { mode: "remarryBase" });
  if ($("btnRmPickUpdate")) $("btnRmPickUpdate").onclick = () => ipc("pick_files", { mode: "remarryUpdate" });
  if ($("btnSfoPickPkg")) $("btnSfoPickPkg").onclick = () => ipc("pick_files", { mode: "backportPkg" });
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
    const updates = [];
    document.querySelectorAll(".sfo-field").forEach(inp => {
      const k = inp.dataset.sfok;
      if (k && k !== "MIN_FW" && k !== "SDK_VER") updates.push({ key: k, value: inp.value });
    });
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
      <div class="set-field"><span class="set-label">PKG</span><input class="input" id="ksiPkg" value="${esc($("rmBasePath").value.trim() || $("bpPkgPath").value.trim())}"/></div>
      <div class="set-field"><span class="set-label">Keystone</span><input class="input" id="ksiFile" placeholder="C:\\path\\keystone"/></div>
    `, [
      { label: t("cancel"), onClick: closeModal },
      { label: t("ks_inject"), cls: "primary", onClick: async () => {
        const r = await ipc("inject_keystone", { pkgPath: $("ksiPkg").value.trim(), keystonePath: $("ksiFile").value.trim() });
        toast(r.ok ? "ok" : "err", r.ok ? t("ks_present") : r.error);
        if (r.ok) closeModal();
      } },
    ]);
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
  if ($("btnSetCheckUpd")) $("btnSetCheckUpd").onclick = () => ipc("check_updates", { manual: true, mirror: state.settings.updateMirror || "github" });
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
  if ($("btnOpenStormTorrentSet")) $("btnOpenStormTorrentSet").onclick = () => ipc("storm_torrent_open");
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

  async function pollTelemetry() {
    try {
      const r = await ipc("app_telemetry");
      if (r.ok) { telemetry = r.data; renderFooter(); if (activeSettingsTab === "about") renderAboutTab(); }
    } catch (_) {}
  }

  let esConnectedOnce = false;
  const es = new EventSource(`/api/events${TOKEN ? "?token=" + encodeURIComponent(TOKEN) : ""}`);
  es.onopen = () => {
    if (esConnectedOnce) {
      ipc("get_state").then(r => { if (r.ok) applyState(r.data); }).catch(() => {});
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
        if (activePage === "console" && activeConsoleTab === "klog") renderKlog();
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
            ipc("rutracker_instant_search", { query: q, rusOnly, limit: 5000 }).then(r => {
              if (r.ok && r.data) {
                rtHitsCache = r.data.hits || [];
                rtIndexTotal = Number(r.data.indexTotal || rtIndexTotal);
                renderRuTrackerPage();
              }
            });
          }
        } else if (activePage === "portals" && synSite === activePortal && !($("portalSearchInput") && $("portalSearchInput").value.trim())) {
          const seq = portalLoadSeq;
          ipc("portal_browse", { site: activePortal, query: "", page: 1, subCat: activePortal === "pshome" ? pshomeSubCat : "" }).then(r => {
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
          ipc("inspect_pkg", { path }).then(r => { if (r.ok) renderSfoEditor(path, r.data); });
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
          const port = Number($("ghBinPortInput").value || state.settings.manualPayloadPort || 9090);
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
    } catch (_) {}
  };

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
      getState: () => state,
      getToken: () => TOKEN,
    });
  }
  ipc("get_state").then(r => { if (r.ok) { applyState(r.data); pollTelemetry(); } });
  setInterval(pollTelemetry, 5000);
})();
