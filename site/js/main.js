//管理官网分页、双语导航、运行时示例、项目案例与下载。
import { I18N, REPO_URL, RELEASES_URL } from './i18n-data.js';
import { initHeroStage } from './hero-stage.js';
import { initLabStudio } from './lab-studio.js';
import { buildReleaseState, fetchLatestRelease } from './releases.js';

const PAGE_ORDER = ['overview', 'editor', 'demo', 'runtimes', 'projects', 'download'];

const HASH_ALIASES = {
  '': 'overview',
  top: 'overview',
  home: 'overview',
  overview: 'overview',
  editor: 'editor',
  'editor-showcase': 'editor',
  demo: 'demo',
  'runtime-lab': 'demo',
  playground: 'demo',
  runtimes: 'runtimes',
  engines: 'runtimes',
  advantages: 'runtimes',
  projects: 'projects',
  'projects/dotnet': 'projects',
  download: 'download',
};

function detectInitialLang() {
  const saved = localStorage.getItem('seric-lang');
  if (saved === 'zh' || saved === 'en') return saved;
  return navigator.language?.toLowerCase().startsWith('zh') ? 'zh' : 'en';
}

function resolvePageFromHash() {
  const raw = (window.location.hash || '').replace(/^#\/?/, '').trim().toLowerCase();
  return HASH_ALIASES[raw] || 'overview';
}

function isLinuxUserAgent() {
  const ua = (navigator.userAgent || '').toLowerCase();
  return ua.includes('linux') && !ua.includes('android');
}

let currentLang = detectInitialLang();
let activePage = resolvePageFromHash();
let activeEditorTab = 'animate';
let activeEngineTab = 'web';
let releaseState = buildReleaseState();

const getLang = () => currentLang;
const getPack = () => I18N[currentLang];

function lookup(obj, path) {
  return path.split('.').reduce((acc, part) => acc?.[part], obj);
}

function applyStaticI18n() {
  const pack = getPack();
  document.documentElement.lang = currentLang === 'zh' ? 'zh-CN' : 'en';
  document.title = pack.metaTitle;
  const metaDesc = document.querySelector('meta[name="description"]');
  if (metaDesc) metaDesc.setAttribute('content', pack.metaDesc);

  document.querySelectorAll('[data-i18n]').forEach(el => {
    const val = lookup(pack, el.dataset.i18n);
    if (typeof val === 'string') el.textContent = val;
  });

  document.querySelectorAll('.lang-btn').forEach(btn => {
    btn.setAttribute('aria-pressed', String(btn.dataset.lang === currentLang));
  });
}

// 渲染首页底部的三栏分页导览带
function renderOverviewRoutes() {
  const routes = getPack().hero.routes;
  const container = document.getElementById('overview-routes');
  container.innerHTML = '';
  for (const item of routes) {
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = 'route-tile';
    btn.innerHTML = `
      <div>
        <h2>${item.title}</h2>
        <p>${item.desc}</p>
      </div>
      <span class="route-cta">${item.cta}</span>
    `;
    btn.addEventListener('click', () => navigateTo(item.page));
    container.appendChild(btn);
  }
}

// 渲染第 2 页：双语真实编辑器截图切换 + 两列工程特性
function renderEditorPage() {
  const ed = getPack().editor;
  const tabsEl = document.getElementById('editor-tabs');
  const imgEl = document.getElementById('editor-shot-img');
  const titleBarEl = document.getElementById('editor-frame-title');
  const captionEl = document.getElementById('editor-caption');
  const zoomHintEl = document.getElementById('editor-zoom-hint');
  const specsEl = document.getElementById('editor-specs');

  const current = ed.tabs.find(t => t.id === activeEditorTab) || ed.tabs[0];
  tabsEl.innerHTML = '';

  for (const item of ed.tabs) {
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = 'editor-tab';
    btn.setAttribute('role', 'tab');
    btn.setAttribute('aria-selected', String(item.id === current.id));
    btn.innerHTML = `
      <span class="editor-tab-title">${item.title}</span>
      <span class="editor-tab-desc">${item.desc}</span>
    `;
    btn.addEventListener('click', () => {
      activeEditorTab = item.id;
      renderEditorPage();
    });
    tabsEl.appendChild(btn);
  }

  imgEl.src = current.img;
  imgEl.alt = current.caption;
  titleBarEl.textContent = `Seric Editor · ${current.title}`;
  captionEl.textContent = current.caption;
  zoomHintEl.textContent = ed.zoomHint;

  specsEl.innerHTML = ed.specs.map(spec => `
    <article class="spec-block ${spec.draft ? 'is-draft' : ''}">
      <h3>${spec.title}</h3>
      <ul class="spec-list">
        ${spec.items.map(line => `<li>${line}</li>`).join('')}
      </ul>
    </article>
  `).join('');
}

// 渲染第 4 页：七端接入代码与规格对照表
function renderRuntimesPage() {
  const rt = getPack().runtimes;
  const tabsEl = document.getElementById('engine-tabs');
  const titleEl = document.getElementById('engine-title');
  const descEl = document.getElementById('engine-desc');
  const bulletsEl = document.getElementById('engine-bullets');
  const docLinkEl = document.getElementById('engine-doc-link');
  const codeEl = document.getElementById('engine-code');
  const copyBtn = document.getElementById('engine-copy');

  const current = rt.items.find(item => item.id === activeEngineTab) || rt.items[0];
  tabsEl.innerHTML = '';

  for (const item of rt.items) {
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = 'engine-tab';
    btn.setAttribute('role', 'tab');
    btn.setAttribute('aria-selected', String(item.id === current.id));
    btn.textContent = item.label;
    btn.addEventListener('click', () => {
      activeEngineTab = item.id;
      renderRuntimesPage();
    });
    tabsEl.appendChild(btn);
  }

  titleEl.textContent = current.title;
  descEl.textContent = current.desc;
  bulletsEl.innerHTML = current.bullets.map(b => `<li>${b}</li>`).join('');
  docLinkEl.href = current.docUrl;
  docLinkEl.textContent = rt.readDocs;
  document.getElementById('engine-project-link').hidden = current.id !== 'native';
  codeEl.textContent = current.code;
  copyBtn.textContent = rt.copy;

  const headEl = document.getElementById('compare-head');
  const bodyEl = document.getElementById('compare-body');
  headEl.innerHTML = `<tr>${rt.compareHead.map(h => `<th scope="col">${h}</th>`).join('')}</tr>`;
  bodyEl.innerHTML = rt.compareRows.map(([dim, sericVal, legacyVal]) => `
    <tr>
      <th scope="row">${dim}</th>
      <td class="col-seric">${sericVal}</td>
      <td class="col-legacy">${legacyVal}</td>
    </tr>
  `).join('');
}

//渲染桌面和运行时下载，以及 .NET 开发包对应的项目案例入口。
function renderDownloadPage() {
  const dl = getPack().download;
  const tagEl = document.getElementById('release-version-pill');
  const allBtn = document.getElementById('release-all-link');
  const srcGuide = document.getElementById('source-guide-link');
  const navDlBtn = document.getElementById('nav-dl-btn');

  tagEl.textContent = releaseState.tag;
  allBtn.href = releaseState.htmlUrl;
  if (srcGuide) {
    srcGuide.href = currentLang === 'zh' ? `${REPO_URL}#源码构建` : `${REPO_URL}#readme`;
  }
  navDlBtn.textContent = currentLang === 'zh' ? `下载 ${releaseState.tag}` : `Get ${releaseState.tag}`;

  const linuxOs = isLinuxUserAgent();
  const recCard = linuxOs ? dl.cardsDesktop[1] : dl.cardsDesktop[0];
  const recAsset = releaseState.resolveAsset(recCard.asset);

  document.getElementById('dl-rec-title').textContent = linuxOs ? dl.recLinuxTitle : dl.recWinTitle;
  document.getElementById('dl-rec-desc').textContent = linuxOs ? dl.recLinuxDesc : dl.recWinDesc;
  document.getElementById('dl-rec-file').textContent = recAsset.name;
  const recBtn = document.getElementById('dl-rec-btn');
  recBtn.textContent = linuxOs ? dl.recLinuxCta : dl.recWinCta;
  recBtn.href = recAsset.url;
  document.getElementById('dl-rec-sha').href = recAsset.shaUrl;

  const renderCards = (cards) => cards.map(card => {
    const name = card.siteAsset;
    const asset = name
      ? { name, url: `./downloads/${name}`, shaUrl: `./downloads/${name}.sha256` }
      : releaseState.resolveAsset(card.asset);
    const isRecommended = (linuxOs && card.key === 'linux') || (!linuxOs && card.key === 'win');
    return `
      <article class="dl-item ${isRecommended ? 'is-featured' : ''}">
        <div>
          <h3>${card.title}</h3>
          <p>${card.desc}</p>
          <div class="dl-file">${asset.name}</div>
        </div>
        <div class="dl-actions">
          <a class="btn ${isRecommended ? 'btn-primary' : 'btn-secondary'} btn-sm" href="${asset.url}" target="_blank" rel="noopener noreferrer">${card.cta}</a>
          <a class="sha-link" href="${asset.shaUrl}" target="_blank" rel="noopener noreferrer">${dl.shaLabel}</a>
          ${card.key === 'dotnet-dev' ? `<a class="btn btn-ghost btn-sm" href="#projects/dotnet">${getPack().projects.openCase}</a>` : ''}
        </div>
      </article>
    `;
  }).join('');

  document.getElementById('download-desktop-grid').innerHTML = renderCards(dl.cardsDesktop);
  document.getElementById('download-runtime-grid').innerHTML = renderCards(dl.cardsRuntimes);

  document.getElementById('dl-cli-code').textContent = dl.cliSnippet;
  document.getElementById('dl-cli-copy').textContent = dl.cliCopy;
}

function renderFooter() {
  const ft = getPack().footer;
  const linksEl = document.getElementById('footer-links');
  linksEl.innerHTML = ft.links
    .map(l => `<a href="${l.href}" target="_blank" rel="noopener noreferrer">${l.label}</a>`)
    .join('');
}

// 渲染底部上一页 / 指示点 / 下一页分页栏
function renderPager() {
  const pack = getPack();
  const idx = PAGE_ORDER.indexOf(activePage);
  const prevBtn = document.getElementById('pager-prev');
  const nextBtn = document.getElementById('pager-next');
  const dotsEl = document.getElementById('pager-dots');

  if (idx > 0) {
    const prevKey = PAGE_ORDER[idx - 1];
    prevBtn.hidden = false;
    prevBtn.textContent = `${pack.pager.prev}${pack.pages[prevKey]}`;
    prevBtn.dataset.targetPage = prevKey;
  } else {
    prevBtn.hidden = true;
    delete prevBtn.dataset.targetPage;
  }

  if (idx < PAGE_ORDER.length - 1) {
    const nextKey = PAGE_ORDER[idx + 1];
    nextBtn.hidden = false;
    nextBtn.textContent = `${pack.pager.next}${pack.pages[nextKey]}`;
    nextBtn.dataset.targetPage = nextKey;
  } else {
    nextBtn.hidden = true;
    delete nextBtn.dataset.targetPage;
  }

  dotsEl.innerHTML = '';
  for (const key of PAGE_ORDER) {
    const dot = document.createElement('button');
    dot.type = 'button';
    dot.className = 'pager-dot';
    dot.setAttribute('aria-label', pack.pages[key]);
    if (key === activePage) dot.setAttribute('aria-current', 'page');
    dot.addEventListener('click', () => navigateTo(key));
    dotsEl.appendChild(dot);
  }
}

let heroStage = null;
let labStudio = null;

// 切换当前分页：同步显隐、顶栏/底栏选中态、URL 锚点，并按需启停 WebGL 舞台
function navigateTo(pageKey, { updateHash = true, scrollTop = true } = {}) {
  const target = PAGE_ORDER.includes(pageKey) ? pageKey : 'overview';
  activePage = target;

  document.querySelectorAll('.page-view').forEach(section => {
    section.hidden = section.dataset.page !== target;
  });

  document.querySelectorAll('[data-nav-page]').forEach(btn => {
    if (btn.dataset.navPage === target) {
      btn.setAttribute('aria-current', 'page');
    } else {
      btn.removeAttribute('aria-current');
    }
  });

  if (updateHash) {
    const nextHash = `#${target}`;
    if (window.location.hash !== nextHash) {
      history.pushState(null, '', nextHash);
    }
  }

  if (target === 'projects' && window.location.hash === '#projects/dotnet') {
    document.getElementById('projects/dotnet').scrollIntoView({ block: 'start', behavior: 'instant' });
  } else if (scrollTop) {
    window.scrollTo({ top: 0, behavior: 'instant' });
  }

  renderPager();
  heroStage?.setVisible(target === 'overview');
  labStudio?.setVisible(target === 'demo');
}

function bindPageControls() {
  document.querySelectorAll('[data-nav-page]').forEach(btn => {
    btn.addEventListener('click', () => navigateTo(btn.dataset.navPage));
  });

  document.querySelectorAll('[data-go-page]').forEach(el => {
    el.addEventListener('click', (e) => {
      e.preventDefault();
      navigateTo(el.dataset.goPage);
    });
  });

  document.getElementById('pager-prev').addEventListener('click', (e) => {
    const target = e.currentTarget.dataset.targetPage;
    if (target) navigateTo(target);
  });

  document.getElementById('pager-next').addEventListener('click', (e) => {
    const target = e.currentTarget.dataset.targetPage;
    if (target) navigateTo(target);
  });

  window.addEventListener('hashchange', () => {
    navigateTo(resolvePageFromHash(), { updateHash: false });
  });

  document.querySelectorAll('.lang-btn').forEach(btn => {
    btn.addEventListener('click', () => {
      const next = btn.dataset.lang;
      if ((next !== 'zh' && next !== 'en') || next === currentLang) return;
      currentLang = next;
      localStorage.setItem('seric-lang', next);
      refreshAll();
      heroStage?.refreshLocale();
      labStudio?.refreshLocale();
    });
  });

  // 编辑器原图灯箱
  const lightbox = document.getElementById('lightbox');
  const lightboxImg = document.getElementById('lightbox-img');
  const lightboxCaption = document.getElementById('lightbox-caption');
  const closeBtn = document.getElementById('lightbox-close');
  const shotBtn = document.getElementById('editor-shot-btn');

  const closeLightbox = () => {
    lightbox.hidden = true;
    document.body.style.overflow = '';
  };

  shotBtn.addEventListener('click', () => {
    const ed = getPack().editor;
    const current = ed.tabs.find(t => t.id === activeEditorTab) || ed.tabs[0];
    lightboxImg.src = current.img;
    lightboxImg.alt = current.caption;
    lightboxCaption.textContent = current.caption;
    lightbox.hidden = false;
    document.body.style.overflow = 'hidden';
    closeBtn.focus();
  });

  closeBtn.addEventListener('click', closeLightbox);
  lightbox.addEventListener('click', (e) => {
    if (e.target === lightbox) closeLightbox();
  });
  window.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && !lightbox.hidden) closeLightbox();
  });

  // 引擎示例代码复制
  const copyBtn = document.getElementById('engine-copy');
  copyBtn.addEventListener('click', async () => {
    const code = document.getElementById('engine-code').textContent || '';
    try {
      await navigator.clipboard.writeText(code);
      copyBtn.textContent = getPack().runtimes.copied;
      setTimeout(() => { copyBtn.textContent = getPack().runtimes.copy; }, 1400);
    } catch {
      copyBtn.textContent = getPack().runtimes.copy;
    }
  });

  // 下载页 CLI 命令复制
  const cliCopyBtn = document.getElementById('dl-cli-copy');
  cliCopyBtn.addEventListener('click', async () => {
    const code = document.getElementById('dl-cli-code').textContent || '';
    try {
      await navigator.clipboard.writeText(code);
      cliCopyBtn.textContent = getPack().download.cliCopied;
      setTimeout(() => { cliCopyBtn.textContent = getPack().download.cliCopy; }, 1400);
    } catch {
      cliCopyBtn.textContent = getPack().download.cliCopy;
    }
  });

  document.querySelectorAll('[data-repo-link]').forEach(a => { a.href = REPO_URL; });
  document.querySelectorAll('[data-releases-link]').forEach(a => { a.href = RELEASES_URL; });
}

function refreshAll() {
  applyStaticI18n();
  renderOverviewRoutes();
  renderEditorPage();
  renderRuntimesPage();
  renderDownloadPage();
  renderFooter();
  renderPager();
}

refreshAll();

heroStage = initHeroStage(getPack, getLang);
labStudio = initLabStudio(getPack, getLang);

bindPageControls();
navigateTo(activePage, { updateHash: false, scrollTop: false });

// 后台同步 GitHub Releases 最新版本，离线或限流时保持静态基线链接可用
fetchLatestRelease()
  .then(latest => {
    releaseState = latest;
    renderDownloadPage();
  })
  .catch(() => {});

window.addEventListener('pagehide', () => {
  heroStage?.dispose();
  labStudio?.dispose();
}, { once: true });
