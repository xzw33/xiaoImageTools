import type { Anchor, Offset, Rect, Size } from './types'

/** 将 content 以 contain 方式居中放入 container，返回其在 container 内的矩形 */
export function containRect(container: Size, content: Size): Rect {
  if (
    container.width <= 0 ||
    container.height <= 0 ||
    content.width <= 0 ||
    content.height <= 0
  ) {
    return { x: 0, y: 0, width: 0, height: 0 }
  }
  const scale = Math.min(container.width / content.width, container.height / content.height)
  const width = content.width * scale
  const height = content.height * scale
  return {
    x: (container.width - width) / 2,
    y: (container.height - height) / 2,
    width,
    height,
  }
}

/** offset 正数向内、负数向外；返回 offset 正方向对应的画布方向 */
export function anchorDirection(anchor: Anchor): { x: 1 | -1; y: 1 | -1 } {
  switch (anchor) {
    case 'topRight':
      return { x: -1, y: 1 }
    case 'bottomLeft':
      return { x: 1, y: -1 }
    case 'bottomRight':
      return { x: -1, y: -1 }
    default:
      return { x: 1, y: 1 }
  }
}

export function anchorOrigin(output: Size, watermark: Size, anchor: Anchor): { x: number; y: number } {
  switch (anchor) {
    case 'topLeft':
      return { x: 0, y: 0 }
    case 'topRight':
      return { x: output.width - watermark.width, y: 0 }
    case 'bottomLeft':
      return { x: 0, y: output.height - watermark.height }
    case 'bottomRight':
      return {
        x: output.width - watermark.width,
        y: output.height - watermark.height,
      }
    case 'center':
      return {
        x: (output.width - watermark.width) / 2,
        y: (output.height - watermark.height) / 2,
      }
  }
}

/** 水印在输出画布中的像素尺寸（宽度 = 输出宽度 × scale，高度按原始宽高比） */
export function watermarkSizeInOutput(output: Size, natural: Size | null, scale: number): Size {
  if (!natural || natural.width <= 0 || natural.height <= 0 || scale <= 0) {
    return { width: 0, height: 0 }
  }
  const width = Math.max(1, Math.round(output.width * scale))
  const height = Math.max(1, Math.round(width * (natural.height / natural.width)))
  return { width, height }
}

export interface WatermarkPlacementInput {
  output: Size
  watermarkNatural: Size | null
  scale: number
  anchor: Anchor
  offset: Offset
}

/** 输出坐标系中的水印矩形（单点锚定位置） */
export function watermarkRectInOutput(input: WatermarkPlacementInput): Rect {
  const wmSize = watermarkSizeInOutput(input.output, input.watermarkNatural, input.scale)
  const base = anchorOrigin(input.output, wmSize, input.anchor)
  const dir = anchorDirection(input.anchor)
  return {
    x: base.x + input.offset.x * dir.x,
    y: base.y + input.offset.y * dir.y,
    width: wmSize.width,
    height: wmSize.height,
  }
}

/** 输出坐标系矩形 → 预览显示坐标（display 为预览图在屏幕上的显示尺寸） */
export function outputRectToDisplay(rect: Rect, output: Size, display: Size): Rect {
  const sx = output.width > 0 ? display.width / output.width : 0
  const sy = output.height > 0 ? display.height / output.height : 0
  return {
    x: rect.x * sx,
    y: rect.y * sy,
    width: rect.width * sx,
    height: rect.height * sy,
  }
}

/** 拖拽位移（显示像素）→ 输出像素偏移增量（已按锚点方向换算，可直接累加到 offset） */
export function dragDeltaToOffsetDelta(
  deltaDisplay: { dx: number; dy: number },
  output: Size,
  display: Size,
  anchor: Anchor,
): Offset {
  const sx = display.width > 0 ? output.width / display.width : 0
  const sy = display.height > 0 ? output.height / display.height : 0
  const dir = anchorDirection(anchor)
  return {
    x: Math.round(deltaDisplay.dx * sx) * dir.x,
    y: Math.round(deltaDisplay.dy * sy) * dir.y,
  }
}
