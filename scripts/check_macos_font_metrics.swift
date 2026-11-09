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
let fittedName = "ProteinViewGeometryFineDots12-Regular"
let fittedURL = root.appendingPathComponent("assets/fonts/\(fittedName).ttf")
precondition(CTFontManagerRegisterFontsForURL(fittedURL as CFURL, .process, nil))
guard let fitted = NSFont(name: fittedName, size: 12) else { fatalError("12 pt font unavailable") }
let fittedRows = ceil(fitted.ascender) + ceil(-fitted.descender) + ceil(fitted.leading)
precondition(fittedRows == 16)
precondition(ceil(fitted.maximumAdvancement.width) == 8)
report.append(["font": fittedName, "size": 12, "rounded_cell_height": fittedRows,
               "rounded_cell_width": ceil(fitted.maximumAdvancement.width),
               "ascent": fitted.ascender, "descent": fitted.descender])
let data = try JSONSerialization.data(withJSONObject: report, options: [.prettyPrinted, .sortedKeys])
print(String(decoding: data, as: UTF8.self))
