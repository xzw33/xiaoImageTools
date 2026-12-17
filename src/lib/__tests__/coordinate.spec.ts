import { describe, expect, it } from 'vitest'
import {
  anchorDirection,
  anchorOrigin,
  containRect,
  dragDeltaToOffsetDelta,
  outputRectToDisplay,
  watermarkRectInOutput,
  watermarkSizeInOutput,
} from '../coordinate'

describe('containRect', () => {
  it('fits wide content and centers vertically', () => {
    expect(containRect({ width: 400, height: 300 }, { width: 200, height: 100 })).toEqual({
      x: 0,
      y: 50,
      width: 400,
      height: 200,
    })
  })

  it('fits tall content and centers horizontally', () => {
    const rect = containRect({ width: 400, height: 300 }, { width: 100, height: 200 })
    expect(rect).toEqual({ x: 125, y: 0, width: 150, height: 300 })
  })

  it('returns an empty rect for zero sizes', () => {
    expect(containRect({ width: 0, height: 100 }, { width: 10, height: 10 })).toEqual({
      x: 0,
      y: 0,
      width: 0,
      height: 0,
    })
  })
})

describe('anchor helpers', () => {
  it('maps positive offset direction inward for each anchor', () => {
    expect(anchorDirection('topLeft')).toEqual({ x: 1, y: 1 })
    expect(anchorDirection('topRight')).toEqual({ x: -1, y: 1 })
    expect(anchorDirection('bottomLeft')).toEqual({ x: 1, y: -1 })
    expect(anchorDirection('bottomRight')).toEqual({ x: -1, y: -1 })
    expect(anchorDirection('center')).toEqual({ x: 1, y: 1 })
  })

  it('computes anchor origins', () => {
    const output = { width: 100, height: 80 }
    const wm = { width: 20, height: 10 }
    expect(anchorOrigin(output, wm, 'topLeft')).toEqual({ x: 0, y: 0 })
    expect(anchorOrigin(output, wm, 'topRight')).toEqual({ x: 80, y: 0 })
    expect(anchorOrigin(output, wm, 'bottomLeft')).toEqual({ x: 0, y: 70 })
    expect(anchorOrigin(output, wm, 'bottomRight')).toEqual({ x: 80, y: 70 })
    expect(anchorOrigin(output, wm, 'center')).toEqual({ x: 40, y: 35 })
  })
})

describe('watermarkRectInOutput', () => {
  const output = { width: 1000, height: 500 }
  const natural = { width: 200, height: 100 }

  it('scales watermark width by scale and keeps aspect ratio', () => {
    expect(watermarkSizeInOutput(output, natural, 0.2)).toEqual({ width: 200, height: 100 })
    expect(watermarkSizeInOutput(output, null, 0.2)).toEqual({ width: 0, height: 0 })
  })

  it('places watermark at bottomRight with inward offset', () => {
    const rect = watermarkRectInOutput({
      output,
      watermarkNatural: natural,
      scale: 0.2,
      anchor: 'bottomRight',
      offset: { x: 10, y: 20 },
    })
    // x = 1000 - 200 - 10 = 790, y = 500 - 100 - 20 = 380
    expect(rect).toEqual({ x: 790, y: 380, width: 200, height: 100 })
  })

  it('places bottomLeft using dynamic canvas size with inward offset', () => {
    const rect = watermarkRectInOutput({
      output: { width: 640, height: 360 },
      watermarkNatural: { width: 320, height: 180 },
      scale: 0.1,
      anchor: 'bottomLeft',
      offset: { x: 5, y: 7 },
    })
    // 水印 64×36；x = 0 + 5 = 5，y = 360 - 36 - 7 = 317
    expect(rect).toEqual({ x: 5, y: 317, width: 64, height: 36 })
  })

  it('lets negative offset move outward', () => {
    const rect = watermarkRectInOutput({
      output,
      watermarkNatural: natural,
      scale: 0.1,
      anchor: 'topLeft',
      offset: { x: -5, y: -3 },
    })
    expect(rect).toEqual({ x: -5, y: -3, width: 100, height: 50 })
  })

  it('places center with offset translation', () => {
    const rect = watermarkRectInOutput({
      output,
      watermarkNatural: natural,
      scale: 0.1,
      anchor: 'center',
      offset: { x: 12, y: -8 },
    })
    // center origin: (1000-100)/2=450, (500-50)/2=225
    expect(rect).toEqual({ x: 462, y: 217, width: 100, height: 50 })
  })
})

describe('display mapping', () => {
  it('scales output rect into display coordinates', () => {
    const rect = outputRectToDisplay(
      { x: 100, y: 50, width: 200, height: 100 },
      { width: 1000, height: 500 },
      { width: 500, height: 250 },
    )
    expect(rect).toEqual({ x: 50, y: 25, width: 100, height: 50 })
  })

  it('converts drag deltas to output pixel offset deltas with anchor direction', () => {
    const output = { width: 1000, height: 500 }
    const display = { width: 500, height: 250 }
    // 显示上向右 10px、向上 4px → 输出 +20px, -8px
    expect(
      dragDeltaToOffsetDelta({ dx: 10, dy: -4 }, output, display, 'topLeft'),
    ).toEqual({ x: 20, y: -8 })
    // bottomRight 的 offset 向内为反向：向右拖 → offset.x 减小
    expect(
      dragDeltaToOffsetDelta({ dx: 10, dy: -4 }, output, display, 'bottomRight'),
    ).toEqual({ x: -20, y: 8 })
  })

  it('returns zero deltas when display size is zero', () => {
    expect(
      dragDeltaToOffsetDelta({ dx: 10, dy: 10 }, { width: 100, height: 100 }, { width: 0, height: 0 }, 'center'),
    ).toEqual({ x: 0, y: 0 })
  })
})
