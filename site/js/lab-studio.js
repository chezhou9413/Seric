// 在线演示页 WebAssembly 运行时演练场：首次进入该分页时懒加载角色包，离开时自动休眠省电
import { STAGE_PRESETS, ANIM_LABELS } from './demos-catalog.js';
import { SericStageController } from './runtime-stage.js';

export function initLabStudio(getLocalePack, getLang) {
  const actorsEl = document.getElementById('lab-actors');
  const canvas = document.getElementById('lab-canvas');
  const overlay = document.getElementById('lab-overlay');
  const loadingEl = document.getElementById('lab-loading');
  const playBtn = document.getElementById('lab-play');
  const scrubEl = document.getElementById('lab-scrub');
  const timeEl = document.getElementById('lab-time');
  const refitBtn = document.getElementById('lab-refit');

  const summaryEl = document.getElementById('lab-summary');
  const sourceEl = document.getElementById('lab-source');
  const animListEl = document.getElementById('lab-anims');
  const animCountEl = document.getElementById('lab-anim-count');
  const speedInput = document.getElementById('lab-speed');
  const speedOut = document.getElementById('lab-speed-out');

  const togBones = document.getElementById('lab-tog-bones');
  const togWire = document.getElementById('lab-tog-wire');
  const togBounds = document.getElementById('lab-tog-bounds');
  const togLoop = document.getElementById('lab-tog-loop');
  const pickBox = document.getElementById('lab-pick-box');
  const labTelEl = document.getElementById('lab-telemetry');

  let activePreset = STAGE_PRESETS[0];
  let currentActors = [];
  let lastPick = null;
  let lastTel = null;
  let scrubbing = false;
  let loaded = false;

  const renderActors = () => {
    const lang = getLang();
    actorsEl.innerHTML = '';
    for (const preset of STAGE_PRESETS) {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'actor-btn';
      btn.setAttribute('role', 'tab');
      btn.setAttribute('aria-selected', String(preset.id === activePreset.id));
      btn.innerHTML = `
        <span class="actor-btn-name">${preset[lang].name}</span>
        <span class="actor-btn-tag">${preset[lang].tag}</span>
      `;
      btn.addEventListener('click', () => {
        if (preset.id === activePreset.id) return;
        activePreset = preset;
        renderActors();
        renderMeta();
        loaded = true;
        stage.loadPreset(preset).catch(err => {
          loadingEl.hidden = false;
          loadingEl.textContent = err.message;
        });
      });
      actorsEl.appendChild(btn);
    }
  };

  const renderMeta = () => {
    const lang = getLang();
    summaryEl.textContent = activePreset[lang].summary;
    sourceEl.textContent = activePreset[lang].source;
  };

  const renderAnimations = () => {
    animListEl.innerHTML = '';
    const primary = currentActors[0]?.player;
    if (!primary) return;
    const lang = getLang();
    const anims = primary.skeleton.animations || [];
    animCountEl.textContent = `${anims.length}`;

    anims.forEach((anim, idx) => {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'chip-btn';
      btn.setAttribute('aria-pressed', String(idx === primary.animIndex));
      btn.textContent = ANIM_LABELS[anim.name]?.[lang] || anim.name;
      btn.addEventListener('click', () => {
        const startAt = anim.name === 'duet_reference' ? 9.1 : null;
        stage.playAnimation(anim.name, 0.2, startAt);
        renderAnimations();
      });
      animListEl.appendChild(btn);
    });
  };

  const renderPickBox = () => {
    const t = getLocalePack().demo;
    const lang = getLang();
    if (!lastPick?.name) {
      pickBox.textContent = t.pickEmpty;
      return;
    }
    const who = lastPick.actor[lang].shortName;
    const stackText = lastPick.hits.join(' / ');
    pickBox.innerHTML = `
      <div>${t.pickHitPrefix}<strong>${who} · ${lastPick.name}</strong></div>
      <div style="margin-top:4px;font-size:0.76rem;">${t.pickStack}${stackText}</div>
    `;
  };

  const renderTelemetry = () => {
    if (!lastTel) return;
    const th = getLocalePack().hero;
    labTelEl.innerHTML = `
      <div class="telemetry-group">
        <span>${th.telBones} <strong>${lastTel.bones}</strong></span>
        <span>${th.telTris} <strong>${lastTel.triangles}</strong></span>
        <span>${th.telDraws} <strong>${lastTel.draws}</strong></span>
        <span>${th.telSolve} <strong>${lastTel.solveMs.toFixed(2)} ms</strong></span>
      </div>
      <div class="telemetry-group">
        <span><strong>${lastTel.fps} FPS</strong> · WASM</span>
      </div>
    `;
    if (!scrubbing) {
      scrubEl.value = lastTel.duration > 0 ? String(lastTel.time / lastTel.duration) : '0';
    }
    timeEl.textContent = `${lastTel.time.toFixed(2)}s / ${lastTel.duration.toFixed(2)}s`;
  };

  const syncPlayButton = () => {
    const t = getLocalePack().demo;
    playBtn.textContent = stage.playing ? t.pause : t.play;
  };

  const stage = new SericStageController(canvas, overlay, {
    showBones: false,
    showWireframe: false,
    showBounds: false,
    onLoading: (busy) => {
      loadingEl.hidden = !busy;
      if (busy) loadingEl.textContent = getLocalePack().demo.loading;
    },
    onLoaded: (actors) => {
      currentActors = actors;
      lastPick = null;
      renderMeta();
      renderAnimations();
      renderPickBox();
      syncPlayButton();
    },
    onPick: (picked) => {
      lastPick = picked;
      renderPickBox();
    },
    onTelemetry: (tel) => {
      lastTel = tel;
      renderTelemetry();
    },
  });

  playBtn.addEventListener('click', () => {
    stage.setPlaying(!stage.playing);
    syncPlayButton();
  });

  refitBtn.addEventListener('click', () => {
    stage.fitToStage(activePreset.fitPadding ?? 0.80);
  });

  scrubEl.addEventListener('pointerdown', () => { scrubbing = true; });
  scrubEl.addEventListener('pointerup', () => { scrubbing = false; });
  scrubEl.addEventListener('input', () => {
    stage.scrubNormalized(Number(scrubEl.value));
  });

  speedInput.addEventListener('input', () => {
    const s = Number(speedInput.value);
    speedOut.textContent = `${s.toFixed(2)}x`;
    stage.speed = s;
  });

  const bindToggle = (btn, key) => {
    btn.addEventListener('click', () => {
      const next = btn.getAttribute('aria-pressed') !== 'true';
      btn.setAttribute('aria-pressed', String(next));
      if (key === 'loop') stage.setLoop(next);
      else stage.setOverlayOptions({ [key]: next });
    });
  };
  bindToggle(togBones, 'showBones');
  bindToggle(togWire, 'showWireframe');
  bindToggle(togBounds, 'showBounds');
  bindToggle(togLoop, 'loop');

  renderActors();
  renderMeta();
  renderPickBox();
  syncPlayButton();

  const ensureLoaded = () => {
    if (loaded) return;
    loaded = true;
    stage.loadPreset(activePreset).catch(err => {
      loaded = false;
      loadingEl.hidden = false;
      loadingEl.textContent = err.message;
    });
  };

  return {
    setVisible(visible) {
      if (visible) {
        ensureLoaded();
      }
      stage.setActive(visible);
    },
    refreshLocale() {
      renderActors();
      renderMeta();
      renderAnimations();
      renderPickBox();
      syncPlayButton();
      renderTelemetry();
    },
    dispose() {
      stage.dispose();
    },
  };
}
