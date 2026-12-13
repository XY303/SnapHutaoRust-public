//! 同卷暂存、备份以及中断后的文件恢复。

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::backend::core::{AppError, AppResult};

const WORK_NAME: &str = ".snap-hutao-conversion";

pub(super) struct ConversionFiles<'a> {
    pub root: &'a Path,
    pub work: PathBuf,
    journal: PathBuf,
    _lock: File,
}

impl<'a> ConversionFiles<'a> {
    pub fn open(root: &'a Path) -> AppResult<Self> {
        let work = checked_path(root, Path::new(WORK_NAME))?;
        fs::create_dir_all(&work)?;
        let lock_path = checked_path(root, &Path::new(WORK_NAME).join("lock"))?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(lock_path)?;
        lock.try_lock()
            .map_err(|error| AppError::internal(format!("无法锁定游戏目录以进行转换：{error}")))?;
        let journal = checked_path(root, &Path::new(WORK_NAME).join("pending.jsonl"))?;
        let files = Self {
            root,
            work,
            journal,
            _lock: lock,
        };
        files.recover()?;
        files.cleanup_preparation()?;
        Ok(files)
    }

    fn cleanup_preparation(&self) -> AppResult<()> {
        for entry in fs::read_dir(&self.work)? {
            let entry = entry?;
            if entry
                .file_name()
                .to_string_lossy()
                .starts_with("preparing-")
                && entry.file_type()?.is_dir()
            {
                let path = entry.path();
                if let Err(error) = fs::remove_dir_all(&path) {
                    return Err(AppError::internal(format!(
                        "无法清理转换暂存目录 {}：{error}",
                        path.display()
                    )));
                }
            }
        }
        Ok(())
    }

    pub fn backup_directories(&self) -> AppResult<Vec<PathBuf>> {
        let work = self
            .work
            .strip_prefix(self.root)
            .expect("转换目录位于游戏目录内");
        let backups = work.join("backups");
        let absolute = checked_path(self.root, &backups)?;
        let entries = match fs::read_dir(absolute) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error.into()),
        };
        let mut dirs = Vec::new();
        for entry in entries {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                dirs.push((
                    entry.metadata()?.modified()?,
                    backups.join(entry.file_name()),
                ));
            }
        }
        dirs.sort_unstable_by(|a, b| b.0.cmp(&a.0));
        Ok(dirs.into_iter().map(|(_, path)| path).collect())
    }

    pub fn pending(root: &Path) -> AppResult<bool> {
        Ok(metadata(&checked_path(
            root,
            &Path::new(WORK_NAME).join("pending.jsonl"),
        )?)?
        .is_some())
    }

    pub fn needs_recovery(&self) -> bool {
        self.journal.exists()
    }

    fn recover(&self) -> AppResult<()> {
        let raw = match fs::read(&self.journal) {
            Ok(raw) => raw,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error.into()),
        };
        // 只有完整并同步到磁盘的记录才可能已执行。
        let mut records = raw
            .split_inclusive(|&byte| byte == b'\n')
            .filter(|line| line.ends_with(b"\n"))
            .map(serde_json::from_slice::<Rename>)
            .collect::<Result<Vec<_>, _>>()?;
        if records.last().is_some_and(|record| record.committed) {
            fs::remove_file(&self.journal)?;
            return Ok(());
        }
        // 每恢复一步就丢弃该条记录。再次中断时，剩余步骤仍可按逆序恢复。
        let journal = OpenOptions::new().write(true).open(&self.journal)?;
        let mut end = raw
            .iter()
            .rposition(|&b| b == b'\n')
            .map_or(0, |offset| offset + 1);
        while let Some(record) = records.pop() {
            let from = checked_path(self.root, &record.from)?;
            let to = checked_path(self.root, &record.to)?;
            match (metadata(&from)?.is_some(), metadata(&to)?.is_some()) {
                (false, true) => fs::rename(to, from)?,
                (true, false) => {}
                _ => {
                    return Err(AppError::internal(format!(
                        "无法恢复转换文件 {}，记录位于 {}",
                        from.display(),
                        self.journal.display()
                    )));
                }
            }
            end = raw[..end - 1]
                .iter()
                .rposition(|&b| b == b'\n')
                .map_or(0, |offset| offset + 1);
            journal.set_len(end as u64)?;
            journal.sync_all()?;
        }
        drop(journal);
        fs::remove_file(&self.journal)?;
        Ok(())
    }

    pub fn commit(
        &self,
        apply: impl FnOnce(&mut Transaction<'_>) -> AppResult<()>,
    ) -> AppResult<()> {
        let mut journal = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&self.journal)?;
        let result = apply(&mut Transaction {
            root: self.root,
            journal: &mut journal,
        })
        .and_then(|()| {
            append(
                &mut journal,
                &Rename {
                    committed: true,
                    ..Default::default()
                },
            )
        });
        drop(journal);
        match result {
            Ok(()) => {
                if let Err(error) = fs::remove_file(&self.journal) {
                    log::warn!(
                        "无法清理已提交的转换日志 {}：{error}",
                        self.journal.display()
                    );
                }
                Ok(())
            }
            Err(error) => match self.recover() {
                Ok(()) => Err(error),
                Err(rollback) => Err(AppError::internal(format!(
                    "转换失败：{error}。自动恢复失败：{rollback}。恢复记录：{}",
                    self.journal.display()
                ))),
            },
        }
    }
}

pub(super) struct Transaction<'a> {
    root: &'a Path,
    journal: &'a mut File,
}

impl Transaction<'_> {
    pub fn move_path(&mut self, from: &Path, to: &Path) -> AppResult<()> {
        let source = checked_path(self.root, from)?;
        let dest = checked_path(self.root, to)?;
        if metadata(&source)?.is_none() || metadata(&dest)?.is_some() {
            return Err(AppError::internal(format!(
                "无法移动 {} 至 {}",
                source.display(),
                dest.display()
            )));
        }
        fs::create_dir_all(dest.parent().expect("目标路径有父目录"))?;
        append(
            self.journal,
            &Rename {
                from: from.to_owned(),
                to: to.to_owned(),
                committed: false,
            },
        )?;
        fs::rename(source, dest)?;
        Ok(())
    }

    pub fn backup(&mut self, path: &Path, backup_dir: &Path) -> AppResult<()> {
        self.backup_to(path, &backup_dir.join(path))
    }

    pub fn backup_to(&mut self, path: &Path, backup_path: &Path) -> AppResult<()> {
        if let Some(meta) = metadata(&checked_path(self.root, path)?)? {
            if !meta.is_file() {
                return Err(AppError::internal(format!(
                    "预期游戏文件，实际路径为 {}",
                    path.display()
                )));
            }
            self.move_path(path, backup_path)?;
        }
        Ok(())
    }
}

#[derive(Default, Deserialize, Serialize)]
struct Rename {
    from: PathBuf,
    to: PathBuf,
    committed: bool,
}

fn append(file: &mut File, record: &Rename) -> AppResult<()> {
    let start = file.metadata()?.len();
    let mut line = serde_json::to_vec(record)?;
    line.push(b'\n');
    if let Err(error) = file.write_all(&line).and_then(|()| file.sync_all()) {
        file.set_len(start)?;
        return Err(error.into());
    }
    Ok(())
}

pub(super) fn game_path(name: &str) -> AppResult<PathBuf> {
    let common = name.replace('\\', "/");
    let mut path = PathBuf::new();
    for part in common.trim_end_matches('/').split('/') {
        let stem = part
            .split('.')
            .next()
            .unwrap_or_default()
            .to_ascii_uppercase();
        let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || ["COM", "LPT"].iter().any(|prefix| {
                stem.strip_prefix(prefix).is_some_and(|n| {
                    matches!(
                        n,
                        "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                    )
                })
            });
        if part.is_empty()
            || part.ends_with(['.', ' '])
            || device
            || part
                .chars()
                .any(|c| c.is_control() || matches!(c, ':' | '<' | '>' | '"' | '|' | '?' | '*'))
            || part.eq_ignore_ascii_case(WORK_NAME)
        {
            return Err(AppError::internal(format!("游戏资源路径无效：{name}")));
        }
        path.push(part);
    }
    Ok(path)
}

pub(super) fn checked_path(root: &Path, relative: &Path) -> AppResult<PathBuf> {
    let mut path = root.to_owned();
    for component in relative.components() {
        let Component::Normal(name) = component else {
            return Err(AppError::internal(format!(
                "无效的相对路径：{}",
                relative.display()
            )));
        };
        path.push(name);
        if let Some(meta) = metadata(&path)? {
            #[cfg(windows)]
            let reparse = std::os::windows::fs::MetadataExt::file_attributes(&meta) & 0x400 != 0;
            #[cfg(not(windows))]
            let reparse = meta.file_type().is_symlink();
            if reparse {
                return Err(AppError::internal(format!(
                    "转换路径包含链接：{}",
                    path.display()
                )));
            }
        }
    }
    if path == root {
        return Err(AppError::internal("转换路径为空"));
    }
    Ok(path)
}

pub(super) fn metadata(path: &Path) -> io::Result<Option<fs::Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
#[path = "conversion_fs_tests.rs"]
mod tests;
