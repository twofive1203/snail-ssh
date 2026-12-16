//! 大日志实时追踪（Live Tail）管理器。
//!
//! 采用「SFTP stat 轮询 + seek/read 增量拉取」，而不是在远端起长驻 `tail -f`：
//! 1. 断线、关闭弹窗或应用异常退出不会在远端残留孤儿 `tail` 进程；
//! 2. 当 `size < cursor` 时自动识别 logrotate / 截断并重置偏移继续追踪。

use crate::rt;
use crate::sftp_ops::align_utf8_chunk;
use crate::ssh::SshManager;
use parking_lot::Mutex;
use serde::Serialize;
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tokio::sync::watch;
use uuid::Uuid;

const TAIL_POLL_INTERVAL: Duration = Duration::from_millis(800);
const TAIL_MAX_READ_PER_TICK: u64 = 256 * 1024;
const TAIL_MAX_CONSECUTIVE_ERRORS: u32 = 3;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogTailPayload {
    pub chunk: String,
    pub new_offset: u64,
    pub file_size: u64,
    pub rotated: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

struct TailHandle {
    session_id: String,
    stop_tx: watch::Sender<bool>,
}

#[derive(Clone, Default)]
pub struct LogTailManager {
    handles: Arc<Mutex<HashMap<String, TailHandle>>>,
}

impl LogTailManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn start_tail(
        &self,
        app: AppHandle,
        ssh_manager: SshManager,
        session_id: String,
        path: String,
        from_offset: u64,
    ) -> Result<String, String> {
        // 先校验会话存在，避免启动一个注定立刻失败的后台轮询任务
        let _ = ssh_manager.get_sftp_session(&session_id)?;

        let tail_id = format!("tail-{}", Uuid::new_v4());
        let (stop_tx, mut stop_rx) = watch::channel(false);
        self.handles.lock().insert(
            tail_id.clone(),
            TailHandle {
                session_id: session_id.clone(),
                stop_tx,
            },
        );

        let handles_ref = Arc::clone(&self.handles);
        let task_tail_id = tail_id.clone();
        let event_name = format!("sftp-log-tail-{}", tail_id);

        rt::spawn(async move {
            let mut cursor = from_offset;
            let mut consecutive_errors: u32 = 0;

            loop {
                tokio::select! {
                    changed = stop_rx.changed() => {
                        if changed.is_err() || *stop_rx.borrow() {
                            break;
                        }
                    }
                    _ = tokio::time::sleep(TAIL_POLL_INTERVAL) => {}
                }

                if *stop_rx.borrow() {
                    break;
                }

                let mgr = ssh_manager.clone();
                let sid = session_id.clone();
                let p = path.clone();
                let cur = cursor;

                let step = tokio::task::spawn_blocking(move || poll_once(&mgr, &sid, &p, cur)).await;
                match step {
                    Ok(Ok(Some((payload, next_cursor)))) => {
                        consecutive_errors = 0;
                        cursor = next_cursor;
                        let _ = app.emit(&event_name, payload);
                    }
                    Ok(Ok(None)) => {
                        consecutive_errors = 0;
                    }
                    Ok(Err(err)) => {
                        consecutive_errors += 1;
                        if consecutive_errors >= TAIL_MAX_CONSECUTIVE_ERRORS {
                            let _ = app.emit(
                                &event_name,
                                LogTailPayload {
                                    chunk: String::new(),
                                    new_offset: cursor,
                                    file_size: cursor,
                                    rotated: false,
                                    error: Some(err),
                                },
                            );
                            break;
                        }
                    }
                    Err(join_err) => {
                        let _ = app.emit(
                            &event_name,
                            LogTailPayload {
                                chunk: String::new(),
                                new_offset: cursor,
                                file_size: cursor,
                                rotated: false,
                                error: Some(format!("轮询任务异常: {}", join_err)),
                            },
                        );
                        break;
                    }
                }
            }

            handles_ref.lock().remove(&task_tail_id);
        });

        Ok(tail_id)
    }

    pub fn stop_tail(&self, tail_id: &str) {
        if let Some(handle) = self.handles.lock().remove(tail_id) {
            let _ = handle.stop_tx.send(true);
        }
    }

    pub fn stop_by_session(&self, session_id: &str) {
        let mut guard = self.handles.lock();
        let ids: Vec<String> = guard
            .iter()
            .filter(|(_, h)| h.session_id == session_id)
            .map(|(id, _)| id.clone())
            .collect();
        for id in ids {
            if let Some(handle) = guard.remove(&id) {
                let _ = handle.stop_tx.send(true);
            }
        }
    }
}

fn poll_once(
    manager: &SshManager,
    session_id: &str,
    remote_path: &str,
    cursor: u64,
) -> Result<Option<(LogTailPayload, u64)>, String> {
    let conn = manager.get_sftp_session(session_id)?;
    let sftp = conn.sftp().map_err(|e| e.to_string())?;
    let stat = sftp
        .stat(Path::new(remote_path))
        .map_err(|e| format!("读取文件状态失败: {}", e))?;
    let file_size = stat.size.unwrap_or(0);

    // 识别 logrotate / 截断：文件长度变小则重置偏移到 0，并尽量同步读出开头新内容
    if file_size < cursor {
        let (chunk, new_offset) = if file_size > 0 {
            read_delta(&sftp, remote_path, 0, file_size)?
        } else {
            (String::new(), 0)
        };
        return Ok(Some((
            LogTailPayload {
                chunk,
                new_offset,
                file_size,
                rotated: true,
                error: None,
            },
            new_offset,
        )));
    }

    if file_size == cursor {
        return Ok(None);
    }

    let (chunk, new_offset) = read_delta(&sftp, remote_path, cursor, file_size)?;
    if chunk.is_empty() && new_offset == cursor {
        return Ok(None);
    }

    Ok(Some((
        LogTailPayload {
            chunk,
            new_offset,
            file_size,
            rotated: false,
            error: None,
        },
        new_offset,
    )))
}

fn read_delta(
    sftp: &crate::sftp_compat::Sftp,
    remote_path: &str,
    start: u64,
    file_size: u64,
) -> Result<(String, u64), String> {
    let mut file = sftp
        .open(Path::new(remote_path))
        .map_err(|e| format!("打开日志文件失败: {}", e))?;
    if start > 0 {
        file.seek(SeekFrom::Start(start))
            .map_err(|e| format!("定位日志偏移失败: {}", e))?;
    }
    let to_read = (file_size - start).min(TAIL_MAX_READ_PER_TICK) as usize;
    let mut buf = Vec::with_capacity(to_read);
    file.take(to_read as u64)
        .read_to_end(&mut buf)
        .map_err(|e| format!("增量读取日志失败: {}", e))?;

    // 末尾若落在多字节 UTF-8 字符中间，将新偏移停在完整字符边界，下一轮再补齐剩余字节
    let (_lead_skip, valid_end, text) = align_utf8_chunk(&buf, false);
    let new_offset = start + valid_end as u64;
    Ok((text, new_offset))
}
