//同时传输请求和两路输出，防止插件因管道写满阻塞编辑器。
use std::io::{Read, Write};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

pub(super) const ACTION_TIMEOUT: Duration = Duration::from_secs(15);

//超限时关闭对应管道并报告错误，避免将插件的无限输出积存在内存。
fn read_pipe(reader: impl Read, limit: u64) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    reader
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > limit {
        return Err(format!("插件输出超过 {} MiB", limit / 1_048_576));
    }
    Ok(bytes)
}

//在规定时间内收齐标准输出和错误，超时只终止本次创建的子进程。
pub(super) fn run(
    mut cmd: Command,
    input: Vec<u8>,
    timeout: Duration,
) -> Result<(ExitStatus, Vec<u8>, Vec<u8>), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("启动 {} 失败：{e}", cmd.get_program().to_string_lossy()))?;
    let mut stdin = child.stdin.take().expect("已连接标准输入");
    let stdout = child.stdout.take().expect("已连接标准输出");
    let stderr = child.stderr.take().expect("已连接标准错误");
    let (tx, rx) = mpsc::channel();
    let writer = tx.clone();
    thread::spawn(move || {
        let _ = writer.send((
            0,
            stdin
                .write_all(&input)
                .map(|_| Vec::new())
                .map_err(|e| e.to_string()),
        ));
    });
    let reader = tx.clone();
    thread::spawn(move || {
        let _ = reader.send((1, read_pipe(stdout, 128 << 20)));
    });
    thread::spawn(move || {
        let _ = tx.send((2, read_pipe(stderr, 1 << 20)));
    });
    let deadline = Instant::now() + timeout;
    let collect = || -> Result<_, String> {
        let mut pipes = [Vec::new(), Vec::new(), Vec::new()];
        let mut input_error = None;
        for _ in 0..3 {
            let (i, data) = rx
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .map_err(|_| format!("插件通信超时（{} 秒）", timeout.as_secs()))?;
            match data {
                Ok(bytes) => pipes[i] = bytes,
                Err(e) if i == 0 => input_error = Some(e),
                Err(e) => return Err(e),
            }
        }
        loop {
            if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
                if status.success()
                    && let Some(e) = input_error
                {
                    return Err(format!("发送请求失败：{e}"));
                }
                let [_, out, err] = pipes;
                return Ok((status, out, err));
            }
            if Instant::now() >= deadline {
                return Err(format!("插件执行超时（{} 秒）", timeout.as_secs()));
            }
            thread::sleep(Duration::from_millis(10));
        }
    };
    let result = {
        let mut collect = collect;
        collect()
    };
    if result.is_err() {
        if child.try_wait().map_err(|e| e.to_string())?.is_none() {
            child
                .kill()
                .map_err(|e| format!("终止插件子进程失败：{e}"))?;
        }
        child
            .wait()
            .map_err(|e| format!("回收插件子进程失败：{e}"))?;
    }
    result
}
