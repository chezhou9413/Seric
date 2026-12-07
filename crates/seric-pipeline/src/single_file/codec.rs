//单文件工程的条目索引与顺序写入共用同一份磁盘格式。
use super::{BUNDLE_MAGIC, validate_entry_path};
use std::collections::HashSet;
use std::io::{self, BufWriter, Write};
use std::path::Path;

//条目名称和内容都借用原文件，打开大图集时只分配索引。
pub struct Bundle<'a> {
    entries: Vec<(&'a str, &'a [u8])>,
}

impl<'a> Bundle<'a> {
    //逐项校验长度和名称，全部通过后才允许调用者解包。
    pub fn parse(bytes: &'a [u8]) -> Result<Self, String> {
        let mut rest = bytes
            .strip_prefix(BUNDLE_MAGIC)
            .ok_or("不是有效的 Seric 单文件工程格式")?;
        let count = u32::from_le_bytes(take(&mut rest, 4)?.try_into().unwrap()) as usize;
        let mut entries = Vec::with_capacity(count.min(4096));
        let mut seen = HashSet::new();
        for _ in 0..count {
            let name_len = u32::from_le_bytes(take(&mut rest, 4)?.try_into().unwrap()) as usize;
            let name = std::str::from_utf8(take(&mut rest, name_len)?)
                .map_err(|_| "工程容器条目名称不是有效 UTF-8")?;
            validate_entry_path(name)?;
            if !seen.insert(name) {
                return Err(format!("工程容器内条目重复：{name}"));
            }
            let length = u64::from_le_bytes(take(&mut rest, 8)?.try_into().unwrap());
            let len = usize::try_from(length).map_err(|_| format!("工程条目过大：{name}"))?;
            entries.push((name, take(&mut rest, len)?));
        }
        if !rest.is_empty() {
            return Err("工程容器条目之后仍有数据".into());
        }
        Ok(Self { entries })
    }

    //按容器原顺序访问媒体和元数据。
    pub fn entries(&self) -> &[(&'a str, &'a [u8])] {
        &self.entries
    }

    //读取指定名称的载荷，原始字节可供保存时逐字保留。
    pub fn get(&self, name: &str) -> Option<&'a [u8]> {
        self.entries
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, data)| *data)
    }

    //编辑器和命令行均从同一必需条目打开主工程。
    pub fn project_json(&self) -> Result<&'a [u8], String> {
        self.get("project.json")
            .ok_or_else(|| "单文件工程缺少 project.json".into())
    }
}

//同时取得定长字段并前移游标，长度超出文件时返回格式错误。
fn take<'a>(bytes: &mut &'a [u8], len: usize) -> Result<&'a [u8], String> {
    let (field, rest) = bytes
        .split_at_checked(len)
        .ok_or("工程文件的条目数据或元数据被截断")?;
    *bytes = rest;
    Ok(field)
}

//计算容器完整长度并检查计数、路径和名称唯一性。
fn encoded_len(entries: &[(&str, &[u8])]) -> Result<usize, String> {
    u32::try_from(entries.len()).map_err(|_| "工程条目过多")?;
    let mut seen = HashSet::with_capacity(entries.len());
    let mut total = BUNDLE_MAGIC.len() + 4;
    for &(name, data) in entries {
        validate_entry_path(name)?;
        if !seen.insert(name) {
            return Err(format!("工程容器内条目重复：{name}"));
        }
        u32::try_from(name.len()).map_err(|_| "工程条目名称过长")?;
        total = total
            .checked_add(12)
            .and_then(|n| n.checked_add(name.len()))
            .and_then(|n| n.checked_add(data.len()))
            .ok_or("单文件工程过大")?;
    }
    Ok(total)
}

//依次写出头部和条目，媒体直接取自调用者的缓冲区。
fn write_entries(out: &mut impl Write, entries: &[(&str, &[u8])]) -> io::Result<()> {
    out.write_all(BUNDLE_MAGIC)?;
    out.write_all(&(entries.len() as u32).to_le_bytes())?;
    for &(name, data) in entries {
        out.write_all(&(name.len() as u32).to_le_bytes())?;
        out.write_all(name.as_bytes())?;
        out.write_all(&(data.len() as u64).to_le_bytes())?;
        out.write_all(data)?;
    }
    Ok(())
}

//将命名条目编码为可独立传递的内存容器。
pub fn encode_bundle(entries: &[(&str, &[u8])]) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::with_capacity(encoded_len(entries)?);
    write_entries(&mut bytes, entries).map_err(|e| e.to_string())?;
    Ok(bytes)
}

//需要在原文件释放后保存各条目时，返回拥有数据的副本。
pub fn decode_bundle(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    Ok(Bundle::parse(bytes)?
        .entries
        .into_iter()
        .map(|(name, data)| (name.to_owned(), data.to_vec()))
        .collect())
}

//直接写入相邻临时文件，完整刷新后替换原工程。
pub fn write_bundle_atomic(path: &Path, entries: &[(&str, &[u8])]) -> Result<usize, String> {
    let size = encoded_len(entries)?;
    crate::atomic_file::replace_file(path, |file| {
        let mut out = BufWriter::new(file);
        write_entries(&mut out, entries)?;
        out.flush()
    })
    .map_err(|e| format!("写入单文件工程 {} 失败：{e}", path.display()))?;
    Ok(size)
}
