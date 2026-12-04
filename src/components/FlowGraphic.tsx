import { useEffect, useRef, useState } from 'react'
import { Pause, Play } from 'lucide-react'
import type { Order } from '../model'

const tau = Math.PI * 2
const strandCount = 42
const segments = 100

// Each cross section rotates along a helix. The curved strand offsets give
// the surface a narrow folded edge that opens and closes as it travels.
function ribbon(width: number, height: number, time: number, order: number, band: number) {
  const phase = -.42 + .24 * Math.sin(time * .64) + order * .69
  const direction = band === 0 ? 1 : -1
  const center = new Float32Array(segments + 1)
  const spread = new Float32Array(segments + 1)
  const curve = new Float32Array(segments + 1)
  const depth = new Float32Array(segments + 1)
  const amplitude = height - 26
  for (let i = 0; i <= segments; i++) {
    const x = i / segments
    const angle = x * tau * 1.04 + phase
    const turn = angle + .94 + .52 * Math.sin(time * .68 - x * 4 + band) + .48 * order
    const bend = Math.sin(x * Math.PI)
    const radius = .133 + .053 * bend
    const drift = .044 * Math.sin(x * 5 - time * .45) * bend
    center[i] = height / 2 + amplitude * (direction * .264 * Math.sin(angle) + drift)
    spread[i] = amplitude * radius * Math.cos(turn)
    curve[i] = amplitude * .085 * Math.sin(turn)
    depth[i] = direction * Math.cos(angle)
  }

  function y(index: number, strand: number) {
    return center[index] + spread[index] * strand + curve[index] * (strand * strand - .5)
  }

  const lead = band === 0 ? 1 - order : order
  const hue = band === 0 ? 214 : 261
  const speed = time * .105
  const glint = (speed + .35 + .42 * lead) % 1
  return { width, y, depth, hue, glint, lead }
}

type Ribbon = ReturnType<typeof ribbon>

function drawBand(ctx: CanvasRenderingContext2D, band: Ribbon, front: boolean) {
  const { width, y, depth, hue, glint, lead } = band
  const dx = width / segments
  const light = ctx.createLinearGradient(0, 0, width, 0)
  const shade = ctx.createLinearGradient(0, 0, width, 0)
  for (let i = 0; i <= segments; i += 2) {
    const t = i / segments
    const distance = Math.abs(t - glint)
    const gleam = Math.exp(-Math.pow(Math.min(distance, 1 - distance) * 7, 2))
    const lum = 63 + 14 * depth[i] + 14 * gleam + lead * 4
    light.addColorStop(t, 'hsl(' + (hue + depth[i] * 4) + ' 100% ' + lum + '%)')
    shade.addColorStop(t, 'hsl(' + hue + ' 58% ' + (18 + 5 * depth[i] + 6 * gleam) + '%)')
  }

  // Split the two ribbons at their crests, where their depth changes and
  // they are far apart. This keeps each crossing in the correct paint order.
  let start = 0
  while (start < segments) {
    let end = start + 1
    while (end < segments && (depth[end] > 0) === (depth[start] > 0)) end++
    if ((depth[start] > 0) === front) {
      ctx.globalAlpha = .94
      ctx.fillStyle = shade
      ctx.beginPath()
      for (let i = start; i <= end; i++) ctx.lineTo(i * dx, y(i, -1))
      for (let i = end; i >= start; i--) ctx.lineTo(i * dx, y(i, 1))
      ctx.fill()
      ctx.strokeStyle = light
      for (let k = 0; k <= strandCount; k++) {
        const strand = 2 * k / strandCount - 1
        const edge = Math.abs(strand)
        ctx.globalAlpha = (.32 + .44 * edge * edge + .09 * lead) * (front ? 1 : .72)
        ctx.lineWidth = k % 7 === 0 ? 1.12 : .65
        ctx.beginPath()
        for (let i = start; i <= end; i++) ctx.lineTo(i * dx, y(i, strand))
        ctx.stroke()
      }
      const head = glint * segments
      if (head >= start && head < end) {
        const i = Math.floor(head)
        const x = head * dx
        const lane = .69
        const py = y(i, lane) + (head - i) * (y(i + 1, lane) - y(i, lane))
        const spark = ctx.createRadialGradient(x, py, 0, x, py, 16)
        spark.addColorStop(0, '#f4f7ff')
        spark.addColorStop(.13, 'hsl(' + hue + ' 100% 83% / .9)')
        spark.addColorStop(1, 'hsl(' + hue + ' 100% 58% / 0)')
        ctx.globalAlpha = .8
        ctx.fillStyle = spark
        ctx.fillRect(x - 16, py - 16, 32, 32)
      }
    }
    start = end
  }
  ctx.globalAlpha = 1
}

function render(ctx: CanvasRenderingContext2D, width: number, height: number, time: number, order: number) {
  ctx.clearRect(0, 0, width, height)
  const a = ribbon(width, height, time, order, 0)
  const b = ribbon(width, height, time, order, 1)
  drawBand(ctx, a, false)
  drawBand(ctx, b, false)
  drawBand(ctx, a, true)
  drawBand(ctx, b, true)
}

export function FlowGraphic({order}: {order: Order}) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const [paused, setPaused] = useState(false)
  const [reduced, setReduced] = useState(() => matchMedia('(prefers-reduced-motion: reduce)').matches)
  const target = order === 'ab' ? 0 : 1
  const progress = useRef(target)
  const elapsed = useRef(0)

  useEffect(() => {
    const media = matchMedia('(prefers-reduced-motion: reduce)')
    const update = () => setReduced(media.matches)
    media.addEventListener('change', update)
    return () => media.removeEventListener('change', update)
  }, [])

  useEffect(() => {
    const element = canvas.current
    const ctx = element?.getContext('2d')
    if (!element || !ctx) return
    let width = 0
    let height = 0
    let frame = 0
    let visible = true
    let last = 0
    const still = reduced || paused
    if (still) progress.current = target

    function paint() {
      if (width && height && ctx) render(ctx, width, height, elapsed.current, progress.current)
    }
    function animate(now: number) {
      const delta = Math.min(64, now - last)
      if (delta >= 1000 / 40) {
        last = now
        elapsed.current += delta / 1000
        progress.current += (target - progress.current) * (1 - Math.exp(-delta / 175))
        paint()
      }
      frame = requestAnimationFrame(animate)
    }
    function syncPlayback() {
      cancelAnimationFrame(frame)
      if (visible && !document.hidden && !still) {
        last = performance.now()
        frame = requestAnimationFrame(animate)
      }
    }
    function resize() {
      if (!element || !ctx) return
      width = element.clientWidth
      height = element.clientHeight
      const ratio = Math.min(window.devicePixelRatio, 2)
      element.width = Math.round(width * ratio)
      element.height = Math.round(height * ratio)
      ctx.setTransform(ratio, 0, 0, ratio, 0, 0)
      paint()
    }
    const size = new ResizeObserver(resize)
    const visibility = new IntersectionObserver(([entry]) => {
      visible = entry.isIntersecting
      syncPlayback()
    })
    resize()
    size.observe(element)
    visibility.observe(element)
    document.addEventListener('visibilitychange', syncPlayback)
    return () => {
      cancelAnimationFrame(frame)
      size.disconnect()
      visibility.disconnect()
      document.removeEventListener('visibilitychange', syncPlayback)
    }
  }, [paused, reduced, target])

  return <div className="flow-stage">
    <div className="flow-grid"/>
    <div className="flow-glow"/>
    <canvas ref={canvas} aria-hidden="true"/>
    <span className="flow-guide guide-a"><i/>Vault A</span>
    <span className="flow-guide guide-b"><i/>Vault B</span>
    {!reduced && <button className="motion-toggle" type="button"
      onClick={() => setPaused(value => !value)}
      aria-label={paused ? 'Play flow animation' : 'Pause flow animation'}
      title={paused ? 'Play animation' : 'Pause animation'}>
      {paused ? <Play size={13}/> : <Pause size={13}/>}
    </button>}
  </div>
}
