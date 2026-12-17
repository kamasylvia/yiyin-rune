globalThis.document = globalThis.document || { fonts: new Map() }
const m = require('./util.bundle.cjs')
module.exports = {
  toRoman: m.toRoman,
  charToNumberChar: m.charToNumberChar,
  loadImage: m.loadImage,
  importFont: m.importFont,
  createCanvas: m.createCanvas,
}
