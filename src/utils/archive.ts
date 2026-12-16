/** SFTP 在线编辑上限：与后端 `sftp.rs` 的 MAX_EDITABLE_FILE_SIZE 保持一致（8MB） */
export const MAX_EDITABLE_FILE_BYTES = 8 * 1024 * 1024

const ARCHIVE_EXTS = [
  '.tar.gz',
  '.tgz',
  '.tar.bz2',
  '.tbz2',
  '.tar.xz',
  '.txz',
  '.tar',
  '.zip',
  '.gz'
]

/** 判断文件名是否为支持一键解压的归档格式 */
export const isExtractableArchive = (name: string): boolean => {
  const lower = name.toLowerCase()
  return ARCHIVE_EXTS.some(ext => lower.endsWith(ext))
}

/** 推导默认归档文件名 */
export const defaultArchiveName = (names: string[], format: 'tar.gz' | 'zip'): string => {
  const ext = format === 'tar.gz' ? '.tar.gz' : '.zip'
  const base = names.length === 1 ? names[0] : `archive-${names.length}items`
  return `${base}${ext}`
}

/** 自动补全归档后缀 */
export const ensureArchiveExtension = (raw: string, format: 'tar.gz' | 'zip'): string => {
  const trimmed = raw.trim()
  const ext = format === 'tar.gz' ? '.tar.gz' : '.zip'
  if (format === 'tar.gz' && (trimmed.toLowerCase().endsWith('.tar.gz') || trimmed.toLowerCase().endsWith('.tgz'))) {
    return trimmed
  }
  if (format === 'zip' && trimmed.toLowerCase().endsWith('.zip')) {
    return trimmed
  }
  return trimmed + ext
}
