// Draws the KeyFix icon and writes assets/KeyFix.icns.  Run from the repo root: swift tools/make_icon.swift
import AppKit

func rgb(_ hex: Int, _ a: CGFloat = 1) -> NSColor {
    NSColor(srgbRed: CGFloat(hex >> 16 & 255) / 255, green: CGFloat(hex >> 8 & 255) / 255, blue: CGFloat(hex & 255) / 255, alpha: a)
}
func rounded(_ r: NSRect, _ radius: CGFloat) -> NSBezierPath { NSBezierPath(roundedRect: r, xRadius: radius, yRadius: radius) }
func shadowed(_ color: NSColor, blur: CGFloat, dy: CGFloat, _ draw: () -> Void) {
    NSGraphicsContext.saveGraphicsState()
    let s = NSShadow(); s.shadowColor = color; s.shadowBlurRadius = blur; s.shadowOffset = NSSize(width: 0, height: dy); s.set()
    draw()
    NSGraphicsContext.restoreGraphicsState()
}
/// Centers the glyph's actual outline (not its line box) on a point.
func glyph(_ text: String, font: NSFont, color: NSColor, center: NSPoint) {
    let line = CTLineCreateWithAttributedString(NSAttributedString(string: text, attributes: [.font: font, .foregroundColor: color]))
    let ctx = NSGraphicsContext.current!.cgContext
    let b = CTLineGetBoundsWithOptions(line, .useGlyphPathBounds)
    ctx.textPosition = CGPoint(x: center.x - b.midX, y: center.y - b.midY)
    CTLineDraw(line, ctx)
}
func keycap(_ r: NSRect, side: NSColor, top: NSGradient, text: String, font: NSFont, ink: NSColor, shift: NSSize = .zero) {
    shadowed(rgb(0x0B1038, 0.45), blur: 40, dy: -18) { side.setFill(); rounded(r, 84).fill() }
    let face = NSRect(x: r.minX + 22, y: r.minY + 52, width: r.width - 44, height: r.height - 70)
    top.draw(in: rounded(face, 66), angle: -90)
    glyph(text, font: font, color: ink, center: NSPoint(x: face.midX + shift.width, y: face.midY + shift.height))
}

func draw() { // 1024 x 1024 canvas, 824 pt body as in Apple's icon grid
    let body = rounded(NSRect(x: 100, y: 100, width: 824, height: 824), 186)
    shadowed(rgb(0x000000, 0.3), blur: 24, dy: -10) { rgb(0x3B4FE0).setFill(); body.fill() }
    NSGradient(starting: rgb(0x6C8BFF), ending: rgb(0x3A2FC4))!.draw(in: body, angle: -90)

    // back key: the wrong letter, muted.  front key: the right one.
    keycap(NSRect(x: 190, y: 440, width: 370, height: 390), side: rgb(0x2C2A93),
           top: NSGradient(starting: rgb(0x6A78EC), ending: rgb(0x5058D0))!,
           text: "A", font: .systemFont(ofSize: 200, weight: .semibold), ink: rgb(0xFFFFFF, 0.8),
           shift: NSSize(width: -52, height: 26)) // keep the letter clear of the front key
    keycap(NSRect(x: 394, y: 190, width: 440, height: 460), side: rgb(0xB9C0E6),
           top: NSGradient(starting: rgb(0xFFFFFF), ending: rgb(0xEEF1FF))!,
           text: "א", font: NSFont(name: "ArialHebrew-Bold", size: 450) ?? .systemFont(ofSize: 390, weight: .bold), ink: rgb(0x3A2FC4))
}

func png(_ px: Int) -> Data {
    let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: px, pixelsHigh: px, bitsPerSample: 8, samplesPerPixel: 4,
                               hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
    // shadows ignore the transform, so draw once at full size and scale the picture down
    if px == 1024 { draw() } else {
        NSGraphicsContext.current!.imageInterpolation = .high
        master.draw(in: NSRect(x: 0, y: 0, width: px, height: px))
    }
    NSGraphicsContext.current!.flushGraphics()
    return rep.representation(using: .png, properties: [:])!
}
let full = png(1024)
let master = NSImage(data: full)!

let fm = FileManager.default
let set = fm.temporaryDirectory.appendingPathComponent("KeyFix-\(getpid()).iconset")
try fm.createDirectory(at: set, withIntermediateDirectories: true)
for s in [16, 32, 128, 256, 512] {
    try png(s).write(to: set.appendingPathComponent("icon_\(s)x\(s).png"))
    try (s == 512 ? full : png(s * 2)).write(to: set.appendingPathComponent("icon_\(s)x\(s)@2x.png"))
}
let p = Process()
p.executableURL = URL(fileURLWithPath: "/usr/bin/iconutil")
p.arguments = ["-c", "icns", set.path, "-o", "assets/KeyFix.icns"]
try p.run(); p.waitUntilExit()
try? fm.removeItem(at: set)
exit(p.terminationStatus)
