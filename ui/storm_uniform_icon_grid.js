/* ============================================================================
   STORM HYPER VELVET - Uniform Auto-Sizing 3-Line Icon Tile Grid (SSOT 2.0.0)
   Guarantees:
     1. Up to 3 lines of label text, strictly full-word wrapping (0 mid-word splits)
     2. Zero ellipsis (...) and zero abbreviations
     3. Every tile matches max(width) x max(height) across active font & viewport
     4. Balanced column count: rows = ceil(N / maxCols), cols = ceil(N / rows)
   ============================================================================ */

(function (global) {
  "use strict";

  function countWrappedLines(words, measureWord, spaceW, maxW) {
    let lines = 1;
    let lineW = 0;
    for (let i = 0; i < words.length; i++) {
      const ww = measureWord(words[i]);
      if (lineW === 0) {
        lineW = ww;
      } else if (lineW + spaceW + ww <= maxW) {
        lineW += spaceW + ww;
      } else {
        lines++;
        lineW = ww;
      }
    }
    return lines;
  }

  function syncUniformIconGrid(gridEl, opts) {
    if (!gridEl) return null;
    const options = opts || {};
    const maxLines = options.maxLines || 3;
    const tileSelector = options.tileSelector || ".hv-icon-tile";
    const labelSelector = options.labelSelector || ".hv-icon-label";
    const tiles = Array.from(gridEl.querySelectorAll(tileSelector));
    if (!tiles.length) return null;

    const gridW = Math.floor(gridEl.getBoundingClientRect().width);
    if (gridW <= 0) return null;

    const firstTile = tiles[0];
    const firstLabel = firstTile.querySelector(labelSelector);
    if (!firstLabel) return null;

    const tileCs = getComputedStyle(firstTile);
    const labelCs = getComputedStyle(firstLabel);
    const gridCs = getComputedStyle(gridEl);

    const padX =
      parseFloat(tileCs.paddingLeft) +
      parseFloat(tileCs.paddingRight) +
      parseFloat(tileCs.borderLeftWidth) +
      parseFloat(tileCs.borderRightWidth);
    const gap = parseFloat(gridCs.columnGap) || 6;

    const probe = document.createElement("span");
    probe.style.cssText =
      "position:absolute;visibility:hidden;pointer-events:none;white-space:nowrap;top:-9999px;left:-9999px;";
    probe.style.fontFamily = labelCs.fontFamily;
    probe.style.fontSize = labelCs.fontSize;
    probe.style.fontWeight = labelCs.fontWeight;
    probe.style.letterSpacing = labelCs.letterSpacing;
    gridEl.appendChild(probe);

    const wordCache = new Map();
    const measureWord = function (w) {
      if (wordCache.has(w)) return wordCache.get(w);
      probe.textContent = w;
      const width = Math.ceil(probe.getBoundingClientRect().width);
      wordCache.set(w, width);
      return width;
    };
    probe.innerHTML = "&nbsp;";
    const spaceW = Math.max(3, Math.ceil(probe.getBoundingClientRect().width));

    const labelWordLists = tiles.map(function (t) {
      const lbl = t.querySelector(labelSelector);
      const raw = (lbl && lbl.textContent ? lbl.textContent : "").trim();
      return raw ? raw.split(/\s+/) : [];
    });

    let maxWordW = options.minContentWidth || 60;
    for (let i = 0; i < labelWordLists.length; i++) {
      const words = labelWordLists[i];
      for (let j = 0; j < words.length; j++) {
        const ww = measureWord(words[j]);
        if (ww > maxWordW) maxWordW = ww;
      }
    }

    const maxAllowedContentW = Math.max(maxWordW + 4, gridW - padX - 2);
    let requiredContentW = Math.min(maxAllowedContentW, maxWordW + 4);

    const fitsAllInLimit = function (w) {
      for (let i = 0; i < labelWordLists.length; i++) {
        if (countWrappedLines(labelWordLists[i], measureWord, spaceW, w) > maxLines) {
          return false;
        }
      }
      return true;
    };

    if (!fitsAllInLimit(requiredContentW)) {
      let lo = requiredContentW;
      let hi = maxAllowedContentW;
      while (lo < hi) {
        const mid = Math.floor((lo + hi) / 2);
        if (fitsAllInLimit(mid)) {
          hi = mid;
        } else {
          lo = mid + 1;
        }
      }
      requiredContentW = lo;
    }

    probe.remove();

    const requiredTileW = Math.ceil(requiredContentW + padX + 2);
    const maxCols = Math.max(1, Math.floor((gridW + gap) / (requiredTileW + gap)));
    let rows = Math.ceil(tiles.length / maxCols);
    let cols = Math.max(1, Math.ceil(tiles.length / rows));

    const lineH = parseFloat(labelCs.lineHeight) || parseFloat(labelCs.fontSize) * 1.24;
    while (cols > 1) {
      gridEl.style.gridTemplateColumns = "repeat(" + cols + ", minmax(0, 1fr))";
      gridEl.style.gridAutoRows = "auto";
      tiles.forEach(function (t) { t.style.height = "auto"; });

      let anyOverflow = false;
      for (let i = 0; i < tiles.length; i++) {
        const lbl = tiles[i].querySelector(labelSelector);
        const r = lbl.getBoundingClientRect();
        const linesRendered = Math.round(r.height / lineH);
        if (lbl.scrollWidth > lbl.clientWidth + 1 || linesRendered > maxLines) {
          anyOverflow = true;
          break;
        }
      }
      if (!anyOverflow) break;
      cols--;
      rows = Math.ceil(tiles.length / cols);
      cols = Math.max(1, Math.min(cols, Math.ceil(tiles.length / rows)));
    }

    gridEl.style.gridTemplateColumns = "repeat(" + cols + ", minmax(0, 1fr))";
    gridEl.style.gridAutoRows = "auto";
    tiles.forEach(function (t) { t.style.height = "auto"; });

    let maxTileH = 0;
    let maxLinesSeen = 1;
    for (let i = 0; i < tiles.length; i++) {
      const th = Math.ceil(tiles[i].getBoundingClientRect().height);
      if (th > maxTileH) maxTileH = th;
      const lbl = tiles[i].querySelector(labelSelector);
      const lines = Math.max(1, Math.round(lbl.getBoundingClientRect().height / lineH));
      if (lines > maxLinesSeen) maxLinesSeen = lines;
    }

    gridEl.style.gridAutoRows = maxTileH + "px";
    tiles.forEach(function (t) { t.style.height = "100%"; });

    return {
      width: Math.round(tiles[0].getBoundingClientRect().width),
      height: Math.round(tiles[0].getBoundingClientRect().height),
      cols: cols,
      maxLinesSeen: maxLinesSeen
    };
  }

  function attachUniformIconGridObserver(gridEl, opts) {
    if (!gridEl) return null;
    let lastW = -1;
    const run = function (force) {
      const w = Math.floor(gridEl.getBoundingClientRect().width);
      if (!force && Math.abs(w - lastW) < 1) return;
      lastW = w;
      syncUniformIconGrid(gridEl, opts);
    };
    run(true);
    if (document.fonts && document.fonts.ready) {
      document.fonts.ready.then(function () { run(true); });
    }
    if (typeof ResizeObserver === "undefined") return null;
    const ro = new ResizeObserver(function () { run(false); });
    ro.observe(gridEl);
    return ro;
  }

  global.StormUniformIconGrid = {
    sync: syncUniformIconGrid,
    observe: attachUniformIconGridObserver
  };
})(typeof window !== "undefined" ? window : globalThis);
