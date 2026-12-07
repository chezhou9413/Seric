//交互式 WebAssembly 运行时演练场：统一控制 6 套真实导出的 .srb 角色包与全部运行时 API。
import { DEMO_CATALOG } from './demos-catalog.js';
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
  const skinSectionEl = document.getElementById('lab-skin-group');
  const skinListEl = document.getElementById('lab-skins');
  const physicsGroupEl = document.getElementById('lab-physics-group');
  const windInput = document.getElementById('lab-wind');
  const windOut = document.getElementById('lab-wind-out');
  const gravInput = document.getElementById('lab-gravity');
  const gravOut = document.getElementById('lab-gravity-out');
  const speedInput = document.getElementById('lab-speed');
  const speedOut = document.getElementById('lab-speed-out');
  const gustBtn = document.getElementById('lab-gust');
  const resetPhysBtn = document.getElementById('lab-reset-phys');

  const togBones = document.getElementById('lab-tog-bones');
  const togWire = document.getElementById('lab-tog-wire');
  const togBounds = document.getElementById('lab-tog-bounds');
  const togLoop = document.getElementById('lab-tog-loop');
  const pickBox = document.getElementById('lab-pick-box');
  const eventFeed = document.getElementById('lab-event-feed');
  const labTelEl = document.getElementById('lab-telemetry');

  let activeDemo = DEMO_CATALOG[0];
  let currentPlayer = null;
  let lastPick = null;
  let recentEvents = [];
  let lastTel = null;
  let scrubbing = false;

  const renderActors = () => {
    const lang = getLang();
    actorsEl.innerHTML = '';
    for (const demo of DEMO_CATALOG) {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'actor-btn';
      btn.setAttribute('role', 'tab');
      btn.setAttribute('aria-selected', String(demo.id === activeDemo.id));
      btn.innerHTML = `
        <span class="actor-btn-name">${demo[lang].shortName}</span>
        <span class="actor-btn-tag">${demo[lang].tag}</span>
      `;
      btn.addEventListener('click', () => {
        if (demo.id === activeDemo.id) return;
        activeDemo = demo;
        renderActors();
        renderMeta();
        stage.loadDemo(demo).catch(err => {
          loadingEl.hidden = false;
          loadingEl.textContent = err.message;
        });
      });
      actorsEl.appendChild(btn);
    }
  };

  const renderMeta = () => {
    const lang = getLang();
    summaryEl.textContent = activeDemo[lang].summary;
    sourceEl.textContent = `${activeDemo[lang].source} · SRB ${activeDemo.srbSize} · Atlas ${activeDemo.atlasSize}`;
    physicsGroupEl.hidden = !activeDemo.hasPhysics;
  };

  const renderAnimations = () => {
    animListEl.innerHTML = '';
    if (!currentPlayer) return;
    const anims = currentPlayer.skeleton.animations || [];
    animCountEl.textContent = `${anims.length}`;
    anims.forEach((anim, idx) => {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'chip-btn';
      btn.setAttribute('aria-pressed', String(idx === currentPlayer.animIndex));
      btn.textContent = anim.name;
      btn.addEventListener('click', () => {
        stage.playAnimation(idx, 0.2);
        renderAnimations();
      });
      animListEl.appendChild(btn);
    });
  };

  const renderSkins = () => {
    skinListEl.innerHTML = '';
    const skins = currentPlayer?.skeleton.skins || [];
    skinSectionEl.hidden = skins.length === 0;
    if (!skins.length) return;
    skins.forEach((skin, idx) => {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'chip-btn is-cyan';
      const active = currentPlayer.activeSkins.includes(idx) || (idx === 0 && currentPlayer.activeSkins.length === 0);
      btn.setAttribute('aria-pressed', String(active));
      btn.textContent = skin.name;
      btn.addEventListener('click', () => {
        stage.setSkins(idx === 0 ? [] : [idx]);
        renderSkins();
      });
      skinListEl.appendChild(btn);
    });
  };

  const renderPickBox = () => {
    const t = getLocalePack().lab;
    if (!lastPick?.name) {
      pickBox.textContent = t.pickEmpty;
      return;
    }
    const stackText = lastPick.hits.join(' / ');
    pickBox.innerHTML = `
      <div>${t.pickHitPrefix}<strong>${lastPick.name}</strong></div>
      <div style="margin-top:4px;font-size:0.76rem;">${t.pickStack}${stackText}</div>
    `;
  };

  const renderEvents = () => {
    const t = getLocalePack().lab;
    if (!recentEvents.length) {
      eventFeed.innerHTML = `<span style="font-size:0.78rem;color:var(--ink-muted)">${t.eventsEmpty}</span>`;
      return;
    }
    eventFeed.innerHTML = recentEvents
      .map(ev => `<span class="event-pill">${ev}</span>`)
      .join('');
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
    const t = getLocalePack().lab;
    playBtn.textContent = stage.playing ? t.pause : t.play;
  };

  const stage = new SericStageController(canvas, overlay, {
    pointerWind: false,
    showBones: false,
    showWireframe: false,
    showBounds: false,
    onLoading: (busy) => {
      loadingEl.hidden = !busy;
      if (busy) loadingEl.textContent = getLocalePack().lab.loading;
    },
    onLoaded: (player) => {
      currentPlayer = player;
      lastPick = null;
      recentEvents = [];
      windInput.value = '0';
      windOut.textContent = '0';
      gravInput.value = '1';
      gravOut.textContent = '1.0x';
      renderMeta();
      renderAnimations();
      renderSkins();
      renderPickBox();
      renderEvents();
      syncPlayButton();
    },
    onPick: (name, hits) => {
      lastPick = name ? { name, hits } : null;
      renderPickBox();
    },
    onEvents: (names) => {
      const stamp = currentPlayer ? `@${currentPlayer.time.toFixed(2)}s` : '';
      for (const name of names) {
        recentEvents.unshift(`${name} ${stamp}`);
      }
      recentEvents = recentEvents.slice(0, 6);
      renderEvents();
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
    stage.fitToAnimation(activeDemo.fitPadding ?? 0.78);
  });

  scrubEl.addEventListener('pointerdown', () => { scrubbing = true; });
  scrubEl.addEventListener('pointerup', () => { scrubbing = false; });
  scrubEl.addEventListener('input', () => {
    stage.scrubNormalized(Number(scrubEl.value));
  });

  windInput.addEventListener('input', () => {
    const w = Number(windInput.value);
    windOut.textContent = `${w > 0 ? '+' : ''}${w}`;
    stage.setPhysicsParams(w, Number(gravInput.value));
  });

  gravInput.addEventListener('input', () => {
    const g = Number(gravInput.value);
    gravOut.textContent = `${g.toFixed(1)}x`;
    stage.setPhysicsParams(Number(windInput.value), g);
  });

  speedInput.addEventListener('input', () => {
    const s = Number(speedInput.value);
    speedOut.textContent = `${s.toFixed(2)}x`;
    stage.speed = s;
  });

  gustBtn.addEventListener('click', () => stage.triggerGust(30));
  resetPhysBtn.addEventListener('click', () => {
    windInput.value = '0';
    windOut.textContent = '0';
    gravInput.value = '1';
    gravOut.textContent = '1.0x';
    stage.setPhysicsParams(0, 1);
    stage.resetPhysics();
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
  renderEvents();
  syncPlayButton();

  //页面首屏优先加载完毕后再异步初始化演练场默认角色。
  stage.loadDemo(activeDemo).catch(err => {
    loadingEl.hidden = false;
    loadingEl.textContent = err.message;
  });

  return {
    refreshLocale() {
      renderActors();
      renderMeta();
      renderPickBox();
      renderEvents();
      syncPlayButton();
      renderTelemetry();
    },
    dispose() {
      stage.dispose();
    },
  };
}
