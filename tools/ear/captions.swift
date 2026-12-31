// The words in VoiceOver's panel on a picture of the screen, by the system's own reading: it writes there what it says. Nothing where
// the panel is not up, which is dark whatever stands behind it.
//
//     swiftc -O tools/ear/captions.swift -o captions && ./captions <picture.png>
import AppKit
import Vision

guard CommandLine.arguments.count > 1,
      let picture = NSImage(contentsOfFile: CommandLine.arguments[1]),
      let pixels = picture.cgImage(forProposedRect: nil, context: nil, hints: nil)
else { fputs("no picture\n", stderr); exit(1) }
// Where the panel stands, from the left and the top, of a screen 1,024 by 768 (seen on macOS 15).
let panel = CGRect(x: 0.105, y: 0.778, width: 0.570, height: 0.124)
let wide = CGFloat(pixels.width), tall = CGFloat(pixels.height)
guard let own = pixels.cropping(to: CGRect(x: panel.minX * wide, y: panel.minY * tall, width: panel.width * wide, height: panel.height * tall))
else { exit(0) }
// Its last corner holds no words.
let ground = NSBitmapImageRep(cgImage: own).colorAt(x: own.width - 6, y: own.height - 6)?.usingColorSpace(.deviceRGB)
guard let ground, ground.brightnessComponent < 0.3 else { exit(0) }
let reads = VNRecognizeTextRequest()
reads.recognitionLevel = .accurate
reads.usesLanguageCorrection = false
do { try VNImageRequestHandler(cgImage: own).perform([reads]) } catch { fputs("\(error)\n", stderr); exit(1) }
// Lines in their order, as one; the cross that closes the panel is read as a letter.
let lines = (reads.results ?? []).sorted { $0.boundingBox.midY > $1.boundingBox.midY }.compactMap { $0.topCandidates(1).first?.string }
let said = lines.filter { !["X", "x", "\u{00d7}"].contains($0) }.joined(separator: " ")
if !said.isEmpty { print(said) }
