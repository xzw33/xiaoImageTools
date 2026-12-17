import { beforeEach, describe, expect, it } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { isSupportedImagePath, useCompositeStore } from '../composite'

beforeEach(() => {
  setActivePinia(createPinia())
})

describe('composite store inputs', () => {
  it('adds inputs with dedupe', () => {
    const store = useCompositeStore()
    store.addInputs(['C:/a.png', 'C:/b.png', 'C:/a.png', ''])
    expect(store.config.inputs).toEqual(['C:/a.png', 'C:/b.png'])
    store.addInputs(['C:/b.png', 'C:/c.jpg'])
    expect(store.config.inputs).toEqual(['C:/a.png', 'C:/b.png', 'C:/c.jpg'])
  })

  it('removes and reorders inputs', () => {
    const store = useCompositeStore()
    store.addInputs(['a.png', 'b.png', 'c.png', 'd.png'])
    store.moveInput(0, 2)
    expect(store.config.inputs).toEqual(['b.png', 'c.png', 'a.png', 'd.png'])
    store.moveInput(3, 1)
    expect(store.config.inputs).toEqual(['b.png', 'd.png', 'c.png', 'a.png'])
    store.removeInput(1)
    expect(store.config.inputs).toEqual(['b.png', 'c.png', 'a.png'])
    // 越界操作不产生副作用
    store.moveInput(0, 99)
    store.removeInput(99)
    expect(store.config.inputs).toEqual(['b.png', 'c.png', 'a.png'])
    store.clearInputs()
    expect(store.config.inputs).toEqual([])
  })

  it('recognizes supported image paths', () => {
    expect(isSupportedImagePath('C:/x/a.PNG')).toBe(true)
    expect(isSupportedImagePath('C:/x/a.JPEG')).toBe(true)
    expect(isSupportedImagePath('C:/x/a.webp')).toBe(true)
    expect(isSupportedImagePath('C:/x/a.bmp')).toBe(true)
    expect(isSupportedImagePath('C:/x/a.gif')).toBe(false)
    expect(isSupportedImagePath('C:/x/a')).toBe(false)
  })
})

describe('composite store watermark', () => {
  it('sets defaults and replaces path while keeping settings', () => {
    const store = useCompositeStore()
    store.setWatermark('C:/wm1.png', { width: 100, height: 50 })
    const wm = store.config.watermark
    expect(wm).toBeDefined()
    expect(wm?.path).toBe('C:/wm1.png')
    expect(wm?.anchor).toBe('bottomRight')
    expect(wm?.scale).toBe(0.18)
    expect(wm?.opacity).toBe(0.85)
    expect(wm?.offset).toEqual({ x: 24, y: 24 })
    expect(store.watermarkMeta).toEqual({ width: 100, height: 50 })

    wm!.anchor = 'topLeft'
    wm!.tiling = { spacingX: 10, spacingY: 10, angle: 0 }
    store.setWatermark('C:/wm2.png', { width: 200, height: 100 })
    expect(store.config.watermark?.path).toBe('C:/wm2.png')
    expect(store.config.watermark?.anchor).toBe('topLeft')
    expect(store.config.watermark?.tiling).toEqual({ spacingX: 10, spacingY: 10, angle: 0 })
  })

  it('resets offset and removes watermark', () => {
    const store = useCompositeStore()
    store.setWatermark('C:/wm.png', null)
    store.config.watermark!.offset = { x: 5, y: 6 }
    store.resetWatermarkOffset()
    expect(store.config.watermark?.offset).toEqual({ x: 0, y: 0 })
    store.removeWatermark()
    expect(store.config.watermark).toBeUndefined()
    expect(store.watermarkMeta).toBeNull()
  })
})

describe('composite store progress & history', () => {
  it('applies progress events', () => {
    const store = useCompositeStore()
    store.applyProgress({ type: 'started', totalItems: 3, outputWidth: 1200, outputHeight: 800 })
    expect(store.outputSize).toEqual({ width: 1200, height: 800 })
    expect(store.progress).toBeNull()

    store.applyProgress({ type: 'phase', phase: 'decoding', current: 2, total: 3 })
    expect(store.progress).toEqual({ phase: 'decoding', current: 2, total: 3 })

    store.applyProgress({ type: 'phase', phase: 'encoding', current: 1, total: 1 })
    store.applyProgress({
      type: 'done',
      outputPath: 'C:/out.png',
      width: 1200,
      height: 800,
      elapsedMs: 42,
    })
    expect(store.progress).toBeNull()

    store.applyProgress({ type: 'failed', message: 'boom' })
    expect(store.progress).toBeNull()
    expect(store.error).toEqual({ kind: 'unknown', message: 'boom' })
  })

  it('stores newest history first and caps at 50', () => {
    const store = useCompositeStore()
    store.pushHistory({
      id: '1',
      outputPath: 'C:/a.png',
      width: 10,
      height: 10,
      elapsedMs: 1,
      createdAt: 1,
      format: 'png',
    })
    expect(store.history).toHaveLength(1)
    for (let i = 0; i < 60; i++) {
      store.pushHistory({
        id: String(i + 2),
        outputPath: `C:/b${i}.png`,
        width: 10,
        height: 10,
        elapsedMs: 1,
        createdAt: i + 2,
        format: 'png',
      })
    }
    expect(store.history).toHaveLength(50)
    expect(store.history[0].id).toBe('61')
    store.clearHistory()
    expect(store.history).toEqual([])
  })

  it('clearPreview resets preview state', () => {
    const store = useCompositeStore()
    store.previewUrl = 'asset://x'
    store.previewSize = { width: 100, height: 100 }
    store.outputSize = { width: 1000, height: 1000 }
    store.error = { kind: 'io', message: 'x' }
    store.progress = { phase: 'decoding', current: 1, total: 2 }
    store.clearPreview()
    expect(store.previewUrl).toBeNull()
    expect(store.previewSize).toBeNull()
    expect(store.outputSize).toBeNull()
    expect(store.error).toBeNull()
    expect(store.progress).toBeNull()
  })
})
