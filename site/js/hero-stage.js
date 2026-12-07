// 首屏实时 WebAssembly 舞台控制：默认展示闹吃与古振兴双人同台对唱，支持单人切换与分页休眠恢复
import { STAGE_PRESETS } from './demos-catalog.js';
import { SericStageController } from './runtime-stage.js';

export function initHeroStage(getLocalePack, getLang) {
  const canvas = document.getElementById('hero-canvas');
  const overlay = document.getElementById('hero-overlay');
  const tabsEl = document.getElementById('hero-actor-tabs');
  const hintEl = document.getElementById('hero-hint');
  const telEl = document.getElementById('hero-telemetry');
  const btnBones = document.getElementById('hero-btn-bones');
  const btnWire = document.getElementById('hero-btn-wire');
  const btnRefit = document.getElementById('hero-btn-refit');

  let activeId = STAGE_PRESETS[0].id;
  let lastPick = null;
  let lastTel = null;
  let loaded = false;

  const renderHint = () => {
    const t = getLocalePack().hero;
    const lang = getLang();
    if (lastPick?.name) {
      const who = lastPick.actor[lang].shortName;
      const layers = lastPick.hits.length > 1
        ? ` · ${lastPick.hits.length} ${t.stageHintLayers}`
        : '';
      hintEl.textContent = `${t.stageHintPicked}${who} / ${lastPick.name}${layers}`;
    } else {
      hintEl.textContent = t.stageHintDefault;
    }
  };

  const renderTelemetry = () => {
    if (!lastTel) return;
    const t = getLocalePack().hero;
    telEl.innerHTML = `
      <div class="telemetry-group">
        <span>${t.telBones} <strong>${lastTel.bones}</strong></span>
        <span>${t.telTris} <strong>${lastTel.triangles}</strong></span>
        <span>${t.telDraws} <strong>${lastTel.draws}</strong></span>
        <span>${t.telSolve} <strong>${lastTel.solveMs.toFixed(2)} ms</strong></span>
        <span>${t.telSrb} <strong>${lastTel.srbSize}</strong></span>
      </div>
      <div class="telemetry-group">
        <span><strong>${lastTel.fps} FPS</strong> · WebGL 2</span>
      </div>
    `;
  };

  const stage = new SericStageController(canvas, overlay, {
    showBones: false,
    showWireframe: false,
    onLoaded: () => {
      lastPick = null;
      renderHint();
    },
    onPick: (picked) => {
      lastPick = picked;
      renderHint();
    },
    onTelemetry: (tel) => {
      lastTel = tel;
      renderTelemetry();
    },
  });

  const renderTabs = () => {
    const lang = getLang();
    tabsEl.innerHTML = '';
    for (const preset of STAGE_PRESETS) {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'stage-pill';
      btn.setAttribute('aria-pressed', String(preset.id === activeId));
      btn.textContent = preset[lang].shortName;
      btn.addEventListener('click', () => {
        if (preset.id === activeId) return;
        activeId = preset.id;
        renderTabs();
        stage.loadPreset(preset).catch(err => {
          hintEl.textContent = err.message;
        });
      });
      tabsEl.appendChild(btn);
    }
  };

  btnBones.addEventListener('click', () => {
    const next = btnBones.getAttribute('aria-pressed') !== 'true';
    btnBones.setAttribute('aria-pressed', String(next));
    stage.setOverlayOptions({ showBones: next });
  });

  btnWire.addEventListener('click', () => {
    const next = btnWire.getAttribute('aria-pressed') !== 'true';
    btnWire.setAttribute('aria-pressed', String(next));
    stage.setOverlayOptions({ showWireframe: next });
  });

  btnRefit.addEventListener('click', () => {
    const preset = STAGE_PRESETS.find(p => p.id === activeId);
    stage.fitToStage(preset?.fitPadding ?? 0.80);
  });

  renderTabs();
  renderHint();

  const ensureLoaded = () => {
    if (loaded) return;
    loaded = true;
    const preset = STAGE_PRESETS.find(p => p.id === activeId) || STAGE_PRESETS[0];
    stage.loadPreset(preset).catch(err => {
      loaded = false;
      hintEl.textContent = err.message;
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
      renderTabs();
      renderHint();
      renderTelemetry();
    },
    dispose() {
      stage.dispose();
    },
  };
}
