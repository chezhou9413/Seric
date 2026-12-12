//网页和节奏游戏共用编辑器内置模板，地址相对模块解析。
function template(id, defaultAnim, bones, clips, zh, en, skins) {
  const source = id + '.srb';
  return {
    id, defaultAnim, skins,
    url: new URL('../assets/demos/' + id + '/' + source, import.meta.url).href,
    cover: new URL('../assets/covers/' + id + '.webp', import.meta.url).href,
    zh: { name: zh[0], summary: zh[1], tag: bones + ' 根骨骼 · ' + clips + ' 段动作', source },
    en: { name: en[0], summary: en[1], tag: bones + ' bones · ' + clips + ' clips', source },
  };
}

export const DEMO_ACTORS = {
  portrait: template('portrait', 'WaveHello', 21, 3,
    ['立绘物理与表情', '切换点头和招手，观察发梢、衣袖与游鱼的跟随节奏。'],
    ['Portrait physics', 'Switch between nodding and waving. Watch the hair, sleeves and koi follow through.']),
  leap: template('leap', '跃起挥斩', 26, 4,
    ['跃起挥斩', '放慢起跳和落地的动作，查看手腕与刀光的轨迹。'],
    ['Leaping slash', 'Slow down the jump and landing to follow the wrist and light trail.'],
    ['Blue blade', 'Crimson blade']),
  outfit: template('outfit', 'CastSpell', 18, 2,
    ['换装与属性驱动', '在施法途中切换服装，比较同一段动作下配饰的位置变化。'],
    ['Costume changes', 'Switch costumes mid-cast to see how the accessories move with the same rig.'],
    ['Crowned hat', 'Crimson dress']),
  stride: template('stride', 'Run', 23, 3,
    ['双足行走与奔跑', '在走路和跑步之间切换，拖动时间轴看落脚点和摆臂幅度。'],
    ['Walk and run', 'Compare foot placement and arm swing by scrubbing through both gait cycles.']),
  koi: template('koi', 'Gust', 4, 2,
    ['鲤鱼旗蒙皮', '打开网格线框，观察风从鱼头传到鱼尾时顶点的位移。'],
    ['Koi mesh', 'Turn on the wireframe to see a gust travel from the head to the tail.']),
};

export const STAGE_PRESETS = Object.values(DEMO_ACTORS).map(actor => ({
  ...actor, actors: [actor], fitPadding: 0.91,
}));

export const ANIM_LABELS = {
  Sway: { zh: '轻摆', en: 'Sway' },
  HappyNod: { zh: '点头', en: 'Nod' },
  WaveHello: { zh: '招手', en: 'Wave hello' },
  Showcase: { zh: '展示', en: 'Showcase' },
  CastSpell: { zh: '施法', en: 'Cast spell' },
  跃起挥斩: { zh: '跃起挥斩', en: 'Slash' },
  待机呼吸: { zh: '待机呼吸', en: 'Idle' },
  流光旋舞: { zh: '流光旋舞', en: 'Spin' },
  疾风奔跑: { zh: '疾风奔跑', en: 'Sprint' },
  Idle: { zh: '站立', en: 'Idle' },
  Walk: { zh: '行走', en: 'Walk' },
  Run: { zh: '奔跑', en: 'Run' },
  Wave: { zh: '微风', en: 'Breeze' },
  Gust: { zh: '阵风', en: 'Gust' },
};
