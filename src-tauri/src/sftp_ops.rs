//! SFTP 进阶运维操作：POSIX 安全转义、远端递归搜索、远端压缩与解压、UTF-8 截断对齐。
//!
//! 所有拼装远端 Shell 命令的参数必须经 `shell_quote` 处理，
//! 归档名和成员名必须经校验禁止路径穿越与控制字符。

use crate::conn::Conn;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

const SEARCH_TIMEOUT: Duration = Duration::from_secs(15);
const ARCHIVE_TIMEOUT: Duration = Duration::from_secs(120);
const MAX_LINE_PREVIEW_CHARS: usize = 240;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteSearchMatch {
    pub path: String,
    pub name: String,
    pub is_dir: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_number: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_preview: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteSearchResponse {
    pub items: Vec<RemoteSearchMatch>,
    pub truncated: bool,
    pub engine: String,
}

/// 标准 POSIX 单引号转义：把 `'` 替换为 `'\''` 并整体包裹在单引号中。
/// 单引号内 `$()`、反引号、空格、分号、换行符、中文均按字面量传递，杜绝命令注入。
pub fn shell_quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('\'');
    for ch in s.chars() {
        if ch == '\'' {
            out.push_str("'\\''");
        } else {
            out.push(ch);
        }
    }
    out.push('\'');
    out
}

/// 校验归档文件名或单个条目名：禁止空名、`.`、`..`、路径分隔符与控制字符。
pub fn validate_archive_name(name: &str) -> Result<(), String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("归档名称不能为空".into());
    }
    if trimmed == "." || trimmed == ".." || trimmed.contains("..") {
        return Err("归档名称不能包含 \"..\"".into());
    }
    if trimmed.contains('/') || trimmed.contains('\\') {
        return Err("归档名称不能包含路径分隔符 \"/\" 或 \"\\\"".into());
    }
    if trimmed.chars().any(|c| (c as u32) < 0x20 || c == '\x7f') {
        return Err("归档名称包含非法控制字符".into());
    }
    Ok(())
}

/// 校验待压缩的当前目录子项名称（禁止路径穿越与分隔符，允许普通文件名包含 `..` 以外字符）。
fn validate_entry_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name == "." || name == ".." {
        return Err("无效的文件名".into());
    }
    if name.contains('/') || name.contains('\\') {
        return Err(format!("无效的文件名: {}", name));
    }
    if name.chars().any(|c| (c as u32) < 0x20 || c == '\x7f') {
        return Err("文件名包含非法控制字符".into());
    }
    Ok(())
}

/// 为 `find -name` / `-iname` 转义 glob 元字符，让用户的输入按子串字面匹配。
fn escape_find_glob(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '*' | '?' | '[' | ']' | '\\' => {
                out.push('\\');
                out.push(ch);
            }
            _ => out.push(ch),
        }
    }
    out
}

/// 尾部读取对齐：当 `offset > 0` 时跳过开头可能出现的 UTF-8 续字节（0x80..=0xBF），
/// 并尽量推进到首个 `\n` 之后确保首行完整不乱码。
/// 返回 `(跳过的字节数, 解码后的文本)`。
pub fn align_utf8_tail_slice(bytes: &[u8], offset: u64) -> (usize, String) {
    if bytes.is_empty() {
        return (0, String::new());
    }
    let mut start = 0usize;
    if offset > 0 {
        while start < bytes.len() && (bytes[start] & 0b1100_0000) == 0b1000_0000 {
            start += 1;
        }
        if let Some(rel_nl) = bytes[start..].iter().position(|&b| b == b'\n') {
            start += rel_nl + 1;
        }
    }
    if start >= bytes.len() {
        return (bytes.len(), String::new());
    }
    (start, String::from_utf8_lossy(&bytes[start..]).to_string())
}

/// 分块读取对齐（用于向前翻页和增量追踪）：
/// - `skip_leading_cont`: 若 `offset > 0`，跳过开头可能存在的 UTF-8 续字节；
/// - 末尾若落在不完整 UTF-8 多字节字符中间，裁掉末尾残缺字节并返回实际有效长度，
///   避免多字节中文在分块边界被拆成 `U+FFFD`。
pub fn align_utf8_chunk(bytes: &[u8], skip_leading_cont: bool) -> (usize, usize, String) {
    if bytes.is_empty() {
        return (0, 0, String::new());
    }
    let mut start = 0usize;
    if skip_leading_cont {
        while start < bytes.len() && (bytes[start] & 0b1100_0000) == 0b1000_0000 {
            start += 1;
        }
    }
    let slice = &bytes[start..];
    let valid_end = trim_incomplete_utf8_tail(slice);
    let end = start + valid_end;
    let text = String::from_utf8_lossy(&bytes[start..end]).to_string();
    (start, end, text)
}

/// 若切片尾部存在截断的不完整 UTF-8 字符序列（最多 3 字节），返回裁切后的有效长度。
fn trim_incomplete_utf8_tail(slice: &[u8]) -> usize {
    if slice.is_empty() {
        return 0;
    }
    // 最多向前看 3 个字节找到最后一个非续字节（UTF-8 首字节）
    let len = slice.len();
    let lookback = len.min(4);
    let mut lead_idx = len;
    for i in (len - lookback..len).rev() {
        if (slice[i] & 0b1100_0000) != 0b1000_0000 {
            lead_idx = i;
            break;
        }
    }
    if lead_idx == len {
        // 全是续字节（极端损坏数据），交给 lossy 处理
        return len;
    }
    let lead = slice[lead_idx];
    let expected = if lead < 0x80 {
        1
    } else if (lead & 0b1110_0000) == 0b1100_0000 {
        2
    } else if (lead & 0b1111_0000) == 0b1110_0000 {
        3
    } else if (lead & 0b1111_1000) == 0b1111_0000 {
        4
    } else {
        1
    };
    let available = len - lead_idx;
    if available < expected {
        lead_idx
    } else {
        len
    }
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut iter = s.chars();
    let collected: String = iter.by_ref().take(max_chars).collect();
    if iter.next().is_some() {
        format!("{}…", collected)
    } else {
        collected
    }
}

fn join_remote(dir: &str, name: &str) -> String {
    let clean_dir = dir.trim_end_matches('/');
    if clean_dir.is_empty() {
        format!("/{}", name)
    } else {
        format!("{}/{}", clean_dir, name)
    }
}

/// 远端递归搜索（按文件名或按文件内容）。
pub fn sftp_search_files(
    session_arc: Arc<Conn>,
    base_dir: &str,
    query: &str,
    mode: &str,
    case_sensitive: bool,
    include_hidden: bool,
    max_results: Option<usize>,
) -> Result<RemoteSearchResponse, String> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(RemoteSearchResponse {
            items: Vec::new(),
            truncated: false,
            engine: if mode == "content" {
                "grep".into()
            } else {
                "find".into()
            },
        });
    }

    let limit = max_results.unwrap_or(200).clamp(1, 500);
    let fetch_limit = limit + 1;
    let dir = if base_dir.trim().is_empty() {
        "/"
    } else {
        base_dir.trim()
    };

    if mode == "content" {
        search_by_content(
            session_arc.as_ref(),
            dir,
            q,
            case_sensitive,
            include_hidden,
            limit,
            fetch_limit,
        )
    } else {
        search_by_name(
            session_arc.as_ref(),
            dir,
            q,
            case_sensitive,
            include_hidden,
            limit,
            fetch_limit,
        )
    }
}

fn search_by_name(
    conn: &Conn,
    dir: &str,
    query: &str,
    case_sensitive: bool,
    include_hidden: bool,
    limit: usize,
    fetch_limit: usize,
) -> Result<RemoteSearchResponse, String> {
    let pattern = format!("*{}*", escape_find_glob(query));
    let name_flag = if case_sensitive { "-name" } else { "-iname" };
    let hidden_clause = if include_hidden {
        ""
    } else {
        "-not -path '*/.*' "
    };

    // 优先使用 GNU find 的 -printf；若远端是 macOS/BusyBox 报错则自动回退到 POSIX sh 标注类型
    let cmd = format!(
        "find {dir} -maxdepth 8 -mindepth 1 {hidden}{flag} {pat} -printf '%y\\t%p\\n' 2>/dev/null | head -n {n}",
        dir = shell_quote(dir),
        hidden = hidden_clause,
        flag = name_flag,
        pat = shell_quote(&pattern),
        n = fetch_limit,
    );

    let out = conn.exec_detailed(&cmd, SEARCH_TIMEOUT)?;
    let mut raw_lines: Vec<String> = out
        .stdout
        .lines()
        .map(|l| l.trim_end_matches('\r').to_string())
        .filter(|l| !l.is_empty())
        .collect();

    // 若 -printf 在非 GNU find 上无输出，回退到 POSIX find + 简单判断
    if raw_lines.is_empty() && out.exit_status.unwrap_or(0) != 0 {
        let fallback_cmd = format!(
            "find {dir} -maxdepth 8 -mindepth 1 {hidden}{flag} {pat} 2>/dev/null | head -n {n} | while IFS= read -r p; do if [ -d \"$p\" ]; then printf 'd\\t%s\\n' \"$p\"; else printf 'f\\t%s\\n' \"$p\"; fi; done",
            dir = shell_quote(dir),
            hidden = hidden_clause,
            flag = name_flag,
            pat = shell_quote(&pattern),
            n = fetch_limit,
        );
        let fb = conn.exec_detailed(&fallback_cmd, SEARCH_TIMEOUT)?;
        raw_lines = fb
            .stdout
            .lines()
            .map(|l| l.trim_end_matches('\r').to_string())
            .filter(|l| !l.is_empty())
            .collect();
    }

    let truncated = raw_lines.len() > limit;
    let mut items = Vec::with_capacity(raw_lines.len().min(limit));
    for line in raw_lines.into_iter().take(limit) {
        let (kind, path) = match line.split_once('\t') {
            Some((k, p)) => (k, p.to_string()),
            None => ("f", line),
        };
        let name = Path::new(&path)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path.clone());
        items.push(RemoteSearchMatch {
            path,
            name,
            is_dir: kind == "d",
            line_number: None,
            line_preview: None,
        });
    }

    Ok(RemoteSearchResponse {
        items,
        truncated,
        engine: "find".into(),
    })
}

fn search_by_content(
    conn: &Conn,
    dir: &str,
    query: &str,
    case_sensitive: bool,
    include_hidden: bool,
    limit: usize,
    fetch_limit: usize,
) -> Result<RemoteSearchResponse, String> {
    let quoted_query = shell_quote(query);
    let quoted_dir = shell_quote(dir);

    let rg_case = if case_sensitive { "" } else { "-i " };
    let rg_hidden = if include_hidden { "--hidden " } else { "" };

    let grep_case = if case_sensitive { "" } else { "-i " };
    let grep_hidden = if include_hidden {
        ""
    } else {
        "--exclude='.*' --exclude-dir='.*' "
    };

    // 单次 exec 内探测 rg，不可用时自动回退 grep，避免多余一次 RTT；所有查询词前加 -- 终止选项解析
    let cmd = format!(
        "if command -v rg >/dev/null 2>&1; then \
           printf 'SNAIL_ENGINE:rg\\n'; \
           rg --no-heading --with-filename --line-number --color=never -F --max-count 5 --max-filesize 5M --glob '!.git' --glob '!node_modules' {rg_case}{rg_hidden}-- {q} {d} 2>/dev/null | head -n {n}; \
         else \
           printf 'SNAIL_ENGINE:grep\\n'; \
           grep -rnIF --binary-files=without-match --exclude-dir=.git --exclude-dir=node_modules {grep_case}{grep_hidden}-- {q} {d} 2>/dev/null | head -n {n}; \
         fi",
        rg_case = rg_case,
        rg_hidden = rg_hidden,
        grep_case = grep_case,
        grep_hidden = grep_hidden,
        q = quoted_query,
        d = quoted_dir,
        n = fetch_limit,
    );

    let out = conn.exec_detailed(&cmd, SEARCH_TIMEOUT)?;
    let mut engine = "grep".to_string();
    let mut data_lines: Vec<&str> = Vec::new();
    for line in out.stdout.lines() {
        let clean = line.trim_end_matches('\r');
        if let Some(eng) = clean.strip_prefix("SNAIL_ENGINE:") {
            engine = eng.trim().to_string();
            continue;
        }
        if !clean.is_empty() {
            data_lines.push(clean);
        }
    }

    let truncated = data_lines.len() > limit;
    let mut items = Vec::with_capacity(data_lines.len().min(limit));
    for line in data_lines.into_iter().take(limit) {
        // 格式: <path>:<line_no>:<content>
        let Some((path, rest)) = line.split_once(':') else {
            continue;
        };
        let Some((line_str, content)) = rest.split_once(':') else {
            continue;
        };
        let Ok(line_no) = line_str.trim().parse::<u64>() else {
            continue;
        };
        let name = Path::new(path)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path.to_string());
        items.push(RemoteSearchMatch {
            path: path.to_string(),
            name,
            is_dir: false,
            line_number: Some(line_no),
            line_preview: Some(truncate_chars(content.trim_start(), MAX_LINE_PREVIEW_CHARS)),
        });
    }

    Ok(RemoteSearchResponse {
        items,
        truncated,
        engine,
    })
}

/// 远端压缩单个或多个文件/目录为 `.tar.gz` 或 `.zip`。
pub fn sftp_compress(
    session_arc: Arc<Conn>,
    base_dir: &str,
    names: Vec<String>,
    archive_name: &str,
    format: &str,
    overwrite: bool,
) -> Result<String, String> {
    if names.is_empty() {
        return Err("请至少选择一个文件或目录进行压缩".into());
    }
    validate_archive_name(archive_name)?;
    for n in &names {
        validate_entry_name(n)?;
    }

    let dir = base_dir.trim();
    if dir.is_empty() {
        return Err("目标目录不能为空".into());
    }

    let target_path = join_remote(dir, archive_name.trim());
    if !overwrite {
        if let Ok(sftp) = session_arc.sftp() {
            if sftp.stat(Path::new(&target_path)).is_ok() {
                return Err(format!("ARCHIVE_EXISTS:{}", target_path));
            }
        }
    }

    let quoted_items = names
        .iter()
        .map(|n| shell_quote(n))
        .collect::<Vec<_>>()
        .join(" ");

    let cmd = match format {
        "tar.gz" => format!(
            "cd {dir} && tar -czf {arch} -- {items}",
            dir = shell_quote(dir),
            arch = shell_quote(archive_name.trim()),
            items = quoted_items,
        ),
        "zip" => format!(
            "if ! command -v zip >/dev/null 2>&1; then echo 'SNAIL_NO_ZIP' >&2; exit 127; fi; cd {dir} && rm -f -- {arch} && zip -rq {arch} -- {items}",
            dir = shell_quote(dir),
            arch = shell_quote(archive_name.trim()),
            items = quoted_items,
        ),
        other => return Err(format!("不支持的压缩格式: {}", other)),
    };

    let out = session_arc.exec_detailed(&cmd, ARCHIVE_TIMEOUT)?;
    if out.stderr.contains("SNAIL_NO_ZIP") {
        return Err("远端未安装 zip，建议改用 .tar.gz".into());
    }
    if out.exit_status != Some(0) {
        let detail = if !out.stderr.trim().is_empty() {
            out.stderr.trim()
        } else if !out.stdout.trim().is_empty() {
            out.stdout.trim()
        } else {
            "远端压缩命令返回非零状态"
        };
        return Err(format!("压缩失败: {}", detail));
    }

    Ok(target_path)
}

/// 根据归档名推导去掉扩展名后的子目录名。
fn strip_archive_ext(file_name: &str) -> String {
    let lower = file_name.to_ascii_lowercase();
    for ext in [".tar.gz", ".tar.bz2", ".tar.xz", ".tgz", ".tbz2", ".txz", ".tar", ".zip", ".gz"] {
        if lower.ends_with(ext) && file_name.len() > ext.len() {
            return file_name[..file_name.len() - ext.len()].to_string();
        }
    }
    format!("{}_extracted", file_name)
}

/// 远端解压归档文件（支持 `.tar.gz`/`.tgz`/`.tar.bz2`/`.tar.xz`/`.tar`/`.zip`/`.gz`）。
pub fn sftp_extract(
    session_arc: Arc<Conn>,
    archive_path: &str,
    target_dir: &str,
    create_subdir: bool,
) -> Result<String, String> {
    let arch_path = archive_path.trim();
    let base_target = target_dir.trim();
    if arch_path.is_empty() || base_target.is_empty() {
        return Err("归档路径与目标目录不能为空".into());
    }
    let file_name = Path::new(arch_path)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .ok_or_else(|| "无法解析归档文件名".to_string())?;
    let lower = file_name.to_ascii_lowercase();

    let dest_dir = if create_subdir {
        let subdir = strip_archive_ext(&file_name);
        validate_archive_name(&subdir)?;
        join_remote(base_target, &subdir)
    } else {
        base_target.to_string()
    };

    let mkdir_prefix = if create_subdir {
        format!("mkdir -p -- {} && ", shell_quote(&dest_dir))
    } else {
        String::new()
    };

    let cmd = if lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
        format!(
            "{mk}tar -xzf {src} -C {dst}",
            mk = mkdir_prefix,
            src = shell_quote(arch_path),
            dst = shell_quote(&dest_dir),
        )
    } else if lower.ends_with(".tar.bz2") || lower.ends_with(".tbz2") {
        format!(
            "{mk}tar -xjf {src} -C {dst}",
            mk = mkdir_prefix,
            src = shell_quote(arch_path),
            dst = shell_quote(&dest_dir),
        )
    } else if lower.ends_with(".tar.xz") || lower.ends_with(".txz") {
        format!(
            "{mk}tar -xJf {src} -C {dst}",
            mk = mkdir_prefix,
            src = shell_quote(arch_path),
            dst = shell_quote(&dest_dir),
        )
    } else if lower.ends_with(".tar") {
        format!(
            "{mk}tar -xf {src} -C {dst}",
            mk = mkdir_prefix,
            src = shell_quote(arch_path),
            dst = shell_quote(&dest_dir),
        )
    } else if lower.ends_with(".zip") {
        format!(
            "if ! command -v unzip >/dev/null 2>&1; then echo 'SNAIL_NO_UNZIP' >&2; exit 127; fi; {mk}unzip -o -q {src} -d {dst}",
            mk = mkdir_prefix,
            src = shell_quote(arch_path),
            dst = shell_quote(&dest_dir),
        )
    } else if lower.ends_with(".gz") {
        let out_name = strip_archive_ext(&file_name);
        validate_archive_name(&out_name)?;
        let out_file = join_remote(&dest_dir, &out_name);
        format!(
            "{mk}gzip -dc -- {src} > {out}",
            mk = mkdir_prefix,
            src = shell_quote(arch_path),
            out = shell_quote(&out_file),
        )
    } else {
        return Err(format!("不支持的归档格式: {}", file_name));
    };

    let out = session_arc.exec_detailed(&cmd, ARCHIVE_TIMEOUT)?;
    if out.stderr.contains("SNAIL_NO_UNZIP") {
        return Err("远端未安装 unzip，无法解压 .zip 归档".into());
    }
    if out.exit_status != Some(0) {
        let detail = if !out.stderr.trim().is_empty() {
            out.stderr.trim()
        } else if !out.stdout.trim().is_empty() {
            out.stdout.trim()
        } else {
            "远端解压命令返回非零状态"
        };
        return Err(format!("解压失败: {}", detail));
    }

    Ok(dest_dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_quote_handles_special_chars_and_unicode() {
        assert_eq!(shell_quote("plain"), "'plain'");
        assert_eq!(shell_quote("a b c"), "'a b c'");
        assert_eq!(shell_quote("it's"), "'it'\\''s'");
        assert_eq!(shell_quote("$(rm -rf /)"), "'$(rm -rf /)'");
        assert_eq!(shell_quote("`whoami`;id\nls"), "'`whoami`;id\nls'");
        assert_eq!(shell_quote("/data/日志 文件/测试'1.log"), "'/data/日志 文件/测试'\\''1.log'");
    }

    #[test]
    fn validate_archive_name_rejects_traversal_and_control_chars() {
        assert!(validate_archive_name("backup-2026.tar.gz").is_ok());
        assert!(validate_archive_name("中文归档.zip").is_ok());
        assert!(validate_archive_name("").is_err());
        assert!(validate_archive_name("   ").is_err());
        assert!(validate_archive_name("..").is_err());
        assert!(validate_archive_name("../evil.tar.gz").is_err());
        assert!(validate_archive_name("a/b.tar.gz").is_err());
        assert!(validate_archive_name("a\\b.zip").is_err());
        assert!(validate_archive_name("bad\nname.zip").is_err());
    }

    #[test]
    fn align_utf8_tail_slice_skips_broken_utf8_and_partial_first_line() {
        // "中文\n第二行\n" -> "中" 是 3 字节 [0xE4, 0xB8, 0xAD]
        let full = "中文\n第二行\n".as_bytes();
        // 从第 1 字节开始（落在了"中"的续字节上），offset > 0
        let broken = &full[1..];
        let (advance, text) = align_utf8_tail_slice(broken, 100);
        assert_eq!(text, "第二行\n");
        assert_eq!(&broken[advance..], "第二行\n".as_bytes());
    }

    #[test]
    fn align_utf8_tail_slice_without_newline_only_aligns_utf8() {
        let full = "你好世界".as_bytes();
        let broken = &full[1..]; // 落在"你"的第 2 字节（续字节）
        let (advance, text) = align_utf8_tail_slice(broken, 50);
        assert_eq!(advance, 2); // 跳过 2 个续字节到"好"
        assert_eq!(text, "好世界");
    }

    #[test]
    fn align_utf8_tail_slice_offset_zero_keeps_everything() {
        let full = "第一行\n第二行".as_bytes();
        let (advance, text) = align_utf8_tail_slice(full, 0);
        assert_eq!(advance, 0);
        assert_eq!(text, "第一行\n第二行");
    }

    #[test]
    fn align_utf8_chunk_trims_incomplete_multibyte_tail() {
        let full = "日志记录".as_bytes(); // 4 * 3 = 12 bytes
        // 截断到第 10 字节（最后一个字"录"只保留了 1 个字节）
        let cut = &full[..10];
        let (start, end, text) = align_utf8_chunk(cut, false);
        assert_eq!(start, 0);
        assert_eq!(end, 9);
        assert_eq!(text, "日志记");
    }
}
