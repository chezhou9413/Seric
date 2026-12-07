//首屏实时 Seric WebAssembly 舞台控制：支持角色快捷切换、鼠标拂风、骨骼叠加与点图拾取。
import { DEMO_CATALOG } from './demos-catalog.js';
import { SericStageController } from './runtime-stage.js';

export function initHeroStage(getLocalePack, getLang) {
  const canvas = document.getElementById('hero-canvas');
  const overlay = document.getElementById('hero-overlay');
  const tabsEl = document.getElementById('hero-actor-tabs');
  const hintEl = document.getElementById('hero-hint');
  const telEl = document.getElementById('hero-telemetry');
  const btnBones = document.getElementById('hero-btn-bones');
  const btnGust = document.getElementById('hero-btn-gust');
  const btnRefit = document.getElementById('hero-btn-refit');

  const heroDemos = DEMO_CATALOG.filter(d => d.heroDefault);
  let activeId = heroDemos[0].id;
  let lastPick = null;
  let lastTel = null;

  const renderHint = () => {
    const t = getLocalePack().hero;
    if (lastPick?.name) {
      const layers = lastPick.hits.length > 1
        ? ` · ${lastPick.hits.length} ${t.stageHintLayers}`
        : '';
      hintEl.textContent = `${t.stageHintPicked}${lastPick.name}${layers}`;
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
    pointerWind: true,
    showBones: false,
    onLoaded: (player, demo) => {
      lastPick = null;
      btnGust.hidden = !demo.hasPhysics;
      renderHint();
    },
    onPick: (name, hits) => {
      lastPick = name ? { name, hits } : null;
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
    for (const demo of heroDemos) {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'stage-pill';
      btn.setAttribute('aria-pressed', String(demo.id === activeId));
      btn.textContent = demo[lang].shortName;
      btn.addEventListener('click', () => {
        if (demo.id === activeId) return;
        activeId = demo.id;
        renderTabs();
        stage.loadDemo(demo).catch(err => {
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

  btnGust.addEventListener('click', () => {
    stage.triggerGust(28);
  });

  btnRefit.addEventListener('click', () => {
    const demo = heroDemos.find(d => d.id === activeId);
    stage.fitToAnimation(demo?.fitPadding ?? 0.78);
  });

  renderTabs();
  renderHint();
  stage.loadDemo(heroDemos[0]).catch(err => {
    hintEl.textContent = err.message;
  });

  return {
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
