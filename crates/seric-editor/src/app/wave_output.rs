//复用三块 PCM 缓冲区，音频驱动归还缓冲区后再填入下一段。
use std::{mem::size_of, ptr};
use windows_sys::Win32::Media::Audio::*;

pub(super) const RATE: u32 = 48_000;
const BLOCK: usize = 2048;

//头部与样本留在独立堆内存中，设备持有的指针在播放期间保持有效。
struct Block {
    header: Box<WAVEHDR>,
    samples: Box<[i16; BLOCK]>,
    prepared: bool,
}

//时间轴所在的界面线程独占设备。正在播放的三段音频共约 128 毫秒。
pub(super) struct WaveOutput {
    device: HWAVEOUT,
    blocks: [Block; 3],
    next: usize,
    pub cursor: u64,
}

impl WaveOutput {
    //按设备原生支持的 PCM 格式打开默认输出。
    pub fn open(time: f32) -> Result<Self, String> {
        let format = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: 1,
            nSamplesPerSec: RATE,
            nAvgBytesPerSec: RATE * 2,
            nBlockAlign: 2,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let mut device = ptr::null_mut();
        check(unsafe { waveOutOpen(&mut device, WAVE_MAPPER, &format, 0, 0, CALLBACK_NULL) })?;
        Ok(Self {
            device,
            next: 0,
            cursor: (time * RATE as f32).round() as u64,
            blocks: std::array::from_fn(|_| Block {
                header: Box::default(),
                samples: Box::new([0; BLOCK]),
                prepared: false,
            }),
        })
    }

    //返回当前输出流使用的采样率。
    pub fn rate(&self) -> u32 { RATE }

    //未播放的缓冲依次接到队尾；已排队的内容不再改写。
    pub fn queue(&mut self, end: u64, mut fill: impl FnMut(u64, &mut [i16])) -> Result<(), String> {
        let len = size_of::<WAVEHDR>() as u32;
        for _ in 0..self.blocks.len() {
            if self.cursor >= end {
                break;
            }
            let block = &mut self.blocks[self.next];
            if block.prepared {
                let status =
                    unsafe { waveOutUnprepareHeader(self.device, &mut *block.header, len) };
                if status == WAVERR_STILLPLAYING {
                    break;
                }
                check(status)?;
                block.prepared = false;
            }
            let n = (end - self.cursor).min(BLOCK as u64) as usize;
            fill(self.cursor, &mut block.samples[..n]);
            *block.header = WAVEHDR {
                lpData: block.samples.as_mut_ptr().cast(),
                dwBufferLength: (n * 2) as u32,
                ..Default::default()
            };
            check(unsafe { waveOutPrepareHeader(self.device, &mut *block.header, len) })?;
            block.prepared = true;
            check(unsafe { waveOutWrite(self.device, &mut *block.header, len) })?;
            self.cursor += n as u64;
            self.next = (self.next + 1) % self.blocks.len();
        }
        Ok(())
    }
}

//停止时先收回全部音频缓冲，再释放设备与内存。
impl Drop for WaveOutput {
    fn drop(&mut self) {
        unsafe {
            waveOutReset(self.device);
            for block in &mut self.blocks {
                if block.prepared {
                    waveOutUnprepareHeader(
                        self.device,
                        &mut *block.header,
                        size_of::<WAVEHDR>() as u32,
                    );
                }
            }
            waveOutClose(self.device);
        }
    }
}

//系统驱动的错误文字随操作结果返回界面。
fn check(status: u32) -> Result<(), String> {
    if status == 0 {
        return Ok(());
    }
    let mut msg = [0u16; 256];
    unsafe {
        waveOutGetErrorTextW(status, msg.as_mut_ptr(), msg.len() as u32);
    }
    let n = msg.iter().position(|&c| c == 0).unwrap_or(msg.len());
    Err(format!(
        "音频设备错误 {status}：{}",
        String::from_utf16_lossy(&msg[..n])
    ))
}
