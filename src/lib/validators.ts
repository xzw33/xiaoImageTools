import type { CompositeConfig } from './types'

export interface ValidationIssue {
  field: string
  message: string
}

export function isFiniteNumber(value: unknown): value is number {
  return typeof value === 'number' && Number.isFinite(value)
}

const OUTPUT_FILE_EXTENSIONS = /\.(png|jpe?g|webp)$/i
const WINDOWS_INVALID_FILE_CHARS = /[\u0000-\u001f\u007f<>:"/\\|?*]/
const WINDOWS_RESERVED_FILE_STEMS = /^(con|prn|aux|nul|com[1-9]|lpt[1-9])$/i

export function defaultOutputFileStem(inputText: string): string | undefined {
  const value = inputText.trim()
  return value.length > 0 ? value : undefined
}

export function validateOutputFileStem(value: string): string | null {
  if (value.length === 0) return '输出文件名不能为空'
  if (value.trim() !== value) return '输出文件名不能以空白开头或结尾'
  if ([...value].length > 200) return '输出文件名不能超过 200 个字符'
  if (WINDOWS_INVALID_FILE_CHARS.test(value)) return '输出文件名包含 Windows 不允许的字符'
  if (value.endsWith('.')) return '输出文件名不能以句点结尾'
  if (OUTPUT_FILE_EXTENSIONS.test(value)) {
    return '文件名不需要包含扩展名，扩展名会根据图片格式自动添加'
  }
  if (WINDOWS_RESERVED_FILE_STEMS.test(value.split('.')[0])) {
    return '输出文件名使用了 Windows 保留名称'
  }
  return null
}

export function validateCompositeConfig(config: CompositeConfig): ValidationIssue[] {
  const issues: ValidationIssue[] = []
  const { layout, watermark, output, background } = config

  if (config.inputs.length === 0) {
    issues.push({ field: 'inputs', message: '请先生成角色拼图' })
  }

  if (!Number.isInteger(layout.columns) || layout.columns < 1 || layout.columns > 20) {
    issues.push({ field: 'layout.columns', message: '列数必须是 1–20 的整数' })
  }
  if (!Number.isInteger(layout.gap) || layout.gap < 0 || layout.gap > 200) {
    issues.push({ field: 'layout.gap', message: '间距必须在 0–200 之间' })
  }
  if (!Number.isInteger(layout.padding) || layout.padding < 0 || layout.padding > 200) {
    issues.push({ field: 'layout.padding', message: '外边距必须在 0–200 之间' })
  }
  if (layout.cellSize) {
    const { width, height } = layout.cellSize
    if (!Number.isInteger(width) || width < 1 || width > 20000) {
      issues.push({ field: 'layout.cellSize.width', message: '单元格宽度必须在 1–20000 之间' })
    }
    if (!Number.isInteger(height) || height < 1 || height > 20000) {
      issues.push({ field: 'layout.cellSize.height', message: '单元格高度必须在 1–20000 之间' })
    }
  }
  if (layout.targetWidth !== undefined) {
    if (
      !Number.isInteger(layout.targetWidth) ||
      layout.targetWidth < 1 ||
      layout.targetWidth > 20000
    ) {
      issues.push({ field: 'layout.targetWidth', message: '目标宽度必须在 1–20000 之间' })
    }
  }

  if (background.type === 'image') {
    if (!background.path) {
      issues.push({ field: 'background.path', message: '请选择背景图片' })
    }
    if (!isFiniteNumber(background.opacity) || background.opacity < 0 || background.opacity > 1) {
      issues.push({ field: 'background.opacity', message: '背景不透明度必须在 0–100% 之间' })
    }
  }

  if (watermark) {
    if (!watermark.path) {
      issues.push({ field: 'watermark.path', message: '请选择水印图片' })
    }
    if (!isFiniteNumber(watermark.scale) || watermark.scale < 0.01 || watermark.scale > 1) {
      issues.push({ field: 'watermark.scale', message: '水印比例必须在 1%–100% 之间' })
    }
    if (!isFiniteNumber(watermark.opacity) || watermark.opacity < 0 || watermark.opacity > 1) {
      issues.push({ field: 'watermark.opacity', message: '水印不透明度必须在 0–100% 之间' })
    }
    if (!Number.isInteger(watermark.offset.x) || !Number.isInteger(watermark.offset.y)) {
      issues.push({ field: 'watermark.offset', message: '水印偏移必须是整数像素' })
    }
    if (watermark.tiling) {
      const { spacingX, spacingY, angle } = watermark.tiling
      if (!Number.isInteger(spacingX) || spacingX < 0 || spacingX > 1000) {
        issues.push({ field: 'watermark.tiling.spacingX', message: '水平间距必须在 0–1000 之间' })
      }
      if (!Number.isInteger(spacingY) || spacingY < 0 || spacingY > 1000) {
        issues.push({ field: 'watermark.tiling.spacingY', message: '垂直间距必须在 0–1000 之间' })
      }
      if (!isFiniteNumber(angle) || angle < -180 || angle > 180) {
        issues.push({ field: 'watermark.tiling.angle', message: '旋转角度必须在 -180°–180° 之间' })
      }
    }
  }

  if (output.quality !== undefined && (output.format === 'jpeg' || output.format === 'webp')) {
    if (!Number.isInteger(output.quality) || output.quality < 1 || output.quality > 100) {
      issues.push({ field: 'output.quality', message: '输出质量必须在 1–100 之间' })
    }
  }

  if (output.fileStem !== undefined) {
    const message = validateOutputFileStem(output.fileStem)
    if (message) issues.push({ field: 'output.fileStem', message })
  }

  return issues
}

export function clamp(
  value: number,
  min: number,
  max: number,
  fallback: number = min,
): number {
  if (!Number.isFinite(value)) return fallback
  return Math.min(max, Math.max(min, value))
}
