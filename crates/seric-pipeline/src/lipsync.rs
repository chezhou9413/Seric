// 纯 Rust 音频自动口型分析器（基于自适应响度包络、512 点实数 FFT 共振峰频带与最短保持去抖，对齐 Spine 插槽换图与控制骨驱动）

use crate::audio::DecodedAudio;
use std::f32::consts::PI;

// 标准 6 口型分类（兼容 AIUEO 与 4 级开合映射）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LipSyncViseme {
    Rest = 0,
    A = 1,
    I = 2,
    U = 3,
    E = 4,
    O = 5,
}

impl LipSyncViseme {
    pub const ALL: [Self; 6] = [Self::Rest, Self::A, Self::I, Self::U, Self::E, Self::O];

    // 4 级开合模式使用的口型槽位（闭口 / 微张 / 半张 / 大张）
    pub const OPENNESS_4: [Self; 4] = [Self::Rest, Self::U, Self::E, Self::A];

    pub fn index(self) -> usize {
        self as usize
    }

    // 返回对应模式下的简短口型标签
    pub fn short_label(self, mode: LipSyncVisemeMode) -> &'static str {
        match mode {
            LipSyncVisemeMode::Vowel6 => match self {
                Self::Rest => "闭",
                Self::A => "A",
                Self::I => "I",
                Self::U => "U",
                Self::E => "E",
                Self::O => "O",
            },
            LipSyncVisemeMode::Openness4 => match self {
                Self::Rest => "闭",
                Self::U | Self::I => "微",
                Self::E | Self::O => "半",
                Self::A => "大",
            },
        }
    }

    // 返回面板映射行名称
    pub fn display_name(self, mode: LipSyncVisemeMode) -> &'static str {
        match mode {
            LipSyncVisemeMode::Vowel6 => match self {
                Self::Rest => "闭口 (Rest / X)",
                Self::A => "张大 (A / 啊)",
                Self::I => "扁口 (I / 依)",
                Self::U => "嘟嘴 (U / 乌)",
                Self::E => "半开 (E / 诶)",
                Self::O => "圆口 (O / 哦)",
            },
            LipSyncVisemeMode::Openness4 => match self {
                Self::Rest => "闭口 (0%)",
                Self::U => "微张 (30%)",
                Self::E => "半张 (65%)",
                Self::A => "大张 (100%)",
                Self::I => "微张 (30%)",
                Self::O => "半张 (65%)",
            },
        }
    }

    // 返回预览时间条对应的区分色 RGB
    pub fn color_rgb(self) -> [u8; 3] {
        match self {
            Self::Rest => [86, 94, 108],
            Self::A => [236, 108, 92],
            Self::I => [92, 206, 232],
            Self::U => [154, 128, 242],
            Self::E => [114, 214, 146],
            Self::O => [244, 178, 84],
        }
    }

    // 未绑定附件时的回退顺序（优先退到相近开合度的口型，最后回退闭口）
    pub fn fallback_order(self) -> &'static [Self] {
        match self {
            Self::Rest => &[Self::Rest],
            Self::A => &[Self::A, Self::O, Self::E, Self::U, Self::I, Self::Rest],
            Self::O => &[Self::O, Self::A, Self::U, Self::E, Self::I, Self::Rest],
            Self::E => &[Self::E, Self::I, Self::A, Self::O, Self::U, Self::Rest],
            Self::I => &[Self::I, Self::E, Self::U, Self::O, Self::A, Self::Rest],
            Self::U => &[Self::U, Self::O, Self::E, Self::I, Self::A, Self::Rest],
        }
    }
}

// 口型离散分类预设
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LipSyncVisemeMode {
    // AIUEO + 闭口（Spine 日系/通用 6 口型标准）
    Vowel6,
    // 闭 / 微 / 半 / 大（简易 4 级音量开合标准）
    Openness4,
}

// 音频口型分析参数
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LipSyncConfig {
    // 分析与对齐帧率（通常与工程导出帧率一致，如 24 或 30）
    pub fps: u32,
    // 静音噪声门限（0.01..=0.60，低于此阈值保持闭口）
    pub threshold: f32,
    // 音量灵敏度增益（0.25..=3.00）
    pub sensitivity: f32,
    // 包络释放平滑度（0.0..=0.95，越大闭口过渡越柔和）
    pub smoothing: f32,
    // 单个口型最短保持时长（秒，过滤单帧抖动）
    pub min_hold_sec: f32,
    // 离散口型分类模式
    pub viseme_mode: LipSyncVisemeMode,
    // 骨骼开合曲线简化容差（0.0..=0.25，过滤冗余平坦帧）
    pub curve_simplify_eps: f32,
}

impl Default for LipSyncConfig {
    fn default() -> Self {
        Self {
            fps: 30,
            threshold: 0.08,
            sensitivity: 1.0,
            smoothing: 0.45,
            min_hold_sec: 0.06,
            viseme_mode: LipSyncVisemeMode::Vowel6,
            curve_simplify_eps: 0.035,
        }
    }
}

// 逐帧口型采样结果
#[derive(Debug, Clone, Copy)]
pub struct LipSyncFrame {
    pub time: f32,
    pub openness: f32,
    pub viseme: LipSyncViseme,
}

// 合并后的连续口型区间（供预览条绘制与生成去重插槽附件帧）
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LipSyncSegment {
    pub start_time: f32,
    pub end_time: f32,
    pub viseme: LipSyncViseme,
}

// 完整音频口型分析输出
#[derive(Debug, Clone)]
pub struct LipSyncAnalysis {
    pub duration_sec: f32,
    pub frames: Vec<LipSyncFrame>,
    pub segments: Vec<LipSyncSegment>,
    // 经 RDP 简化后的 (时间, 归一化开合度 0..1) 曲线关键点，供骨骼/控制骨直接写帧
    pub envelope_keys: Vec<(f32, f32)>,
}

// 分析已解码的单声道 WAV 音频，输出逐帧开合度、合并口型分段与简化骨骼包络关键点
pub fn analyze_audio_lipsync(audio: &DecodedAudio, cfg: LipSyncConfig) -> LipSyncAnalysis {
    let fps = cfg.fps.clamp(8, 60);
    let dt = 1.0 / fps as f32;
    let sr = audio.sample_rate.max(1) as f32;
    let samples = &audio.mono_samples;
    if samples.is_empty() || audio.duration_sec <= 0.0 {
        return LipSyncAnalysis {
            duration_sec: 0.0,
            frames: Vec::new(),
            segments: Vec::new(),
            envelope_keys: Vec::new(),
        };
    }

    let frame_count = ((audio.duration_sec * fps as f32).ceil() as usize).max(1);
    let fft_len = 512usize;
    let hann: Vec<f32> = (0..fft_len)
        .map(|i| 0.5 * (1.0 - (2.0 * PI * i as f32 / (fft_len - 1) as f32).cos()))
        .collect();

    // 第一遍：计算每帧加窗 RMS 与频带能量特征
    #[derive(Default)]
    struct RawFrame {
        time: f32,
        rms: f32,
        zcr: f32,
        band_low: f32,      // 200..520 Hz（闭/后元音 U、I 第一共振峰）
        band_open: f32,     // 520..1000 Hz（开元音 A、O、E 第一共振峰）
        band_back_f2: f32,  // 700..1350 Hz（后圆唇元音 O、U、A 第二共振峰）
        band_front_f2: f32, // 1550..2900 Hz（前展唇元音 I、E 第二共振峰）
        band_sibilant: f32, // 3000..6500 Hz（齿擦音 s/sh/f）
    }

    let mut raw_frames = Vec::with_capacity(frame_count);
    let mut fft_re = vec![0.0_f32; fft_len];
    let mut fft_im = vec![0.0_f32; fft_len];
    let bin_hz = sr / fft_len as f32;

    for fi in 0..frame_count {
        let time = (fi as f32 * dt).min(audio.duration_sec);
        let center = (time * sr) as isize;
        let start = center - (fft_len as isize / 2);

        let mut energy = 0.0_f32;
        let mut zc = 0u32;
        let mut prev = 0.0_f32;
        for i in 0..fft_len {
            let idx = start + i as isize;
            let s = if idx >= 0 && (idx as usize) < samples.len() {
                samples[idx as usize]
            } else {
                0.0
            };
            if i > 0 && ((s >= 0.0) != (prev >= 0.0)) {
                zc += 1;
            }
            prev = s;
            let ws = s * hann[i];
            energy += ws * ws;
            fft_re[i] = ws;
            fft_im[i] = 0.0;
        }
        // Hann 窗功率补偿因子（均值平方约为 0.375）
        let rms = (energy / (fft_len as f32 * 0.375)).sqrt();
        //四级开合只读取响度，静音帧也没有可用的元音频带。
        if cfg.viseme_mode == LipSyncVisemeMode::Openness4 || rms == 0.0 {
            raw_frames.push(RawFrame { time, rms, ..Default::default() });
            continue;
        }
        let zcr = zc as f32 / (fft_len - 1) as f32;

        fft_radix2(&mut fft_re, &mut fft_im);

        let mut band_low = 0.0_f32;
        let mut band_open = 0.0_f32;
        let mut band_back_f2 = 0.0_f32;
        let mut band_front_f2 = 0.0_f32;
        let mut band_sibilant = 0.0_f32;
        let half = fft_len / 2;
        for b in 1..half {
            let hz = b as f32 * bin_hz;
            if hz > 6500.0 {
                break;
            }
            let mag2 = fft_re[b] * fft_re[b] + fft_im[b] * fft_im[b];
            if (200.0..520.0).contains(&hz) {
                band_low += mag2;
            }
            if (520.0..1000.0).contains(&hz) {
                band_open += mag2;
            }
            if (700.0..1350.0).contains(&hz) {
                band_back_f2 += mag2;
            }
            if (1550.0..2900.0).contains(&hz) {
                band_front_f2 += mag2;
            }
            if (3000.0..6500.0).contains(&hz) {
                band_sibilant += mag2;
            }
        }

        raw_frames.push(RawFrame {
            time,
            rms,
            zcr,
            band_low,
            band_open,
            band_back_f2,
            band_front_f2,
            band_sibilant,
        });
    }

    // 自适应 95 分位归一化基准（兼容音量大小不同的配音素材，同时防止底噪被过度放大）
    let mut levels: Vec<f32> = raw_frames
        .iter()
        .map(|f| f.rms)
        .filter(|&r| r > 1e-4)
        .collect();
    let ref_rms = if levels.is_empty() {
        1.0
    } else {
        let index = ((levels.len() - 1) as f32 * 0.95) as usize;
        let (_, p95, _) = levels.select_nth_unstable_by(index, f32::total_cmp);
        p95.max(0.035)
    };

    let open_thresh = cfg.threshold.clamp(0.01, 0.65);
    let close_thresh = open_thresh * 0.72;
    let sensitivity = cfg.sensitivity.clamp(0.2, 3.0);
    let smooth = cfg.smoothing.clamp(0.0, 0.95);
    // 开口快（响应辅音/爆破音），闭口柔（避免齿间抖动）
    let attack_alpha = (1.0 - smooth * 0.35).clamp(0.35, 1.0);
    let release_alpha = (1.0 - smooth * 0.82).clamp(0.08, 1.0);

    let mut env = 0.0_f32;
    let mut voiced = false;
    let mut frames = Vec::with_capacity(raw_frames.len());

    for rf in raw_frames {
        let norm_rms = (rf.rms / ref_rms * sensitivity).clamp(0.0, 1.25);
        if voiced {
            if norm_rms < close_thresh {
                voiced = false;
            }
        } else if norm_rms >= open_thresh {
            voiced = true;
        }
        let target_open = if voiced {
            ((norm_rms - close_thresh) / (1.0 - close_thresh).max(0.1)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let alpha = if target_open >= env {
            attack_alpha
        } else {
            release_alpha
        };
        env += (target_open - env) * alpha;
        if !voiced && env < 0.03 {
            env = 0.0;
        }

        let viseme = if !voiced || env < 0.05 {
            LipSyncViseme::Rest
        } else {
            match cfg.viseme_mode {
                LipSyncVisemeMode::Openness4 => classify_openness4(env),
                LipSyncVisemeMode::Vowel6 => classify_vowel6(
                    env,
                    rf.zcr,
                    rf.band_low,
                    rf.band_open,
                    rf.band_back_f2,
                    rf.band_front_f2,
                    rf.band_sibilant,
                ),
            }
        };

        frames.push(LipSyncFrame {
            time: rf.time,
            openness: env.clamp(0.0, 1.0),
            viseme,
        });
    }

    // 按最短保持时间合并短抖动口型，生成干净可读的 Spine 分段
    let min_hold_frames = ((cfg.min_hold_sec.clamp(0.0, 0.35) * fps as f32).round() as usize).max(1);
    let cleaned = smooth_viseme_sequence(&frames, min_hold_frames);
    for (f, v) in frames.iter_mut().zip(cleaned.iter()) {
        f.viseme = *v;
    }

    let segments = build_viseme_segments(&frames, audio.duration_sec);
    let envelope_keys = simplify_envelope_curve(&frames, cfg.curve_simplify_eps.clamp(0.005, 0.25));

    LipSyncAnalysis {
        duration_sec: audio.duration_sec,
        frames,
        segments,
        envelope_keys,
    }
}

// 4 级响度开合映射
fn classify_openness4(openness: f32) -> LipSyncViseme {
    if openness >= 0.70 {
        LipSyncViseme::A
    } else if openness >= 0.36 {
        LipSyncViseme::E
    } else {
        LipSyncViseme::U
    }
}

// 基于 F1/F2 共振峰相对能量与高频齿擦音特征识别 AIUEO 元音口型
fn classify_vowel6(
    openness: f32,
    zcr: f32,
    band_low: f32,
    band_open: f32,
    band_back_f2: f32,
    band_front_f2: f32,
    band_sibilant: f32,
) -> LipSyncViseme {
    let total = (band_low + band_open + band_back_f2 + band_front_f2 + band_sibilant).max(1e-9);
    let r_low = band_low / total;
    let r_open = band_open / total;
    let r_back = band_back_f2 / total;
    let r_front = band_front_f2 / total;
    let r_sib = band_sibilant / total;

    // 齿擦音（s / sh / f / ch）或极强高频前元音：收窄扁口 I
    if r_sib > 0.34 || (zcr > 0.22 && r_front + r_sib > 0.42 && openness < 0.65) {
        return LipSyncViseme::I;
    }
    // 强前元音 F2（1550..2900Hz）：高开度为 E，中低开度为 I
    if r_front > r_back * 1.18 && r_front > 0.16 {
        return if r_open > r_low * 0.95 && openness > 0.38 {
            LipSyncViseme::E
        } else {
            LipSyncViseme::I
        };
    }
    // 高开口 F1（520..1000Hz）主导：强后圆集中为 O，更亮更开为 A
    if r_open >= r_low * 0.85 {
        if openness >= 0.56 && r_front >= r_back * 0.35 {
            return LipSyncViseme::A;
        }
        if r_back > r_front * 1.65 && openness < 0.78 {
            return LipSyncViseme::O;
        }
        return if openness >= 0.45 {
            LipSyncViseme::A
        } else {
            LipSyncViseme::E
        };
    }
    // 低频闭元音 F1（200..520Hz）主导：极低前展为 U，略宽响亮为 O
    if openness > 0.52 && r_back > 0.22 {
        LipSyncViseme::O
    } else if r_front > 0.24 {
        LipSyncViseme::I
    } else {
        LipSyncViseme::U
    }
}

// 过滤短于 min_hold_frames 的孤立毛刺帧（并入相邻主导口型）
fn smooth_viseme_sequence(frames: &[LipSyncFrame], min_hold: usize) -> Vec<LipSyncViseme> {
    let mut seq: Vec<LipSyncViseme> = frames.iter().map(|f| f.viseme).collect();
    if seq.len() <= 2 || min_hold <= 1 {
        return seq;
    }
    // 两轮短游程吸收，避免连续 1 帧交替噪声
    for _ in 0..2 {
        let mut runs: Vec<(usize, usize, LipSyncViseme)> = Vec::new();
        let mut i = 0;
        while i < seq.len() {
            let v = seq[i];
            let mut j = i + 1;
            while j < seq.len() && seq[j] == v {
                j += 1;
            }
            runs.push((i, j, v));
            i = j;
        }
        if runs.len() <= 1 {
            break;
        }
        let mut changed = false;
        for ri in 0..runs.len() {
            let (s, e, v) = runs[ri];
            if e - s >= min_hold {
                continue;
            }
            // 仅在相邻两侧均非当前口型时吸收，优先并入较长邻段
            let prev = (ri > 0).then(|| runs[ri - 1]);
            let next = (ri + 1 < runs.len()).then(|| runs[ri + 1]);
            let replacement = match (prev, next) {
                (Some((ps, pe, pv)), Some((ns, ne, nv))) => {
                    if pv == nv {
                        pv
                    } else if (pe - ps) >= (ne - ns) {
                        pv
                    } else {
                        nv
                    }
                }
                (Some((_, _, pv)), None) => pv,
                (None, Some((_, _, nv))) => nv,
                (None, None) => v,
            };
            if replacement != v {
                for slot in &mut seq[s..e] {
                    *slot = replacement;
                }
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    seq
}

// 将逐帧口型合并为连续分段列表
fn build_viseme_segments(frames: &[LipSyncFrame], duration_sec: f32) -> Vec<LipSyncSegment> {
    if frames.is_empty() {
        return Vec::new();
    }
    let mut segs = Vec::new();
    let mut cur = frames[0].viseme;
    let mut start = frames[0].time;
    for f in frames.iter().skip(1) {
        if f.viseme != cur {
            segs.push(LipSyncSegment {
                start_time: start,
                end_time: f.time,
                viseme: cur,
            });
            cur = f.viseme;
            start = f.time;
        }
    }
    segs.push(LipSyncSegment {
        start_time: start,
        end_time: duration_sec.max(start),
        viseme: cur,
    });
    segs
}

// 简化包络曲线：先压缩长静音段只保留起止 0 点，再用 RDP 剔除平坦冗余帧
fn simplify_envelope_curve(frames: &[LipSyncFrame], eps: f32) -> Vec<(f32, f32)> {
    if frames.is_empty() {
        return Vec::new();
    }
    let mut compact: Vec<(f32, f32)> = Vec::with_capacity(frames.len());
    for i in 0..frames.len() {
        let v = frames[i].openness;
        let is_zero = v <= 1e-4;
        let prev_zero = i > 0 && frames[i - 1].openness <= 1e-4;
        let next_zero = i + 1 < frames.len() && frames[i + 1].openness <= 1e-4;
        // 连续静音中间的 0 点不保留，只留起止锚点以保证曲线干净平直
        if is_zero && prev_zero && next_zero {
            continue;
        }
        compact.push((frames[i].time, if is_zero { 0.0 } else { v }));
    }
    if compact.len() <= 2 {
        return compact;
    }

    let mut keep = vec![false; compact.len()];
    keep[0] = true;
    keep[compact.len() - 1] = true;
    // 强制保留所有静音边界点，确保开口前不会提前缓慢翘起
    for i in 1..(compact.len() - 1) {
        let cur_z = compact[i].1 <= 1e-4;
        let prev_z = compact[i - 1].1 <= 1e-4;
        let next_z = compact[i + 1].1 <= 1e-4;
        if cur_z && (!prev_z || !next_z) {
            keep[i] = true;
        }
    }
    rdp_mark(&compact, eps, &mut keep);

    compact
        .into_iter()
        .enumerate()
        .filter_map(|(i, pt)| keep[i].then_some(pt))
        .collect()
}

//用待细分的区间代替递归，长录音的连续尖峰也不会耗尽调用栈。
fn rdp_mark(pts: &[(f32, f32)], eps: f32, keep: &mut [bool]) {
    let mut spans = vec![(0, pts.len() - 1)];
    while let Some((start, end)) = spans.pop() {
        let (t0, v0) = pts[start];
        let (t1, v1) = pts[end];
        let dt = (t1 - t0).max(1e-6);
        let mut max_err = eps;
        let mut split = None;
        for (offset, &(t, v)) in pts[start + 1..end].iter().enumerate() {
            let interp = v0 + (v1 - v0) * ((t - t0) / dt);
            let err = (v - interp).abs();
            if err > max_err {
                max_err = err;
                split = Some(start + 1 + offset);
            }
        }
        if let Some(i) = split {
            keep[i] = true;
            if i > start + 1 { spans.push((start, i)); }
            if end > i + 1 { spans.push((i, end)); }
        }
    }
}

// 原地基-2 Cooley-Tukey FFT（输入长度为 2 的幂）
fn fft_radix2(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    debug_assert!(n.is_power_of_two() && im.len() == n);
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2usize;
    while len <= n {
        let half = len >> 1;
        let ang = -2.0 * PI / len as f32;
        let (w_step_im, w_step_re) = ang.sin_cos();
        for start in (0..n).step_by(len) {
            let mut wr = 1.0_f32;
            let mut wi = 0.0_f32;
            for k in 0..half {
                let u_re = re[start + k];
                let u_im = im[start + k];
                let v_re = re[start + k + half] * wr - im[start + k + half] * wi;
                let v_im = re[start + k + half] * wi + im[start + k + half] * wr;
                re[start + k] = u_re + v_re;
                im[start + k] = u_im + v_im;
                re[start + k + half] = u_re - v_re;
                im[start + k + half] = u_im - v_im;
                let next_wr = wr * w_step_re - wi * w_step_im;
                wi = wr * w_step_im + wi * w_step_re;
                wr = next_wr;
            }
        }
        len <<= 1;
    }
}

// 按 Spine / Rhubarb / 中英文常见口型命名自动匹配候选附件到 6 个口型槽位
pub fn auto_match_viseme_attachments(
    mode: LipSyncVisemeMode,
    candidates: &[String],
) -> [Option<String>; 6] {
    let mut mapped: [Option<String>; 6] = Default::default();
    if candidates.is_empty() {
        return mapped;
    }

    let mut used = vec![false; candidates.len()];
    let find_best = |used: &mut [bool], matcher: &dyn Fn(&str) -> i32| -> Option<String> {
        let mut best: Option<(usize, i32)> = None;
        for (idx, name) in candidates.iter().enumerate() {
            if used[idx] {
                continue;
            }
            let score = matcher(&name.to_ascii_lowercase());
            if score > 0 && best.is_none_or(|(_, bs)| score > bs) {
                best = Some((idx, score));
            }
        }
        best.map(|(idx, _)| {
            used[idx] = true;
            candidates[idx].clone()
        })
    };

    // 1. 闭口（优先匹配 close/closed/rest/idle/x/闭/0）
    mapped[LipSyncViseme::Rest.index()] = find_best(&mut used, &|s| {
        if has_token(s, &["close", "closed", "rest", "idle", "shut", "silent", "none"])
            || s.contains("闭")
            || s.contains("合")
            || ends_with_marker(s, &["x", "0"])
        {
            10
        } else {
            0
        }
    });

    match mode {
        LipSyncVisemeMode::Vowel6 => {
            mapped[LipSyncViseme::A.index()] = find_best(&mut used, &|s| {
                if ends_with_marker(s, &["a", "aa", "ah", "d"])
                    || has_token(s, &["open", "wide"])
                    || s.contains("啊")
                    || s.contains("大张")
                {
                    10
                } else {
                    0
                }
            });
            mapped[LipSyncViseme::I.index()] = find_best(&mut used, &|s| {
                if ends_with_marker(s, &["i", "ee", "iy", "c"])
                    || has_token(s, &["smile", "grin"])
                    || s.contains("依")
                    || s.contains("扁")
                {
                    10
                } else {
                    0
                }
            });
            mapped[LipSyncViseme::U.index()] = find_best(&mut used, &|s| {
                if ends_with_marker(s, &["u", "oo", "uw", "w", "f"])
                    || has_token(s, &["pucker"])
                    || s.contains("乌")
                    || s.contains("嘟")
                {
                    10
                } else {
                    0
                }
            });
            mapped[LipSyncViseme::E.index()] = find_best(&mut used, &|s| {
                if ends_with_marker(s, &["e", "eh", "b"])
                    || has_token(s, &["mid", "half"])
                    || s.contains("诶")
                    || s.contains("半")
                {
                    10
                } else {
                    0
                }
            });
            mapped[LipSyncViseme::O.index()] = find_best(&mut used, &|s| {
                if ends_with_marker(s, &["o", "oh", "ow", "h"])
                    || has_token(s, &["round"])
                    || s.contains("哦")
                    || s.contains("圆")
                {
                    10
                } else {
                    0
                }
            });
        }
        LipSyncVisemeMode::Openness4 => {
            mapped[LipSyncViseme::U.index()] = find_best(&mut used, &|s| {
                if has_token(s, &["small", "slight", "low"])
                    || s.contains("微")
                    || s.contains("小")
                    || ends_with_marker(s, &["1", "u", "i"])
                {
                    10
                } else {
                    0
                }
            });
            mapped[LipSyncViseme::E.index()] = find_best(&mut used, &|s| {
                if has_token(s, &["mid", "half", "medium"])
                    || s.contains("半")
                    || s.contains("中")
                    || ends_with_marker(s, &["2", "e", "o"])
                {
                    10
                } else {
                    0
                }
            });
            mapped[LipSyncViseme::A.index()] = find_best(&mut used, &|s| {
                if has_token(s, &["wide", "open", "big", "max"])
                    || s.contains("大")
                    || s.contains("张")
                    || ends_with_marker(s, &["3", "a"])
                {
                    10
                } else {
                    0
                }
            });
        }
    }

    // 兜底：若闭口尚未匹配则使用首个附件，其余按出现顺序补齐未命中的槽位
    if mapped[LipSyncViseme::Rest.index()].is_none()
        && let Some(idx) = used.iter().position(|&u| !u)
    {
        used[idx] = true;
        mapped[LipSyncViseme::Rest.index()] = Some(candidates[idx].clone());
    }
    let slots: &[LipSyncViseme] = match mode {
        LipSyncVisemeMode::Vowel6 => &LipSyncViseme::ALL,
        LipSyncVisemeMode::Openness4 => &LipSyncViseme::OPENNESS_4,
    };
    for &v in slots {
        if mapped[v.index()].is_none()
            && let Some(idx) = used.iter().position(|&u| !u)
        {
            used[idx] = true;
            mapped[v.index()] = Some(candidates[idx].clone());
        }
    }

    mapped
}

fn has_token(lower: &str, keys: &[&str]) -> bool {
    lower
        .split(|c: char| !c.is_alphanumeric())
        .any(|tok| keys.contains(&tok))
}

fn ends_with_marker(lower: &str, markers: &[&str]) -> bool {
    let base = lower
        .rsplit_once('.')
        .map(|(b, _)| b)
        .unwrap_or(lower);
    let last_tok = base
        .rsplit(|c: char| !c.is_alphanumeric())
        .find(|t| !t.is_empty())
        .unwrap_or(base);
    markers.contains(&last_tok)
}

// 合成内置 AIUEO 示范语音 WAV（16kHz 16-bit 单声道，约 2.6 秒，120 BPM 节奏），供零素材测试波形与自动口型
pub fn synthesize_demo_voice_wav() -> Vec<u8> {
    let sr = 16000u32;
    let mut pcm: Vec<f32> = Vec::with_capacity(sr as usize * 3);

    let push_silence = |buf: &mut Vec<f32>, dur: f32| {
        let n = (sr as f32 * dur) as usize;
        buf.resize(buf.len() + n, 0.0);
    };

    // 柔和声门泛音 + 指定共振峰（带淡入淡出包络，听感自然且频谱清晰覆盖 A/I/U/E/O 五元音）
    let push_vowel = |buf: &mut Vec<f32>, dur: f32, f0_start: f32, f0_end: f32, amp: f32, formants: &[(f32, f32)]| {
        let n = (sr as f32 * dur) as usize;
        let fade = (sr as f32 * 0.035).max(1.0);
        let mut phase = 0.0_f32;
        for i in 0..n {
            let frac = i as f32 / n.max(1) as f32;
            let t = i as f32 / sr as f32;
            let f0 = f0_start + (f0_end - f0_start) * frac;
            phase += 2.0 * PI * f0 / sr as f32;
            let env_in = (i as f32 / fade).min(1.0);
            let env_out = ((n.saturating_sub(i)) as f32 / fade).min(1.0);
            let env = env_in * env_out;
            let mut s = phase.sin() * 0.10;
            for &(hz, w) in formants {
                s += (2.0 * PI * hz * t).sin() * w;
            }
            buf.push((s * amp * env).clamp(-0.95, 0.95));
        }
    };

    push_silence(&mut pcm, 0.14);
    // A：强开元音 F1 + 亮度高频，大张口
    push_vowel(&mut pcm, 0.36, 195.0, 185.0, 0.85, &[(760.0, 0.52), (1220.0, 0.24), (1780.0, 0.22)]);
    push_silence(&mut pcm, 0.12);
    // I：低 F1 + 强高频前元音 F2，展唇
    push_vowel(&mut pcm, 0.36, 215.0, 205.0, 0.72, &[(300.0, 0.34), (2320.0, 0.58)]);
    push_silence(&mut pcm, 0.12);
    // U：低 F1 + 低后元音 F2，圆唇聚口
    push_vowel(&mut pcm, 0.36, 185.0, 175.0, 0.68, &[(330.0, 0.56), (820.0, 0.24)]);
    push_silence(&mut pcm, 0.12);
    // E：中高开度 F1 + 强前元音 F2
    push_vowel(&mut pcm, 0.36, 205.0, 195.0, 0.76, &[(620.0, 0.44), (2050.0, 0.50)]);
    push_silence(&mut pcm, 0.12);
    // O：中开口 F1 + 强后圆唇 F2（中等音量避免落入 A）
    push_vowel(&mut pcm, 0.38, 190.0, 172.0, 0.58, &[(580.0, 0.42), (960.0, 0.52)]);
    push_silence(&mut pcm, 0.22);

    crate::audio::encode_mono_wav_16bit(&pcm, sr)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::compute_waveform_peaks;

    fn make_test_audio(sample_rate: u32, samples: Vec<f32>) -> DecodedAudio {
        let duration_sec = samples.len() as f32 / sample_rate as f32;
        let peaks = compute_waveform_peaks(&samples, 128);
        DecodedAudio {
            sample_rate,
            channels: 1,
            duration_sec,
            mono_samples: samples,
            peaks,
        }
    }

    fn push_tone(buf: &mut Vec<f32>, sr: u32, dur_sec: f32, freqs_amps: &[(f32, f32)]) {
        let n = (sr as f32 * dur_sec) as usize;
        for i in 0..n {
            let t = i as f32 / sr as f32;
            let mut s = 0.0_f32;
            for &(hz, amp) in freqs_amps {
                s += (2.0 * PI * hz * t).sin() * amp;
            }
            buf.push(s.clamp(-1.0, 1.0));
        }
    }

    #[test]
    fn silence_stays_rest_and_vowels_produce_distinct_visemes() {
        let sr = 16000;
        let mut pcm = Vec::new();
        // 0.25s 静音 -> 0.30s 元音 A (F1=750Hz, F2=1200Hz) -> 0.30s 元音 I (F1=300Hz, F2=2300Hz) -> 0.30s 静音
        push_tone(&mut pcm, sr, 0.25, &[]);
        push_tone(&mut pcm, sr, 0.30, &[(750.0, 0.65), (1200.0, 0.30)]);
        push_tone(&mut pcm, sr, 0.30, &[(300.0, 0.35), (2300.0, 0.60)]);
        push_tone(&mut pcm, sr, 0.30, &[]);

        let audio = make_test_audio(sr, pcm);
        let res = analyze_audio_lipsync(&audio, LipSyncConfig::default());

        assert!(res.frames.len() >= 30);
        // 开头与结尾静音应保持闭口
        assert_eq!(res.segments.first().unwrap().viseme, LipSyncViseme::Rest);
        assert_eq!(res.segments.last().unwrap().viseme, LipSyncViseme::Rest);

        // 中段应识别出 A 与 I 等非闭口元音，且简化后的包络帧远少于原始总帧数
        let active_visemes: Vec<LipSyncViseme> = res
            .segments
            .iter()
            .map(|s| s.viseme)
            .filter(|&v| v != LipSyncViseme::Rest)
            .collect();
        assert!(active_visemes.contains(&LipSyncViseme::A) || active_visemes.contains(&LipSyncViseme::O));
        assert!(active_visemes.contains(&LipSyncViseme::I) || active_visemes.contains(&LipSyncViseme::E));
        assert!(res.envelope_keys.len() < res.frames.len());
    }

    #[test]
    fn builtin_demo_voice_triggers_all_five_vowels_and_rest() {
        let bytes = synthesize_demo_voice_wav();
        let audio = crate::audio::decode_wav_bytes(&bytes).expect("内置示范 WAV 应可无损解码");
        assert!(audio.duration_sec > 2.2 && audio.duration_sec < 3.2);
        let res = analyze_audio_lipsync(&audio, LipSyncConfig::default());
        let seen: std::collections::HashSet<LipSyncViseme> =
            res.segments.iter().map(|s| s.viseme).collect();
        for expected in [
            LipSyncViseme::Rest,
            LipSyncViseme::A,
            LipSyncViseme::I,
            LipSyncViseme::U,
            LipSyncViseme::E,
            LipSyncViseme::O,
        ] {
            assert!(
                seen.contains(&expected),
                "内置示范语音未触发口型 {:?}，实际分段: {:?}",
                expected,
                res.segments
            );
        }
        assert!(res.envelope_keys.len() >= 6);
    }

    #[test]
    fn auto_match_maps_spine_mouth_attachment_names() {
        let names: Vec<String> = vec![
            "mouth_closed",
            "mouth_A",
            "mouth_I",
            "mouth_U",
            "mouth_E",
            "mouth_O",
        ]
        .into_iter()
        .map(String::from)
        .collect();
        let mapped = auto_match_viseme_attachments(LipSyncVisemeMode::Vowel6, &names);
        assert_eq!(mapped[LipSyncViseme::Rest.index()].as_deref(), Some("mouth_closed"));
        assert_eq!(mapped[LipSyncViseme::A.index()].as_deref(), Some("mouth_A"));
        assert_eq!(mapped[LipSyncViseme::I.index()].as_deref(), Some("mouth_I"));
        assert_eq!(mapped[LipSyncViseme::U.index()].as_deref(), Some("mouth_U"));
        assert_eq!(mapped[LipSyncViseme::E.index()].as_deref(), Some("mouth_E"));
        assert_eq!(mapped[LipSyncViseme::O.index()].as_deref(), Some("mouth_O"));
    }
}
