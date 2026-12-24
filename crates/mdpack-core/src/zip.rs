//! Minimal, defensive ZIP reader/writer for MDZip archives.
//!
//! Only STORE (0) and DEFLATE (8) are accepted, encryption/ZIP64/special files are
//! rejected, and every declared size is validated against hard limits before a
//! decompression buffer is allocated.

use std::io::{Read, Write};
use std::ops::Range;
use std::sync::Arc;

use flate2::Compression;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;

use crate::error::{CoreError, Result};
use crate::{i18n::tr, tr_format};

const SIG_LOCAL: u32 = 0x0403_4b50;
const SIG_CENTRAL: u32 = 0x0201_4b50;
const SIG_EOCD: u32 = 0x0605_4b50;

pub const DEFAULT_MAX_ENTRIES: usize = 4096;
pub const DEFAULT_MAX_ENTRY_SIZE: u64 = 512 * 1024 * 1024;
pub const DEFAULT_MAX_TOTAL_SIZE: u64 = 1024 * 1024 * 1024;
pub const DEFAULT_MAX_RATIO: u64 = 300;

#[derive(Clone, Debug)]
pub struct ZipEntryMeta {
    pub name: String,
    pub is_dir: bool,
    pub method: u16,
    pub flags: u16,
    pub crc32: u32,
    pub compressed_size: u64,
    pub uncompressed_size: u64,
    pub mod_time: u16,
    pub mod_date: u16,
    pub internal_attrs: u16,
    pub external_attrs: u32,
    pub comment: Vec<u8>,
    pub local_header_offset: usize,
    pub data_start: usize,
    pub compressed_range: Range<usize>,
}

pub struct ZipArchive {
    data: Arc<Vec<u8>>,
    entries: Vec<ZipEntryMeta>,
}

fn u16_at(data: &[u8], off: usize) -> Result<u16> {
    let b = data.get(off..off + 2).ok_or_else(|| CoreError::Zip(tr("数据截断（u16）", "Truncated data (u16)").into()))?;
    Ok(u16::from_le_bytes([b[0], b[1]]))
}

fn u32_at(data: &[u8], off: usize) -> Result<u32> {
    let b = data.get(off..off + 4).ok_or_else(|| CoreError::Zip(tr("数据截断（u32）", "Truncated data (u32)").into()))?;
    Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn push_u16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn push_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

impl ZipArchive {
    pub fn open_bytes(data: Arc<Vec<u8>>) -> Result<Self> {
        if data.len() < 22 {
            return Err(CoreError::Zip(tr("文件过小，不是有效 ZIP", "The file is too small to be a ZIP archive").into()));
        }
        let search_start = data.len().saturating_sub(22 + 65535);
        let mut eocd = None;
        for pos in (search_start..=data.len() - 22).rev() {
            if u32_at(&data, pos).ok() == Some(SIG_EOCD) {
                let comment_len = u16_at(&data, pos + 20)? as usize;
                if pos + 22 + comment_len == data.len() {
                    eocd = Some(pos);
                    break;
                }
            }
        }
        let eocd = eocd.ok_or_else(|| CoreError::Zip(tr("找不到 ZIP 中央目录结尾", "End of ZIP central directory not found").into()))?;
        let disk = u16_at(&data, eocd + 4)?;
        let cd_disk = u16_at(&data, eocd + 6)?;
        let entries_disk = u16_at(&data, eocd + 8)?;
        let entries_total = u16_at(&data, eocd + 10)?;
        let cd_size = u32_at(&data, eocd + 12)? as usize;
        let cd_offset = u32_at(&data, eocd + 16)? as usize;
        if disk != 0 || cd_disk != 0 || entries_disk != entries_total {
            return Err(CoreError::Zip(tr("不支持分卷 ZIP", "Split ZIP archives are not supported").into()));
        }
        if entries_total == 0xffff || cd_size == 0xffff_ffff || cd_offset == 0xffff_ffff {
            return Err(CoreError::Zip(tr("不支持 ZIP64（除非字段无法表示）", "ZIP64 archives are not supported").into()));
        }
        let total = entries_total as usize;
        if total > DEFAULT_MAX_ENTRIES {
            return Err(CoreError::Limit(tr_format!("条目数 {total} 超过上限 {DEFAULT_MAX_ENTRIES}", "Entry count {total} exceeds the limit of {DEFAULT_MAX_ENTRIES}")));
        }
        let cd_end = cd_offset
            .checked_add(cd_size)
            .ok_or_else(|| CoreError::Zip(tr("中央目录偏移溢出", "Central directory offset overflow").into()))?;
        if cd_end > eocd || cd_offset < 22 && cd_size > 0 && cd_offset != 0 {
            return Err(CoreError::Zip(tr("中央目录范围无效", "Invalid central directory range").into()));
        }

        let mut entries = Vec::with_capacity(total);
        let mut cursor = cd_offset;
        let mut total_uncompressed: u64 = 0;
        for i in 0..total {
            if u32_at(&data, cursor)? != SIG_CENTRAL {
                return Err(CoreError::Zip(tr_format!("第 {} 个中央目录项签名无效", "Invalid signature in central directory entry {}", i + 1)));
            }
            let fixed = data.get(cursor..cursor + 46).ok_or_else(|| CoreError::Zip(tr("中央目录项截断", "Truncated central directory entry").into()))?;
            let _version_made = u16::from_le_bytes([fixed[4], fixed[5]]);
            let flags = u16::from_le_bytes([fixed[8], fixed[9]]);
            let method = u16::from_le_bytes([fixed[10], fixed[11]]);
            let mod_time = u16::from_le_bytes([fixed[12], fixed[13]]);
            let mod_date = u16::from_le_bytes([fixed[14], fixed[15]]);
            let crc32 = u32::from_le_bytes([fixed[16], fixed[17], fixed[18], fixed[19]]);
            let compressed_size = u32::from_le_bytes([fixed[20], fixed[21], fixed[22], fixed[23]]) as u64;
            let uncompressed_size = u32::from_le_bytes([fixed[24], fixed[25], fixed[26], fixed[27]]) as u64;
            let name_len = u16::from_le_bytes([fixed[28], fixed[29]]) as usize;
            let extra_len = u16::from_le_bytes([fixed[30], fixed[31]]) as usize;
            let comment_len = u16::from_le_bytes([fixed[32], fixed[33]]) as usize;
            let disk_start = u16::from_le_bytes([fixed[34], fixed[35]]);
            let internal_attrs = u16::from_le_bytes([fixed[36], fixed[37]]);
            let external_attrs = u32::from_le_bytes([fixed[38], fixed[39], fixed[40], fixed[41]]);
            let local_offset = u32::from_le_bytes([fixed[42], fixed[43], fixed[44], fixed[45]]);
            if flags & 0x0001 != 0 || flags & 0x0040 != 0 || flags & 0x2000 != 0 || method == 99 {
                return Err(CoreError::Zip(tr("不支持加密 ZIP 条目", "Encrypted ZIP entries are not supported").into()));
            }
            if method != 0 && method != 8 {
                return Err(CoreError::Zip(tr_format!("不支持的压缩方法 {method}（仅允许 STORE / DEFLATE）", "Unsupported compression method {method}. Use STORE or DEFLATE.")));
            }
            if compressed_size == 0xffff_ffff || uncompressed_size == 0xffff_ffff || local_offset == 0xffff_ffff {
                return Err(CoreError::Zip(tr("不支持 ZIP64 条目", "ZIP64 entries are not supported").into()));
            }
            if disk_start != 0 {
                return Err(CoreError::Zip(tr("不支持多卷条目", "Multi-volume entries are not supported").into()));
            }
            let name_start = cursor + 46;
            let name_end = name_start
                .checked_add(name_len)
                .ok_or_else(|| CoreError::Zip(tr("文件名长度溢出", "File name length overflow").into()))?;
            let extra_end = name_end
                .checked_add(extra_len)
                .ok_or_else(|| CoreError::Zip(tr("扩展字段长度溢出", "Extra field length overflow").into()))?;
            let comment_end = extra_end
                .checked_add(comment_len)
                .ok_or_else(|| CoreError::Zip(tr("注释长度溢出", "Comment length overflow").into()))?;
            if comment_end > cd_end || comment_end > eocd {
                return Err(CoreError::Zip(tr("中央目录项越界", "Central directory entry out of bounds").into()));
            }
            let name = std::str::from_utf8(&data[name_start..name_end])
                .map_err(|_| CoreError::Zip(tr("条目名不是有效 UTF-8", "Entry name is not valid UTF-8").into()))?
                .to_string();
            if name.is_empty() {
                return Err(CoreError::Zip(tr("条目名为空", "Empty entry name").into()));
            }
            let comment = data[extra_end..comment_end].to_vec();
            let is_dir = name.ends_with('/');

            // Unix symlink / special-file detection. Version-made-by upper byte 3 = Unix.
            let made_by = u16::from_le_bytes([fixed[4], fixed[5]]);
            if (made_by >> 8) == 3 || (external_attrs >> 16) != 0 {
                let mode = external_attrs >> 16;
                let file_type = mode & 0o170000;
                if file_type != 0 && file_type != 0o100000 && file_type != 0o040000 {
                    return Err(CoreError::Zip(tr_format!("不允许的条目类型：{name}", "Disallowed entry type — {name}")));
                }
                if is_dir && file_type == 0o100000 {
                    return Err(CoreError::Zip(tr_format!("目录条目带普通文件类型：{name}", "Directory marked as a regular file — {name}")));
                }
            }

            if uncompressed_size > DEFAULT_MAX_ENTRY_SIZE {
                return Err(CoreError::Limit(tr_format!("条目 {name} 声明大小超过上限", "The declared size of {name} exceeds the limit")));
            }
            total_uncompressed = total_uncompressed
                .checked_add(uncompressed_size)
                .ok_or_else(|| CoreError::Limit(tr("解压总大小溢出", "Total uncompressed size overflow").into()))?;
            if total_uncompressed > DEFAULT_MAX_TOTAL_SIZE {
                return Err(CoreError::Limit(tr("解压总大小超过 1 GiB 上限", "Total uncompressed size exceeds 1 GiB").into()));
            }
            if compressed_size > 0 && uncompressed_size > 4 * 1024 * 1024 {
                let ratio = uncompressed_size / compressed_size.max(1);
                if ratio > DEFAULT_MAX_RATIO {
                    return Err(CoreError::Limit(tr_format!(
                        "条目 {name} 压缩比 {ratio}:1 超过安全上限 {DEFAULT_MAX_RATIO}:1（疑似压缩炸弹）", "Compression ratio {ratio}:1 for {name} exceeds the safety limit of {DEFAULT_MAX_RATIO}:1"
                    )));
                }
            }

            let local_offset = local_offset as usize;
            if u32_at(&data, local_offset)? != SIG_LOCAL {
                return Err(CoreError::Zip(tr_format!("条目 {name} 的本地文件头签名无效", "Invalid local file header signature for {name}")));
            }
            let local_name_len = u16_at(&data, local_offset + 26)? as usize;
            let local_extra_len = u16_at(&data, local_offset + 28)? as usize;
            let data_start = local_offset
                .checked_add(30)
                .and_then(|v| v.checked_add(local_name_len))
                .and_then(|v| v.checked_add(local_extra_len))
                .ok_or_else(|| CoreError::Zip(tr("本地文件头偏移溢出", "Local header offset overflow").into()))?;
            let data_end = data_start
                .checked_add(compressed_size as usize)
                .ok_or_else(|| CoreError::Zip(tr("压缩数据长度溢出", "Compressed data length overflow").into()))?;
            if data_end > data.len() {
                return Err(CoreError::Zip(tr_format!("条目 {name} 的压缩数据越界", "Compressed data for {name} extends beyond the archive")));
            }
            if is_dir && (compressed_size != 0 || uncompressed_size != 0) {
                return Err(CoreError::Zip(tr_format!("目录条目包含数据：{name}", "Directory entry contains data — {name}")));
            }
            entries.push(ZipEntryMeta {
                name,
                is_dir,
                method,
                flags,
                crc32,
                compressed_size,
                uncompressed_size,
                mod_time,
                mod_date,
                internal_attrs,
                external_attrs,
                comment,
                local_header_offset: local_offset,
                data_start,
                compressed_range: data_start..data_end,
            });
            cursor = comment_end;
        }
        if cursor > cd_end {
            return Err(CoreError::Zip(tr("中央目录越界", "Central directory out of bounds").into()));
        }
        Ok(Self { data, entries })
    }

    pub fn entries(&self) -> &[ZipEntryMeta] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn data(&self) -> &Arc<Vec<u8>> {
        &self.data
    }

    pub fn compressed_bytes(&self, idx: usize) -> Result<&[u8]> {
        let entry = self.entries.get(idx).ok_or_else(|| CoreError::NotFound(tr("ZIP 条目", "ZIP entry").into()))?;
        self.data
            .get(entry.compressed_range.clone())
            .ok_or_else(|| CoreError::Zip(tr("压缩数据范围无效", "Invalid compressed data range").into()))
    }

    pub fn read_entry(&self, idx: usize) -> Result<Vec<u8>> {
        let entry = self.entries.get(idx).ok_or_else(|| CoreError::NotFound(tr("ZIP 条目", "ZIP entry").into()))?;
        if entry.is_dir {
            return Ok(Vec::new());
        }
        if entry.uncompressed_size > DEFAULT_MAX_ENTRY_SIZE {
            return Err(CoreError::Limit(tr_format!("条目 {} 解压超过上限", "Uncompressed entry {} exceeds the limit", entry.name)));
        }
        let compressed = self.compressed_bytes(idx)?;
        let out = match entry.method {
            0 => {
                if compressed.len() as u64 != entry.uncompressed_size {
                    return Err(CoreError::Zip(tr_format!("STORE 条目 {} 大小不一致", "Size mismatch for STORE entry {}", entry.name)));
                }
                compressed.to_vec()
            }
            8 => {
                let mut decoder = DeflateDecoder::new(compressed).take(entry.uncompressed_size.saturating_add(1));
                let mut out = Vec::with_capacity(entry.uncompressed_size.min(16 * 1024 * 1024) as usize);
                decoder
                    .read_to_end(&mut out)
                    .map_err(|err| CoreError::Zip(tr_format!("条目 {} 解压失败：{err}", "Could not extract entry {}. {err}", entry.name)))?;
                if out.len() as u64 != entry.uncompressed_size {
                    return Err(CoreError::Zip(tr_format!(
                        "条目 {} 解压后大小 {} 与声明 {} 不一致", "Uncompressed size of {} is {}, expected {}",
                        entry.name,
                        out.len(),
                        entry.uncompressed_size
                    )));
                }
                out
            }
            m => return Err(CoreError::Zip(tr_format!("不支持的压缩方法 {m}", "Unsupported compression method {m}"))),
        };
        let actual_crc = crc32fast::hash(&out);
        if actual_crc != entry.crc32 {
            return Err(CoreError::Zip(tr_format!(
                "条目 {} CRC 校验失败（期望 {:08x}，实际 {:08x}）", "CRC check failed for {} (expected {:08x}, got {:08x})",
                entry.name, entry.crc32, actual_crc
            )));
        }
        Ok(out)
    }
}

#[derive(Clone)]
pub struct ZipWriteMeta {
    pub name: String,
    pub method: u16,
    pub mod_time: u16,
    pub mod_date: u16,
    pub internal_attrs: u16,
    pub external_attrs: u32,
    pub comment: Vec<u8>,
    pub crc32: u32,
    pub uncompressed_size: u64,
}

struct CentralRecord {
    meta: ZipWriteMeta,
    flags: u16,
    compressed_size: u64,
    local_header_offset: u32,
}

pub struct ZipWriter<W: Write> {
    out: W,
    offset: u64,
    records: Vec<CentralRecord>,
}

impl<W: Write> ZipWriter<W> {
    pub fn new(out: W) -> Self {
        Self { out, offset: 0, records: Vec::new() }
    }

    fn write_all(&mut self, bytes: &[u8]) -> Result<()> {
        self.out.write_all(bytes)?;
        self.offset = self
            .offset
            .checked_add(bytes.len() as u64)
            .ok_or_else(|| CoreError::Limit(tr("ZIP 输出超过可表示范围", "ZIP output exceeds the supported range").into()))?;
        Ok(())
    }

    pub fn add_entry(&mut self, meta: ZipWriteMeta, compressed: &[u8]) -> Result<()> {
        if self.records.len() >= DEFAULT_MAX_ENTRIES {
            return Err(CoreError::Limit(tr("条目数超过上限", "Too many entries").into()));
        }
        if meta.method != 0 && meta.method != 8 {
            return Err(CoreError::Zip(tr("写出时只允许 STORE/DEFLATE", "Only STORE and DEFLATE can be written").into()));
        }
        let compressed_size = compressed.len() as u64;
        if compressed_size > u32::MAX as u64 || meta.uncompressed_size > u32::MAX as u64 {
            return Err(CoreError::Unsupported(tr("条目超过 4 GiB，需要 ZIP64（MVP 不支持）", "Entry exceeds 4 GiB and requires ZIP64").into()));
        }
        if meta.uncompressed_size > DEFAULT_MAX_ENTRY_SIZE {
            return Err(CoreError::Limit(tr("条目超过写出上限", "Entry exceeds the write limit").into()));
        }
        let local_offset = u32::try_from(self.offset)
            .map_err(|_| CoreError::Unsupported(tr("归档超过 4 GiB，需要 ZIP64（MVP 不支持）", "Archive exceeds 4 GiB and requires ZIP64").into()))?;
        let name_bytes = meta.name.as_bytes();
        if name_bytes.len() > u16::MAX as usize || meta.comment.len() > u16::MAX as usize {
            return Err(CoreError::Zip(tr("文件名或注释过长", "File name or comment too long").into()));
        }
        let flags = 0x0800u16; // UTF-8 name and comment
        let mut header = Vec::with_capacity(30 + name_bytes.len());
        push_u32(&mut header, SIG_LOCAL);
        push_u16(&mut header, 20);
        push_u16(&mut header, flags);
        push_u16(&mut header, meta.method);
        push_u16(&mut header, meta.mod_time);
        push_u16(&mut header, meta.mod_date);
        push_u32(&mut header, meta.crc32);
        push_u32(&mut header, compressed_size as u32);
        push_u32(&mut header, meta.uncompressed_size as u32);
        push_u16(&mut header, name_bytes.len() as u16);
        push_u16(&mut header, 0);
        header.extend_from_slice(name_bytes);
        self.write_all(&header)?;
        self.write_all(compressed)?;
        self.records.push(CentralRecord {
            meta,
            flags,
            compressed_size,
            local_header_offset: local_offset,
        });
        Ok(())
    }

    pub fn finish(mut self) -> Result<W> {
        let cd_offset = u32::try_from(self.offset)
            .map_err(|_| CoreError::Unsupported(tr("归档超过 4 GiB，需要 ZIP64（MVP 不支持）", "Archive exceeds 4 GiB and requires ZIP64").into()))?;
        let mut cd = Vec::new();
        for rec in &self.records {
            let name = rec.meta.name.as_bytes();
            push_u32(&mut cd, SIG_CENTRAL);
            push_u16(&mut cd, 0x0014); // made by MS-DOS 2.0: avoid implying Unix mode bits
            push_u16(&mut cd, 20);
            push_u16(&mut cd, rec.flags);
            push_u16(&mut cd, rec.meta.method);
            push_u16(&mut cd, rec.meta.mod_time);
            push_u16(&mut cd, rec.meta.mod_date);
            push_u32(&mut cd, rec.meta.crc32);
            push_u32(&mut cd, rec.compressed_size as u32);
            push_u32(&mut cd, rec.meta.uncompressed_size as u32);
            push_u16(&mut cd, name.len() as u16);
            push_u16(&mut cd, 0);
            push_u16(&mut cd, rec.meta.comment.len() as u16);
            push_u16(&mut cd, 0);
            push_u16(&mut cd, rec.meta.internal_attrs);
            push_u32(&mut cd, rec.meta.external_attrs);
            push_u32(&mut cd, rec.local_header_offset);
            cd.extend_from_slice(name);
            cd.extend_from_slice(&rec.meta.comment);
        }
        let cd_size = u32::try_from(cd.len()).map_err(|_| CoreError::Limit(tr("中央目录过大", "Central directory too large").into()))?;
        self.write_all(&cd)?;
        let count = u16::try_from(self.records.len()).map_err(|_| CoreError::Limit(tr("条目数超过 ZIP 限制", "Entry count exceeds the ZIP limit").into()))?;
        let mut eocd = Vec::with_capacity(22);
        push_u32(&mut eocd, SIG_EOCD);
        push_u16(&mut eocd, 0);
        push_u16(&mut eocd, 0);
        push_u16(&mut eocd, count);
        push_u16(&mut eocd, count);
        push_u32(&mut eocd, cd_size);
        push_u32(&mut eocd, cd_offset);
        push_u16(&mut eocd, 0);
        self.write_all(&eocd)?;
        self.out.flush()?;
        Ok(self.out)
    }
}

pub fn compress_entry(data: &[u8], compressible: bool) -> Result<(u16, u32, Vec<u8>)> {
    let crc = crc32fast::hash(data);
    if compressible && data.len() > 32 {
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::new(6));
        encoder.write_all(data)?;
        let deflated = encoder.finish()?;
        if deflated.len() < data.len() {
            return Ok((8, crc, deflated));
        }
    }
    Ok((0, crc, data.to_vec()))
}
