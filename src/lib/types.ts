export type FitMode = 'contain' | 'cover' | 'stretch'

export interface CellSize {
  width: number
  height: number
}

export interface LayoutConfig {
  columns: number
  gap: number
  padding: number
  fit: FitMode
  cellSize?: CellSize
  targetWidth?: number
}

export type Background =
  | { type: 'color'; rgba: [number, number, number, number] }
  | { type: 'image'; path: string; opacity: number; fit: FitMode }
  | { type: 'transparent' }

export type Anchor = 'topLeft' | 'topRight' | 'bottomLeft' | 'bottomRight' | 'center'

export interface Offset {
  x: number
  y: number
}

export interface Tiling {
  spacingX: number
  spacingY: number
  angle: number
}

export interface WatermarkConfig {
  path: string
  anchor: Anchor
  offset: Offset
  /** 水印宽度 / 输出宽度 */
  scale: number
  /** 0.0–1.0 */
  opacity: number
  tiling?: Tiling
}

export type OutputFormat = 'png' | 'jpeg' | 'webp'

export interface OutputConfig {
  format: OutputFormat
  quality?: number
  path?: string
  /** 自动输出目录中使用的文件名（不含扩展名）；为空时使用随机文件名 */
  fileStem?: string
}

export interface CompositeConfig {
  inputs: string[]
  layout: LayoutConfig
  background: Background
  watermark?: WatermarkConfig
  output: OutputConfig
  previewOnly?: boolean
}

export type PhaseName = 'decoding' | 'compositing' | 'watermarking' | 'encoding'

export type ProgressEvent =
  | { type: 'started'; totalItems: number; outputWidth: number; outputHeight: number }
  | { type: 'phase'; phase: PhaseName; current: number; total: number }
  | { type: 'done'; outputPath: string; width: number; height: number; elapsedMs: number }
  | { type: 'failed'; message: string }

export interface CompositeResult {
  outputPath: string
  width: number
  height: number
  elapsedMs: number
}

export type CompositeErrorKind =
  | 'inputNotFound'
  | 'unsupportedFormat'
  | 'decodeFailed'
  | 'encodeFailed'
  | 'layoutInvalid'
  | 'invalidInput'
  | 'io'
  | 'cancelled'
  | 'network'
  | 'scriptFailed'
  | 'hostNotAllowed'
  | 'unknown'

export interface CompositeError {
  kind: CompositeErrorKind
  message: string
}

export interface Size {
  width: number
  height: number
}

export interface Rect {
  x: number
  y: number
  width: number
  height: number
}

export type JobStatus = 'idle' | 'previewing' | 'exporting' | 'error'

export interface ProgressState {
  phase: PhaseName
  current: number
  total: number
}

export interface HistoryEntry {
  id: string
  outputPath: string
  width: number
  height: number
  elapsedMs: number
  createdAt: number
  format: OutputFormat
}

export type ThemePreference = 'dark' | 'light'

export const PHASE_LABELS: Record<PhaseName, string> = {
  decoding: '解码图片',
  compositing: '合成网格',
  watermarking: '叠加水印',
  encoding: '编码输出',
}

export function normalizeCompositeError(error: unknown): CompositeError {
  if (error && typeof error === 'object') {
    const candidate = error as Partial<CompositeError>
    if (typeof candidate.message === 'string') {
      return {
        kind: candidate.kind ?? 'unknown',
        message: candidate.message,
      }
    }
  }
  if (typeof error === 'string') {
    return { kind: 'unknown', message: error }
  }
  return { kind: 'unknown', message: '发生未知错误' }
}
// ─────────────── 框选截图 ───────────────

export interface ScreenRect {
  x: number
  y: number
  width: number
  height: number
}

export interface CaptureOverlayContext {
  sourcePath: string
  imageWidth: number
  imageHeight: number
  monitorX: number
  monitorY: number
  monitorWidth: number
  monitorHeight: number
  initialRect: ScreenRect
  windows: ScreenRect[]
}

// ─────────────── 角色拼图 ───────────────

export interface RoleItem {
  id: string
  chinese: string
  english: string
  photo: string | null
}

export interface RosterBook {
  prefix: string
  suffix: string
  roles: RoleItem[]
}

export type CollageLayoutMode = 'vertical' | 'horizontal' | 'wrap'

export interface CollageLayoutConfig {
  mode: CollageLayoutMode
  /** 换行模式下每行的列数 */
  columns: number
  width: number
  height: number
  gap: number
  padding: number
  fit: FitMode
}

export interface RosterGenerateInput {
  text: string
  prefix: string
  suffix: string
  roles: RoleItem[]
  layout: CollageLayoutConfig
}

export interface RosterGenerateResult {
  english: string
  imagePath: string
  width: number
  height: number
  elapsedMs: number
  matched: number
  total: number
  unknownNames: string[]
}

export interface RosterSourceImage {
  path: string
  fileName: string
  /** 相对于来源根目录的文件夹名称；根目录直接图片为空数组 */
  folderSegments: string[]
  thumbnailPath: string
}

export interface RosterSourceListing {
  dir: string
  images: RosterSourceImage[]
  skipped: number
}

// ─────────────── 脚本管理与图片下载 ───────────────

export interface ScriptInfo {
  id: string
  name: string
  fileName: string
  sourceUrl: string
  allowedHosts: string[]
}

export interface ScriptLibrary {
  scripts: ScriptInfo[]
}

export interface ImageDownloadImage {
  url: string
  fileName: string
  headers: Record<string, string> | null
}

export interface ImageDownloadGroup {
  name: string
  images: ImageDownloadImage[]
}

export interface ImageDownloadPayload {
  schemaVersion: number
  title: string | null
  notes: string | null
  groups: ImageDownloadGroup[]
}

export interface PreparedDownloadPayload {
  id: string
  payload: ImageDownloadPayload
}

export interface DownloadTargetCheck {
  missingFolders: string[]
  conflicts: string[]
}

export interface DownloadSummary {
  succeeded: number
  skipped: number
  failed: number
  elapsedMs: number
  cancelled: boolean
}

export interface SourceFolderEntry {
  name: string
  segments: string[]
}

export type DownloadOperation = 'parse' | 'download'
export type DownloadFileOutcome = 'succeeded' | 'skipped' | 'failed'

export type DownloadEvent =
  | { type: 'started'; operation: DownloadOperation; totalFiles: number }
  | { type: 'progress'; message: string }
  | {
      type: 'file'
      groupName: string
      fileName: string
      outcome: DownloadFileOutcome
      message: string | null
    }
  | {
      type: 'done'
      succeeded: number
      skipped: number
      failed: number
      elapsedMs: number
      cancelled: boolean
    }
