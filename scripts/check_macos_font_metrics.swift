// Developer-only native metrics check; no Terminal access or profile changes.
import AppKit
import CoreText

let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
var report: [[String: Any]] = []
for name in ["ProteinViewGeometry-Regular", "ProteinViewGeometryFineDots-Regular"] {
    let url = root.appendingPathComponent("assets/fonts/\(name).ttf")
    precondition(CTFontManagerRegisterFontsForURL(url as CFURL, .process, nil))
    for size in [10.0, 20.0, 30.0] {
        guard let font = NSFont(name: name, size: size) else { fatalError("Font unavailable: \(name)") }
        // Terminal rounds ascent and descent independently. -300/1000 becomes
        // -3.0000305 at 10 pt in CoreText and therefore used to claim four rows.
        let rows = ceil(font.ascender) + ceil(-font.descender) + ceil(font.leading)
        precondition(rows == size * 1.2, "Extra character row: \(name), \(size), \(rows)")
        precondition(font.maximumAdvancement.width == size * 0.6)
        report.append(["font": name, "size": size, "rounded_cell_height": rows,
                       "ascent": font.ascender, "descent": font.descender])
    }
}
for size in stride(from: 6, through: 20, by: 2) {
    let name = (size == 10 || size == 20) ? "ProteinViewGeometryFineDots-Regular" : "ProteinViewGeometryFineDots\(size)-Regular"
    if size != 10 && size != 20 {
        let url = root.appendingPathComponent("assets/fonts/\(name).ttf")
        precondition(CTFontManagerRegisterFontsForURL(url as CFURL, .process, nil))
    }
    guard let font = NSFont(name: name, size: CGFloat(size)) else { fatalError("Font unavailable: \(name)") }
    let width = ceil(CGFloat(size) * 0.6)
    let rows = ceil(font.ascender) + ceil(-font.descender) + ceil(font.leading)
    precondition(rows == width * 2, "Extra cell rows: \(name), \(rows)")
    precondition(ceil(font.maximumAdvancement.width) == width, "Extra cell column: \(name)")
    report.append(["font":name, "size":size, "rounded_cell_height":rows,
                   "rounded_cell_width":width, "ascent":font.ascender, "descent":font.descender])
}
let data = try JSONSerialization.data(withJSONObject: report, options: [.prettyPrinted, .sortedKeys])
print(String(decoding: data, as: UTF8.self))
