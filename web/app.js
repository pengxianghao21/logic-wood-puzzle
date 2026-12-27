"use strict";

/* ==========================================================================
   Logic Wood Puzzle — Zero-Dependency Rust WASM Browser Demo
   Powers Tiling Puzzle, Memory Match (Solo + 2P), Sokoban, and Wood Sudoku
   live via `logic_wood_wasm.wasm`.
   ========================================================================== */

(() => {
  // --------------------------------------------------------------------------
  // Constants, I18N & Totem Metadata
  // --------------------------------------------------------------------------
  const STORAGE_KEY = "logic_wood_wasm_demo_v1";
  const MATERIALS = ["sunlit-birch", "warm-walnut", "sage-felt", "honey-cedar"];

  const TOTEMS = [
    { file: "totem_01_leaf.svg", zh: "桦树叶", en: "Birch Leaf", accent: "#5F8564" },
    { file: "totem_02_acorn.svg", zh: "橡果", en: "Acorn", accent: "#B87D4B" },
    { file: "totem_03_owl.svg", zh: "猫头鹰", en: "Wood Owl", accent: "#94728D" },
    { file: "totem_04_mushroom.svg", zh: "蘑菇", en: "Mushroom", accent: "#C96E52" },
    { file: "totem_05_boat.svg", zh: "木帆船", en: "Sailboat", accent: "#63849A" },
    { file: "totem_06_pine.svg", zh: "青松", en: "Alpine Pine", accent: "#537D5A" },
    { file: "totem_07_moon.svg", zh: "弦月", en: "Crescent", accent: "#6F789B" },
    { file: "totem_08_sun.svg", zh: "晨阳", en: "Morning Sun", accent: "#D9A44E" },
    { file: "totem_09_flower.svg", zh: "山花", en: "Flower", accent: "#D48A78" },
    { file: "totem_10_butterfly.svg", zh: "彩蝶", en: "Butterfly", accent: "#B5656D" },
    { file: "totem_11_whale.svg", zh: "蓝鲸", en: "Whale", accent: "#5982A0" },
    { file: "totem_12_house.svg", zh: "木屋", en: "Cottage", accent: "#B86B3B" },
    { file: "totem_13_star.svg", zh: "金星", en: "Stamp Star", accent: "#C78A22" },
    { file: "totem_14_shell.svg", zh: "海贝", en: "Shell", accent: "#C9B08A" },
    { file: "totem_15_feather.svg", zh: "飞羽", en: "Feather", accent: "#8D9A5E" },
  ];

  const I18N = {
    zh: {
      appTitle: "逻辑木拼",
      appBadge: "WASM 工坊试玩",
      stampsLabel: "工坊印章",
      materialBtn: "材质",
      materialPickerTitle: "案台木料材质",
      matBirch: "暖阳白桦",
      matWalnut: "夜读胡桃",
      matSage: "鼠尾草毛毡",
      matCedar: "蜜蜡雪松",
      soundOn: "音效",
      soundOff: "静音",
      homeTitle: "逻辑木拼工坊",
      homeTagline: "阳光手作益智木盒 · 纯 Rust WebAssembly 离线实时求解",
      homeFoot: "完全离线 · 零广告 · 零金币体力 · 全部算法由 Rust 编译为 WebAssembly 在本地运行",
      gameTiling: "木块拼图",
      gameMemory: "记忆翻牌",
      gameSokoban: "推箱仓库",
      gameSudoku: "木刻数独",
      subTiling: "3 关含木钉阵 · u128 位图求解",
      subMemory: "木刻自然图腾 · 单人 & 双人同桌",
      subSokoban: "4 关精选 · BFS 最短路 & 死锁预警",
      subSudoku: "4×4 / 6×6 / 9×9 · MRV 唯一解引擎",
      openBox: "打开木盒",
      backHome: "返回木盒",
      rotateBtn: "旋转 (R)",
      flipBtn: "翻转 (F)",
      hintBtn: "提示",
      undoBtn: "撤销",
      resetBtn: "重置",
      eraseBtn: "擦除",
      replayBtn: "再玩一次",
      nextStage: "下一关",
      newDealBtn: "重新洗牌",
      tilingTrayTitle: "剩余木块",
      tilingTrayHint: "点选木块放置，点击盘面已放木块可收回",
      modeSolo: "单人 Solo",
      modeCoPlay: "双人同桌 2P",
      player1: "玩家 1",
      player2: "玩家 2",
      sokoControlTitle: "木偶方向键",
      sokoControlHint: "键盘方向键 / WASD · Z 撤销 · R 重置",
      stepsLabel: "步数",
      parLabel: "标准步数 Par",
      boxesLabel: "已归位箱子",
      sudokuPadTitle: "木刻数字盘",
      sudokuPadHint: "点击格子或键盘输入数字 · N 切换草稿",
      notesOff: "草稿模式：关 (N)",
      notesOn: "草稿模式：开 (N)",
      dirUp: "上 ↑",
      dirDown: "下 ↓",
      dirLeft: "左 ←",
      dirRight: "右 →",
      wasmReady: (kb) => `Rust WASM 就绪 · ${kb} KB`,
      wasmLoading: "正在加载 Rust WASM…",
      wasmErr: "WASM 加载失败（请通过本地 HTTP 服务打开）",
      tilingMeta: (placed, total, pegs) =>
        `已放 ${placed} / ${total} 块` + (pegs > 0 ? ` · ${pegs} 枚固定木钉` : ""),
      tilingHintOk: (code, rem) =>
        `提示：木块 ${code} 已自动调好朝向，请放入金色高亮槽位（点击高亮格可直接落位，剩余 ${rem} 块）`,
      tilingDeadEnd: "当前摆放已无完整解，请点击盘面收回部分木块或撤销。",
      memPreview: "记忆预览中… 记住图腾位置！",
      memSoloMeta: (matched, total, moves) => `已配对 ${matched} / ${total} · 翻牌 ${moves} 次`,
      memCoPlayMeta: (matched, total) => `双人同桌 · 已配对 ${matched} / ${total}`,
      memTurn: (p, bonus) => (bonus ? `玩家 ${p} 连击奖励回合！` : `轮到玩家 ${p} 翻牌`),
      sokoMeta: (name, steps, par) => `${name} · ${steps} 步 / Par ${par}`,
      sokoDeadlock: (cnt) => `检测到 ${cnt} 个箱子陷入冻结死锁，建议撤销上一步。`,
      sokoHintOk: (dir, rem, par) => `BFS 最优下一步：向${dir}移动（距过关还需 ${rem} 步 · Par ${par}）`,
      sokoHintDead: "当前盘面已无法求解，请撤销或重置关卡。",
      sudokuMeta: (name, filled, total) => `${name} · 已填 ${filled} / ${total}`,
      sudokuHintL1: (r, c, cand) =>
        `L1 提示：聚焦第 ${r} 行第 ${c} 列（仅 ${cand} 个候选数）。再点一次提示将直接填入答案。`,
      sudokuHintL3: (r, c, d) => `L3 提示：已在第 ${r} 行第 ${c} 列填入 ${d}。`,
      sudokuDeadEnd: "盘面存在冲突或无解数字，请先修正红色冲突格或撤销。",
      victoryTitle: "工坊通关盖印！",
      victoryStampNew: "新获工坊印章",
      victoryStampEarned: "已收录印章",
      victoryParBadge: "标准步数印章 · Par 达成",
      victoryCoPlayWin: (p, s1, s2) => `玩家 ${p} 获胜！（${s1} : ${s2}）`,
      victoryCoPlayTie: (s1, s2) => `旗鼓相当，平局收官！（${s1} : ${s2}）`,
      victoryStepsSub: (steps, par) => `用时 ${steps} 步完成（标准步数 Par ${par}）`,
      victoryMovesSub: (moves) => `共翻牌 ${moves} 次完成全部木刻图腾配对`,
      victorySimpleSub: (name) => `已完成「${name}」`,
    },
    en: {
      appTitle: "Logic Wood Puzzle",
      appBadge: "WASM Craft Demo",
      stampsLabel: "Stamps",
      materialBtn: "Material",
      materialPickerTitle: "Craft Desk Material",
      matBirch: "Sunlit Birch",
      matWalnut: "Warm Walnut",
      matSage: "Sage Felt",
      matCedar: "Honey Cedar",
      soundOn: "Sound",
      soundOff: "Muted",
      homeTitle: "Logic Wood Workshop",
      homeTagline: "Sunlit Craft Puzzle Boxes · Pure Rust WebAssembly Offline Solvers",
      homeFoot: "100% offline · Zero ads · Zero coins/stamina · Real Rust WASM solvers running locally",
      gameTiling: "Tiling Puzzle",
      gameMemory: "Memory Match",
      gameSokoban: "Sokoban",
      gameSudoku: "Wood Sudoku",
      subTiling: "3 stages incl. Pegged Board · u128 solver",
      subMemory: "Carved wood totems · Solo & 2P Co-Play",
      subSokoban: "4 curated stages · BFS & deadlock guard",
      subSudoku: "4×4 / 6×6 / 9×9 · MRV unique-solution engine",
      openBox: "Open Box",
      backHome: "All Boxes",
      rotateBtn: "Rotate (R)",
      flipBtn: "Flip (F)",
      hintBtn: "Hint",
      undoBtn: "Undo",
      resetBtn: "Reset",
      eraseBtn: "Erase",
      replayBtn: "Play Again",
      nextStage: "Next Stage",
      newDealBtn: "New Shuffle",
      tilingTrayTitle: "Wooden Pieces",
      tilingTrayHint: "Pick a piece to place; click a placed piece on the board to lift it back",
      modeSolo: "Solo",
      modeCoPlay: "2P Co-Play",
      player1: "Player 1",
      player2: "Player 2",
      sokoControlTitle: "Puppet Controls",
      sokoControlHint: "Arrow Keys / WASD · Z Undo · R Reset",
      stepsLabel: "Steps",
      parLabel: "Par",
      boxesLabel: "Crates Placed",
      sudokuPadTitle: "Carved Numpad",
      sudokuPadHint: "Click cells or type digits · N toggles Notes",
      notesOff: "Notes: Off (N)",
      notesOn: "Notes: On (N)",
      dirUp: "Up ↑",
      dirDown: "Down ↓",
      dirLeft: "Left ←",
      dirRight: "Right →",
      wasmReady: (kb) => `Rust WASM Ready · ${kb} KB`,
      wasmLoading: "Loading Rust WASM…",
      wasmErr: "Failed to load WASM (serve via local HTTP server)",
      tilingMeta: (placed, total, pegs) =>
        `${placed} / ${total} placed` + (pegs > 0 ? ` · ${pegs} wooden pegs` : ""),
      tilingHintOk: (code, rem) =>
        `Hint: Piece ${code} oriented for the golden slots (click highlighted cells to snap, ${rem} left)`,
      tilingDeadEnd: "No valid completion from current layout — lift a piece or Undo.",
      memPreview: "Previewing carved totems…",
      memSoloMeta: (matched, total, moves) => `${matched} / ${total} pairs · ${moves} moves`,
      memCoPlayMeta: (matched, total) => `2P Co-Play · ${matched} / ${total} pairs`,
      memTurn: (p, bonus) => (bonus ? `Player ${p} Bonus Turn!` : `Player ${p}'s Turn`),
      sokoMeta: (name, steps, par) => `${name} · ${steps} steps / Par ${par}`,
      sokoDeadlock: (cnt) => `Freeze deadlock detected on ${cnt} crate(s) — Undo recommended.`,
      sokoHintOk: (dir, rem, par) => `BFS Optimal Move: ${dir} (${rem} steps left · Par ${par})`,
      sokoHintDead: "No winning path from this state — Undo or Reset.",
      sudokuMeta: (name, filled, total) => `${name} · ${filled} / ${total} filled`,
      sudokuHintL1: (r, c, cand) =>
        `L1 Hint: Focus Row ${r}, Col ${c} (${cand} candidate(s)). Click Hint again to reveal digit.`,
      sudokuHintL3: (r, c, d) => `L3 Hint: Placed ${d} at Row ${r}, Col ${c}.`,
      sudokuDeadEnd: "Board has conflicts or an unsolvable branch — fix alert cells or Undo.",
      victoryTitle: "Workshop Stamp Earned!",
      victoryStampNew: "New Workshop Stamp",
      victoryStampEarned: "Stamp Recorded",
      victoryParBadge: "Par Efficiency Stamp",
      victoryCoPlayWin: (p, s1, s2) => `Player ${p} Wins! (${s1} : ${s2})`,
      victoryCoPlayTie: (s1, s2) => `Friendly Tie! (${s1} : ${s2})`,
      victoryStepsSub: (steps, par) => `Cleared in ${steps} steps (Par ${par})`,
      victoryMovesSub: (moves) => `Matched every carved totem in ${moves} moves`,
      victorySimpleSub: (name) => `Completed "${name}"`,
    },
  };

  // --------------------------------------------------------------------------
  // Persistent User Preferences (try/catch safe localStorage)
  // --------------------------------------------------------------------------
  const prefs = {
    material: "sunlit-birch",
    lang: "zh",
    sound: true,
    stamps: new Set(),
  };

  function loadPrefs() {
    try {
      const raw = window.localStorage.getItem(STORAGE_KEY);
      if (!raw) return;
      const parsed = JSON.parse(raw);
      if (MATERIALS.includes(parsed.material)) prefs.material = parsed.material;
      if (parsed.lang === "zh" || parsed.lang === "en") prefs.lang = parsed.lang;
      if (typeof parsed.sound === "boolean") prefs.sound = parsed.sound;
      if (Array.isArray(parsed.stamps)) {
        prefs.stamps = new Set(parsed.stamps.filter((s) => typeof s === "string"));
      }
    } catch (_) {
      // Storage unavailable (private browsing / restricted iframe) — continue gracefully.
    }
  }

  function savePrefs() {
    try {
      window.localStorage.setItem(
        STORAGE_KEY,
        JSON.stringify({
          material: prefs.material,
          lang: prefs.lang,
          sound: prefs.sound,
          stamps: Array.from(prefs.stamps),
        })
      );
    } catch (_) {
      // Ignore quota / security errors cleanly.
    }
  }

  function t(key, ...args) {
    const dict = I18N[prefs.lang] || I18N.zh;
    const val = dict[key];
    return typeof val === "function" ? val(...args) : val ?? key;
  }

  // --------------------------------------------------------------------------
  // Wooden Foley Audio Player (Web Audio API + HTMLAudio fallback)
  // --------------------------------------------------------------------------
  const SFX_FILES = {
    place: "audio/place.wav",
    rotate: "audio/rotate.wav",
    step: "audio/step.wav",
    match: "audio/match.wav",
    mismatch: "audio/mismatch.wav",
    error: "audio/error.wav",
    win: "audio/win.wav",
  };

  const audioEngine = {
    ctx: null,
    buffers: new Map(),
    pending: new Map(),
    play(name) {
      if (!prefs.sound) return;
      const url = SFX_FILES[name];
      if (!url) return;
      try {
        const AudioCtx = window.AudioContext || window.webkitAudioContext;
        if (AudioCtx) {
          if (!this.ctx) this.ctx = new AudioCtx();
          if (this.ctx.state === "suspended") {
            this.ctx.resume().catch(() => {});
          }
          const cached = this.buffers.get(name);
          if (cached) {
            const src = this.ctx.createBufferSource();
            src.buffer = cached;
            src.connect(this.ctx.destination);
            src.start(0);
            return;
          }
          if (!this.pending.has(name)) {
            const p = fetch(url)
              .then((r) => (r.ok ? r.arrayBuffer() : Promise.reject()))
              .then((ab) => this.ctx.decodeAudioData(ab))
              .then((buf) => {
                this.buffers.set(name, buf);
                const src = this.ctx.createBufferSource();
                src.buffer = buf;
                src.connect(this.ctx.destination);
                src.start(0);
              })
              .catch(() => this.fallbackPlay(url))
              .finally(() => this.pending.delete(name));
            this.pending.set(name, p);
          }
          return;
        }
      } catch (_) {
        // Fall through to HTMLAudioElement.
      }
      this.fallbackPlay(url);
    },
    fallbackPlay(url) {
      try {
        const el = new Audio(url);
        el.volume = 0.7;
        const promise = el.play();
        if (promise && typeof promise.catch === "function") {
          promise.catch(() => {});
        }
      } catch (_) {
        // Silent no-op when audio playback is blocked.
      }
    },
  };

  // --------------------------------------------------------------------------
  // Rust WASM Bridge (`logic_wood_wasm.wasm`)
  // --------------------------------------------------------------------------
  const decoder = new TextDecoder("utf-8");
  const wasmState = {
    ready: false,
    exports: null,
    bytes: 0,
    error: null,
  };

  function readWasmResultJson() {
    const exp = wasmState.exports;
    const ptr = exp.wasm_result_ptr();
    const len = exp.wasm_result_len();
    const view = new Uint8Array(exp.memory.buffer, ptr, len);
    return JSON.parse(decoder.decode(view));
  }

  function withWasmBytes(bytes, callback) {
    const exp = wasmState.exports;
    const len = bytes.length;
    const ptr = len > 0 ? exp.wasm_alloc(len) : 0;
    try {
      if (len > 0) {
        new Uint8Array(exp.memory.buffer, ptr, len).set(bytes);
      }
      return callback(ptr, len);
    } finally {
      if (len > 0 && ptr !== 0) {
        exp.wasm_free(ptr, len);
      }
    }
  }

  async function initWasm() {
    const dot = document.getElementById("wasm-status-dot");
    const text = document.getElementById("wasm-status-text");
    text.textContent = t("wasmLoading");
    try {
      const resp = await fetch("logic_wood_wasm.wasm");
      if (!resp.ok) throw new Error(`HTTP ${resp.status}`);
      const buf = await resp.arrayBuffer();
      wasmState.bytes = buf.byteLength;
      const { instance } = await WebAssembly.instantiate(buf, {});
      wasmState.exports = instance.exports;
      wasmState.ready = true;

      // Hydrate static game libraries directly from Rust WASM!
      wasmState.exports.tiling_stages_json();
      tiling.stages = readWasmResultJson().stages;

      wasmState.exports.sokoban_levels_json();
      soko.levels = readWasmResultJson().levels;

      wasmState.exports.sudoku_levels_json();
      sudoku.levels = readWasmResultJson().levels;

      dot.className = "status-dot ready";
      updateWasmBadge();
      updateHomeProgress();
      if (activeScreen !== "home") {
        showScreen(activeScreen);
      }
    } catch (err) {
      wasmState.error = String(err);
      dot.className = "status-dot error";
      text.textContent = t("wasmErr");
    }
  }

  function updateWasmBadge() {
    const text = document.getElementById("wasm-status-text");
    if (wasmState.ready) {
      text.textContent = t("wasmReady", (wasmState.bytes / 1024).toFixed(1));
    } else if (wasmState.error) {
      text.textContent = t("wasmErr");
    } else {
      text.textContent = t("wasmLoading");
    }
  }

  // --------------------------------------------------------------------------
  // Global Navigation, Theme, I18N, Stamps & Victory Modal
  // --------------------------------------------------------------------------
  let activeScreen = "home";
  let victoryActionNext = null;
  let victoryActionReplay = null;

  function applyMaterial(mat) {
    if (!MATERIALS.includes(mat)) return;
    prefs.material = mat;
    document.documentElement.setAttribute("data-material", mat);
    document.querySelectorAll("[data-pick-material]").forEach((btn) => {
      btn.classList.toggle("active", btn.getAttribute("data-pick-material") === mat);
    });
    savePrefs();
    if (activeScreen === "sokoban") {
      renderSokobanCanvas();
    }
  }

  function applyLanguage(lang) {
    prefs.lang = lang === "en" ? "en" : "zh";
    document.documentElement.lang = prefs.lang === "zh" ? "zh-CN" : "en";
    document.querySelectorAll("[data-i18n]").forEach((el) => {
      const key = el.getAttribute("data-i18n");
      el.textContent = t(key);
    });
    updateSoundUi();
    updateWasmBadge();
    if (activeScreen === "tiling") renderTiling();
    if (activeScreen === "memory") renderMemory();
    if (activeScreen === "sokoban") renderSokoban();
    if (activeScreen === "sudoku") renderSudoku();
    savePrefs();
  }

  function updateSoundUi() {
    const btn = document.getElementById("btn-sound");
    const icon = document.getElementById("sound-icon");
    const label = document.getElementById("sound-label");
    btn.setAttribute("aria-pressed", String(prefs.sound));
    icon.className = prefs.sound ? "ui-icon icon-sound-on" : "ui-icon icon-sound-off";
    label.textContent = prefs.sound ? t("soundOn") : t("soundOff");
  }

  function awardStamp(key) {
    const isNew = !prefs.stamps.has(key);
    if (isNew) {
      prefs.stamps.add(key);
      savePrefs();
    }
    updateHomeProgress();
    return isNew;
  }

  function updateHomeProgress() {
    document.getElementById("stamp-count").textContent = String(prefs.stamps.size);
    const countPrefix = (keys) => keys.filter((k) => prefs.stamps.has(k)).length;
    const tKeys = tiling.stages.map((s) => s.key);
    const mKeys = ["memory_4x3", "memory_4x4"];
    const skKeys = soko.levels.map((l) => l.key);
    const suKeys = sudoku.levels.map((l) => l.key);
    document.getElementById("prog-tiling").textContent = `${countPrefix(tKeys)} / ${tKeys.length || 3}`;
    document.getElementById("prog-memory").textContent = `${countPrefix(mKeys)} / 2`;
    document.getElementById("prog-sokoban").textContent = `${countPrefix(skKeys)} / ${skKeys.length || 4}`;
    document.getElementById("prog-sudoku").textContent = `${countPrefix(suKeys)} / ${suKeys.length || 6}`;
  }

  function showScreen(name) {
    clearMemoryTimer();
    closeVictoryModal();
    activeScreen = name;
    ["home", "tiling", "memory", "sokoban", "sudoku"].forEach((s) => {
      document.getElementById(`screen-${s}`).hidden = s !== name;
    });
    if (name === "home") {
      updateHomeProgress();
    } else if (name === "tiling") {
      if (!tiling.initialized && wasmState.ready) loadTilingStage(0);
      renderTiling();
    } else if (name === "memory") {
      if (!memory.initialized && wasmState.ready) startMemoryDeal();
      renderMemory();
    } else if (name === "sokoban") {
      if (!soko.initialized && wasmState.ready) loadSokobanLevel(0);
      renderSokoban();
    } else if (name === "sudoku") {
      if (!sudoku.initialized && wasmState.ready) loadSudokuLevel(0);
      renderSudoku();
    }
  }

  function openVictoryModal({ title, subtitle, badges, nextLabel, onNext, onReplay }) {
    document.getElementById("victory-title").textContent = title || t("victoryTitle");
    document.getElementById("victory-subtitle").textContent = subtitle || "";
    const badgeBox = document.getElementById("victory-badges");
    badgeBox.innerHTML = "";
    (badges || []).forEach((b) => {
      const span = document.createElement("span");
      span.className = b.sage ? "stamp-badge sage" : "stamp-badge";
      span.textContent = b.text;
      badgeBox.appendChild(span);
    });
    const nextBtn = document.getElementById("victory-next");
    if (onNext) {
      nextBtn.hidden = false;
      nextBtn.textContent = nextLabel || t("nextStage");
      victoryActionNext = onNext;
    } else {
      nextBtn.hidden = true;
      victoryActionNext = null;
    }
    victoryActionReplay = onReplay || null;
    document.getElementById("victory-modal").hidden = false;
  }

  function closeVictoryModal() {
    document.getElementById("victory-modal").hidden = true;
  }

  // --------------------------------------------------------------------------
  // Game 1: Tiling Puzzle (Real WASM u128 Bitmask Solver)
  // --------------------------------------------------------------------------
  const tiling = {
    stages: [],
    initialized: false,
    stageIdx: 0,
    pieces: [], // { idx, type, color, grain, baseCells, rotation, flipped, placed: null | { row, col, cells } }
    selectedIdx: null,
    hoverCell: null,
    hint: null, // { block_idx, rotation, flipped, row, col, cells }
    bannerMsg: null,
    bannerAlert: false,
    undoStack: [],
  };

  function normalizeOffsets(cells) {
    let minR = Infinity;
    let minC = Infinity;
    for (const [r, c] of cells) {
      if (r < minR) minR = r;
      if (c < minC) minC = c;
    }
    return cells.map(([r, c]) => [r - minR, c - minC]);
  }

  function transformCells(baseCells, rotation, flipped) {
    let cells = baseCells.map(([r, c]) => [r, c]);
    if (flipped) {
      cells = normalizeOffsets(cells.map(([r, c]) => [r, -c]));
    }
    const turns = ((rotation % 4) + 4) % 4;
    for (let i = 0; i < turns; i++) {
      cells = normalizeOffsets(cells.map(([r, c]) => [c, -r]));
    }
    return cells;
  }

  function loadTilingStage(stageIdx) {
    const stage = tiling.stages[stageIdx];
    if (!stage) return;
    tiling.initialized = true;
    tiling.stageIdx = stageIdx;
    tiling.pieces = stage.blocks.map((b) => ({
      idx: b.idx,
      type: b.type,
      color: b.color,
      grain: b.grain,
      baseCells: b.cells,
      rotation: 0,
      flipped: false,
      placed: null,
    }));
    tiling.selectedIdx = 0;
    tiling.hoverCell = null;
    tiling.hint = null;
    tiling.bannerMsg = null;
    tiling.bannerAlert = false;
    tiling.undoStack = [];
    renderTiling();
  }

  function tilingStage() {
    return tiling.stages[tiling.stageIdx];
  }

  function tilingSnapshot() {
    return tiling.pieces.map((p) => ({
      rotation: p.rotation,
      flipped: p.flipped,
      placed: p.placed ? { row: p.placed.row, col: p.placed.col, cells: p.placed.cells.map((c) => [...c]) } : null,
    }));
  }

  function tilingOccupiedMap() {
    const stage = tilingStage();
    const map = new Map();
    for (const [r, c] of stage.blocked) {
      map.set(`${r},${c}`, "peg");
    }
    for (const p of tiling.pieces) {
      if (p.placed) {
        for (const [r, c] of p.placed.cells) {
          map.set(`${r},${c}`, p.idx);
        }
      }
    }
    return map;
  }

  function canPlaceTilingPiece(piece, anchorR, anchorC) {
    const stage = tilingStage();
    const occ = tilingOccupiedMap();
    const offsets = transformCells(piece.baseCells, piece.rotation, piece.flipped);
    const abs = [];
    for (const [dr, dc] of offsets) {
      const r = anchorR + dr;
      const c = anchorC + dc;
      if (r < 0 || r >= stage.rows || c < 0 || c >= stage.cols) return null;
      if (occ.has(`${r},${c}`)) return null;
      abs.push([r, c]);
    }
    return abs;
  }

  function placeTilingPiece(pieceIdx, row, col) {
    const piece = tiling.pieces[pieceIdx];
    if (!piece || piece.placed) return false;
    const cells = canPlaceTilingPiece(piece, row, col);
    if (!cells) {
      audioEngine.play("error");
      return false;
    }
    tiling.undoStack.push(tilingSnapshot());
    piece.placed = { row, col, cells };
    tiling.hint = null;
    tiling.bannerMsg = null;
    tiling.bannerAlert = false;
    audioEngine.play("place");

    // Auto-select next unplaced block for smooth rapid placement.
    const nextUnplaced = tiling.pieces.find((p) => !p.placed);
    tiling.selectedIdx = nextUnplaced ? nextUnplaced.idx : null;
    renderTiling();

    if (!nextUnplaced) {
      const stage = tilingStage();
      const isNew = awardStamp(stage.key);
      audioEngine.play("win");
      const hasNext = tiling.stageIdx + 1 < tiling.stages.length;
      openVictoryModal({
        title: t("victoryTitle"),
        subtitle: t("victorySimpleSub", prefs.lang === "zh" ? stage.name_zh : stage.name_en),
        badges: [{ text: isNew ? t("victoryStampNew") : t("victoryStampEarned") }],
        onNext: hasNext
          ? () => {
              closeVictoryModal();
              loadTilingStage(tiling.stageIdx + 1);
            }
          : null,
        onReplay: () => {
          closeVictoryModal();
          loadTilingStage(tiling.stageIdx);
        },
      });
    }
    return true;
  }

  function removeTilingPiece(pieceIdx) {
    const piece = tiling.pieces[pieceIdx];
    if (!piece || !piece.placed) return;
    tiling.undoStack.push(tilingSnapshot());
    piece.placed = null;
    tiling.selectedIdx = piece.idx;
    tiling.hint = null;
    tiling.bannerMsg = null;
    tiling.bannerAlert = false;
    audioEngine.play("rotate");
    renderTiling();
  }

  function rotateSelectedTiling() {
    if (tiling.selectedIdx === null) return;
    const piece = tiling.pieces[tiling.selectedIdx];
    if (!piece || piece.placed) return;
    piece.rotation = (piece.rotation + 1) % 4;
    tiling.hint = null;
    audioEngine.play("rotate");
    renderTiling();
  }

  function flipSelectedTiling() {
    if (tiling.selectedIdx === null) return;
    const piece = tiling.pieces[tiling.selectedIdx];
    if (!piece || piece.placed) return;
    piece.flipped = !piece.flipped;
    tiling.hint = null;
    audioEngine.play("rotate");
    renderTiling();
  }

  function undoTiling() {
    const prev = tiling.undoStack.pop();
    if (!prev) return;
    prev.forEach((snap, i) => {
      tiling.pieces[i].rotation = snap.rotation;
      tiling.pieces[i].flipped = snap.flipped;
      tiling.pieces[i].placed = snap.placed;
    });
    const nextUnplaced = tiling.pieces.find((p) => !p.placed);
    tiling.selectedIdx = nextUnplaced ? nextUnplaced.idx : null;
    tiling.hint = null;
    tiling.bannerMsg = null;
    tiling.bannerAlert = false;
    audioEngine.play("rotate");
    renderTiling();
  }

  function requestTilingHint() {
    if (!wasmState.ready) return;
    const stage = tilingStage();
    let occLo = 0;
    let occHi = 0;
    let placedMask = 0;
    for (const p of tiling.pieces) {
      if (p.placed) {
        placedMask |= 1 << p.idx;
        for (const [r, c] of p.placed.cells) {
          const bitIdx = r * stage.cols + c;
          if (bitIdx < 32) {
            occLo = (occLo | (1 << bitIdx)) >>> 0;
          } else {
            occHi = (occHi | (1 << (bitIdx - 32))) >>> 0;
          }
        }
      }
    }
    wasmState.exports.tiling_hint_json(tiling.stageIdx, occLo, occHi, placedMask >>> 0);
    const res = readWasmResultJson();
    if (res.status === "ok") {
      tiling.hint = res;
      const piece = tiling.pieces[res.block_idx];
      if (piece && !piece.placed) {
        piece.rotation = res.rotation;
        piece.flipped = Boolean(res.flipped);
        tiling.selectedIdx = piece.idx;
      }
      tiling.bannerMsg = t("tilingHintOk", piece ? piece.type : "#", res.remaining);
      tiling.bannerAlert = false;
      audioEngine.play("step");
    } else if (res.status === "dead_end") {
      tiling.hint = null;
      tiling.bannerMsg = t("tilingDeadEnd");
      tiling.bannerAlert = true;
      audioEngine.play("error");
    }
    renderTiling();
  }

  function renderTiling() {
    const stage = tilingStage();
    if (!stage) return;

    // Stage selector pills
    const pills = document.getElementById("tiling-stage-pills");
    pills.innerHTML = "";
    tiling.stages.forEach((st, idx) => {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "pill-btn" + (idx === tiling.stageIdx ? " active" : "") + (prefs.stamps.has(st.key) ? " stamped" : "");
      btn.textContent = prefs.lang === "zh" ? st.name_zh : st.name_en;
      btn.addEventListener("click", () => loadTilingStage(idx));
      pills.appendChild(btn);
    });

    const placedCount = tiling.pieces.filter((p) => p.placed).length;
    document.getElementById("tiling-meta").textContent = t(
      "tilingMeta",
      placedCount,
      tiling.pieces.length,
      stage.blocked.length
    );

    const banner = document.getElementById("tiling-banner");
    if (tiling.bannerMsg) {
      banner.hidden = false;
      banner.className = tiling.bannerAlert ? "status-banner alert" : "status-banner";
      banner.textContent = tiling.bannerMsg;
    } else {
      banner.hidden = true;
    }

    document.getElementById("tiling-undo").disabled = tiling.undoStack.length === 0;

    // Board grid
    const gridEl = document.getElementById("tiling-grid");
    gridEl.style.gridTemplateColumns = `repeat(${stage.cols}, auto)`;
    gridEl.innerHTML = "";
    const occ = tilingOccupiedMap();

    const hintSet = new Set();
    if (tiling.hint && tiling.hint.cells) {
      for (const [r, c] of tiling.hint.cells) hintSet.add(`${r},${c}`);
    }

    const previewSet = new Set();
    let previewValid = false;
    if (tiling.hoverCell && tiling.selectedIdx !== null) {
      const sel = tiling.pieces[tiling.selectedIdx];
      if (sel && !sel.placed) {
        const offsets = transformCells(sel.baseCells, sel.rotation, sel.flipped);
        const abs = canPlaceTilingPiece(sel, tiling.hoverCell[0], tiling.hoverCell[1]);
        previewValid = Boolean(abs);
        for (const [dr, dc] of offsets) {
          const r = tiling.hoverCell[0] + dr;
          const c = tiling.hoverCell[1] + dc;
          if (r >= 0 && r < stage.rows && c >= 0 && c < stage.cols) {
            previewSet.add(`${r},${c}`);
          }
        }
      }
    }

    for (let r = 0; r < stage.rows; r++) {
      for (let c = 0; c < stage.cols; c++) {
        const key = `${r},${c}`;
        const cell = document.createElement("button");
        cell.type = "button";
        cell.className = "tiling-cell";
        const owner = occ.get(key);
        if (owner === "peg") {
          cell.classList.add("peg");
          cell.disabled = true;
        } else if (typeof owner === "number") {
          const piece = tiling.pieces[owner];
          cell.classList.add("placed", `grain-${piece.grain}`);
          cell.style.backgroundColor = piece.color;
          cell.addEventListener("click", () => removeTilingPiece(owner));
          cell.addEventListener("contextmenu", (ev) => {
            ev.preventDefault();
            removeTilingPiece(owner);
          });
        } else {
          if (hintSet.has(key)) cell.classList.add("hint-cell");
          if (previewSet.has(key)) {
            cell.classList.add(previewValid ? "preview-valid" : "preview-invalid");
          }
          cell.addEventListener("mouseenter", () => {
            tiling.hoverCell = [r, c];
            updateTilingPreviewClasses();
          });
          cell.addEventListener("click", () => {
            if (tiling.hint && hintSet.has(key)) {
              const h = tiling.hint;
              const hp = tiling.pieces[h.block_idx];
              if (hp && !hp.placed) {
                hp.rotation = h.rotation;
                hp.flipped = Boolean(h.flipped);
                placeTilingPiece(h.block_idx, h.row, h.col);
                return;
              }
            }
            if (tiling.selectedIdx !== null) {
              placeTilingPiece(tiling.selectedIdx, r, c);
            }
          });
        }
        cell.dataset.r = String(r);
        cell.dataset.c = String(c);
        gridEl.appendChild(cell);
      }
    }

    gridEl.onmouseleave = () => {
      tiling.hoverCell = null;
      updateTilingPreviewClasses();
    };

    // Tray pieces
    const trayEl = document.getElementById("tiling-tray");
    trayEl.innerHTML = "";
    tiling.pieces.forEach((p) => {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className =
        "tray-piece-btn" +
        (tiling.selectedIdx === p.idx && !p.placed ? " selected" : "") +
        (p.placed ? " placed" : "");
      const cells = transformCells(p.baseCells, p.rotation, p.flipped);
      const maxR = Math.max(...cells.map(([r]) => r));
      const maxC = Math.max(...cells.map(([, c]) => c));
      const set = new Set(cells.map(([r, c]) => `${r},${c}`));

      const mini = document.createElement("div");
      mini.className = "mini-shape";
      mini.style.gridTemplateColumns = `repeat(${maxC + 1}, 15px)`;
      for (let r = 0; r <= maxR; r++) {
        for (let c = 0; c <= maxC; c++) {
          const sq = document.createElement("span");
          sq.className = set.has(`${r},${c}`) ? "mini-cell filled" : "mini-cell";
          if (set.has(`${r},${c}`)) sq.style.backgroundColor = p.color;
          mini.appendChild(sq);
        }
      }
      const lbl = document.createElement("span");
      lbl.className = "tray-piece-label";
      lbl.textContent = `${p.type} · ${p.baseCells.length}`;
      btn.appendChild(mini);
      btn.appendChild(lbl);
      btn.addEventListener("click", () => {
        if (p.placed) {
          removeTilingPiece(p.idx);
        } else {
          tiling.selectedIdx = p.idx;
          audioEngine.play("step");
          renderTiling();
        }
      });
      trayEl.appendChild(btn);
    });
  }

  function updateTilingPreviewClasses() {
    const stage = tilingStage();
    if (!stage) return;
    const gridEl = document.getElementById("tiling-grid");
    const previewSet = new Set();
    let valid = false;
    if (tiling.hoverCell && tiling.selectedIdx !== null) {
      const sel = tiling.pieces[tiling.selectedIdx];
      if (sel && !sel.placed) {
        const offsets = transformCells(sel.baseCells, sel.rotation, sel.flipped);
        valid = Boolean(canPlaceTilingPiece(sel, tiling.hoverCell[0], tiling.hoverCell[1]));
        for (const [dr, dc] of offsets) {
          const r = tiling.hoverCell[0] + dr;
          const c = tiling.hoverCell[1] + dc;
          if (r >= 0 && r < stage.rows && c >= 0 && c < stage.cols) {
            previewSet.add(`${r},${c}`);
          }
        }
      }
    }
    gridEl.querySelectorAll(".tiling-cell").forEach((el) => {
      el.classList.remove("preview-valid", "preview-invalid");
      if (el.classList.contains("placed") || el.classList.contains("peg")) return;
      const k = `${el.dataset.r},${el.dataset.c}`;
      if (previewSet.has(k)) {
        el.classList.add(valid ? "preview-valid" : "preview-invalid");
      }
    });
  }

  // --------------------------------------------------------------------------
  // Game 2: Memory Match (Real WASM LCG Fisher-Yates Shuffler + 2P Co-Play)
  // --------------------------------------------------------------------------
  const memory = {
    initialized: false,
    mode: "solo", // "solo" | "coplay"
    pairs: 6, // 6 (4x3) | 8 (4x4)
    rows: 3,
    cols: 4,
    cards: [], // { patternId, faceUp, matched, matchedBy: null | 1 | 2, mismatch }
    flipped: [],
    moves: 0,
    matchedPairs: 0,
    currentTurn: 1,
    scores: [0, 0],
    bonusTurn: false,
    locked: false,
    previewing: false,
    timerId: null,
  };

  function clearMemoryTimer() {
    if (memory.timerId !== null) {
      window.clearTimeout(memory.timerId);
      memory.timerId = null;
    }
  }

  function startMemoryDeal() {
    if (!wasmState.ready) return;
    clearMemoryTimer();
    const seed = (Date.now() ^ ((Math.random() * 0xffffffff) >>> 0)) >>> 0;
    wasmState.exports.memory_new_deck_json(memory.pairs, seed);
    const data = readWasmResultJson();

    memory.initialized = true;
    memory.rows = data.rows;
    memory.cols = data.cols;
    memory.cards = data.deck.map((patternId) => ({
      patternId,
      faceUp: true, // brief initial preview peek
      matched: false,
      matchedBy: null,
      mismatch: false,
    }));
    memory.flipped = [];
    memory.moves = 0;
    memory.matchedPairs = 0;
    memory.currentTurn = 1;
    memory.scores = [0, 0];
    memory.bonusTurn = false;
    memory.locked = true;
    memory.previewing = true;
    renderMemory();

    memory.timerId = window.setTimeout(() => {
      memory.cards.forEach((c) => {
        c.faceUp = false;
      });
      memory.locked = false;
      memory.previewing = false;
      memory.timerId = null;
      renderMemory();
    }, memory.pairs === 6 ? 1200 : 950);
  }

  function onMemoryCardClick(idx) {
    if (memory.locked) return;
    const card = memory.cards[idx];
    if (!card || card.faceUp || card.matched) return;

    card.faceUp = true;
    memory.flipped.push(idx);
    audioEngine.play("step");
    renderMemory();

    if (memory.flipped.length < 2) return;

    memory.moves += 1;
    const [aIdx, bIdx] = memory.flipped;
    const a = memory.cards[aIdx];
    const b = memory.cards[bIdx];

    if (a.patternId === b.patternId) {
      a.matched = true;
      b.matched = true;
      if (memory.mode === "coplay") {
        a.matchedBy = memory.currentTurn;
        b.matchedBy = memory.currentTurn;
        memory.scores[memory.currentTurn - 1] += 1;
        memory.bonusTurn = true;
      }
      memory.matchedPairs += 1;
      memory.flipped = [];
      audioEngine.play("match");
      renderMemory();

      if (memory.matchedPairs === memory.pairs) {
        const stampKey = memory.pairs === 6 ? "memory_4x3" : "memory_4x4";
        const isNew = awardStamp(stampKey);
        audioEngine.play("win");
        let subtitle = t("victoryMovesSub", memory.moves);
        const badges = [{ text: isNew ? t("victoryStampNew") : t("victoryStampEarned") }];
        if (memory.mode === "coplay") {
          const [s1, s2] = memory.scores;
          subtitle =
            s1 === s2
              ? t("victoryCoPlayTie", s1, s2)
              : t("victoryCoPlayWin", s1 > s2 ? 1 : 2, s1, s2);
          badges.push({ text: `P1 ${s1} : ${s2} P2`, sage: true });
        }
        openVictoryModal({
          title: t("victoryTitle"),
          subtitle,
          badges,
          nextLabel: t("newDealBtn"),
          onNext: () => {
            closeVictoryModal();
            startMemoryDeal();
          },
          onReplay: () => {
            closeVictoryModal();
            startMemoryDeal();
          },
        });
      }
    } else {
      a.mismatch = true;
      b.mismatch = true;
      memory.locked = true;
      memory.bonusTurn = false;
      audioEngine.play("mismatch");
      renderMemory();
      memory.timerId = window.setTimeout(() => {
        a.faceUp = false;
        b.faceUp = false;
        a.mismatch = false;
        b.mismatch = false;
        memory.flipped = [];
        memory.locked = false;
        if (memory.mode === "coplay") {
          memory.currentTurn = memory.currentTurn === 1 ? 2 : 1;
        }
        memory.timerId = null;
        renderMemory();
      }, 850);
    }
  }

  function renderMemory() {
    document.getElementById("mem-mode-solo").classList.toggle("active", memory.mode === "solo");
    document.getElementById("mem-mode-2p").classList.toggle("active", memory.mode === "coplay");
    document.getElementById("mem-size-6").classList.toggle("active", memory.pairs === 6);
    document.getElementById("mem-size-8").classList.toggle("active", memory.pairs === 8);
    document.getElementById("mem-size-6").classList.toggle("stamped", prefs.stamps.has("memory_4x3"));
    document.getElementById("mem-size-8").classList.toggle("stamped", prefs.stamps.has("memory_4x4"));

    document.getElementById("memory-meta").textContent =
      memory.mode === "coplay"
        ? t("memCoPlayMeta", memory.matchedPairs, memory.pairs)
        : t("memSoloMeta", memory.matchedPairs, memory.pairs, memory.moves);

    const plaque = document.getElementById("memory-coplay-plaque");
    if (memory.mode === "coplay") {
      plaque.hidden = false;
      document.getElementById("mem-p1-score").textContent = String(memory.scores[0]);
      document.getElementById("mem-p2-score").textContent = String(memory.scores[1]);
      document.getElementById("mem-p1-chip").classList.toggle("active-turn", memory.currentTurn === 1);
      document.getElementById("mem-p2-chip").classList.toggle("active-turn", memory.currentTurn === 2);
      document.getElementById("mem-turn-text").textContent = t("memTurn", memory.currentTurn, memory.bonusTurn);
    } else {
      plaque.hidden = true;
    }

    const banner = document.getElementById("memory-banner");
    if (memory.previewing) {
      banner.hidden = false;
      banner.className = "status-banner";
      banner.textContent = t("memPreview");
    } else {
      banner.hidden = true;
    }

    const grid = document.getElementById("memory-grid");
    grid.style.gridTemplateColumns = `repeat(${memory.cols}, auto)`;
    grid.innerHTML = "";

    memory.cards.forEach((card, idx) => {
      const totem = TOTEMS[card.patternId % TOTEMS.length];
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "memory-card";
      if (card.faceUp) btn.classList.add("face-up");
      if (card.matched) btn.classList.add("matched");
      if (card.matchedBy === 1) btn.classList.add("matched-p1");
      if (card.matchedBy === 2) btn.classList.add("matched-p2");
      if (card.mismatch) btn.classList.add("mismatch");
      btn.setAttribute("aria-label", card.faceUp || card.matched ? totem[prefs.lang] : "Card");

      const inner = document.createElement("div");
      inner.className = "memory-card-inner";

      const back = document.createElement("div");
      back.className = "memory-face memory-back";

      const front = document.createElement("div");
      front.className = "memory-face memory-front";
      if (!card.matched && !card.mismatch) {
        front.style.borderColor = totem.accent;
      }

      const img = document.createElement("img");
      img.src = `svg/${totem.file}`;
      img.alt = totem[prefs.lang];
      const lbl = document.createElement("span");
      lbl.className = "totem-label";
      lbl.textContent = totem[prefs.lang];

      front.appendChild(img);
      front.appendChild(lbl);
      inner.appendChild(back);
      inner.appendChild(front);
      btn.appendChild(inner);
      btn.addEventListener("click", () => onMemoryCardClick(idx));
      grid.appendChild(btn);
    });
  }

  // --------------------------------------------------------------------------
  // Game 3: Sokoban (Real WASM Freeze-Deadlock Detector + Bounded BFS Solver)
  // --------------------------------------------------------------------------
  const soko = {
    levels: [],
    initialized: false,
    levelIdx: 0,
    player: [0, 0],
    boxes: [],
    lastDir: "down",
    steps: 0,
    won: false,
    undoStack: [],
    deadlocked: [],
    hint: null, // { status, dir, remaining_steps, par, focus_box, push_dir }
  };

  const DIR_DELTAS = {
    up: [-1, 0],
    down: [1, 0],
    left: [0, -1],
    right: [0, 1],
  };

  function sokoLevel() {
    return soko.levels[soko.levelIdx];
  }

  function sokoCellAt(lvl, r, c) {
    if (r < 0 || r >= lvl.height || c < 0 || c >= lvl.width) return "#";
    return lvl.grid[r][c];
  }

  function loadSokobanLevel(idx) {
    const lvl = soko.levels[idx];
    if (!lvl) return;
    soko.initialized = true;
    soko.levelIdx = idx;
    soko.player = [lvl.player[0], lvl.player[1]];
    soko.boxes = lvl.boxes.map(([r, c]) => [r, c]);
    soko.lastDir = "down";
    soko.steps = 0;
    soko.won = false;
    soko.undoStack = [];
    soko.hint = null;
    refreshSokobanDeadlocks();
    renderSokoban();
  }

  function sokoBoxesFlatBytes() {
    const arr = new Uint8Array(soko.boxes.length * 2);
    soko.boxes.forEach(([r, c], i) => {
      arr[i * 2] = r;
      arr[i * 2 + 1] = c;
    });
    return arr;
  }

  function refreshSokobanDeadlocks() {
    if (!wasmState.ready || !sokoLevel()) return;
    const flat = sokoBoxesFlatBytes();
    withWasmBytes(flat, (ptr, len) => {
      wasmState.exports.sokoban_deadlocks_json(soko.levelIdx, ptr, len);
    });
    soko.deadlocked = readWasmResultJson().deadlocked || [];
  }

  function moveSokoban(dir) {
    const lvl = sokoLevel();
    if (!lvl || soko.won) return;
    const [dr, dc] = DIR_DELTAS[dir];
    const nr = soko.player[0] + dr;
    const nc = soko.player[1] + dc;
    if (sokoCellAt(lvl, nr, nc) === "#") {
      audioEngine.play("error");
      return;
    }

    const boxIdx = soko.boxes.findIndex(([r, c]) => r === nr && c === nc);
    if (boxIdx !== -1) {
      const br = nr + dr;
      const bc = nc + dc;
      const occupied = soko.boxes.some(([r, c]) => r === br && c === bc);
      if (sokoCellAt(lvl, br, bc) === "#" || occupied) {
        audioEngine.play("error");
        return;
      }
      soko.undoStack.push({
        player: [...soko.player],
        boxes: soko.boxes.map((b) => [...b]),
        lastDir: soko.lastDir,
        steps: soko.steps,
      });
      soko.boxes[boxIdx] = [br, bc];
      soko.player = [nr, nc];
      soko.lastDir = dir;
      soko.steps += 1;
      soko.hint = null;
      audioEngine.play("place");
    } else {
      soko.undoStack.push({
        player: [...soko.player],
        boxes: soko.boxes.map((b) => [...b]),
        lastDir: soko.lastDir,
        steps: soko.steps,
      });
      soko.player = [nr, nc];
      soko.lastDir = dir;
      soko.steps += 1;
      soko.hint = null;
      audioEngine.play("step");
    }

    refreshSokobanDeadlocks();
    const allSeated = soko.boxes.every(([r, c]) => sokoCellAt(lvl, r, c) === ".");
    if (allSeated) {
      soko.won = true;
      const isNew = awardStamp(lvl.key);
      const metPar = soko.steps <= lvl.par;
      audioEngine.play("win");
      renderSokoban();
      const badges = [{ text: isNew ? t("victoryStampNew") : t("victoryStampEarned") }];
      if (metPar) badges.push({ text: t("victoryParBadge"), sage: true });
      const hasNext = soko.levelIdx + 1 < soko.levels.length;
      openVictoryModal({
        title: t("victoryTitle"),
        subtitle: t("victoryStepsSub", soko.steps, lvl.par),
        badges,
        onNext: hasNext
          ? () => {
              closeVictoryModal();
              loadSokobanLevel(soko.levelIdx + 1);
            }
          : null,
        onReplay: () => {
          closeVictoryModal();
          loadSokobanLevel(soko.levelIdx);
        },
      });
      return;
    }

    renderSokoban();
  }

  function undoSokoban() {
    const snap = soko.undoStack.pop();
    if (!snap) return;
    soko.player = snap.player;
    soko.boxes = snap.boxes;
    soko.lastDir = snap.lastDir;
    soko.steps = snap.steps;
    soko.won = false;
    soko.hint = null;
    refreshSokobanDeadlocks();
    audioEngine.play("rotate");
    renderSokoban();
  }

  function requestSokobanHint() {
    if (!wasmState.ready || !sokoLevel() || soko.won) return;
    const flat = sokoBoxesFlatBytes();
    withWasmBytes(flat, (ptr, len) => {
      wasmState.exports.sokoban_hint_dir(soko.levelIdx, soko.player[0], soko.player[1], ptr, len);
    });
    const res = readWasmResultJson();
    soko.hint = res;
    if (res.status === "ok") {
      audioEngine.play("step");
    } else {
      audioEngine.play("error");
    }
    renderSokoban();
  }

  function localizedDir(dir) {
    if (dir === "up") return t("dirUp");
    if (dir === "down") return t("dirDown");
    if (dir === "left") return t("dirLeft");
    return t("dirRight");
  }

  function renderSokoban() {
    const lvl = sokoLevel();
    if (!lvl) return;

    const pills = document.getElementById("soko-level-pills");
    pills.innerHTML = "";
    soko.levels.forEach((l, idx) => {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "pill-btn" + (idx === soko.levelIdx ? " active" : "") + (prefs.stamps.has(l.key) ? " stamped" : "");
      btn.textContent = prefs.lang === "zh" ? l.name_zh : l.name_en;
      btn.addEventListener("click", () => loadSokobanLevel(idx));
      pills.appendChild(btn);
    });

    const seated = soko.boxes.filter(([r, c]) => sokoCellAt(lvl, r, c) === ".").length;
    document.getElementById("soko-meta").textContent = t(
      "sokoMeta",
      prefs.lang === "zh" ? lvl.name_zh : lvl.name_en,
      soko.steps,
      lvl.par
    );
    document.getElementById("soko-steps").textContent = String(soko.steps);
    document.getElementById("soko-par").textContent = String(lvl.par);
    document.getElementById("soko-boxes").textContent = `${seated} / ${soko.boxes.length}`;
    document.getElementById("soko-undo").disabled = soko.undoStack.length === 0;

    const deadBanner = document.getElementById("soko-deadlock-banner");
    if (soko.deadlocked.length > 0 && !soko.won) {
      deadBanner.hidden = false;
      document.getElementById("soko-deadlock-text").textContent = t("sokoDeadlock", soko.deadlocked.length);
    } else {
      deadBanner.hidden = true;
    }

    const hintBanner = document.getElementById("soko-hint-banner");
    if (soko.hint && !soko.won) {
      hintBanner.hidden = false;
      if (soko.hint.status === "ok") {
        hintBanner.className = "status-banner";
        hintBanner.textContent = t("sokoHintOk", localizedDir(soko.hint.dir), soko.hint.remaining_steps, soko.hint.par);
      } else {
        hintBanner.className = "status-banner alert";
        hintBanner.textContent = t("sokoHintDead");
      }
    } else {
      hintBanner.hidden = true;
    }

    renderSokobanCanvas();
  }

  function renderSokobanCanvas() {
    const lvl = sokoLevel();
    if (!lvl) return;
    const canvas = document.getElementById("soko-canvas");
    const ctx = canvas.getContext("2d");
    const styles = getComputedStyle(document.documentElement);
    const col = (name, fb) => styles.getPropertyValue(name).trim() || fb;

    const cRecess = col("--board-recess", "#E8D8BE");
    const cSlot = col("--cell-slot", "#DEC9A8");
    const cFrame = col("--board-frame", "#D7B489");
    const cEdge = col("--board-frame-edge", "#B58E61");
    const cInk = col("--ink-primary", "#3A2718");
    const cPrimary = col("--btn-primary-bg", "#B86B3B");
    const cGold = col("--accent-gold", "#C78A22");
    const cSage = col("--accent-sage", "#5F8564");
    const cAlert = col("--accent-alert", "#C0533C");

    const tile = Math.min(64, Math.floor(540 / Math.max(lvl.width, lvl.height)));
    const pad = 16;
    const cssW = lvl.width * tile + pad * 2;
    const cssH = lvl.height * tile + pad * 2;
    const dpr = Math.min(window.devicePixelRatio || 1, 2);

    canvas.style.width = `${cssW}px`;
    canvas.style.height = `${cssH}px`;
    canvas.width = Math.round(cssW * dpr);
    canvas.height = Math.round(cssH * dpr);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

    // Floor backdrop
    ctx.fillStyle = cRecess;
    ctx.fillRect(0, 0, cssW, cssH);

    const deadSet = new Set(soko.deadlocked.map(([r, c]) => `${r},${c}`));

    // Draw grid tiles (walls, floor planks, mossy goals)
    for (let r = 0; r < lvl.height; r++) {
      for (let c = 0; c < lvl.width; c++) {
        const x = pad + c * tile;
        const y = pad + r * tile;
        const ch = lvl.grid[r][c];
        if (ch === "#") {
          // Carved timber wall block
          ctx.fillStyle = cEdge;
          ctx.fillRect(x + 1, y + 1, tile - 2, tile - 2);
          ctx.fillStyle = cFrame;
          ctx.fillRect(x + 4, y + 4, tile - 10, tile - 10);
          ctx.strokeStyle = "rgba(255,255,255,0.22)";
          ctx.lineWidth = 1.5;
          ctx.beginPath();
          ctx.moveTo(x + 4, y + tile - 6);
          ctx.lineTo(x + 4, y + 4);
          ctx.lineTo(x + tile - 6, y + 4);
          ctx.stroke();
        } else {
          // Subtle alternating wooden floor planks
          ctx.fillStyle = (r + c) % 2 === 0 ? cRecess : cSlot;
          ctx.fillRect(x, y, tile, tile);
          ctx.strokeStyle = "rgba(58,39,24,0.08)";
          ctx.lineWidth = 1;
          ctx.strokeRect(x + 0.5, y + 0.5, tile - 1, tile - 1);

          if (ch === ".") {
            // Mossy carved goal ring
            const cx = x + tile / 2;
            const cy = y + tile / 2;
            ctx.save();
            ctx.strokeStyle = cSage;
            ctx.lineWidth = 3.2;
            ctx.beginPath();
            ctx.arc(cx, cy, tile * 0.27, 0, Math.PI * 2);
            ctx.stroke();
            ctx.fillStyle = cSage;
            ctx.globalAlpha = 0.28;
            ctx.beginPath();
            ctx.arc(cx, cy, tile * 0.14, 0, Math.PI * 2);
            ctx.fill();
            ctx.restore();
          }
        }
      }
    }

    // Draw X-braced wooden crates
    for (const [r, c] of soko.boxes) {
      const x = pad + c * tile;
      const y = pad + r * tile;
      const onGoal = sokoCellAt(lvl, r, c) === ".";
      const isDead = deadSet.has(`${r},${c}`);
      const m = 6;
      const s = tile - m * 2;

      ctx.save();
      ctx.fillStyle = onGoal ? cSage : "#C5894B";
      ctx.strokeStyle = isDead ? cAlert : onGoal ? "#3E6244" : "#7A4D24";
      ctx.lineWidth = isDead ? 3.5 : 2.2;

      drawRoundRect(ctx, x + m, y + m, s, s, 7);
      ctx.fill();
      ctx.stroke();

      // Inner X-brace wood slats
      ctx.strokeStyle = onGoal ? "rgba(255,253,248,0.55)" : "rgba(74,42,16,0.45)";
      ctx.lineWidth = 2.4;
      ctx.beginPath();
      ctx.moveTo(x + m + 6, y + m + 6);
      ctx.lineTo(x + m + s - 6, y + m + s - 6);
      ctx.moveTo(x + m + s - 6, y + m + 6);
      ctx.lineTo(x + m + 6, y + m + s - 6);
      ctx.stroke();

      // Deadlock alert corner ring
      if (isDead) {
        ctx.strokeStyle = cAlert;
        ctx.lineWidth = 2.6;
        ctx.setLineDash([5, 3]);
        drawRoundRect(ctx, x + 2.5, y + 2.5, tile - 5, tile - 5, 9);
        ctx.stroke();
      }
      ctx.restore();
    }

    // Hint focus crate ring
    if (soko.hint && soko.hint.status === "ok" && soko.hint.focus_box) {
      const [br, bc] = soko.hint.focus_box;
      ctx.save();
      ctx.strokeStyle = cGold;
      ctx.lineWidth = 3;
      ctx.setLineDash([6, 4]);
      drawRoundRect(ctx, pad + bc * tile + 2, pad + br * tile + 2, tile - 4, tile - 4, 9);
      ctx.stroke();
      ctx.restore();
    }

    // Draw carved wooden puppet with directional facing
    {
      const [pr, pc] = soko.player;
      const cx = pad + pc * tile + tile / 2;
      const cy = pad + pr * tile + tile / 2;
      const rad = tile * 0.31;
      const [dr, dc] = DIR_DELTAS[soko.lastDir];

      ctx.save();
      // Soft contact shadow
      ctx.fillStyle = "rgba(30,18,10,0.22)";
      ctx.beginPath();
      ctx.ellipse(cx, cy + rad * 0.72, rad * 0.92, rad * 0.38, 0, 0, Math.PI * 2);
      ctx.fill();

      // Outstretched carved wooden hands facing movement direction
      const handDist = rad * 0.95;
      const perpR = -dc;
      const perpC = dr;
      ctx.fillStyle = "#E7C59B";
      ctx.strokeStyle = cInk;
      ctx.lineWidth = 1.6;
      for (const side of [-0.48, 0.48]) {
        const hx = cx + dc * handDist + perpC * rad * side;
        const hy = cy + dr * handDist + perpR * rad * side;
        ctx.beginPath();
        ctx.arc(hx, hy, rad * 0.24, 0, Math.PI * 2);
        ctx.fill();
        ctx.stroke();
      }

      // Turned-wood tunic/body
      ctx.fillStyle = cPrimary;
      ctx.strokeStyle = cInk;
      ctx.lineWidth = 2;
      ctx.beginPath();
      ctx.arc(cx, cy, rad, 0, Math.PI * 2);
      ctx.fill();
      ctx.stroke();

      // Turned wooden head cap
      ctx.fillStyle = "#F2D5AE";
      ctx.beginPath();
      ctx.arc(cx + dc * 1.5, cy + dr * 1.5, rad * 0.64, 0, Math.PI * 2);
      ctx.fill();
      ctx.stroke();

      // Directional carved eyes
      ctx.fillStyle = cInk;
      const eyeFwd = rad * 0.26;
      for (const side of [-0.24, 0.24]) {
        const ex = cx + dc * eyeFwd + perpC * rad * side;
        const ey = cy + dr * eyeFwd + perpR * rad * side;
        ctx.beginPath();
        ctx.arc(ex, ey, 2.2, 0, Math.PI * 2);
        ctx.fill();
      }
      ctx.restore();

      // Active BFS hint directional arrow from puppet
      if (soko.hint && soko.hint.status === "ok" && soko.hint.dir) {
        const [hdr, hdc] = DIR_DELTAS[soko.hint.dir];
        const ax = cx + hdc * (tile * 0.56);
        const ay = cy + hdr * (tile * 0.56);
        ctx.save();
        ctx.fillStyle = cGold;
        ctx.strokeStyle = cInk;
        ctx.lineWidth = 1.6;
        ctx.beginPath();
        const angle = Math.atan2(hdr, hdc);
        ctx.translate(ax, ay);
        ctx.rotate(angle);
        ctx.moveTo(10, 0);
        ctx.lineTo(-6, -7);
        ctx.lineTo(-3, 0);
        ctx.lineTo(-6, 7);
        ctx.closePath();
        ctx.fill();
        ctx.stroke();
        ctx.restore();
      }
    }
  }

  function drawRoundRect(ctx, x, y, w, h, r) {
    ctx.beginPath();
    ctx.moveTo(x + r, y);
    ctx.arcTo(x + w, y, x + w, y + h, r);
    ctx.arcTo(x + w, y + h, x, y + h, r);
    ctx.arcTo(x, y + h, x, y, r);
    ctx.arcTo(x, y, x + w, y, r);
    ctx.closePath();
  }

  // --------------------------------------------------------------------------
  // Game 4: Wood Sudoku (Real WASM Bitmask MRV Solver & Conflict Detector)
  // --------------------------------------------------------------------------
  const sudoku = {
    levels: [],
    initialized: false,
    levelIdx: 0,
    clues: new Uint8Array(0),
    grid: new Uint8Array(0),
    notes: [],
    selectedIdx: 0,
    notesMode: false,
    conflicts: new Set(),
    undoStack: [],
    activeHint: null, // { row, col, digit, candidates, tier: 1 | 3 }
    bannerMsg: null,
    bannerAlert: false,
    won: false,
  };

  function sudokuLevel() {
    return sudoku.levels[sudoku.levelIdx];
  }

  function loadSudokuLevel(idx) {
    const lvl = sudoku.levels[idx];
    if (!lvl) return;
    sudoku.initialized = true;
    sudoku.levelIdx = idx;
    sudoku.clues = Uint8Array.from(lvl.clues);
    sudoku.grid = Uint8Array.from(lvl.clues);
    sudoku.notes = new Array(lvl.clues.length).fill(0);
    sudoku.selectedIdx = lvl.clues.findIndex((v) => v === 0);
    if (sudoku.selectedIdx < 0) sudoku.selectedIdx = 0;
    sudoku.notesMode = false;
    sudoku.undoStack = [];
    sudoku.activeHint = null;
    sudoku.bannerMsg = null;
    sudoku.bannerAlert = false;
    sudoku.won = false;
    refreshSudokuStatus(false);
    renderSudoku();
  }

  function refreshSudokuStatus(checkWin) {
    const lvl = sudokuLevel();
    if (!wasmState.ready || !lvl) return;
    withWasmBytes(sudoku.grid, (ptr, len) => {
      wasmState.exports.sudoku_conflicts_json(lvl.size_idx, ptr, len);
    });
    const res = readWasmResultJson();
    sudoku.conflicts = new Set(res.conflicts || []);
    if (checkWin && res.complete && !sudoku.won) {
      sudoku.won = true;
      const isNew = awardStamp(lvl.key);
      audioEngine.play("win");
      const hasNext = sudoku.levelIdx + 1 < sudoku.levels.length;
      openVictoryModal({
        title: t("victoryTitle"),
        subtitle: t("victorySimpleSub", prefs.lang === "zh" ? lvl.name_zh : lvl.name_en),
        badges: [{ text: isNew ? t("victoryStampNew") : t("victoryStampEarned") }],
        onNext: hasNext
          ? () => {
              closeVictoryModal();
              loadSudokuLevel(sudoku.levelIdx + 1);
            }
          : null,
        onReplay: () => {
          closeVictoryModal();
          loadSudokuLevel(sudoku.levelIdx);
        },
      });
    }
  }

  function enterSudokuDigit(digit) {
    const lvl = sudokuLevel();
    if (!lvl || sudoku.won) return;
    const idx = sudoku.selectedIdx;
    if (idx < 0 || idx >= sudoku.grid.length) return;
    if (sudoku.clues[idx] !== 0) {
      audioEngine.play("error");
      return;
    }

    sudoku.undoStack.push({
      grid: Uint8Array.from(sudoku.grid),
      notes: [...sudoku.notes],
    });
    sudoku.activeHint = null;
    sudoku.bannerMsg = null;
    sudoku.bannerAlert = false;

    if (digit === 0) {
      sudoku.grid[idx] = 0;
      sudoku.notes[idx] = 0;
      audioEngine.play("rotate");
    } else if (sudoku.notesMode) {
      sudoku.grid[idx] = 0;
      sudoku.notes[idx] ^= 1 << digit;
      audioEngine.play("step");
    } else {
      sudoku.grid[idx] = digit;
      sudoku.notes[idx] = 0;
      audioEngine.play("place");
    }

    refreshSudokuStatus(true);
    if (sudoku.conflicts.size > 0 && digit !== 0 && !sudoku.notesMode) {
      audioEngine.play("error");
    }
    renderSudoku();
  }

  function undoSudoku() {
    const snap = sudoku.undoStack.pop();
    if (!snap) return;
    sudoku.grid = snap.grid;
    sudoku.notes = snap.notes;
    sudoku.won = false;
    sudoku.activeHint = null;
    sudoku.bannerMsg = null;
    sudoku.bannerAlert = false;
    refreshSudokuStatus(false);
    audioEngine.play("rotate");
    renderSudoku();
  }

  function requestSudokuHint() {
    const lvl = sudokuLevel();
    if (!wasmState.ready || !lvl || sudoku.won) return;

    withWasmBytes(sudoku.grid, (ptr, len) => {
      wasmState.exports.sudoku_hint_json(lvl.size_idx, ptr, len);
    });
    const res = readWasmResultJson();

    if (res.status === "dead_end") {
      sudoku.activeHint = null;
      sudoku.bannerMsg = t("sudokuDeadEnd");
      sudoku.bannerAlert = true;
      audioEngine.play("error");
      renderSudoku();
      return;
    }
    if (res.status !== "ok") return;

    const targetIdx = res.row * lvl.dim + res.col;
    // Progressive L1 (focus cell) -> L3 (exact digit fill)
    if (
      sudoku.activeHint &&
      sudoku.activeHint.tier === 1 &&
      sudoku.activeHint.row === res.row &&
      sudoku.activeHint.col === res.col
    ) {
      sudoku.selectedIdx = targetIdx;
      sudoku.undoStack.push({
        grid: Uint8Array.from(sudoku.grid),
        notes: [...sudoku.notes],
      });
      sudoku.grid[targetIdx] = res.digit;
      sudoku.notes[targetIdx] = 0;
      sudoku.activeHint = { ...res, tier: 3 };
      sudoku.bannerMsg = t("sudokuHintL3", res.row + 1, res.col + 1, res.digit);
      sudoku.bannerAlert = false;
      audioEngine.play("place");
      refreshSudokuStatus(true);
    } else {
      sudoku.selectedIdx = targetIdx;
      sudoku.activeHint = { ...res, tier: 1 };
      sudoku.bannerMsg = t("sudokuHintL1", res.row + 1, res.col + 1, res.candidates);
      sudoku.bannerAlert = false;
      audioEngine.play("step");
    }
    renderSudoku();
  }

  function renderSudoku() {
    const lvl = sudokuLevel();
    if (!lvl) return;

    const pills = document.getElementById("sudoku-level-pills");
    pills.innerHTML = "";
    sudoku.levels.forEach((l, idx) => {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "pill-btn" + (idx === sudoku.levelIdx ? " active" : "") + (prefs.stamps.has(l.key) ? " stamped" : "");
      btn.textContent = `${l.dim}×${l.dim} #${(idx % 2) + 1}`;
      btn.addEventListener("click", () => loadSudokuLevel(idx));
      pills.appendChild(btn);
    });

    const filled = sudoku.grid.reduce((acc, v) => acc + (v > 0 ? 1 : 0), 0);
    document.getElementById("sudoku-meta").textContent = t(
      "sudokuMeta",
      prefs.lang === "zh" ? lvl.name_zh : lvl.name_en,
      filled,
      lvl.dim * lvl.dim
    );

    const banner = document.getElementById("sudoku-banner");
    if (sudoku.bannerMsg) {
      banner.hidden = false;
      banner.className = sudoku.bannerAlert ? "status-banner alert" : "status-banner";
      banner.textContent = sudoku.bannerMsg;
    } else {
      banner.hidden = true;
    }

    const notesBtn = document.getElementById("sudoku-notes-btn");
    notesBtn.classList.toggle("active", sudoku.notesMode);
    notesBtn.setAttribute("aria-pressed", String(sudoku.notesMode));
    document.getElementById("sudoku-notes-label").textContent = sudoku.notesMode ? t("notesOn") : t("notesOff");
    document.getElementById("sudoku-undo").disabled = sudoku.undoStack.length === 0;

    // Grid rendering
    const gridEl = document.getElementById("sudoku-grid");
    gridEl.className = `sudoku-grid dim-${lvl.dim}`;
    gridEl.style.gridTemplateColumns = `repeat(${lvl.dim}, auto)`;
    gridEl.innerHTML = "";

    const selR = Math.floor(sudoku.selectedIdx / lvl.dim);
    const selC = sudoku.selectedIdx % lvl.dim;
    const selVal = sudoku.grid[sudoku.selectedIdx] || 0;
    const selBoxR = Math.floor(selR / lvl.box_rows);
    const selBoxC = Math.floor(selC / lvl.box_cols);

    for (let idx = 0; idx < lvl.dim * lvl.dim; idx++) {
      const r = Math.floor(idx / lvl.dim);
      const c = idx % lvl.dim;
      const val = sudoku.grid[idx];
      const isClue = sudoku.clues[idx] !== 0;

      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "sudoku-cell";
      if (isClue) btn.classList.add("clue");
      else if (val > 0) btn.classList.add("user-digit");

      if ((c + 1) % lvl.box_cols === 0 && c + 1 < lvl.dim) btn.classList.add("box-right");
      if ((r + 1) % lvl.box_rows === 0 && r + 1 < lvl.dim) btn.classList.add("box-bottom");
      if (c + 1 === lvl.dim) btn.classList.add("last-col");
      if (r + 1 === lvl.dim) btn.classList.add("last-row");

      const inPeer =
        r === selR ||
        c === selC ||
        (Math.floor(r / lvl.box_rows) === selBoxR && Math.floor(c / lvl.box_cols) === selBoxC);

      if (idx === sudoku.selectedIdx) btn.classList.add("selected");
      else if (selVal > 0 && val === selVal) btn.classList.add("same-digit");
      else if (inPeer) btn.classList.add("peer");

      if (sudoku.conflicts.has(idx)) btn.classList.add("conflict");
      if (sudoku.activeHint && sudoku.activeHint.row === r && sudoku.activeHint.col === c) {
        btn.classList.add("hint-focus");
      }

      if (val > 0) {
        btn.textContent = String(val);
      } else if (sudoku.notes[idx]) {
        const notesGrid = document.createElement("div");
        notesGrid.className = "sudoku-notes";
        notesGrid.style.gridTemplateColumns = `repeat(${lvl.dim === 4 ? 2 : 3}, 1fr)`;
        for (let d = 1; d <= lvl.dim; d++) {
          const sp = document.createElement("span");
          if ((sudoku.notes[idx] & (1 << d)) !== 0) sp.textContent = String(d);
          notesGrid.appendChild(sp);
        }
        btn.appendChild(notesGrid);
      }

      btn.addEventListener("click", () => {
        sudoku.selectedIdx = idx;
        renderSudoku();
      });
      gridEl.appendChild(btn);
    }

    // Numpad
    const pad = document.getElementById("sudoku-numpad");
    pad.innerHTML = "";
    pad.style.gridTemplateColumns = `repeat(${lvl.dim === 4 ? 2 : 3}, 1fr)`;
    for (let d = 1; d <= lvl.dim; d++) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "num-btn";
      btn.textContent = String(d);
      btn.addEventListener("click", () => enterSudokuDigit(d));
      pad.appendChild(btn);
    }
  }

  // --------------------------------------------------------------------------
  // Event Wiring & Keyboard Shortcuts
  // --------------------------------------------------------------------------
  function bindEvents() {
    // Top bar & navigation
    document.getElementById("btn-home").addEventListener("click", () => showScreen("home"));
    document.querySelectorAll("[data-go-home]").forEach((btn) => {
      btn.addEventListener("click", () => showScreen("home"));
    });

    document.querySelectorAll("[data-open-game]").forEach((el) => {
      el.addEventListener("click", (ev) => {
        ev.stopPropagation();
        const game = el.getAttribute("data-open-game");
        audioEngine.play("step");
        showScreen(game);
      });
    });

    // Material switcher popover
    const matBtn = document.getElementById("btn-material");
    const matPop = document.getElementById("material-popover");
    const closeMatPop = () => {
      matPop.hidden = true;
      matBtn.setAttribute("aria-expanded", "false");
    };
    matBtn.addEventListener("click", (ev) => {
      ev.stopPropagation();
      const willOpen = matPop.hidden;
      matPop.hidden = !willOpen;
      matBtn.setAttribute("aria-expanded", String(willOpen));
    });
    document.getElementById("btn-material-close").addEventListener("click", closeMatPop);
    document.querySelectorAll("[data-pick-material]").forEach((btn) => {
      btn.addEventListener("click", () => {
        applyMaterial(btn.getAttribute("data-pick-material"));
        audioEngine.play("step");
        closeMatPop();
      });
    });
    document.addEventListener("click", (ev) => {
      if (!matPop.hidden && !matPop.contains(ev.target) && ev.target !== matBtn) {
        closeMatPop();
      }
    });

    // Sound & Language toggles
    document.getElementById("btn-sound").addEventListener("click", () => {
      prefs.sound = !prefs.sound;
      updateSoundUi();
      savePrefs();
      if (prefs.sound) audioEngine.play("step");
    });

    document.getElementById("btn-lang").addEventListener("click", () => {
      applyLanguage(prefs.lang === "zh" ? "en" : "zh");
      audioEngine.play("step");
    });

    // Tiling controls
    document.getElementById("tiling-rotate").addEventListener("click", rotateSelectedTiling);
    document.getElementById("tiling-flip").addEventListener("click", flipSelectedTiling);
    document.getElementById("tiling-hint").addEventListener("click", requestTilingHint);
    document.getElementById("tiling-undo").addEventListener("click", undoTiling);
    document.getElementById("tiling-reset").addEventListener("click", () => {
      audioEngine.play("rotate");
      loadTilingStage(tiling.stageIdx);
    });

    // Memory controls
    document.getElementById("mem-mode-solo").addEventListener("click", () => {
      memory.mode = "solo";
      startMemoryDeal();
    });
    document.getElementById("mem-mode-2p").addEventListener("click", () => {
      memory.mode = "coplay";
      startMemoryDeal();
    });
    document.getElementById("mem-size-6").addEventListener("click", () => {
      memory.pairs = 6;
      startMemoryDeal();
    });
    document.getElementById("mem-size-8").addEventListener("click", () => {
      memory.pairs = 8;
      startMemoryDeal();
    });
    document.getElementById("memory-new").addEventListener("click", () => {
      audioEngine.play("rotate");
      startMemoryDeal();
    });

    // Sokoban controls
    document.querySelectorAll("[data-soko-dir]").forEach((btn) => {
      btn.addEventListener("click", () => moveSokoban(btn.getAttribute("data-soko-dir")));
    });
    document.getElementById("soko-hint").addEventListener("click", requestSokobanHint);
    document.getElementById("soko-undo").addEventListener("click", undoSokoban);
    document.getElementById("soko-deadlock-undo").addEventListener("click", undoSokoban);
    document.getElementById("soko-reset").addEventListener("click", () => {
      audioEngine.play("rotate");
      loadSokobanLevel(soko.levelIdx);
    });

    // Sudoku controls
    document.getElementById("sudoku-notes-btn").addEventListener("click", () => {
      sudoku.notesMode = !sudoku.notesMode;
      audioEngine.play("step");
      renderSudoku();
    });
    document.getElementById("sudoku-erase").addEventListener("click", () => enterSudokuDigit(0));
    document.getElementById("sudoku-hint").addEventListener("click", requestSudokuHint);
    document.getElementById("sudoku-undo").addEventListener("click", undoSudoku);
    document.getElementById("sudoku-reset").addEventListener("click", () => {
      audioEngine.play("rotate");
      loadSudokuLevel(sudoku.levelIdx);
    });

    // Victory modal buttons
    document.getElementById("victory-next").addEventListener("click", () => {
      if (victoryActionNext) victoryActionNext();
    });
    document.getElementById("victory-replay").addEventListener("click", () => {
      if (victoryActionReplay) victoryActionReplay();
    });
    document.getElementById("victory-home").addEventListener("click", () => showScreen("home"));

    // Keyboard shortcuts per active game
    document.addEventListener("keydown", (ev) => {
      if (!document.getElementById("victory-modal").hidden) {
        if (ev.key === "Escape") closeVictoryModal();
        return;
      }

      if (activeScreen === "tiling") {
        if (ev.key === "r" || ev.key === "R" || ev.key === " ") {
          ev.preventDefault();
          rotateSelectedTiling();
        } else if (ev.key === "f" || ev.key === "F") {
          ev.preventDefault();
          flipSelectedTiling();
        } else if (ev.key === "z" || ev.key === "Z") {
          undoTiling();
        }
      } else if (activeScreen === "sokoban") {
        const keyMap = {
          ArrowUp: "up",
          w: "up",
          W: "up",
          ArrowDown: "down",
          s: "down",
          S: "down",
          ArrowLeft: "left",
          a: "left",
          A: "left",
          ArrowRight: "right",
          d: "right",
          D: "right",
        };
        if (keyMap[ev.key]) {
          ev.preventDefault();
          moveSokoban(keyMap[ev.key]);
        } else if (ev.key === "z" || ev.key === "Z") {
          undoSokoban();
        } else if (ev.key === "r" || ev.key === "R") {
          loadSokobanLevel(soko.levelIdx);
        }
      } else if (activeScreen === "sudoku") {
        const lvl = sudokuLevel();
        if (!lvl) return;
        const dim = lvl.dim;
        const r = Math.floor(sudoku.selectedIdx / dim);
        const c = sudoku.selectedIdx % dim;
        if (ev.key === "ArrowUp") {
          ev.preventDefault();
          sudoku.selectedIdx = ((r + dim - 1) % dim) * dim + c;
          renderSudoku();
        } else if (ev.key === "ArrowDown") {
          ev.preventDefault();
          sudoku.selectedIdx = ((r + 1) % dim) * dim + c;
          renderSudoku();
        } else if (ev.key === "ArrowLeft") {
          ev.preventDefault();
          sudoku.selectedIdx = r * dim + ((c + dim - 1) % dim);
          renderSudoku();
        } else if (ev.key === "ArrowRight") {
          ev.preventDefault();
          sudoku.selectedIdx = r * dim + ((c + 1) % dim);
          renderSudoku();
        } else if (ev.key === "n" || ev.key === "N") {
          sudoku.notesMode = !sudoku.notesMode;
          renderSudoku();
        } else if (ev.key === "z" || ev.key === "Z") {
          undoSudoku();
        } else if (ev.key === "Backspace" || ev.key === "Delete" || ev.key === "0") {
          enterSudokuDigit(0);
        } else if (/^[1-9]$/.test(ev.key)) {
          const d = Number(ev.key);
          if (d <= dim) enterSudokuDigit(d);
        }
      }
    });
  }

  // --------------------------------------------------------------------------
  // Bootstrap
  // --------------------------------------------------------------------------
  loadPrefs();
  applyMaterial(prefs.material);
  applyLanguage(prefs.lang);
  bindEvents();
  initWasm();
})();
