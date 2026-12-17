/**
 * 确定性 fixtures 生成器：生成带 EXIF 的测试 JPEG 与 manifest.json。
 *
 * 使用固定种子的伪随机数与渐变、几何色块合成图片；同参数重复生成时逐字节一致。
 */
import { Buffer } from 'node:buffer'
import { execFileSync } from 'node:child_process'
import fs from 'node:fs'
import path from 'node:path'
import process from 'node:process'
import { fileURLToPath } from 'node:url'
import sharp from 'sharp'

type BrightnessTier = '<15' | '15-20' | '20-40' | 'normal'

interface FixtureSpec {
  name: string
  width: number
  height: number
  orientation: number
  brightnessTier: BrightnessTier
  seed: number
  /** 非空时生成对应档位的灰度暗图；为空时生成彩色普通亮度图。 */
  darkBase?: number
  make?: string
  model?: string
  lensMake?: string
  lensModel?: string
}

interface ManifestItem {
  file: string
  path: string
  width: number
  height: number
  orientation: number
  brightnessTier: BrightnessTier
  averageBrightness: number
  exifTags: Record<string, string | number>
}

const specs: FixtureSpec[] = [
  {
    name: 'nikon_z62_landscape.jpg',
    width: 6048,
    height: 4024,
    orientation: 1,
    brightnessTier: 'normal',
    seed: 101,
    make: 'NIKON CORPORATION',
    model: 'NIKON Z 6_2',
    lensMake: 'NIKON',
    lensModel: 'NIKKOR Z 24-70mm f/2.8 S',
  },
  {
    name: 'sony_a7m4_portrait.jpg',
    width: 4024,
    height: 6048,
    orientation: 1,
    brightnessTier: 'normal',
    seed: 102,
    make: 'SONY',
    model: 'ILCE-7M4',
    lensMake: 'SONY',
    lensModel: 'FE 35mm F1.4 GM',
  },
  {
    name: 'canon_r5_square_dark.jpg',
    width: 3000,
    height: 3000,
    orientation: 1,
    brightnessTier: '<15',
    seed: 103,
    darkBase: 9,
    make: 'Canon',
    model: 'Canon EOS R5',
    lensMake: 'Canon',
    lensModel: 'RF50mm F1.2 L USM',
  },
  {
    name: 'fujifilm_xt5_pano_dark2.jpg',
    width: 8000,
    height: 2000,
    orientation: 1,
    brightnessTier: '15-20',
    seed: 104,
    darkBase: 17.2,
    make: 'FUJIFILM',
    model: 'X-T5',
    lensMake: 'FUJIFILM',
    lensModel: 'XF33mmF1.4 R LM WR',
  },
  {
    name: 'dji_fc3582_small_dark3.jpg',
    width: 1200,
    height: 900,
    orientation: 1,
    brightnessTier: '20-40',
    seed: 105,
    darkBase: 29,
    make: 'DJI',
    model: 'FC3582',
    lensMake: 'DJI',
    lensModel: '24.0 mm f/1.7',
  },
  {
    name: 'apple_iphone15pro_landscape.jpg',
    width: 6048,
    height: 4024,
    orientation: 1,
    brightnessTier: 'normal',
    seed: 106,
    make: 'Apple',
    model: 'iPhone 15 Pro',
    lensMake: 'Apple',
    lensModel: 'iPhone 15 Pro back triple camera 6.765mm f/1.78',
  },
  {
    name: 'nikon_z62_orientation6.jpg',
    width: 6048,
    height: 4024,
    orientation: 6,
    brightnessTier: 'normal',
    seed: 107,
    make: 'NIKON CORPORATION',
    model: 'NIKON Z 6_2',
    lensMake: 'NIKON',
    lensModel: 'NIKKOR Z 50mm f/1.8 S',
  },
  {
    name: 'sony_a7m4_square.jpg',
    width: 3000,
    height: 3000,
    orientation: 1,
    brightnessTier: 'normal',
    seed: 108,
    make: 'SONY',
    model: 'ILCE-7M4',
    lensMake: 'SONY',
    lensModel: 'FE 24-70mm F2.8 GM II',
  },
  {
    name: 'canon_landscape_normal.jpg',
    width: 6048,
    height: 4024,
    orientation: 1,
    brightnessTier: 'normal',
    seed: 109,
    make: 'Canon',
    model: 'Canon EOS 5D Mark IV',
    lensMake: 'Canon',
    lensModel: 'EF24-70mm f/2.8L II USM',
  },
  {
    name: 'fujifilm_x100vi_portrait.jpg',
    width: 4024,
    height: 6048,
    orientation: 1,
    brightnessTier: 'normal',
    seed: 110,
    make: 'FUJIFILM',
    model: 'X100VI',
    lensMake: 'FUJIFILM',
    lensModel: '23mm F2',
  },
  {
    name: 'dji_mavic3_pano.jpg',
    width: 8000,
    height: 2000,
    orientation: 1,
    brightnessTier: 'normal',
    seed: 111,
    make: 'DJI',
    model: 'Mavic 3',
    lensMake: 'DJI',
    lensModel: 'Hasselblad L2D-20c',
  },
  {
    name: 'noexif_small_normal.jpg',
    width: 1200,
    height: 900,
    orientation: 1,
    brightnessTier: 'normal',
    seed: 112,
  },
]

/** 固定种子伪随机数生成器。 */
function mulberry32(seed: number) {
  let state = seed >>> 0
  return () => {
    state = (state + 0x6D2B79F5) >>> 0
    let t = state
    t = Math.imul(t ^ (t >>> 15), t | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

/** 生成渐变背景与若干几何色块组成的 RGB 原始像素。 */
function generateRaw(spec: FixtureSpec) {
  const { width: w, height: h, seed } = spec
  const rand = mulberry32(seed)
  const buf = Buffer.allocUnsafe(w * h * 3)
  const dark = typeof spec.darkBase === 'number'

  const baseR = dark ? spec.darkBase! : 70 + rand() * 120
  const baseG = dark ? spec.darkBase! : 70 + rand() * 120
  const baseB = dark ? spec.darkBase! : 70 + rand() * 120
  const gradAmpR = dark ? 1.6 : 30
  const gradAmpG = dark ? 1.6 : 30
  const gradAmpB = dark ? 1.6 : 30
  const angle = rand() * Math.PI * 2
  const dirX = Math.cos(angle)
  const dirY = Math.sin(angle)

  for (let y = 0; y < h; y++) {
    const ny = (y / h - 0.5) * dirY
    for (let x = 0; x < w; x++) {
      const nx = (x / w - 0.5) * dirX
      const g = nx + ny
      const i = (y * w + x) * 3
      buf[i] = clampByte(baseR + g * gradAmpR)
      buf[i + 1] = clampByte(baseG + g * gradAmpG)
      buf[i + 2] = clampByte(baseB + g * gradAmpB)
    }
  }

  // 几何色块：伪随机确定位置、尺寸与颜色。
  const blockCount = 5
  for (let n = 0; n < blockCount; n++) {
    const bw = Math.max(1, Math.floor(w * (0.08 + rand() * 0.22)))
    const bh = Math.max(1, Math.floor(h * (0.08 + rand() * 0.22)))
    const bx = Math.floor(rand() * Math.max(1, w - bw))
    const by = Math.floor(rand() * Math.max(1, h - bh))
    const delta = dark ? (rand() - 0.5) * 1.2 : (rand() - 0.5) * 80
    const r = clampByte((dark ? baseR : 70 + rand() * 120) + delta)
    const g2 = clampByte((dark ? baseG : 70 + rand() * 120) + delta)
    const b = clampByte((dark ? baseB : 70 + rand() * 120) + delta)

    for (let y = by; y < by + bh; y++) {
      for (let x = bx; x < bx + bw; x++) {
        const i = (y * w + x) * 3
        buf[i] = r
        buf[i + 1] = g2
        buf[i + 2] = b
      }
    }
  }

  return buf
}

function clampByte(v: number) {
  if (v < 0) return 0
  if (v > 255) return 255
  return Math.round(v)
}

function averageBrightness(buf: Buffer) {
  let total = 0
  for (let i = 0; i < buf.length; i += 3) {
    total += (buf[i] + buf[i + 1] + buf[i + 2]) / 3
  }
  return total / (buf.length / 3)
}

function findExiftool() {
  const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..')
  const candidate = path.join(root, 'dist-electron', 'exiftool', process.platform === 'win32' ? 'exiftool.exe' : 'exiftool')
  if (fs.existsSync(candidate)) {
    return candidate
  }
  throw new Error(`未找到 exiftool: ${candidate}，请先运行 yarn build`)
}

function writeExif(exiftool: string, filePath: string, spec: FixtureSpec) {
  const tags: Record<string, string | number> = {
    Make: spec.make || '',
    Model: spec.model || '',
    LensMake: spec.lensMake || '',
    LensModel: spec.lensModel || '',
    FNumber: '2.8',
    ISO: '400',
    FocalLength: '50',
    FocalLengthIn35mmFormat: '50',
    ExposureTime: '1/125',
    DateTimeOriginal: '2024:01:02 03:04:05',
    ExposureCompensation: '0',
    WhiteBalance: 'Auto',
    ExposureProgram: 'Manual',
    MeteringMode: 'Multi-segment',
  }

  const args = ['-overwrite_original']
  for (const [key, value] of Object.entries(tags)) {
    args.push(`-${key}=${value}`)
  }
  if (spec.orientation !== 1) {
    args.push(`-Orientation#=${spec.orientation}`)
  }
  args.push(filePath)
  execFileSync(exiftool, args)
  return tags
}

/** 生成 fixtures 与 manifest.json，返回 manifest 路径。 */
export async function makeFixtures(outDir: string) {
  const dir = path.resolve(outDir)
  fs.mkdirSync(dir, { recursive: true })
  const exiftool = findExiftool()
  const manifest: ManifestItem[] = []

  for (const spec of specs) {
    const filePath = path.join(dir, spec.name)
    const raw = generateRaw(spec)
    const avg = averageBrightness(raw)

    await sharp(raw, {
      raw: { width: spec.width, height: spec.height, channels: 3 },
    })
      .jpeg({ quality: 92, chromaSubsampling: '4:4:4' })
      .toFile(filePath)

    const hasExif = Boolean(spec.make && spec.model)
    const exifTags = hasExif ? writeExif(exiftool, filePath, spec) : {}

    manifest.push({
      file: spec.name,
      path: filePath,
      width: spec.width,
      height: spec.height,
      orientation: spec.orientation,
      brightnessTier: spec.brightnessTier,
      averageBrightness: Math.round(avg * 100) / 100,
      exifTags,
    })
  }

  const manifestPath = path.join(dir, 'manifest.json')
  fs.writeFileSync(manifestPath, `${JSON.stringify({ fixtures: manifest }, null, 2)}\n`)
  return manifestPath
}
