//官网展示用的双人 RhythmDuel 原生导出角色包配置（仅包含 Fedora 与 Goatee）。
export const DEMO_ACTORS = {
  fedora: {
    id: 'fedora',
    url: './assets/demos/fedora/Fedora.srb',
    srbSize: '90.6 KB',
    atlasSize: '2048×2048',
    defaultAnim: 'sing_phrase',
    zh: {
      name: '黑帽壮汉 · Fedora',
      shortName: '黑帽壮汉',
      tag: '17 骨骼 · 4 套动作与口型切换',
      summary: '正面半身节奏对战角色，含 17 根层级骨骼、3 组同步口型（face_rest / face_a / face_o）与 4 套完整节奏动作。',
    },
    en: {
      name: 'Fedora Performer',
      shortName: 'Fedora',
      tag: '17 Bones · 4 Synced Actions',
      summary: 'Front-facing rhythm performer rig with 17 bones, 3 lip-sync face shapes (rest / a / o), and 4 choreographed actions.',
    },
  },
  goatee: {
    id: 'goatee',
    url: './assets/demos/goatee/Goatee.srb',
    srbSize: '117.8 KB',
    atlasSize: '2048×2048',
    defaultAnim: 'sing_phrase',
    zh: {
      name: '短发歌手 · Goatee',
      shortName: '短发歌手',
      tag: '17 骨骼 · 4 套动作与手势切换',
      summary: '轮唱对手角色，17 根骨骼搭配拳掌部件切换与同步口型关键帧，与黑帽壮汉共用同一套 143 秒双人节拍时间轴。',
    },
    en: {
      name: 'Goatee Vocalist',
      shortName: 'Goatee',
      tag: '17 Bones · Hand & Lip-Sync',
      summary: 'Duet counterpart with 17 bones, fist/palm attachment switching, lip-sync frames, and shared 143-second duet timing.',
    },
  },
};

//三个展示视图均由上述两个角色驱动：双人同台同步 + 两位角色各自独演。
export const STAGE_PRESETS = [
  {
    id: 'duet',
    actors: [DEMO_ACTORS.fedora, DEMO_ACTORS.goatee],
    defaultAnim: 'duet_reference',
    startTime: 9.1,
    fitPadding: 0.84,
    srbSize: '90.6 + 117.8 KB',
    zh: {
      name: '双人同台轮唱',
      shortName: '双人同台',
      tag: '双 .srb 实时同帧同步 · 143s',
      summary: '黑帽壮汉与短发歌手在同一画布由两个 SericWebPlayer 实例同帧驱动，共享底边舞台根与 duet_reference 全长时间轴，实时演绎轮唱交接。',
      source: 'RhythmDuel 原生导出 · Fedora.srb + Goatee.srb',
    },
    en: {
      name: 'Duet Stage Sync',
      shortName: 'Duet Sync',
      tag: '2 Live .srb Instances · 143s',
      summary: 'Fedora and Goatee run side-by-side on one shared stage via two synchronized SericWebPlayer instances aligned at baseline height.',
      source: 'RhythmDuel Native Export · Fedora.srb + Goatee.srb',
    },
  },
  {
    id: 'fedora',
    actors: [DEMO_ACTORS.fedora],
    defaultAnim: 'sing_phrase',
    startTime: 0,
    fitPadding: 0.80,
    srbSize: '90.6 KB',
    zh: {
      name: '黑帽壮汉 · Fedora',
      shortName: '黑帽壮汉',
      tag: '17 骨骼 · 单角色检视',
      summary: DEMO_ACTORS.fedora.zh.summary,
      source: 'RhythmDuel 原生导出 · Fedora.srb (90.6 KB)',
    },
    en: {
      name: 'Fedora Performer',
      shortName: 'Fedora',
      tag: '17 Bones · Solo Inspect',
      summary: DEMO_ACTORS.fedora.en.summary,
      source: 'RhythmDuel Native Export · Fedora.srb (90.6 KB)',
    },
  },
  {
    id: 'goatee',
    actors: [DEMO_ACTORS.goatee],
    defaultAnim: 'sing_phrase',
    startTime: 0,
    fitPadding: 0.80,
    srbSize: '117.8 KB',
    zh: {
      name: '短发歌手 · Goatee',
      shortName: '短发歌手',
      tag: '17 骨骼 · 单角色检视',
      summary: DEMO_ACTORS.goatee.zh.summary,
      source: 'RhythmDuel Native Export · Goatee.srb (117.8 KB)',
    },
    en: {
      name: 'Goatee Vocalist',
      shortName: 'Goatee',
      tag: '17 Bones · Solo Inspect',
      summary: DEMO_ACTORS.goatee.en.summary,
      source: 'RhythmDuel Native Export · Goatee.srb (117.8 KB)',
    },
  },
];

//动作原名对应的双语友好标签。
export const ANIM_LABELS = {
  idle: { zh: 'idle · 循环待机', en: 'idle · Loop' },
  accent: { zh: 'accent · 重拍动作', en: 'accent · Beat Accent' },
  sing_phrase: { zh: 'sing_phrase · 完整唱句', en: 'sing_phrase · Sing Phrase' },
  duet_reference: { zh: 'duet_reference · 双人全曲 (143s)', en: 'duet_reference · Full Duet (143s)' },
};
