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
func stroke(_ p: NSBezierPath, _ width: CGFloat, _ color: NSColor) {
    p.lineWidth = width; p.lineCapStyle = .round; p.lineJoinStyle = .round
    color.setStroke(); p.stroke()
}
/// `halves` alternating humps from `from`, each `step` wide and `amp` high.
func squiggle(from: NSPoint, step: CGFloat, amp: CGFloat, halves: Int) -> NSBezierPath {
    let p = NSBezierPath(); p.move(to: from)
    for i in 0..<halves {
        let x = from.x + step * CGFloat(i), y = from.y + (i % 2 == 0 ? 1 : -1) * amp * 4 / 3
        p.curve(to: NSPoint(x: x + step, y: from.y), controlPoint1: NSPoint(x: x + step * 0.364, y: y), controlPoint2: NSPoint(x: x + step * 0.636, y: y))
    }
    return p
}

/// The icon is itself one keycap (1024 x 1024 canvas, 824 pt body as in Apple's icon grid). Its legend is a typo squiggle
/// that resolves into a check: curvy = wrong, crisp = right. No letters, so it belongs to no language.
/// `small` is the 16-64 px cut: one hump, heavier strokes, same silhouette.
func draw(small: Bool) {
    let body = rounded(NSRect(x: 100, y: 100, width: 824, height: 824), 186)
    shadowed(rgb(0x000000, 0.3), blur: 24, dy: -10) { rgb(0x3021A0).setFill(); body.fill() }
    NSGradient(starting: rgb(0x3D2EC0), ending: rgb(0x3021A0))!.draw(in: body, angle: -90)
    let face = rounded(NSRect(x: 160, y: 250, width: 704, height: 638), 138)
    NSGradient(starting: rgb(0x625CF6), ending: rgb(0x4A3EE0))!.draw(in: face, angle: -90)

    let wrong = rgb(0xFFA38B), right = rgb(0xFFFFFF)
    let check = NSBezierPath()
    if small {
        stroke(squiggle(from: NSPoint(x: 262, y: 575), step: 150, amp: 95, halves: 1), 96, wrong)
        check.move(to: NSPoint(x: 412, y: 575)); check.line(to: NSPoint(x: 500, y: 445)); check.line(to: NSPoint(x: 762, y: 715))
        stroke(check, 100, right)
    } else {
        stroke(squiggle(from: NSPoint(x: 238, y: 560), step: 88, amp: 36, halves: 3), 56, wrong)
        check.move(to: NSPoint(x: 502, y: 560)); check.line(to: NSPoint(x: 584, y: 462)); check.line(to: NSPoint(x: 780, y: 700))
        stroke(check, 82, right)
    }
}

func png(_ px: Int, small: Bool = false, from master: NSImage? = nil) -> Data {
    let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: px, pixelsHigh: px, bitsPerSample: 8, samplesPerPixel: 4,
                               hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
    // shadows ignore the transform, so draw once at full size and scale the picture down
    if let master {
        NSGraphicsContext.current!.imageInterpolation = .high
        master.draw(in: NSRect(x: 0, y: 0, width: px, height: px))
    } else { draw(small: small) }
    NSGraphicsContext.current!.flushGraphics()
    return rep.representation(using: .png, properties: [:])!
}
let full = png(1024), fullImage = NSImage(data: full)!
let smallImage = NSImage(data: png(1024, small: true))!
func scaled(_ px: Int) -> Data { px == 1024 ? full : png(px, small: px <= 64, from: px <= 64 ? smallImage : fullImage) }

let fm = FileManager.default
let set = fm.temporaryDirectory.appendingPathComponent("KeyFix-\(getpid()).iconset")
try fm.createDirectory(at: set, withIntermediateDirectories: true)
for s in [16, 32, 128, 256, 512] {
    try scaled(s).write(to: set.appendingPathComponent("icon_\(s)x\(s).png"))
    try scaled(s * 2).write(to: set.appendingPathComponent("icon_\(s)x\(s)@2x.png"))
}
let p = Process()
p.executableURL = URL(fileURLWithPath: "/usr/bin/iconutil")
p.arguments = ["-c", "icns", set.path, "-o", "assets/KeyFix.icns"]
try p.run(); p.waitUntilExit()
try? fm.removeItem(at: set)
exit(p.terminationStatus)
