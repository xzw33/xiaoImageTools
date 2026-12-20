import { describe, expect, it } from 'vitest'
import type { CompositeConfig } from '../types'
import {
  clamp,
  defaultOutputFileStem,
  validateCompositeConfig,
  validateOutputFileStem,
} from '../validators'

function validConfig(): CompositeConfig {
  return {
    inputs: ['C:/images/a.png'],
    layout: { columns: 3, gap: 8, padding: 16, fit: 'contain' },
    background: { type: 'color', rgba: [255, 255, 255, 255] },
    output: { format: 'png', quality: 90 },
  }
}

describe('validateCompositeConfig', () => {
  it('accepts a valid default config', () => {
    expect(validateCompositeConfig(validConfig())).toEqual([])
  })

  it('requires at least one input', () => {
    const config = validConfig()
    config.inputs = []
    const issues = validateCompositeConfig(config)
    expect(issues.some((i) => i.field === 'inputs')).toBe(true)
  })

  it('validates layout ranges', () => {
    const config = validConfig()
    config.layout.columns = 21
    config.layout.gap = -1
    config.layout.padding = 201
    const fields = validateCompositeConfig(config).map((i) => i.field)
    expect(fields).toContain('layout.columns')
    expect(fields).toContain('layout.gap')
    expect(fields).toContain('layout.padding')
  })

  it('rejects non-integer columns', () => {
    const config = validConfig()
    config.layout.columns = 2.5
    expect(validateCompositeConfig(config).map((i) => i.field)).toContain('layout.columns')
  })

  it('validates optional cell size and target width', () => {
    const config = validConfig()
    config.layout.cellSize = { width: 0, height: 100 }
    config.layout.targetWidth = 50000
    const fields = validateCompositeConfig(config).map((i) => i.field)
    expect(fields).toContain('layout.cellSize.width')
    expect(fields).toContain('layout.targetWidth')
  })

  it('validates background image config', () => {
    const config = validConfig()
    config.background = { type: 'image', path: '', opacity: 2, fit: 'cover' }
    const fields = validateCompositeConfig(config).map((i) => i.field)
    expect(fields).toContain('background.path')
    expect(fields).toContain('background.opacity')
  })

  it('accepts transparent background without issues', () => {
    const config = validConfig()
    config.background = { type: 'transparent' }
    expect(validateCompositeConfig(config)).toEqual([])
  })

  it('validates watermark scale, opacity, offset and tiling', () => {
    const config = validConfig()
    config.watermark = {
      path: 'C:/images/wm.png',
      anchor: 'bottomRight',
      offset: { x: 1.5, y: 0 },
      scale: 0.001,
      opacity: 1.5,
      tiling: { spacingX: 2000, spacingY: -1, angle: 200 },
    }
    const fields = validateCompositeConfig(config).map((i) => i.field)
    expect(fields).toContain('watermark.scale')
    expect(fields).toContain('watermark.opacity')
    expect(fields).toContain('watermark.offset')
    expect(fields).toContain('watermark.tiling.spacingX')
    expect(fields).toContain('watermark.tiling.spacingY')
    expect(fields).toContain('watermark.tiling.angle')
  })

  it('accepts a valid watermark', () => {
    const config = validConfig()
    config.watermark = {
      path: 'C:/images/wm.png',
      anchor: 'center',
      offset: { x: 0, y: 0 },
      scale: 0.2,
      opacity: 0.8,
      tiling: { spacingX: 20, spacingY: 20, angle: -30 },
    }
    expect(validateCompositeConfig(config)).toEqual([])
  })

  it('only validates quality for jpeg and webp', () => {
    const config = validConfig()
    config.output = { format: 'jpeg', quality: 101 }
    expect(validateCompositeConfig(config).map((i) => i.field)).toContain('output.quality')

    config.output = { format: 'png', quality: 101 }
    expect(validateCompositeConfig(config)).toEqual([])
  })

  it('validates a custom output file stem', () => {
    const config = validConfig()
    config.output = { format: 'png', quality: 90, fileStem: '角色总览' }
    expect(validateCompositeConfig(config)).toEqual([])

    for (const invalid of ['', 'a/b', 'CON', '角色.png', '名称 ', '名称.']) {
      config.output.fileStem = invalid
      expect(validateCompositeConfig(config).map((i) => i.field)).toContain('output.fileStem')
    }
    expect(validateOutputFileStem('v1.2')).toBeNull()
    expect(validateOutputFileStem('collage 2026')).toBeNull()
  })
})

describe('clamp', () => {
  it('clamps and falls back for NaN', () => {
    expect(clamp(5, 0, 10)).toBe(5)
    expect(clamp(-5, 0, 10)).toBe(0)
    expect(clamp(50, 0, 10)).toBe(10)
    expect(clamp(Number.NaN, 2, 10)).toBe(2)
    expect(clamp(Number.NaN, 2, 10, 7)).toBe(7)
  })
})

describe('defaultOutputFileStem', () => {
  it('uses the roster name input as the default filename stem', () => {
    expect(defaultOutputFileStem(' 菲比+洛可可 ')).toBe('菲比+洛可可')
    expect(defaultOutputFileStem('菲比，洛可可')).toBe('菲比，洛可可')
    expect(defaultOutputFileStem('   \n ')).toBeUndefined()
    expect(defaultOutputFileStem('')).toBeUndefined()
  })
})
