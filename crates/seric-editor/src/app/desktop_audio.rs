//使用 CoreAudio 或 ALSA 播放时间轴混音，设备回调从无锁缓冲区取样。
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, FromSample, SampleFormat, SizedSample, Stream, StreamConfig};
use rtrb::{Consumer, Producer, RingBuffer};
use std::sync::mpsc::{self, Receiver, SyncSender};

const BLOCK: usize = 2048;

pub(super) struct WaveOutput {
    _stream: Stream,
    samples: Producer<i16>,
    errors: Receiver<cpal::StreamError>,
    rate: u32,
    pub cursor: u64,
}

impl WaveOutput {
    //沿用默认设备实际支持的采样率、声道数和样本格式。
    pub fn open(time: f32) -> Result<Self, String> {
        let device = cpal::default_host().default_output_device()
            .ok_or_else(|| "没有可用的音频输出设备".to_owned())?;
        let supported = device.default_output_config().map_err(|e| e.to_string())?;
        let config = supported.config();
        let (samples, reader) = RingBuffer::new(3 * BLOCK);
        let (sender, errors) = mpsc::sync_channel(1);
        let stream = match supported.sample_format() {
            SampleFormat::F32 => stream::<f32>(&device, &config, reader, sender),
            SampleFormat::F64 => stream::<f64>(&device, &config, reader, sender),
            SampleFormat::I8 => stream::<i8>(&device, &config, reader, sender),
            SampleFormat::I16 => stream::<i16>(&device, &config, reader, sender),
            SampleFormat::I24 => stream::<cpal::I24>(&device, &config, reader, sender),
            SampleFormat::I32 => stream::<i32>(&device, &config, reader, sender),
            SampleFormat::I64 => stream::<i64>(&device, &config, reader, sender),
            SampleFormat::U8 => stream::<u8>(&device, &config, reader, sender),
            SampleFormat::U16 => stream::<u16>(&device, &config, reader, sender),
            SampleFormat::U32 => stream::<u32>(&device, &config, reader, sender),
            SampleFormat::U64 => stream::<u64>(&device, &config, reader, sender),
            format => return Err(format!("设备的默认音频格式暂不支持：{format}")),
        }.map_err(|e| format!("打开音频输出失败：{e}"))?;
        stream.play().map_err(|e| format!("启动音频输出失败：{e}"))?;
        Ok(Self { _stream: stream, samples, errors, rate: config.sample_rate,
            cursor: (time * config.sample_rate as f32).round() as u64 })
    }

    //返回设备采样率供时间轴重采样。
    pub fn rate(&self) -> u32 { self.rate }

    //生产端只填写当前可用的缓冲区，不阻塞界面或声音回调。
    pub fn queue(&mut self, end: u64, mut fill: impl FnMut(u64, &mut [i16])) -> Result<(), String> {
        if let Ok(err) = self.errors.try_recv() { return Err(format!("音频设备错误：{err}")); }
        let mut buffer = [0i16; BLOCK];
        let mut free = self.samples.slots();
        while free > 0 && self.cursor < end {
            let n = free.min(BLOCK).min((end - self.cursor) as usize);
            fill(self.cursor, &mut buffer[..n]);
            self.samples.push_entire_slice(&buffer[..n]).expect("单一生产者已预留空间");
            self.cursor += n as u64;
            free -= n;
        }
        Ok(())
    }
}

//将时间轴的单声道样本复制到设备各声道，欠载时输出静音。
fn stream<T: SizedSample + FromSample<i16>>(
    device: &Device, config: &StreamConfig, mut reader: Consumer<i16>,
    errors: SyncSender<cpal::StreamError>,
) -> Result<Stream, cpal::BuildStreamError> {
    let channels = usize::from(config.channels);
    device.build_output_stream(config, move |out: &mut [T], _| {
        for frame in out.chunks_mut(channels) {
            frame.fill(T::from_sample(reader.pop().unwrap_or(0)));
        }
    }, move |e| { let _ = errors.try_send(e); }, None)
}
