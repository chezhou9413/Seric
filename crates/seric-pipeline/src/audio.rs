// 纯 Rust PCM WAV 音频解码器与时间轴波形峰值提取器（支持 8/16/24 位整型与 32 位浮点 WAV）

use std::path::Path;

// 解码后的参考音频波形数据
#[derive(Debug, Clone)]
pub struct DecodedAudio {
    pub sample_rate: u32,
    pub channels: u16,
    pub duration_sec: f32,
    pub mono_samples: Vec<f32>,
    // 预计算的波形包络峰值（每格 0.0..=1.0，便于时间轴高速绘制）
    pub peaks: Vec<f32>,
}

// 从文件路径读取并解码 PCM WAV 音频
pub fn load_wav_audio(path: &Path) -> Result<DecodedAudio, String> {
    let bytes = std::fs::read(path)
        .map_err(|e| format!("读取音频文件 '{}' 失败: {e}", path.display()))?;
    decode_wav_bytes(&bytes)
}

// 解码内存中的 RIFF/WAVE 字节流
pub fn decode_wav_bytes(bytes: &[u8]) -> Result<DecodedAudio, String> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("仅支持标准 RIFF/WAVE (.wav) 音频文件".to_string());
    }

    let mut audio_fmt = 0u16;
    let mut channels = 0u16;
    let mut sample_rate = 0u32;
    let mut bits_per_sample = 0u16;
    let mut pcm_data: Option<&[u8]> = None;

    let mut pos = 12usize;
    while pos + 8 <= bytes.len() {
        let chunk_id = &bytes[pos..pos + 4];
        let chunk_len = u32::from_le_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]) as usize;
        pos += 8;
        if pos + chunk_len > bytes.len() {
            break;
        }
        let body = &bytes[pos..pos + chunk_len];
        if chunk_id == b"fmt " && body.len() >= 16 {
            audio_fmt = u16::from_le_bytes([body[0], body[1]]);
            channels = u16::from_le_bytes([body[2], body[3]]);
            sample_rate = u32::from_le_bytes([body[4], body[5], body[6], body[7]]);
            bits_per_sample = u16::from_le_bytes([body[14], body[15]]);
        } else if chunk_id == b"data" {
            pcm_data = Some(body);
        }
        // RIFF 块长度按偶数字节对齐
        pos += chunk_len + (chunk_len & 1);
    }

    let data = pcm_data.ok_or_else(|| "WAV 文件中缺少 data 音频数据块".to_string())?;
    if channels == 0 || sample_rate == 0 {
        return Err("WAV 文件头缺少有效的采样率或声道数".to_string());
    }

    let bytes_per_sample = (bits_per_sample / 8) as usize;
    if bytes_per_sample == 0 {
        return Err(format!("不支持的 WAV 位深: {bits_per_sample}"));
    }
    let frame_stride = bytes_per_sample * channels as usize;
    let frame_count = data.len() / frame_stride;
    let mut mono = Vec::with_capacity(frame_count);

    for f in 0..frame_count {
        let base = f * frame_stride;
        let mut sum = 0.0_f32;
        for ch in 0..channels as usize {
            let off = base + ch * bytes_per_sample;
            let sample = match (audio_fmt, bits_per_sample) {
                (1, 8) => (data[off] as f32 - 128.0) / 128.0,
                (1, 16) => i16::from_le_bytes([data[off], data[off + 1]]) as f32 / 32768.0,
                (1, 24) => {
                    let raw = (data[off] as i32)
                        | ((data[off + 1] as i32) << 8)
                        | ((data[off + 2] as i8 as i32) << 16);
                    raw as f32 / 8_388_608.0
                }
                (3, 32) => f32::from_le_bytes([
                    data[off],
                    data[off + 1],
                    data[off + 2],
                    data[off + 3],
                ])
                .clamp(-1.0, 1.0),
                _ => {
                    return Err(format!(
                        "不支持的 WAV 编码格式（format={audio_fmt}, bits={bits_per_sample}），请转换为 PCM 16-bit WAV"
                    ));
                }
            };
            sum += sample;
        }
        mono.push((sum / channels as f32).clamp(-1.0, 1.0));
    }

    let duration_sec = frame_count as f32 / sample_rate as f32;
    let peaks = compute_waveform_peaks(&mono, 512);
    Ok(DecodedAudio {
        sample_rate,
        channels,
        duration_sec,
        mono_samples: mono,
        peaks,
    })
}

// 按指定槽位数汇总单声道采样的绝对峰值包络
pub fn compute_waveform_peaks(samples: &[f32], buckets: usize) -> Vec<f32> {
    if samples.is_empty() || buckets == 0 {
        return Vec::new();
    }
    let count = buckets.min(samples.len());
    let mut peaks = Vec::with_capacity(count);
    for i in 0..count {
        let s = i * samples.len() / count;
        let e = ((i + 1) * samples.len() / count).max(s + 1).min(samples.len());
        let mut mx = 0.0_f32;
        for &v in &samples[s..e] {
            mx = mx.max(v.abs());
        }
        peaks.push(mx.clamp(0.0, 1.0));
    }
    peaks
}

// 将单声道浮点采样编码为 16-bit PCM WAV（便于生成测试音频或导出参考节拍轨）
pub fn encode_mono_wav_16bit(samples: &[f32], sample_rate: u32) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let riff_size = 36 + data_bytes;
    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples {
        let v = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_pcm_encode_decode_and_peaks() {
        let sr = 8000u32;
        let samples: Vec<f32> = (0..4000)
            .map(|i| ((i as f32 / sr as f32) * 440.0 * std::f32::consts::TAU).sin() * 0.75)
            .collect();
        let bytes = encode_mono_wav_16bit(&samples, sr);
        let decoded = decode_wav_bytes(&bytes).unwrap();
        assert_eq!(decoded.sample_rate, sr);
        assert_eq!(decoded.channels, 1);
        assert!((decoded.duration_sec - 0.5).abs() < 0.01);
        assert!(!decoded.peaks.is_empty());
        assert!(decoded.peaks.iter().copied().fold(0.0_f32, f32::max) > 0.7);
    }
}
