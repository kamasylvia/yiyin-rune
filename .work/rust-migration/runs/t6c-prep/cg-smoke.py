#!/usr/bin/env python3
"""pyobjc 调 CoreGraphics 的冒烟测试：逐步找出哪种传参方式能画出一个字形并读回像素。"""

import ctypes
import sys

import Quartz
from CoreText import CTFontCreateWithName, CTFontGetGlyphsForCharacters

WIDTH, HEIGHT = 200, 120
mode = sys.argv[1] if len(sys.argv) > 1 else "image"


def read_via_image(context):
    image = Quartz.CGBitmapContextCreateImage(context)
    provider = Quartz.CGImageGetDataProvider(image)
    data = Quartz.CGDataProviderCopyData(provider)
    return bytes(data)


print("1 建上下文", flush=True)
if mode == "buffer":
    buffer = bytearray(WIDTH * HEIGHT * 4)
    context = Quartz.CGBitmapContextCreate(buffer, WIDTH, HEIGHT, 8, WIDTH * 4, Quartz.CGColorSpaceCreateDeviceRGB(),
                                           Quartz.kCGImageAlphaPremultipliedLast)
else:
    context = Quartz.CGBitmapContextCreate(None, WIDTH, HEIGHT, 8, WIDTH * 4, Quartz.CGColorSpaceCreateDeviceRGB(),
                                           Quartz.kCGImageAlphaPremultipliedLast)
print("  上下文", context, flush=True)

print("2 建字体", flush=True)
font = CTFontCreateWithName("PingFangSC-Semibold", 73.348, None)
print("  ", font, flush=True)

print("3 设字体与矩阵", flush=True)
Quartz.CGContextSetFont(context, font)
Quartz.CGContextSetFontSize(context, 73.348)
Quartz.CGContextSetShouldAntialias(context, True)
Quartz.CGContextSetAllowsFontSubpixelPositioning(context, True)
Quartz.CGContextSetAllowsFontSubpixelQuantization(context, False)
Quartz.CGContextSetRGBFillColor(context, 1.0, 1.0, 1.0, 1.0)
Quartz.CGContextTranslateCTM(context, 0, HEIGHT)
Quartz.CGContextScaleCTM(context, 1, -1)
Quartz.CGContextSetTextMatrix(context, Quartz.CGAffineTransformMake(1.0, 0.0, 0.0, -1.0, 0.0, 0.0))

print("4 画字形", flush=True)
glyphs = (ctypes.c_uint16 * 2)(0, 0)
chars = "5"
utf16 = chars.encode("utf-16-le")
cg_chars = (ctypes.c_uint16 * 1).from_buffer_copy(utf16)
CTFontGetGlyphsForCharacters(font, cg_chars, glyphs, 1)
gid = glyphs[0]
print("  字形号", gid, flush=True)
arr = (ctypes.c_uint16 * 1)(gid)
import array
import CoreText
from pathlib import Path


def save(context, name):
    image = Quartz.CGBitmapContextCreateImage(context)
    url = Quartz.CFURLCreateFromFileSystemRepresentation(None, str(Path(__file__).with_name(name)).encode("utf-8"),
                                                          len(str(Path(__file__).with_name(name)).encode("utf-8")), False)
    dest = Quartz.CGImageDestinationCreateWithURL(url, "public.png", 1, None)
    Quartz.CGImageDestinationAddImage(dest, image, None)
    Quartz.CGImageDestinationFinalize(dest)


for label, matrix, position, call in (
    ("翻转矩阵 + CTFontDrawGlyphs", Quartz.CGAffineTransformMake(1.0, 0.0, 0.0, -1.0, 0.0, 0.0), (20.0, 90.0), "ct"),
    ("单位矩阵（y 向上）+ CTFontDrawGlyphs", Quartz.CGAffineTransformIdentity, (20.0, 30.0), "ct"),
    ("翻转矩阵 + ShowGlyphsAtPositions", Quartz.CGAffineTransformMake(1.0, 0.0, 0.0, -1.0, 0.0, 0.0), (20.0, 90.0), "cg"),
    ("单位矩阵 + ShowGlyphsAtPositions", Quartz.CGAffineTransformIdentity, (20.0, 30.0), "cg"),
):
    print("  试", label, flush=True)
    Quartz.CGContextSaveGState(context)
    Quartz.CGContextClearRect(context, Quartz.CGRectMake(0, 0, WIDTH, HEIGHT))
    Quartz.CGContextSetTextMatrix(context, matrix)
    positions_arg = [Quartz.CGPointMake(*position)]
    try:
        if call == "ct":
            CoreText.CTFontDrawGlyphs(font, [gid], positions_arg, 1, context)
        else:
            Quartz.CGContextShowGlyphsAtPositions(context, [gid], positions_arg, 1)
        Quartz.CGContextFlush(context)
        raw = read_via_image(context)
        alpha = raw[3::4]
        print("    alpha 非零像素数", sum(1 for v in alpha if v), "最大", max(alpha), flush=True)
        save(context, f"smoke-{len(label)}.png")
    except Exception as error:  # noqa: BLE001
        print("    失败：", error, flush=True)
    Quartz.CGContextRestoreGState(context)
sys.exit(0)
positions = [Quartz.CGPointMake(20.0, 90.0)]
print("  positions", positions, flush=True)
Quartz.CGContextShowGlyphsAtPositions(context, arr, positions, 1)

print("5 读像素", flush=True)
if mode == "buffer":
    raw = bytes(buffer)
else:
    raw = read_via_image(context)
alpha = raw[3::4]
ink = sum(1 for v in alpha if v)
print("alpha 非零像素数", ink, "最大", max(alpha), flush=True)
