// Draws the DMG window background with AppKit, so packaging needs no image
// tools beyond Xcode.
//
//   swift artwork.swift background <directory>
//     Writes background.png (660 × 480 points) and background@2x.png into
//     <directory>; dmgbuild combines the two into a HiDPI TIFF.
//
// The layout constants here and in dmg-settings.py describe the same window.

import AppKit

// Taller than the window's content (420 points under a title bar), so no
// macOS title bar height leaves an undrawn strip at the bottom.
let windowSize = NSSize(width: 660, height: 480)
let backgroundColor = NSColor(srgbRed: 0xf4 / 255, green: 0xf2 / 255, blue: 0xf8 / 255, alpha: 1)
let titleColor = NSColor(srgbRed: 0x14 / 255, green: 0x12 / 255, blue: 0x1c / 255, alpha: 1)
let secondaryColor = NSColor(srgbRed: 0x6c / 255, green: 0x68 / 255, blue: 0x7a / 255, alpha: 1)
// Icon centers, measured from the top left as Finder does (dmg-settings.py).
let iconCenterY: CGFloat = 228
let appCenterX: CGFloat = 190
let applicationsCenterX: CGFloat = 470

func fail(_ message: String) -> Never {
    FileHandle.standardError.write(Data("artwork.swift: \(message)\n".utf8))
    exit(1)
}

/// Renders `draw` into a bitmap of `size` points at `scale` pixels per point,
/// with a flipped (top-left origin) coordinate system.
func render(size: NSSize, scale: CGFloat, _ draw: () -> Void) -> NSBitmapImageRep {
    guard let bitmap = NSBitmapImageRep(
        bitmapDataPlanes: nil, pixelsWide: Int(size.width * scale), pixelsHigh: Int(size.height * scale),
        bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
        colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0
    ) else { fail("cannot allocate a bitmap") }
    bitmap.size = size
    guard let bitmapContext = NSGraphicsContext(bitmapImageRep: bitmap) else { fail("cannot draw into a bitmap") }
    // The context already maps points to pixels. Flip it and tell AppKit, so
    // text is laid out upright.
    let cgContext = bitmapContext.cgContext
    cgContext.translateBy(x: 0, y: size.height)
    cgContext.scaleBy(x: 1, y: -1)
    let context = NSGraphicsContext(cgContext: cgContext, flipped: true)
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = context
    draw()
    context.flushGraphics()
    NSGraphicsContext.restoreGraphicsState()
    return bitmap.retagging(with: .sRGB) ?? bitmap
}

func write(_ bitmap: NSBitmapImageRep, to url: URL) {
    guard let data = bitmap.representation(using: .png, properties: [:]) else { fail("cannot encode \(url.path)") }
    do { try data.write(to: url) } catch { fail("cannot write \(url.path): \(error)") }
}

func font(_ name: String, _ size: CGFloat, fallback weight: NSFont.Weight) -> NSFont {
    NSFont(name: name, size: size) ?? NSFont.systemFont(ofSize: size, weight: weight)
}

/// Draws `text` centered horizontally on the window, its line box centered on `centerY`.
func drawCentered(_ text: String, centerY: CGFloat, font: NSFont, color: NSColor, kern: CGFloat) {
    let string = NSAttributedString(string: text, attributes: [.font: font, .foregroundColor: color, .kern: kern])
    let size = string.size()
    string.draw(at: NSPoint(x: (windowSize.width - size.width) / 2, y: centerY - size.height / 2))
}

func drawBackground() {
    backgroundColor.setFill()
    NSRect(origin: .zero, size: windowSize).fill()
    drawCentered("Install Celesta", centerY: 78, font: font("HelveticaNeue-Medium", 38, fallback: .medium),
                 color: titleColor, kern: -0.6)
    drawCentered("Drag to Applications", centerY: 122, font: font("HelveticaNeue", 16, fallback: .regular),
                 color: secondaryColor, kern: 0)
    // Lucide's arrow-right (M5 12h14 and m12 5 7 7-7 7 on a 24-unit grid),
    // scaled up with a fixed, thin stroke.
    let unit: CGFloat = 2.6
    let origin = NSPoint(x: (appCenterX + applicationsCenterX) / 2 - 12 * unit, y: iconCenterY - 12 * unit)
    func point(_ x: CGFloat, _ y: CGFloat) -> NSPoint { NSPoint(x: origin.x + x * unit, y: origin.y + y * unit) }
    let arrow = NSBezierPath()
    arrow.move(to: point(5, 12))
    arrow.line(to: point(19, 12))
    arrow.move(to: point(12, 5))
    arrow.line(to: point(19, 12))
    arrow.line(to: point(12, 19))
    arrow.lineWidth = 1.75
    arrow.lineCapStyle = .round
    arrow.lineJoinStyle = .round
    secondaryColor.setStroke()
    arrow.stroke()
}

let arguments = CommandLine.arguments.dropFirst()
switch (arguments.first, arguments.count) {
case ("background", 2):
    let directory = URL(fileURLWithPath: arguments[arguments.startIndex + 1], isDirectory: true)
    write(render(size: windowSize, scale: 1, drawBackground), to: directory.appendingPathComponent("background.png"))
    write(render(size: windowSize, scale: 2, drawBackground), to: directory.appendingPathComponent("background@2x.png"))
default:
    fail("usage: artwork.swift background <directory>")
}
