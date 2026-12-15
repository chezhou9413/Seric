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
    ['立绘物理与表情', '点头时两侧线缆回摆，招手时掌上的小飞行器升起。'],
    ['Portrait physics', 'Watch the cables sway with a nod and the drone rise above the waving hand.']),
  leap: template('leap', '跃起挥斩', 26, 4,
    ['跃起挥斩', '慢放练习机器人的起跳和落地，看光刃和披风的轨迹。'],
    ['Leaping slash', 'Slow down the training robot’s leap to follow the blade and cape.'],
    ['Blue blade', 'Crimson blade']),
  outfit: template('outfit', 'CastSpell', 18, 2,
    ['换装与属性驱动', '全息球升起时，试着给机器人装上天线或换上红色外壳。'],
    ['Costume changes', 'As the hologram rises, add an antenna or switch to the red shell.'],
    ['Antenna', 'Red shell']),
  stride: template('stride', 'Run', 23, 3,
    ['双足行走与奔跑', '在走路和跑步之间切换，拖动时间轴看落脚点和摆臂幅度。'],
    ['Walk and run', 'Compare foot placement and arm swing by scrubbing through both gait cycles.']),
  koi: template('koi', 'Gust', 4, 2,
    ['风向袋蒙皮', '打开线框，从袋口到末端看风向袋的网格怎么弯曲。'],
    ['Windsock Skinning', 'Turn on the wireframe to follow a gust from the opening to the tip.']),
};

export const STAGE_PRESETS = Object.values(DEMO_ACTORS).map(actor => ({
  ...actor, actors: [actor], fitPadding: 0.91,
}));

export const ANIM_LABELS = {
  Sway: { zh: '轻摆', en: 'Sway' },
  HappyNod: { zh: '点头', en: 'Nod' },
  WaveHello: { zh: '招手', en: 'Wave hello' },
  Showcase: { zh: '展示', en: 'Showcase' },
  CastSpell: { zh: '投影', en: 'Projection' },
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
