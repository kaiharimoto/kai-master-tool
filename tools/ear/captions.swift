// The words in a picture, a line each, by the system's own reading: VoiceOver writes what it says in a panel on the screen.
//
//     swiftc -O tools/ear/captions.swift -o captions && ./captions <picture.png>
import AppKit
import Vision

guard CommandLine.arguments.count > 1,
      let picture = NSImage(contentsOfFile: CommandLine.arguments[1]),
      let pixels = picture.cgImage(forProposedRect: nil, context: nil, hints: nil)
else { fputs("no picture\n", stderr); exit(1) }
let reads = VNRecognizeTextRequest()
reads.recognitionLevel = .accurate
reads.usesLanguageCorrection = false
do { try VNImageRequestHandler(cgImage: pixels).perform([reads]) } catch { fputs("\(error)\n", stderr); exit(1) }
for line in reads.results ?? [] {
    if let words = line.topCandidates(1).first { print(words.string) }
}
