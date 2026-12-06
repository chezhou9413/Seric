//先在目标旁完整写入临时文件，再一次替换原文件。
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

//创建相邻文件以保证重命名在同一文件系统内完成。
pub(crate) fn replace_file(
    path: &Path,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> io::Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let (temp, mut file) = loop {
        let name = format!(
            ".seric-{}-{}.tmp",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let temp = path.with_file_name(name);
        match OpenOptions::new().write(true).create_new(true).open(&temp) {
            Ok(file) => break (temp, file),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    };
    let written = write(&mut file).and_then(|()| file.sync_all());
    drop(file);
    let result = written.and_then(|()| fs::rename(&temp, path));
    if let Err(error) = result {
        fs::remove_file(&temp).map_err(|cleanup| {
            io::Error::other(format!("{error}；清理 {} 失败：{cleanup}", temp.display()))
        })?;
        return Err(error);
    }
    Ok(())
}

//工程、运行时数据和配置使用相同的完整写入保证。
pub fn write_file_atomic(path: impl AsRef<Path>, bytes: impl AsRef<[u8]>) -> io::Result<()> {
    replace_file(path.as_ref(), |file| file.write_all(bytes.as_ref()))
}

#[cfg(test)]
mod tests {
    use super::*;

    //写入中途失败时仍能读到完整的原文件。
    #[test]
    fn partial_write_preserves_the_previous_file() {
        let path = std::env::temp_dir().join(format!(
            "seric-atomic-test-{}-{}.bin",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        write_file_atomic(&path, b"original").unwrap();
        let result = replace_file(&path, |file| {
            file.write_all(b"incomplete")?;
            Err(io::Error::other("空间不足"))
        });
        assert!(result.is_err());
        assert_eq!(fs::read(&path).unwrap(), b"original");
        write_file_atomic(&path, b"complete").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"complete");
        fs::remove_file(path).unwrap();
    }
}
