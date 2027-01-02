// STORM PS4 PKG SENDER - PS4 / PS4 Pro Remote Play Client (WebCodecs H.264 + Opus + Gamepad + Mobile DS4 Touch Overlay)
(function () {
  const BTN = {
    CROSS: 1 << 0,
    CIRCLE: 1 << 1,
    SQUARE: 1 << 2,
    TRIANGLE: 1 << 3,
    DPAD_LEFT: 1 << 4,
    DPAD_RIGHT: 1 << 5,
    DPAD_UP: 1 << 6,
    DPAD_DOWN: 1 << 7,
    L1: 1 << 8,
    R1: 1 << 9,
    L3: 1 << 10,
    R3: 1 << 11,
    OPTIONS: 1 << 12,
    SHARE: 1 << 13,
    TOUCHPAD: 1 << 14,
    PS: 1 << 15,
  };

  let deps = null;
  let initialized = false;
  let ws = null;
  let wsReconnectTimer = null;
  let videoDecoder = null;
  let videoConfiguredCodec = "";
  let waitingForKey = true;
  let audioDecoder = null;
  let audioCtx = null;
  let gainNode = null;
  let nextAudioTime = 0;
  let muted = false;
  let volume = 0.85;
  let streamState = "idle"; // idle | connecting | streaming | error
  let selectedProfileId = "";
  let discoveredHosts = [];
  let rpQuality = "720p";
  let rpFps = 60;
  let rpBitrate = 12000;
  let showHud = true;
  let showTouch = false;
  let touchOpacity = 72;
  let touchScale = 100;
  let inputLoopTimer = null;
  let lastReportSig = "";
  let gamepadConnectedName = "";
  let localFramesDrawn = 0;
  let localFpsTs = 0;
  let localMeasuredFps = 0;
  let latestTelemetry = {
    width: 0, height: 0, nativeWidth: 0, nativeHeight: 0,
    fps: 0, targetFps: 60, bitrateKbps: 0, lossPct: 0,
    serverType: "PS4", upscaled: false,
  };

  // Single reused WebGL2 CAS Super-Resolution + High-Refresh Pacing renderer (Q31 Shield T129)
  const RES_DIMS = {
    "360p": [640, 360],
    "540p": [960, 540],
    "720p": [1280, 720],
    "1080p": [1920, 1080],
    "1440p": [2560, 1440],
    "1600p": [2844, 1600],
    "1800p": [3200, 1800],
    "2160p": [3840, 2160],
  };
  let glState = null; // { gl, prog, texCurr, texPrev, uTexSize, uSharpen, uBlend, texAllocW, texAllocH, failed }
  let hasCurrFrame = false;
  let hasPrevFrame = false;
  let pendingVideoFrame = null;
  let pendingScreenshotCallback = null;
  let lastFrameTs = 0;
  let lastPacedDrawTs = 0;
  let prevFrameIntervalMs = 16.67;
  let framePaceRaf = null;
  let pacedFramesDrawn = 0;
  let pacedFpsTs = 0;
  let pacedMeasuredFps = 0;

  // Input layers merged together at 125 Hz (Gamepad + Keyboard + Mobile Touch)
  const kbState = { buttons: 0, lx: 0, ly: 0, rx: 0, ry: 0, l2: 0, r2: 0 };
  const touchState = {
    buttons: 0,
    lx: 0,
    ly: 0,
    rx: 0,
    ry: 0,
    l2: 0,
    r2: 0,
    touches: [
      { active: false, id: 1, x: 0, y: 0 },
      { active: false, id: 2, x: 0, y: 0 },
    ],
  };
  const pressedKeys = new Set();

  const $ = id => document.getElementById(id);
  const t = k => (deps ? deps.t(k) : k);
  const esc = s => (deps ? deps.esc(s) : String(s || ""));
  const ipc = (c, p) => (deps ? deps.ipc(c, p) : Promise.resolve({ ok: false, error: "Not initialized" }));
  const toast = (k, m) => deps && deps.toast(k, m);
  const getState = () => (deps ? deps.getState() : {});
  const isTouchDevice = () =>
    (getState().platform === "android") ||
    (typeof navigator !== "undefined" && navigator.maxTouchPoints > 0 && window.innerWidth <= 1180);

  function notifyAndroidRemotePlay(active) {
    if (window.StormAndroid && typeof window.StormAndroid.onAction === "function") {
      try {
        window.StormAndroid.onAction(JSON.stringify({
          action: "setRemotePlayMode",
          active: !!active,
          landscape: !!active,
        }));
      } catch (err) { console.debug("[RemotePlay:androidMode]", err); }
    }
  }

  function extractAvcCodecFromAnnexB(bytes) {
    for (let i = 0; i + 7 < bytes.length; i++) {
      if (bytes[i] === 0 && bytes[i + 1] === 0) {
        let off = -1;
        if (bytes[i + 2] === 1) off = i + 3;
        else if (bytes[i + 2] === 0 && bytes[i + 3] === 1) off = i + 4;
        if (off > 0 && off + 3 < bytes.length && (bytes[off] & 0x1f) === 7) {
          const p = bytes[off + 1].toString(16).padStart(2, "0");
          const c = bytes[off + 2].toString(16).padStart(2, "0");
          const l = bytes[off + 3].toString(16).padStart(2, "0");
          return `avc1.${p}${c}${l}`;
        }
      }
    }
    return "";
  }

  function ensureGlRenderer() {
    if (glState && glState.gl) return glState;
    if (glState && glState.failed) return null;
    const canvas = $("rpVideoCanvas");
    if (!canvas) return null;
    if (!canvas._stormCtxLossBound) {
      canvas._stormCtxLossBound = true;
      canvas.addEventListener("webglcontextlost", ev => {
        ev.preventDefault();
        glState = null;
        hasCurrFrame = false;
        hasPrevFrame = false;
      }, false);
      canvas.addEventListener("webglcontextrestored", () => {
        glState = null;
        hasCurrFrame = false;
        hasPrevFrame = false;
      }, false);
    }
    let gl = null;
    try {
      gl = canvas.getContext("webgl2", {
        alpha: false, antialias: false, depth: false, stencil: false,
        desynchronized: true, preserveDrawingBuffer: false, powerPreference: "high-performance",
      });
    } catch (err) {
      console.debug("[RemotePlay:webgl2Init]", err);
    }
    if (!gl) {
      glState = { gl: null, failed: true };
      return null;
    }
    const vsSrc = `#version 300 es
      in vec2 aPos;
      out vec2 vUv;
      void main() {
        vUv = vec2(aPos.x * 0.5 + 0.5, 0.5 - aPos.y * 0.5);
        gl_Position = vec4(aPos, 0.0, 1.0);
      }`;
    // AMD FidelityFX CAS-inspired 5-tap contrast-adaptive sharpening + temporal high-FPS blend
    const fsSrc = `#version 300 es
      precision highp float;
      in vec2 vUv;
      out vec4 fragColor;
      uniform sampler2D uCurr;
      uniform sampler2D uPrev;
      uniform vec2 uTexSize;
      uniform float uSharpen;
      uniform float uBlend;
      vec3 sampleMixed(vec2 uv) {
        vec3 c = texture(uCurr, uv).rgb;
        if (uBlend > 0.001) {
          vec3 p = texture(uPrev, uv).rgb;
          c = mix(p, c, clamp(uBlend, 0.0, 1.0));
        }
        return c;
      }
      void main() {
        vec2 px = 1.0 / max(uTexSize, vec2(1.0));
        vec3 c = sampleMixed(vUv);
        if (uSharpen <= 0.001) {
          fragColor = vec4(c, 1.0);
          return;
        }
        vec3 n = sampleMixed(vUv + vec2(0.0, -px.y));
        vec3 s = sampleMixed(vUv + vec2(0.0, px.y));
        vec3 e = sampleMixed(vUv + vec2(px.x, 0.0));
        vec3 w = sampleMixed(vUv + vec2(-px.x, 0.0));
        vec3 mn = min(min(n, s), min(e, min(w, c)));
        vec3 mx = max(max(n, s), max(e, max(w, c)));
        vec3 amp = clamp(min(mn, 1.0 - mx) / max(mx, vec3(0.0001)), 0.0, 1.0);
        amp = sqrt(amp);
        float peak = -1.0 / mix(8.0, 5.0, clamp(uSharpen, 0.0, 1.0));
        vec3 wgt = amp * peak;
        vec3 outC = (c + (n + s + e + w) * wgt) / max(vec3(1.0) + 4.0 * wgt, vec3(0.0001));
        fragColor = vec4(clamp(outC, 0.0, 1.0), 1.0);
      }`;
    const compile = (type, src) => {
      const sh = gl.createShader(type);
      gl.shaderSource(sh, src);
      gl.compileShader(sh);
      if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
        console.debug("[RemotePlay:shaderErr]", gl.getShaderInfoLog(sh));
        gl.deleteShader(sh);
        return null;
      }
      return sh;
    };
    const vs = compile(gl.VERTEX_SHADER, vsSrc);
    const fs = compile(gl.FRAGMENT_SHADER, fsSrc);
    if (!vs || !fs) {
      glState = { gl: null, failed: true };
      return null;
    }
    const prog = gl.createProgram();
    gl.attachShader(prog, vs);
    gl.attachShader(prog, fs);
    gl.linkProgram(prog);
    gl.deleteShader(vs);
    gl.deleteShader(fs);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
      console.debug("[RemotePlay:linkErr]", gl.getProgramInfoLog(prog));
      glState = { gl: null, failed: true };
      return null;
    }
    const vbo = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
    const aPos = gl.getAttribLocation(prog, "aPos");
    gl.enableVertexAttribArray(aPos);
    gl.vertexAttribPointer(aPos, 2, gl.FLOAT, false, 0, 0);
    const makeTex = () => {
      const tx = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, tx);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      return tx;
    };
    const texCurr = makeTex();
    const texPrev = makeTex();
    gl.useProgram(prog);
    gl.uniform1i(gl.getUniformLocation(prog, "uCurr"), 0);
    gl.uniform1i(gl.getUniformLocation(prog, "uPrev"), 1);
    glState = {
      gl, prog, texCurr, texPrev, failed: false,
      texAllocW: 0, texAllocH: 0,
      uTexSize: gl.getUniformLocation(prog, "uTexSize"),
      uSharpen: gl.getUniformLocation(prog, "uSharpen"),
      uBlend: gl.getUniformLocation(prog, "uBlend"),
    };
    return glState;
  }

  function renderGlFrame(blendAlpha) {
    if (!glState || !glState.gl) return;
    const { gl, prog, texCurr, texPrev, uTexSize, uSharpen, uBlend } = glState;
    const canvas = $("rpVideoCanvas");
    if (!canvas) return;
    const [tw, th] = RES_DIMS[rpQuality] || [latestTelemetry.nativeWidth || 1280, latestTelemetry.nativeHeight || 720];
    if (canvas.width !== tw || canvas.height !== th) {
      canvas.width = tw;
      canvas.height = th;
    }
    const nw = latestTelemetry.nativeWidth || 1280;
    const nh = latestTelemetry.nativeHeight || 720;
    const isUpscaled = tw > nw || th > nh;
    const sharpenAmt = isUpscaled ? (tw >= 3200 ? 0.85 : tw >= 2560 ? 0.72 : 0.58) : 0.18;
    gl.viewport(0, 0, canvas.width, canvas.height);
    gl.useProgram(prog);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, texCurr);
    gl.activeTexture(gl.TEXTURE1);
    gl.bindTexture(gl.TEXTURE_2D, texPrev);
    gl.uniform2f(uTexSize, nw, nh);
    gl.uniform1f(uSharpen, sharpenAmt);
    gl.uniform1f(uBlend, hasPrevFrame ? blendAlpha : 1.0);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
  }

  function consumePendingScreenshot(canvas) {
    if (!pendingScreenshotCallback || !canvas) return;
    const cb = pendingScreenshotCallback;
    pendingScreenshotCallback = null;
    try {
      canvas.toBlob(cb, "image/png");
    } catch (err) {
      console.debug("[RemotePlay:screenshot]", err);
    }
  }

  function startFramePacer() {
    if (framePaceRaf !== null) return;
    const tick = now => {
      framePaceRaf = requestAnimationFrame(tick);
      if (streamState !== "streaming") return;
      if (pendingVideoFrame) {
        const frame = pendingVideoFrame;
        pendingVideoFrame = null;
        try {
          latestTelemetry.nativeWidth = frame.displayWidth;
          latestTelemetry.nativeHeight = frame.displayHeight;
          const [targetW, targetH] = RES_DIMS[rpQuality] || [frame.displayWidth, frame.displayHeight];
          latestTelemetry.width = targetW;
          latestTelemetry.height = targetH;
          latestTelemetry.upscaled = targetW > frame.displayWidth || targetH > frame.displayHeight;

          const gls = ensureGlRenderer();
          const canvas = $("rpVideoCanvas");
          if (gls && gls.gl) {
            const { gl } = gls;
            if (lastFrameTs > 0) {
              const dt = now - lastFrameTs;
              if (dt >= 4 && dt <= 100) prevFrameIntervalMs = prevFrameIntervalMs * 0.7 + dt * 0.3;
            }
            lastFrameTs = now;
            lastPacedDrawTs = now;
            const fw = frame.displayWidth;
            const fh = frame.displayHeight;
            if (gls.texAllocW !== fw || gls.texAllocH !== fh) {
              gl.bindTexture(gl.TEXTURE_2D, gls.texPrev);
              gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, fw, fh, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
              gl.bindTexture(gl.TEXTURE_2D, gls.texCurr);
              gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, frame);
              gls.texAllocW = fw;
              gls.texAllocH = fh;
              hasPrevFrame = false;
            } else {
              if (hasCurrFrame) {
                const tmp = gls.texPrev;
                gls.texPrev = gls.texCurr;
                gls.texCurr = tmp;
                hasPrevFrame = true;
              }
              gl.bindTexture(gl.TEXTURE_2D, gls.texCurr);
              gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, gl.RGBA, gl.UNSIGNED_BYTE, frame);
            }
            hasCurrFrame = true;
            renderGlFrame(1.0);
            consumePendingScreenshot(canvas);
          } else if (canvas) {
            if (canvas.width !== targetW || canvas.height !== targetH) {
              canvas.width = targetW;
              canvas.height = targetH;
            }
            const ctx = canvas.getContext("2d", { alpha: false, desynchronized: true });
            if (ctx) {
              ctx.imageSmoothingEnabled = true;
              ctx.imageSmoothingQuality = "high";
              ctx.drawImage(frame, 0, 0, canvas.width, canvas.height);
              consumePendingScreenshot(canvas);
            }
          }
          localFramesDrawn++;
          if (!localFpsTs) localFpsTs = now;
          if (now - localFpsTs >= 1000) {
            localMeasuredFps = Math.round((localFramesDrawn * 10000) / (now - localFpsTs)) / 10;
            localFramesDrawn = 0;
            localFpsTs = now;
            renderHud();
          }
        } finally {
          frame.close();
        }
        return;
      }
      if (pendingScreenshotCallback && glState && glState.gl && hasCurrFrame) {
        renderGlFrame(1.0);
        consumePendingScreenshot($("rpVideoCanvas"));
      }
      if (rpFps > 60 && glState && glState.gl && hasCurrFrame && lastFrameTs) {
        const targetInterval = 1000 / rpFps;
        if (now - lastPacedDrawTs < targetInterval * 0.92) return;
        lastPacedDrawTs = now;
        renderGlFrame(1.0);
        pacedFramesDrawn++;
        if (!pacedFpsTs) pacedFpsTs = now;
        if (now - pacedFpsTs >= 1000) {
          pacedMeasuredFps = Math.round((pacedFramesDrawn * 10000) / (now - pacedFpsTs)) / 10;
          pacedFramesDrawn = 0;
          pacedFpsTs = now;
          renderHud();
        }
      }
    };
    framePaceRaf = requestAnimationFrame(tick);
  }

  function stopFramePacer() {
    if (framePaceRaf !== null) {
      cancelAnimationFrame(framePaceRaf);
      framePaceRaf = null;
    }
    if (pendingVideoFrame) {
      try { pendingVideoFrame.close(); } catch (err) { console.debug("[RemotePlay:closePendingFrame]", err); }
      pendingVideoFrame = null;
    }
    pendingScreenshotCallback = null;
    pacedFramesDrawn = 0;
    pacedFpsTs = 0;
    pacedMeasuredFps = 0;
    hasCurrFrame = false;
    hasPrevFrame = false;
    lastFrameTs = 0;
    lastPacedDrawTs = 0;
  }

  function ensureVideoDecoder(codecStr) {
    if (typeof VideoDecoder === "undefined") {
      toast("err", t("rp_err_no_webcodecs"));
      return false;
    }
    const codec = codecStr || videoConfiguredCodec || "avc1.640028";
    if (videoDecoder && videoDecoder.state === "configured" && videoConfiguredCodec === codec) {
      return true;
    }
    closeVideoDecoder();
    try {
      videoDecoder = new VideoDecoder({
        output: frame => {
          // Newest-frame-wins VSync slot: never let decoded frames stall or accumulate latency
          if (pendingVideoFrame) {
            try { pendingVideoFrame.close(); } catch (err) { console.debug("[RemotePlay:dropPendingFrame]", err); }
          }
          pendingVideoFrame = frame;
        },
        error: err => {
          console.debug("[RemotePlay:videoDecoder]", err);
          waitingForKey = true;
          sendWsControl({ cmd: "requestIdr" });
        },
      });
      videoDecoder.configure({
        codec,
        hardwareAcceleration: "prefer-hardware",
        optimizeForLatency: true,
      });
      videoConfiguredCodec = codec;
      waitingForKey = true;
      return true;
    } catch (err) {
      console.debug("[RemotePlay:ensureVideoDecoder]", err);
      return false;
    }
  }

  function closeVideoDecoder() {
    if (videoDecoder) {
      try { videoDecoder.close(); } catch (err) { console.debug("[RemotePlay:closeVideoDecoder]", err); }
      videoDecoder = null;
    }
    videoConfiguredCodec = "";
    waitingForKey = true;
  }

  function ensureAudioDecoder(sampleRate = 48000, channels = 2) {
    try {
      const AC = window.AudioContext || window.webkitAudioContext;
      if (!AC) return;
      if (!audioCtx) {
        audioCtx = new AC({ sampleRate, latencyHint: "interactive" });
        gainNode = audioCtx.createGain();
        gainNode.gain.value = muted ? 0 : volume;
        gainNode.connect(audioCtx.destination);
      }
      if (audioCtx.state === "suspended") {
        audioCtx.resume().catch(err => console.debug("[RemotePlay:audioResume]", err));
      }
      if (typeof AudioDecoder === "undefined") return;
      if (audioDecoder && audioDecoder.state === "configured") return;
      closeAudioDecoder();
      audioDecoder = new AudioDecoder({
        output: audioData => {
          try {
            if (!audioCtx || !gainNode || audioCtx.state !== "running") return;
            const nCh = audioData.numberOfChannels || 2;
            const nFr = audioData.numberOfFrames;
            if (!nFr) return;
            const abuf = audioCtx.createBuffer(nCh, nFr, audioData.sampleRate || 48000);
            const fmt = String(audioData.format || "");
            if (fmt.includes("planar")) {
              for (let ch = 0; ch < nCh; ch++) {
                const f32 = new Float32Array(nFr);
                audioData.copyTo(f32, { planeIndex: ch, format: "f32-planar" });
                abuf.copyToChannel(f32, ch);
              }
            } else {
              const inter = new Float32Array(nFr * nCh);
              audioData.copyTo(inter, { planeIndex: 0, format: "f32" });
              for (let ch = 0; ch < nCh; ch++) {
                const chan = abuf.getChannelData(ch);
                for (let i = 0; i < nFr; i++) chan[i] = inter[i * nCh + ch];
              }
            }
            const src = audioCtx.createBufferSource();
            src.buffer = abuf;
            src.connect(gainNode);
            const now = audioCtx.currentTime;
            if (nextAudioTime < now + 0.01 || nextAudioTime > now + 0.14) {
              nextAudioTime = now + 0.025;
            }
            src.start(nextAudioTime);
            nextAudioTime += abuf.duration;
          } catch (err) {
            console.debug("[RemotePlay:audioFrame]", err);
          } finally {
            audioData.close();
          }
        },
        error: err => { console.debug("[RemotePlay:audioDecoder]", err); },
      });
      audioDecoder.configure({
        codec: "opus",
        sampleRate,
        numberOfChannels: channels,
      });
    } catch (err) { console.debug("[RemotePlay:ensureAudioDecoder]", err); }
  }

  function closeAudioDecoder() {
    if (audioDecoder) {
      try { audioDecoder.close(); } catch (err) { console.debug("[RemotePlay:closeAudioDecoder]", err); }
      audioDecoder = null;
    }
    if (audioCtx && audioCtx.state === "running") {
      try { audioCtx.suspend().catch(err => console.debug("[RemotePlay:audioSuspend]", err)); } catch (err) { console.debug("[RemotePlay:audioSuspend]", err); }
    }
    nextAudioTime = 0;
  }

  function sendWsControl(obj) {
    if (!ws || ws.readyState !== WebSocket.OPEN) return;
    const enc = new TextEncoder().encode(JSON.stringify(obj));
    const buf = new Uint8Array(1 + enc.length);
    buf[0] = 0x11;
    buf.set(enc, 1);
    try { ws.send(buf); } catch (err) { console.debug("[RemotePlay:sendWsControl]", err); }
  }

  function connectWs() {
    if (ws && (ws.readyState === WebSocket.OPEN || ws.readyState === WebSocket.CONNECTING)) return;
    const tok = deps ? deps.getToken() : "";
    const proto = location.protocol === "https:" ? "wss:" : "ws:";
    const url = `${proto}//${location.host}/api/remoteplay/ws${tok ? "?token=" + encodeURIComponent(tok) : ""}`;
    try {
      ws = new WebSocket(url);
      ws.binaryType = "arraybuffer";
    } catch (err) {
      console.debug("[RemotePlay:connectWs]", err);
      return;
    }
    ws.onmessage = ev => {
      if (!(ev.data instanceof ArrayBuffer)) return;
      const bytes = new Uint8Array(ev.data);
      if (bytes.length < 2) return;
      const tag = bytes[0];
      if (tag === 0x01 && bytes.length > 6) {
        const isKey = (bytes[1] & 1) !== 0;
        const view = new DataView(ev.data);
        const ptsUs = view.getUint32(2, true);
        const payload = bytes.subarray(6);
        if (isKey) {
          const detected = extractAvcCodecFromAnnexB(payload);
          ensureVideoDecoder(detected || videoConfiguredCodec || "avc1.640028");
          waitingForKey = false;
        }
        if (waitingForKey || !videoDecoder || videoDecoder.state !== "configured") return;
        // Never drop isolated delta frames (that corrupts H.264 reference chain); instead cleanly resync on IDR.
        if (!isKey && videoDecoder.decodeQueueSize > 8) {
          waitingForKey = true;
          sendWsControl({ cmd: "requestIdr" });
          return;
        }
        try {
          videoDecoder.decode(new EncodedVideoChunk({
            type: isKey ? "key" : "delta",
            timestamp: ptsUs,
            data: payload,
          }));
        } catch (err) {
          console.debug("[RemotePlay:decodeVideo]", err);
          waitingForKey = true;
          sendWsControl({ cmd: "requestIdr" });
        }
      } else if (tag === 0x02 && bytes.length > 5) {
        if (!audioDecoder || audioDecoder.state !== "configured" || muted) return;
        const view = new DataView(ev.data);
        const ptsUs = view.getUint32(1, true);
        const opus = bytes.subarray(5);
        try {
          audioDecoder.decode(new EncodedAudioChunk({
            type: "key",
            timestamp: ptsUs,
            data: opus,
          }));
        } catch (err) { console.debug("[RemotePlay:decodeAudio]", err); }
      } else if (tag === 0x03) {
        try {
          const msg = JSON.parse(new TextDecoder().decode(bytes.subarray(1)));
          handleServerEvent(msg);
        } catch (err) { console.debug("[RemotePlay:parseWsEvent]", err); }
      }
    };
    ws.onclose = () => {
      ws = null;
      if (streamState === "streaming" || streamState === "connecting") {
        clearTimeout(wsReconnectTimer);
        wsReconnectTimer = setTimeout(connectWs, 1200);
      }
    };
  }

  function handleServerEvent(msg) {
    if (!msg || !msg.type) return;
    if (msg.type === "status" && msg.status) {
      if (msg.status.nativeWidth) latestTelemetry.nativeWidth = msg.status.nativeWidth;
      if (msg.status.nativeHeight) latestTelemetry.nativeHeight = msg.status.nativeHeight;
      if (msg.status.targetFps) latestTelemetry.targetFps = msg.status.targetFps;
      if (typeof msg.status.upscaled === "boolean") latestTelemetry.upscaled = msg.status.upscaled;
      setStreamState(msg.status.state || "idle", msg.status.lastError || "");
    } else if (msg.type === "state") {
      setStreamState(msg.state || "idle", "");
    } else if (msg.type === "config") {
      latestTelemetry.nativeWidth = msg.width || latestTelemetry.nativeWidth;
      latestTelemetry.nativeHeight = msg.height || latestTelemetry.nativeHeight;
      const [tw, th] = RES_DIMS[rpQuality] || [msg.width || 1280, msg.height || 720];
      latestTelemetry.width = tw;
      latestTelemetry.height = th;
      latestTelemetry.upscaled = tw > (msg.width || 1280) || th > (msg.height || 720);
      latestTelemetry.serverType = msg.serverType || latestTelemetry.serverType;
      ensureAudioDecoder(msg.audioRate || 48000, msg.audioChannels || 2);
      setStreamState("streaming", "");
      renderHud();
    } else if (msg.type === "resize") {
      latestTelemetry.nativeWidth = msg.width || latestTelemetry.nativeWidth;
      latestTelemetry.nativeHeight = msg.height || latestTelemetry.nativeHeight;
      renderHud();
    } else if (msg.type === "telemetry") {
      const [tw, th] = RES_DIMS[rpQuality] || [msg.width || 1280, msg.height || 720];
      latestTelemetry = {
        ...latestTelemetry,
        nativeWidth: msg.width || latestTelemetry.nativeWidth,
        nativeHeight: msg.height || latestTelemetry.nativeHeight,
        width: tw,
        height: th,
        upscaled: tw > (msg.width || 1280) || th > (msg.height || 720),
        fps: msg.fps || 0,
        bitrateKbps: msg.bitrateKbps || 0,
        lossPct: msg.lossPct || 0,
        serverType: msg.serverType || latestTelemetry.serverType,
      };
      renderHud();
    } else if (msg.type === "rumble") {
      triggerRumble(msg.left || 0, msg.right || 0);
    } else if (msg.type === "keyboardOpen") {
      openRemoteKeyboardModal(msg.text || "");
    } else if (msg.type === "loginPinRequired") {
      openLoginPinModal(!!msg.incorrect);
    } else if (msg.type === "disconnected") {
      setStreamState("idle", "");
      if (msg.reason) toast("info", msg.reason);
    } else if (msg.type === "error") {
      setStreamState("error", msg.error || "");
      if (msg.error) toast("err", msg.error);
    }
  }

  function setStreamState(nextState, errMsg) {
    streamState = nextState;
    const streaming = nextState === "streaming";
    const connecting = nextState === "connecting";
    const badge = $("rpStatusBadge");
    if (badge) {
      badge.textContent = streaming
        ? `${t("rp_state_streaming")} (${latestTelemetry.serverType || "PS4"})`
        : connecting
          ? t("rp_state_connecting")
          : nextState === "error"
            ? t("rp_state_error")
            : t("rp_state_idle");
      badge.className = `badge xs ${streaming ? "ok" : connecting ? "cyan" : nextState === "error" ? "err" : ""}`;
    }
    if ($("rpIdleOverlay")) $("rpIdleOverlay").classList.toggle("hidden", streaming);
    if ($("rpIdleMsg")) {
      $("rpIdleMsg").textContent = errMsg || t("rp_idle_desc");
    }
    if ($("btnRpConnect")) {
      $("btnRpConnect").textContent = (streaming || connecting) ? t("rp_btn_disconnect") : t("rp_btn_connect");
      $("btnRpConnect").classList.toggle("danger", streaming || connecting);
      $("btnRpConnect").classList.toggle("primary", !(streaming || connecting));
    }
    if (streaming) {
      startInputLoop();
      startFramePacer();
      notifyAndroidRemotePlay(true);
    } else {
      stopInputLoop();
      stopFramePacer();
      closeVideoDecoder();
      closeAudioDecoder();
      notifyAndroidRemotePlay(false);
    }
    renderHud();
  }

  function triggerRumble(left, right) {
    const strong = Math.min(1, left / 255);
    const weak = Math.min(1, right / 255);
    if (typeof navigator !== "undefined" && navigator.getGamepads) {
      const pads = navigator.getGamepads() || [];
      for (const p of pads) {
        if (p && p.vibrationActuator && typeof p.vibrationActuator.playEffect === "function") {
          p.vibrationActuator.playEffect("dual-rumble", {
            startDelay: 0,
            duration: 140,
            strongMagnitude: strong,
            weakMagnitude: weak,
          }).catch(err => console.debug("[RemotePlay:rumble]", err));
        }
      }
    }
    if (showTouch && typeof navigator !== "undefined" && typeof navigator.vibrate === "function" && (left > 35 || right > 35)) {
      try { navigator.vibrate(Math.min(60, Math.round(Math.max(left, right) / 5))); } catch (err) { console.debug("[RemotePlay:vibrateRumble]", err); }
    }
  }

  function pollGamepadState() {
    const out = { buttons: 0, lx: 0, ly: 0, rx: 0, ry: 0, l2: 0, r2: 0 };
    if (typeof navigator === "undefined" || !navigator.getGamepads) return out;
    const pads = navigator.getGamepads() || [];
    let activePad = null;
    for (const p of pads) {
      if (p && p.connected) { activePad = p; break; }
    }
    const name = activePad ? activePad.id.slice(0, 34) : "";
    if (name !== gamepadConnectedName) {
      gamepadConnectedName = name;
      renderHud();
    }
    if (!activePad) return out;
    const b = i => !!(activePad.buttons[i] && activePad.buttons[i].pressed);
    const v = i => (activePad.buttons[i] ? Math.round(Math.max(0, Math.min(1, activePad.buttons[i].value)) * 255) : 0);
    if (b(0)) out.buttons |= BTN.CROSS;
    if (b(1)) out.buttons |= BTN.CIRCLE;
    if (b(2)) out.buttons |= BTN.SQUARE;
    if (b(3)) out.buttons |= BTN.TRIANGLE;
    if (b(4)) out.buttons |= BTN.L1;
    if (b(5)) out.buttons |= BTN.R1;
    out.l2 = v(6);
    out.r2 = v(7);
    if (b(8)) out.buttons |= BTN.SHARE;
    if (b(9)) out.buttons |= BTN.OPTIONS;
    if (b(10)) out.buttons |= BTN.L3;
    if (b(11)) out.buttons |= BTN.R3;
    if (b(12)) out.buttons |= BTN.DPAD_UP;
    if (b(13)) out.buttons |= BTN.DPAD_DOWN;
    if (b(14)) out.buttons |= BTN.DPAD_LEFT;
    if (b(15)) out.buttons |= BTN.DPAD_RIGHT;
    if (b(16)) out.buttons |= BTN.PS;
    if (b(17)) out.buttons |= BTN.TOUCHPAD;

    const axis = idx => {
      const raw = activePad.axes[idx] || 0;
      const dead = 0.08;
      if (Math.abs(raw) < dead) return 0;
      const scaled = (raw - Math.sign(raw) * dead) / (1 - dead);
      return Math.max(-32768, Math.min(32767, Math.round(scaled * 32767)));
    };
    out.lx = axis(0);
    out.ly = axis(1);
    out.rx = axis(2);
    out.ry = axis(3);
    return out;
  }

  function recomputeKeyboardState() {
    let buttons = 0;
    let lx = 0, ly = 0, rx = 0, ry = 0, l2 = 0, r2 = 0;
    const has = code => pressedKeys.has(code);
    if (has("KeyW")) ly -= 32767;
    if (has("KeyS")) ly += 32767;
    if (has("KeyA")) lx -= 32767;
    if (has("KeyD")) lx += 32767;
    if (has("ArrowUp")) buttons |= BTN.DPAD_UP;
    if (has("ArrowDown")) buttons |= BTN.DPAD_DOWN;
    if (has("ArrowLeft")) buttons |= BTN.DPAD_LEFT;
    if (has("ArrowRight")) buttons |= BTN.DPAD_RIGHT;
    if (has("Enter") || has("Space") || has("KeyK")) buttons |= BTN.CROSS;
    if (has("Backspace") || has("KeyL")) buttons |= BTN.CIRCLE;
    if (has("KeyJ")) buttons |= BTN.SQUARE;
    if (has("KeyI")) buttons |= BTN.TRIANGLE;
    if (has("KeyQ")) buttons |= BTN.L1;
    if (has("KeyE")) buttons |= BTN.R1;
    if (has("Digit1") || has("ShiftLeft")) l2 = 255;
    if (has("Digit3") || has("ControlLeft")) r2 = 255;
    if (has("KeyZ")) buttons |= BTN.L3;
    if (has("KeyC")) buttons |= BTN.R3;
    if (has("Tab")) buttons |= BTN.TOUCHPAD;
    if (has("F4")) buttons |= BTN.SHARE;
    if (has("F2")) buttons |= BTN.OPTIONS;
    if (has("Home") || has("F3")) buttons |= BTN.PS;
    if (has("Numpad4")) rx -= 32767;
    if (has("Numpad6")) rx += 32767;
    if (has("Numpad8")) ry -= 32767;
    if (has("Numpad2")) ry += 32767;
    kbState.buttons = buttons;
    kbState.lx = lx;
    kbState.ly = ly;
    kbState.rx = rx;
    kbState.ry = ry;
    kbState.l2 = l2;
    kbState.r2 = r2;
  }

  function mergeAndSendDs4() {
    if (!ws || ws.readyState !== WebSocket.OPEN || streamState !== "streaming") return;
    const gp = pollGamepadState();
    const buttons = (gp.buttons | kbState.buttons | touchState.buttons) >>> 0;
    const clampAxis = (a, b, c) => Math.max(-32768, Math.min(32767, (a || b || c || 0)));
    const lx = clampAxis(gp.lx, touchState.lx, kbState.lx);
    const ly = clampAxis(gp.ly, touchState.ly, kbState.ly);
    const rx = clampAxis(gp.rx, touchState.rx, kbState.rx);
    const ry = clampAxis(gp.ry, touchState.ry, kbState.ry);
    const l2 = Math.max(gp.l2, kbState.l2, touchState.l2) & 0xff;
    const r2 = Math.max(gp.r2, kbState.r2, touchState.r2) & 0xff;
    const t0 = touchState.touches[0];
    const t1 = touchState.touches[1];

    const sig = `${buttons}|${lx}|${ly}|${rx}|${ry}|${l2}|${r2}|${t0.active ? 1 : 0}:${t0.x}:${t0.y}|${t1.active ? 1 : 0}:${t1.x}:${t1.y}`;
    if (sig === lastReportSig) return;
    lastReportSig = sig;

    const buf = new ArrayBuffer(27);
    const dv = new DataView(buf);
    dv.setUint8(0, 0x10);
    dv.setUint32(1, buttons, true);
    dv.setInt16(5, lx, true);
    dv.setInt16(7, ly, true);
    dv.setInt16(9, rx, true);
    dv.setInt16(11, ry, true);
    dv.setUint8(13, l2);
    dv.setUint8(14, r2);
    dv.setUint8(15, t0.active ? 1 : 0);
    dv.setUint8(16, t0.id & 0x7f);
    dv.setUint16(17, Math.min(1920, Math.max(0, t0.x)), true);
    dv.setUint16(19, Math.min(942, Math.max(0, t0.y)), true);
    dv.setUint8(21, t1.active ? 1 : 0);
    dv.setUint8(22, t1.id & 0x7f);
    dv.setUint16(23, Math.min(1920, Math.max(0, t1.x)), true);
    dv.setUint16(25, Math.min(942, Math.max(0, t1.y)), true);
    try { ws.send(buf); } catch (err) { console.debug("[RemotePlay:sendDs4Report]", err); }
  }

  function startInputLoop() {
    if (inputLoopTimer) clearInterval(inputLoopTimer);
    lastReportSig = "";
    const pollMs = rpFps >= 90 ? 4 : 8; // 250 Hz at 90/120/144 FPS, 125 Hz at 30/60 FPS
    inputLoopTimer = setInterval(mergeAndSendDs4, pollMs);
  }

  function stopInputLoop() {
    if (inputLoopTimer) {
      clearInterval(inputLoopTimer);
      inputLoopTimer = null;
    }
    pressedKeys.clear();
    recomputeKeyboardState();
  }

  function renderHud() {
    const hud = $("rpTelemetryHud");
    if (hud) {
      hud.classList.toggle("hidden", !showHud || streamState !== "streaming");
      const streamFps = localMeasuredFps || latestTelemetry.fps || 0;
      const fpsText = (rpFps > 60 && pacedMeasuredFps > 0)
        ? `${pacedMeasuredFps} (${streamFps})`
        : String(streamFps);
      const mbps = ((latestTelemetry.bitrateKbps || 0) / 1000).toFixed(1);
      const nw = latestTelemetry.nativeWidth || 0;
      const nh = latestTelemetry.nativeHeight || 0;
      const [tw, th] = RES_DIMS[rpQuality] || [latestTelemetry.width || nw, latestTelemetry.height || nh];
      const res = (nw && nh && (tw > nw || th > nh))
        ? `${nw}x${nh} -> ${tw}x${th} CAS`
        : (tw && th ? `${tw}x${th}` : rpQuality);
      hud.innerHTML = `
        <span class="rp-hud-chip"><span class="hv-field-label">FPS</span><b class="mono tabular">${esc(fpsText)}</b></span>
        <span class="rp-hud-chip"><span class="hv-field-label">${esc(t("rp_hud_bitrate"))}</span><b class="mono tabular">${mbps} ${esc(t("rp_unit_mbps"))}</b></span>
        <span class="rp-hud-chip"><span class="hv-field-label">${esc(t("rp_hud_res"))}</span><b class="mono tabular">${esc(res)}</b></span>
        <span class="rp-hud-chip"><span class="hv-field-label">${esc(t("rp_hud_loss"))}</span><b class="mono tabular">${latestTelemetry.lossPct || 0}%</b></span>
      `;
    }
    const gBadge = $("rpGamepadBadge");
    if (gBadge) {
      gBadge.textContent = gamepadConnectedName ? `${t("rp_gamepad_ok")}: ${gamepadConnectedName}` : t("rp_gamepad_none");
      gBadge.className = `badge xs ${gamepadConnectedName ? "ok" : ""}`;
    }
  }

  function renderProfilesStrip() {
    const box = $("rpProfilesBar");
    if (!box) return;
    const profiles = (getState().settings && getState().settings.remotePlayProfiles) || [];
    if (!selectedProfileId && profiles.length) selectedProfileId = profiles[0].id;
    const parts = [];
    profiles.forEach(p => {
      const act = p.id === selectedProfileId ? "active" : "";
      parts.push(`<div class="rp-profile-pill ${act}" data-rpp="${esc(p.id)}" data-storm-tip="${esc(t("dblclick_open_hint"))}">
        <span class="dot ok"></span>
        <b>${esc(p.name || p.ip)}</b>
        <span class="mono muted">${esc(p.ip)}</span>
        <span class="badge xs cyan">${esc(p.resolution || "720p")}</span>
        <button class="icon-btn xs" data-rpwake="${esc(p.id)}" data-storm-tip="${esc(t("rp_btn_wakeup"))}">${deps && deps.monolithIcon ? deps.monolithIcon("bolt", 14) : ""}</button>
        <button class="icon-btn xs del" data-rpdel="${esc(p.id)}" data-storm-tip="${esc(t("btn_delete"))}">${deps && deps.monolithIcon ? deps.monolithIcon("close", 14) : ""}</button>
      </div>`);
    });
    discoveredHosts.forEach(h => {
      const already = profiles.some(p => p.ip === h.ip);
      if (already) return;
      parts.push(`<div class="rp-profile-pill rp-found-pill" data-rpfound="${esc(h.ip)}" data-rpver="${esc(h.systemVersion || "")}" data-rptype="${esc(h.hostType || "PS4")}">
        <span class="dot ${h.state === "ready" ? "on" : "warn"}"></span>
        <b>${esc(h.hostName || h.ip)}</b>
        <span class="mono muted">${esc(h.ip)}</span>
        <span class="badge xs ${h.state === "ready" ? "ok" : "amber"}">${esc(h.state === "standby" ? t("rp_host_standby") : t("rp_host_ready"))}</span>
      </div>`);
    });
    if (!parts.length) {
      box.innerHTML = `<span class="muted" style="font-size:11.4px">${esc(t("rp_no_profiles"))}</span>`;
      return;
    }
    box.innerHTML = parts.join("");
    box.querySelectorAll("[data-rpp]").forEach(el => {
      const selectProf = () => {
        selectedProfileId = el.dataset.rpp;
        const p = profiles.find(x => x.id === selectedProfileId);
        if (p) {
          if ($("rpHostInput")) $("rpHostInput").value = p.ip;
          let hasSavedQ = false;
          try {
            hasSavedQ = !!localStorage.getItem("storm_rp_quality");
          } catch (err) { console.debug("[RemotePlay:readSavedQ]", err); }
          if (!hasSavedQ) {
            rpQuality = p.resolution || "720p";
            rpFps = p.fps || 60;
            rpBitrate = p.bitrateKbps || 12000;
            syncQualityControls();
          }
        }
        box.querySelectorAll("[data-rpp]").forEach(chip => {
          chip.classList.toggle("active", chip.dataset.rpp === selectedProfileId);
        });
      };
      if (deps && typeof deps.bindDoubleAction === "function") {
        deps.bindDoubleAction(el, () => {
          selectProf();
        }, () => {
          selectProf();
          doConnectOrDisconnect();
        });
      } else {
        let lastTapAt = 0;
        let lastDblAt = 0;
        el.onclick = e => {
          if (e.target && e.target.closest("button")) return;
          selectProf();
        };
        el.ondblclick = e => {
          if (e.target && e.target.closest("button")) return;
          const now = Date.now();
          if (now - lastDblAt < 450) return;
          lastDblAt = now;
          e.preventDefault();
          selectProf();
          doConnectOrDisconnect();
        };
        el.addEventListener("pointerup", e => {
          if (e.pointerType !== "touch") return;
          if (e.target && e.target.closest("button")) return;
          const now = Date.now();
          if (now - lastTapAt < 340 && now - lastDblAt >= 450) {
            lastTapAt = 0;
            lastDblAt = now;
            selectProf();
            doConnectOrDisconnect();
          } else {
            lastTapAt = now;
          }
        });
      }
    });
    box.querySelectorAll("[data-rpfound]").forEach(el => el.onclick = () => {
      if ($("rpHostInput")) $("rpHostInput").value = el.dataset.rpfound;
      if ($("rpPairSysVer")) $("rpPairSysVer").value = el.dataset.rpver || "";
      if ($("rpPairHostType")) $("rpPairHostType").value = el.dataset.rptype || "PS4";
      togglePairingPanel(true);
    });
    box.querySelectorAll("[data-rpwake]").forEach(b => b.onclick = async e => {
      e.stopPropagation();
      const r = await ipc("rp_wakeup", { profileId: b.dataset.rpwake });
      toast(r.ok ? "ok" : "err", r.ok ? t("rp_wakeup_sent") : r.error);
    });
    box.querySelectorAll("[data-rpdel]").forEach(b => b.onclick = async e => {
      e.stopPropagation();
      const r = await ipc("rp_delete_profile", { profileId: b.dataset.rpdel });
      if (r.ok) {
        if (selectedProfileId === b.dataset.rpdel) selectedProfileId = "";
        toast("ok", t("rp_profile_deleted"));
      }
    });
  }

  function syncQualityControls() {
    if (deps && deps.renderDropdown) {
      deps.renderDropdown("ddRpQualityWrap", [
        { value: "2160p", label: "4K (2160p - PS4 Pro CAS)" },
        { value: "1800p", label: "3K (1800p - PS4 Pro CAS)" },
        { value: "1600p", label: "2.5K (1600p - PS4 Pro CAS)" },
        { value: "1440p", label: "2K (1440p - PS4 Pro CAS)" },
        { value: "1080p", label: "1080p (PS4 / PS4 Pro)" },
        { value: "720p", label: "720p (HD)" },
        { value: "540p", label: "540p" },
        { value: "360p", label: "360p" },
      ], rpQuality, v => {
        const prevNativeHigh = ["1080p", "1440p", "1600p", "1800p", "2160p"].includes(rpQuality);
        rpQuality = v;
        const nextNativeHigh = ["1080p", "1440p", "1600p", "1800p", "2160p"].includes(rpQuality);
        if (v === "2160p" && rpBitrate < 35000) rpBitrate = 40000;
        else if (v === "1800p" && rpBitrate < 28000) rpBitrate = 32000;
        else if (v === "1600p" && rpBitrate < 24000) rpBitrate = 28000;
        else if (v === "1440p" && rpBitrate < 20000) rpBitrate = 25000;
        else if (v === "1080p" && rpBitrate < 15000) rpBitrate = 18000;
        else if (v === "720p" && rpBitrate > 18000) rpBitrate = 12000;
        try {
          localStorage.setItem("storm_rp_quality", rpQuality);
          localStorage.setItem("storm_rp_bitrate", String(rpBitrate));
        } catch (err) { console.debug("[RemotePlay:saveQuality]", err); }
        syncQualityControls();
        renderHud();
        if (streamState === "streaming") {
          if (prevNativeHigh !== nextNativeHigh) {
            doConnectOrDisconnect().then(() => setTimeout(doConnectOrDisconnect, 520));
          } else if (hasCurrFrame) {
            renderGlFrame(1.0);
          }
        }
      }, t("rp_hud_res"));
      deps.renderDropdown("ddRpFpsWrap", [
        { value: "144", label: "144 FPS" },
        { value: "120", label: "120 FPS" },
        { value: "90", label: "90 FPS" },
        { value: "60", label: "60 FPS" },
        { value: "30", label: "30 FPS" },
      ], String(rpFps), v => {
        rpFps = Number(v) || 60;
        try { localStorage.setItem("storm_rp_fps", String(rpFps)); } catch (err) { console.debug("[RemotePlay:saveFps]", err); }
        syncQualityControls();
        if (streamState === "streaming") {
          startInputLoop();
          if (rpFps > 60) startFramePacer();
          else stopFramePacer();
        }
        renderHud();
      }, "FPS");
    }
    syncBitrateSlider();
  }

  function syncRangePct(el) {
    if (!el) return;
    const min = Number(el.min || 0);
    const max = Number(el.max || 100);
    const val = Number(el.value || 0);
    const pct = max > min ? Math.max(0, Math.min(100, ((val - min) / (max - min)) * 100)) : 0;
    el.style.setProperty("--st-pct", `${pct.toFixed(1)}%`);
    if (deps && deps.updateRangePct) deps.updateRangePct(el);
  }

  function syncBitrateSlider() {
    const rng = $("rngRpBitrate");
    if (rng) {
      rng.value = String(rpBitrate);
      syncRangePct(rng);
    }
    if ($("lblRpBitrateVal")) $("lblRpBitrateVal").textContent = `${(rpBitrate / 1000).toFixed(0)} ${t("rp_unit_mbps")}`;
  }

  function togglePairingPanel(forceShow) {
    const p = $("rpPairingPanel");
    if (!p) return;
    const show = typeof forceShow === "boolean" ? forceShow : p.classList.contains("hidden");
    p.classList.toggle("hidden", !show);
    if (show && $("rpPinInput")) $("rpPinInput").focus();
  }

  function applyTouchPrefs() {
    const ov = $("rpTouchOverlay");
    if (!ov) return;
    ov.classList.toggle("hidden", !showTouch);
    ov.style.setProperty("--rp-touch-opacity", String(touchOpacity / 100));
    ov.style.setProperty("--rp-touch-scale", String(touchScale / 100));
    if ($("btnRpTouchToggle")) $("btnRpTouchToggle").classList.toggle("active-toggle", showTouch);
    if ($("rngRpTouchOpacity")) {
      $("rngRpTouchOpacity").value = String(touchOpacity);
      syncRangePct($("rngRpTouchOpacity"));
    }
    if ($("rngRpTouchScale")) {
      $("rngRpTouchScale").value = String(touchScale);
      syncRangePct($("rngRpTouchScale"));
    }
  }

  function spawnRipple(el, clientX, clientY) {
    if (!el) return;
    const rect = el.getBoundingClientRect();
    const rip = document.createElement("span");
    rip.className = "rp-ripple";
    rip.style.left = `${(clientX - rect.left).toFixed(1)}px`;
    rip.style.top = `${(clientY - rect.top).toFixed(1)}px`;
    el.appendChild(rip);
    setTimeout(() => { if (rip.parentNode) rip.parentNode.removeChild(rip); }, 420);
  }

  function bindTouchOverlay() {
    const ov = $("rpTouchOverlay");
    if (!ov) return;

    // 1. Analog Force Triggers (L2 / R2): combine hardware pointer pressure + vertical drag depth
    ov.querySelectorAll("[data-ds4-trigger]").forEach(el => {
      const which = el.dataset.ds4Trigger;
      const valEl = el.querySelector(".rp-trig-val");
      let activePtr = null;
      let startY = 0;
      const applyForce = norm => {
        const clamped = Math.max(0, Math.min(1, norm));
        const byte = Math.round(clamped * 255);
        el.style.setProperty("--rp-force", clamped.toFixed(3));
        el.classList.toggle("pressed", clamped > 0.04);
        if (valEl) valEl.textContent = `${Math.round(clamped * 100)}%`;
        if (which === "L2") touchState.l2 = byte;
        else touchState.r2 = byte;
      };
      const computeForce = e => {
        const drag = Math.max(0, e.clientY - startY);
        const dragNorm = drag > 4 ? Math.min(1, 0.35 + (drag / 52) * 0.65) : 1.0;
        const hwPress = (e.pressure && e.pressure > 0 && e.pressure < 0.99 && e.pointerType !== "mouse") ? e.pressure : 0;
        return hwPress > 0 ? Math.max(hwPress, Math.min(1, drag / 52)) : dragNorm;
      };
      el.addEventListener("pointerdown", e => {
        e.preventDefault();
        activePtr = e.pointerId;
        startY = e.clientY;
        try { el.setPointerCapture(e.pointerId); } catch (err) { console.debug("[RemotePlay:trigCapture]", err); }
        spawnRipple(el, e.clientX, e.clientY);
        applyForce(computeForce(e));
        if (navigator.vibrate) { try { navigator.vibrate(12); } catch (err) { console.debug("[RemotePlay:trigVibrate]", err); } }
      });
      el.addEventListener("pointermove", e => {
        if (e.pointerId !== activePtr) return;
        e.preventDefault();
        applyForce(computeForce(e));
      });
      const release = e => {
        if (e.pointerId !== activePtr) return;
        activePtr = null;
        applyForce(0);
      };
      el.addEventListener("pointerup", release);
      el.addEventListener("pointercancel", release);
    });

    // 2. Sculpted 3D D-Pad with slide & diagonal multi-direction support
    const dpad = $("rpDpadPad");
    const dpadCross = $("rpDpadCross");
    if (dpad) {
      let activePtr = null;
      const dBtns = {
        UP: dpad.querySelector('[data-ds4-btn="DPAD_UP"]'),
        DOWN: dpad.querySelector('[data-ds4-btn="DPAD_DOWN"]'),
        LEFT: dpad.querySelector('[data-ds4-btn="DPAD_LEFT"]'),
        RIGHT: dpad.querySelector('[data-ds4-btn="DPAD_RIGHT"]'),
      };
      const clearDpad = () => {
        touchState.buttons &= ~(BTN.DPAD_UP | BTN.DPAD_DOWN | BTN.DPAD_LEFT | BTN.DPAD_RIGHT);
        Object.values(dBtns).forEach(b => b && b.classList.remove("pressed"));
        if (dpadCross) {
          dpadCross.style.setProperty("--rp-dpad-rx", "0deg");
          dpadCross.style.setProperty("--rp-dpad-ry", "0deg");
        }
      };
      const updateDpad = (cx, cy) => {
        const rect = dpad.getBoundingClientRect();
        const dx = cx - (rect.left + rect.width / 2);
        const dy = cy - (rect.top + rect.height / 2);
        const r = Math.max(12, rect.width * 0.5);
        const dist = Math.hypot(dx, dy);
        clearDpad();
        if (dist < r * 0.16) return;
        const ang = Math.atan2(dy, dx) * (180 / Math.PI);
        const up = ang < -22 && ang > -158;
        const down = ang > 22 && ang < 158;
        const right = ang > -68 && ang < 68;
        const left = ang > 112 || ang < -112;
        if (up) { touchState.buttons |= BTN.DPAD_UP; dBtns.UP && dBtns.UP.classList.add("pressed"); }
        if (down) { touchState.buttons |= BTN.DPAD_DOWN; dBtns.DOWN && dBtns.DOWN.classList.add("pressed"); }
        if (left) { touchState.buttons |= BTN.DPAD_LEFT; dBtns.LEFT && dBtns.LEFT.classList.add("pressed"); }
        if (right) { touchState.buttons |= BTN.DPAD_RIGHT; dBtns.RIGHT && dBtns.RIGHT.classList.add("pressed"); }
        if (dpadCross) {
          const tiltX = Math.max(-16, Math.min(16, (-dy / r) * 16));
          const tiltY = Math.max(-16, Math.min(16, (dx / r) * 16));
          dpadCross.style.setProperty("--rp-dpad-rx", `${tiltX.toFixed(1)}deg`);
          dpadCross.style.setProperty("--rp-dpad-ry", `${tiltY.toFixed(1)}deg`);
        }
      };
      dpad.addEventListener("pointerdown", e => {
        e.preventDefault();
        activePtr = e.pointerId;
        try { dpad.setPointerCapture(e.pointerId); } catch (err) { console.debug("[RemotePlay:dpadCapture]", err); }
        updateDpad(e.clientX, e.clientY);
        if (navigator.vibrate) { try { navigator.vibrate(9); } catch (err) { console.debug("[RemotePlay:dpadVibrate]", err); } }
      });
      dpad.addEventListener("pointermove", e => {
        if (e.pointerId !== activePtr) return;
        e.preventDefault();
        updateDpad(e.clientX, e.clientY);
      });
      const endDpad = e => { if (e.pointerId === activePtr) { activePtr = null; clearDpad(); } };
      dpad.addEventListener("pointerup", endDpad);
      dpad.addEventListener("pointercancel", endDpad);
    }

    // 3. Digital 3D Buttons (face domes, bumpers, SHARE/OPTIONS, L3/R3, PS)
    ov.querySelectorAll("[data-ds4-btn]:not([data-ds4-trigger]):not(.rp-dpad-btn)").forEach(el => {
      const bitName = el.dataset.ds4Btn;
      const setActive = down => {
        el.classList.toggle("pressed", down);
        if (BTN[bitName]) {
          if (down) touchState.buttons |= BTN[bitName];
          else touchState.buttons &= ~BTN[bitName];
        }
        if (down && navigator.vibrate) { try { navigator.vibrate(10); } catch (err) { console.debug("[RemotePlay:touchVibrate]", err); } }
      };
      el.addEventListener("pointerdown", e => {
        e.preventDefault();
        try { el.setPointerCapture(e.pointerId); } catch (err) { console.debug("[RemotePlay:btnPointerCapture]", err); }
        spawnRipple(el, e.clientX, e.clientY);
        setActive(true);
      });
      const release = e => { e.preventDefault(); setActive(false); };
      el.addEventListener("pointerup", release);
      el.addEventListener("pointercancel", release);
    });

    // 4. Volumetric 3D Analog Sticks with force ring, vector beam, 3D tilt & edge bump haptic
    ov.querySelectorAll("[data-ds4-stick]").forEach(zone => {
      const side = zone.dataset.ds4Stick;
      const pctEl = zone.querySelector(".rp-stick-pct");
      let activePtr = null;
      let hitEdge = false;
      const updateStick = (clientX, clientY) => {
        const rect = zone.getBoundingClientRect();
        const cx = rect.left + rect.width / 2;
        const cy = rect.top + rect.height / 2;
        const maxR = Math.max(20, rect.width * 0.36);
        let dx = clientX - cx;
        let dy = clientY - cy;
        const dist = Math.hypot(dx, dy);
        if (dist > maxR) {
          dx = (dx / dist) * maxR;
          dy = (dy / dist) * maxR;
        }
        const mag = Math.min(1, dist / maxR);
        const ang = Math.atan2(dy, dx) * (180 / Math.PI);
        zone.style.setProperty("--rp-tx", `${dx.toFixed(1)}px`);
        zone.style.setProperty("--rp-ty", `${dy.toFixed(1)}px`);
        zone.style.setProperty("--rp-mag", mag.toFixed(3));
        zone.style.setProperty("--rp-angle", `${ang.toFixed(1)}deg`);
        zone.style.setProperty("--rp-tilt-x", `${((-dy / maxR) * 18).toFixed(1)}deg`);
        zone.style.setProperty("--rp-tilt-y", `${((dx / maxR) * 18).toFixed(1)}deg`);
        if (pctEl) pctEl.textContent = `${Math.round(mag * 100)}%`;
        if (mag >= 0.95 && !hitEdge) {
          hitEdge = true;
          if (navigator.vibrate) { try { navigator.vibrate(6); } catch (err) { console.debug("[RemotePlay:stickBump]", err); } }
        } else if (mag < 0.85) {
          hitEdge = false;
        }
        const nx = Math.max(-32768, Math.min(32767, Math.round((dx / maxR) * 32767)));
        const ny = Math.max(-32768, Math.min(32767, Math.round((dy / maxR) * 32767)));
        if (side === "left") { touchState.lx = nx; touchState.ly = ny; }
        else { touchState.rx = nx; touchState.ry = ny; }
      };
      const resetStick = () => {
        activePtr = null;
        hitEdge = false;
        zone.classList.remove("active");
        zone.style.setProperty("--rp-tx", "0px");
        zone.style.setProperty("--rp-ty", "0px");
        zone.style.setProperty("--rp-mag", "0");
        zone.style.setProperty("--rp-tilt-x", "0deg");
        zone.style.setProperty("--rp-tilt-y", "0deg");
        if (pctEl) pctEl.textContent = "0%";
        if (side === "left") { touchState.lx = 0; touchState.ly = 0; }
        else { touchState.rx = 0; touchState.ry = 0; }
      };
      zone.addEventListener("pointerdown", e => {
        e.preventDefault();
        activePtr = e.pointerId;
        zone.classList.add("active");
        try { zone.setPointerCapture(e.pointerId); } catch (err) { console.debug("[RemotePlay:stickPointerCapture]", err); }
        updateStick(e.clientX, e.clientY);
      });
      zone.addEventListener("pointermove", e => {
        if (e.pointerId !== activePtr) return;
        e.preventDefault();
        updateStick(e.clientX, e.clientY);
      });
      zone.addEventListener("pointerup", e => { if (e.pointerId === activePtr) resetStick(); });
      zone.addEventListener("pointercancel", e => { if (e.pointerId === activePtr) resetStick(); });
    });

    // 5. Multi-touch DS4 Touchpad surface with live glowing tracking dot (maps to 1920x942)
    const pad = $("rpTouchpadSurface");
    const tpDot = $("rpTpDot");
    if (pad) {
      let ptrId = null;
      let downTs = 0;
      let moved = false;
      const mapCoords = (cx, cy) => {
        const r = pad.getBoundingClientRect();
        const fx = Math.max(0, Math.min(1, (cx - r.left) / Math.max(1, r.width)));
        const fy = Math.max(0, Math.min(1, (cy - r.top) / Math.max(1, r.height)));
        if (tpDot) {
          tpDot.style.left = `${(fx * 100).toFixed(1)}%`;
          tpDot.style.top = `${(fy * 100).toFixed(1)}%`;
        }
        return [Math.round(fx * 1920), Math.round(fy * 942)];
      };
      pad.addEventListener("pointerdown", e => {
        e.preventDefault();
        ptrId = e.pointerId;
        downTs = Date.now();
        moved = false;
        pad.classList.add("pressed");
        try { pad.setPointerCapture(e.pointerId); } catch (err) { console.debug("[RemotePlay:padPointerCapture]", err); }
        const [x, y] = mapCoords(e.clientX, e.clientY);
        touchState.touches[0] = { active: true, id: 1, x, y };
      });
      pad.addEventListener("pointermove", e => {
        if (e.pointerId !== ptrId) return;
        e.preventDefault();
        moved = true;
        const [x, y] = mapCoords(e.clientX, e.clientY);
        touchState.touches[0] = { active: true, id: 1, x, y };
      });
      const endPad = e => {
        if (e.pointerId !== ptrId) return;
        ptrId = null;
        pad.classList.remove("pressed");
        touchState.touches[0].active = false;
        if (!moved && Date.now() - downTs < 240) {
          touchState.buttons |= BTN.TOUCHPAD;
          setTimeout(() => { touchState.buttons &= ~BTN.TOUCHPAD; }, 90);
        }
      };
      pad.addEventListener("pointerup", endPad);
      pad.addEventListener("pointercancel", endPad);
    }
  }

  function openControlsHelpModal() {
    if (!deps || !deps.openModal) return;
    deps.openModal(t("rp_controls_title"), `
      <div class="rp-help-grid">
        <div><span class="hv-field-label">W A S D</span><span>${esc(t("rp_key_lstick"))}</span></div>
        <div><span class="hv-field-label">&uarr; &darr; &larr; &rarr;</span><span>${esc(t("rp_key_dpad"))}</span></div>
        <div><span class="hv-field-label">Enter / ${esc(t("rp_key_space"))} / K</span><span>${esc(t("rp_key_cross"))} (&times;)</span></div>
        <div><span class="hv-field-label">Backspace / L</span><span>${esc(t("rp_key_circle"))} (&bigcirc;)</span></div>
        <div><span class="hv-field-label">J / I</span><span>${esc(t("rp_key_sq_tri"))} (&square; / &bigtriangleup;)</span></div>
        <div><span class="hv-field-label">Q / E</span><span>L1 / R1</span></div>
        <div><span class="hv-field-label">1 / 3 (Shift / Ctrl)</span><span>L2 / R2</span></div>
        <div><span class="hv-field-label">Tab / F4 / F2 / Home</span><span>${esc(t("rp_key_touch_sys"))}</span></div>
      </div>
    `);
  }

  function openRemoteKeyboardModal(initialText) {
    if (!deps || !deps.openModal) return;
    deps.openModal(t("rp_kb_title"), `
      <input class="input" id="rpKbInput" value="${esc(initialText || "")}" placeholder="${esc(t("rp_kb_ph"))}"/>
    `, [
      { label: t("cancel"), onClick: () => { sendWsControl({ cmd: "keyboardReject" }); deps.closeModal(); } },
      { label: t("apply"), cls: "primary", onClick: () => {
        const txt = ($("rpKbInput") && $("rpKbInput").value) || "";
        sendWsControl({ cmd: "keyboardText", text: txt });
        setTimeout(() => sendWsControl({ cmd: "keyboardAccept" }), 80);
        deps.closeModal();
      } },
    ]);
  }

  function openLoginPinModal(incorrect) {
    if (!deps || !deps.openModal) return;
    deps.openModal(t("rp_login_pin_title"), `
      <div class="muted" style="font-size:11.6px">${esc(incorrect ? t("rp_login_pin_wrong") : t("rp_login_pin_hint"))}</div>
      <input class="input mono" id="rpLoginPinIn" maxlength="4" placeholder="0000"/>
    `, [
      { label: t("cancel"), onClick: deps.closeModal },
      { label: t("apply"), cls: "primary", onClick: () => {
        const pin = ($("rpLoginPinIn") && $("rpLoginPinIn").value.trim()) || "";
        if (pin) sendWsControl({ cmd: "loginPin", pin });
        deps.closeModal();
      } },
    ]);
  }

  async function doConnectOrDisconnect() {
    if (streamState === "streaming" || streamState === "connecting") {
      await ipc("rp_disconnect");
      setStreamState("idle", "");
      return;
    }
    const ip = ($("rpHostInput") && $("rpHostInput").value.trim()) || "";
    const profiles = (getState().settings && getState().settings.remotePlayProfiles) || [];
    const matched = profiles.find(p => p.id === selectedProfileId) || profiles.find(p => p.ip === ip) || profiles[0];
    if (!matched) {
      toast("info", t("rp_need_pair_first"));
      togglePairingPanel(true);
      return;
    }
    // Unlock AudioContext on user gesture
    ensureAudioDecoder(48000, 2);
    connectWs();
    setStreamState("connecting", "");
    const r = await ipc("rp_connect", {
      profileId: matched.id,
      ip: ip || matched.ip,
      resolution: rpQuality,
      fps: rpFps,
      bitrateKbps: rpBitrate,
    });
    if (!r.ok) {
      setStreamState("error", r.error || "");
      toast("err", r.error);
    } else if (r.data) {
      latestTelemetry.serverType = r.data.serverType || "PS4";
      setStreamState("streaming", "");
      toast("ok", `${t("rp_state_streaming")}: ${r.data.hostName || r.data.ip} (${r.data.resolution} ${r.data.fps} FPS)`);
    }
  }

  async function doDiscover() {
    const btn = $("btnRpDiscover");
    if (btn) btn.disabled = true;
    const r = await ipc("rp_discover", { timeoutMs: 2200 });
    if (btn) btn.disabled = false;
    if (!r.ok) { toast("err", r.error); return; }
    discoveredHosts = r.data || [];
    renderProfilesStrip();
    if (discoveredHosts.length) {
      const first = discoveredHosts[0];
      if ($("rpHostInput") && !$("rpHostInput").value.trim()) {
        $("rpHostInput").value = first.ip;
      }
      toast("ok", `${t("rp_found_count")}: ${discoveredHosts.length}`);
    } else {
      toast("info", t("rp_found_none"));
    }
  }

  async function doPairSubmit() {
    const ip = ($("rpHostInput") && $("rpHostInput").value.trim()) || "";
    const accountId = ($("rpAccountIdInput") && $("rpAccountIdInput").value.trim()) || "";
    const pin = ($("rpPinInput") && $("rpPinInput").value.trim()) || "";
    const sysVer = ($("rpPairSysVer") && $("rpPairSysVer").value.trim()) || "";
    const hostType = ($("rpPairHostType") && $("rpPairHostType").value.trim()) || "";
    if (!ip || !accountId || pin.replace(/\D/g, "").length !== 8) {
      toast("err", t("rp_pair_validate_err"));
      return;
    }
    const btn = $("btnRpPairSubmit");
    if (btn) btn.disabled = true;
    const r = await ipc("rp_pair", { ip, accountId, pin, systemVersion: sysVer, hostType });
    if (btn) btn.disabled = false;
    if (!r.ok) {
      toast("err", r.error);
      return;
    }
    selectedProfileId = r.data.profileId || "";
    if ($("rpPinInput")) $("rpPinInput").value = "";
    togglePairingPanel(false);
    toast("ok", `${t("rp_pair_success")}: ${r.data.name || ip}`);
  }

  function toggleFullscreen() {
    const stage = $("rpStageWrap");
    if (!stage) return;
    const isFs = document.fullscreenElement === stage || stage.classList.contains("rp-fullscreen-fallback");
    if (!isFs) {
      if (stage.requestFullscreen) {
        stage.requestFullscreen().catch(err => {
          console.debug("[RemotePlay:enterFullscreen]", err);
          stage.classList.add("rp-fullscreen-fallback");
        });
      } else {
        stage.classList.add("rp-fullscreen-fallback");
      }
    } else {
      stage.classList.remove("rp-fullscreen-fallback");
      if (document.fullscreenElement && document.exitFullscreen) {
        document.exitFullscreen().catch(err => console.debug("[RemotePlay:exitFullscreen]", err));
      }
    }
  }

  function saveScreenshot() {
    const canvas = $("rpVideoCanvas");
    if (!canvas || streamState !== "streaming") return;
    pendingScreenshotCallback = blob => {
      if (!blob) return;
      const a = document.createElement("a");
      a.href = URL.createObjectURL(blob);
      const ts = new Date().toISOString().replace(/[:.]/g, "-").slice(0, 19);
      a.download = `STORM_PS4_RemotePlay_${ts}.png`;
      a.click();
      setTimeout(() => URL.revokeObjectURL(a.href), 5000);
      toast("ok", t("rp_screenshot_saved"));
    };
  }

  function init(appDeps) {
    deps = appDeps;
    if (initialized) return;
    initialized = true;

    try {
      const savedQ = localStorage.getItem("storm_rp_quality");
      if (savedQ && Object.prototype.hasOwnProperty.call(RES_DIMS, savedQ)) rpQuality = savedQ;
      const savedFps = Number(localStorage.getItem("storm_rp_fps"));
      if ([30, 60, 90, 120, 144].includes(savedFps)) rpFps = savedFps;
      const savedBr = Number(localStorage.getItem("storm_rp_bitrate"));
      if (savedBr >= 1500 && savedBr <= 50000) rpBitrate = savedBr;
      const savedOp = Number(localStorage.getItem("storm_rp_touch_op"));
      if (savedOp >= 20 && savedOp <= 95) touchOpacity = savedOp;
      const savedSc = Number(localStorage.getItem("storm_rp_touch_sc"));
      if (savedSc >= 70 && savedSc <= 130) touchScale = savedSc;
    } catch (err) { console.debug("[RemotePlay:loadTouchPrefs]", err); }
    showTouch = isTouchDevice();

    if ($("btnRpDiscover")) $("btnRpDiscover").onclick = doDiscover;
    if ($("btnRpConnect")) $("btnRpConnect").onclick = doConnectOrDisconnect;
    if ($("btnRpPair")) $("btnRpPair").onclick = () => togglePairingPanel();
    if ($("btnRpPairSubmit")) $("btnRpPairSubmit").onclick = doPairSubmit;
    if ($("btnRpPairCancel")) $("btnRpPairCancel").onclick = () => togglePairingPanel(false);
    if ($("btnRpFullscreen")) $("btnRpFullscreen").onclick = toggleFullscreen;
    if ($("btnRpControlsHelp")) $("btnRpControlsHelp").onclick = openControlsHelpModal;
    if ($("btnRpScreenshot")) $("btnRpScreenshot").onclick = saveScreenshot;
    if ($("btnRpPsHome")) $("btnRpPsHome").onclick = () => sendWsControl({ cmd: "goHome" });
    if ($("btnRpRestMode")) $("btnRpRestMode").onclick = () => sendWsControl({ cmd: "gotoBed" });
    if ($("btnRpIdr")) $("btnRpIdr").onclick = () => sendWsControl({ cmd: "requestIdr" });

    if ($("btnRpTouchToggle")) $("btnRpTouchToggle").onclick = () => {
      showTouch = !showTouch;
      applyTouchPrefs();
    };
    if ($("btnRpMute")) $("btnRpMute").onclick = () => {
      muted = !muted;
      if (gainNode) gainNode.gain.value = muted ? 0 : volume;
      $("btnRpMute").classList.toggle("active-toggle", muted);
    };
    if ($("rngRpVolume")) $("rngRpVolume").oninput = e => {
      volume = Number(e.target.value) / 100;
      if (gainNode && !muted) gainNode.gain.value = volume;
      syncRangePct(e.target);
    };
    if ($("rngRpBitrate")) $("rngRpBitrate").oninput = e => {
      rpBitrate = Number(e.target.value) || 12000;
      try { localStorage.setItem("storm_rp_bitrate", String(rpBitrate)); } catch (err) { console.debug("[RemotePlay:saveBitrate]", err); }
      syncBitrateSlider();
    };
    if ($("chkRpShowHud")) $("chkRpShowHud").onchange = e => {
      showHud = e.target.checked;
      renderHud();
    };
    if ($("rngRpTouchOpacity")) $("rngRpTouchOpacity").oninput = e => {
      touchOpacity = Number(e.target.value) || 72;
      try { localStorage.setItem("storm_rp_touch_op", String(touchOpacity)); } catch (err) { console.debug("[RemotePlay:saveTouchOpacity]", err); }
      syncRangePct(e.target);
      applyTouchPrefs();
    };
    if ($("rngRpTouchScale")) $("rngRpTouchScale").oninput = e => {
      touchScale = Number(e.target.value) || 100;
      try { localStorage.setItem("storm_rp_touch_sc", String(touchScale)); } catch (err) { console.debug("[RemotePlay:saveTouchScale]", err); }
      syncRangePct(e.target);
      applyTouchPrefs();
    };

    // Keyboard capture while streaming on active Remote Play page (never intercepts Law 77 shortcuts or open overlays)
    window.addEventListener("keydown", e => {
      const rpPage = $("page-remoteplay");
      if (!rpPage || !rpPage.classList.contains("active")) return;
      if (document.querySelector(".storm-ctx-menu:not([hidden])")) return;
      const modalOpen = $("modalBackdrop") && !$("modalBackdrop").classList.contains("hidden");
      const cmdOpen = $("cmdPaletteOverlay") && !$("cmdPaletteOverlay").classList.contains("hidden");
      if (modalOpen || cmdOpen || document.querySelector(".ss-portal")) return;
      const el = document.activeElement;
      const tag = (el && el.tagName) || "";
      if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || (el && el.isContentEditable)) return;
      if (e.altKey && !e.ctrlKey && !e.metaKey && e.code === "Enter") {
        e.preventDefault();
        toggleFullscreen();
        return;
      }
      if (streamState !== "streaming") return;
      if (e.code === "F11" || e.code === "Escape" || e.code === "F1") return;
      if (e.altKey || ((e.ctrlKey || e.metaKey) && e.code !== "ControlLeft" && e.code !== "ControlRight")) return;
      if (["Space", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "Tab", "Backspace"].includes(e.code)) {
        e.preventDefault();
      }
      pressedKeys.add(e.code);
      recomputeKeyboardState();
      mergeAndSendDs4();
    });
    window.addEventListener("keyup", e => {
      if (!pressedKeys.size) return;
      pressedKeys.delete(e.code);
      recomputeKeyboardState();
      mergeAndSendDs4();
    });
    window.addEventListener("blur", () => {
      if (pressedKeys.size) {
        pressedKeys.clear();
        recomputeKeyboardState();
        mergeAndSendDs4();
      }
    });

    bindTouchOverlay();
    syncQualityControls();
    applyTouchPrefs();
    syncRangePct($("rngRpVolume"));
    renderHud();
  }

  function onStateUpdate(st) {
    if (!initialized) return;
    const hostInput = $("rpHostInput");
    if (hostInput && !hostInput.value.trim()) {
      const rpProfs = (st.settings && st.settings.remotePlayProfiles) || [];
      const activeCon = (st.settings && st.settings.consoles || []).find(c => c.id === st.settings.activeConsoleId) || (st.settings && st.settings.consoles && st.settings.consoles[0]);
      if (rpProfs.length && rpProfs[0].ip) hostInput.value = rpProfs[0].ip;
      else if (activeCon && activeCon.ip) hostInput.value = activeCon.ip;
    }
    renderProfilesStrip();
    syncBitrateSlider();
    renderHud();
  }

  function onPageShow() {
    syncQualityControls();
    applyTouchPrefs();
    renderProfilesStrip();
    renderHud();
    if (streamState === "streaming" || streamState === "connecting") {
      connectWs();
    }
  }

  function isStageFullscreen() {
    const stage = $("rpStageWrap");
    return !!(stage && (document.fullscreenElement === stage || stage.classList.contains("rp-fullscreen-fallback")));
  }

  function exitStageFullscreen() {
    const stage = $("rpStageWrap");
    if (!stage || !isStageFullscreen()) return false;
    stage.classList.remove("rp-fullscreen-fallback");
    if (document.fullscreenElement && document.exitFullscreen) {
      document.exitFullscreen().catch(err => console.debug("[RemotePlay:exitStageFullscreen]", err));
    }
    return true;
  }

  window.StormRemotePlay = {
    init,
    onStateUpdate,
    onPageShow,
    isStreaming: () => streamState === "streaming",
    isFullscreen: isStageFullscreen,
    exitFullscreen: exitStageFullscreen,
    disconnect: () => ipc("rp_disconnect"),
  };
})();
