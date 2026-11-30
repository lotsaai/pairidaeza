// Hosted macOS runners boot at 1024×768, shorter than the 800–900pt windows the desktop UI tests open;
// macOS keeps such windows on screen by cutting off their bottom, where the sidebar footer and composer sit.
import CoreGraphics
import Foundation

// Largest test window (1400×900) plus the menu bar and title bar.
let minWidth = 1400
let minHeight = 1000

let display = CGMainDisplayID()

func hasRoom() -> Bool {
    let bounds = CGDisplayBounds(display)
    return Int(bounds.width) >= minWidth && Int(bounds.height) >= minHeight
}

func fail(_ message: String) -> Never {
    FileHandle.standardError.write(Data("\(message)\n".utf8))
    exit(1)
}

print("Display before: \(CGDisplayBounds(display))")
if hasRoom() { exit(0) }

let modes = (CGDisplayCopyAllDisplayModes(display, nil) as? [CGDisplayMode]) ?? []
guard let mode = modes
    .filter({ $0.width >= minWidth && $0.height >= minHeight })
    .min(by: { $0.width * $0.height < $1.width * $1.height })
else {
    fail("No display mode of at least \(minWidth)×\(minHeight); available: \(modes.map { "\($0.width)×\($0.height)" })")
}

var config: CGDisplayConfigRef?
guard CGBeginDisplayConfiguration(&config) == .success, let config else { fail("Cannot begin display configuration") }
guard CGConfigureDisplayWithDisplayMode(config, display, mode, nil) == .success else {
    CGCancelDisplayConfiguration(config)
    fail("Cannot select \(mode.width)×\(mode.height)")
}
// forSession: the mode outlives this process, for the test steps that follow.
guard CGCompleteDisplayConfiguration(config, .forSession) == .success else { fail("Cannot apply \(mode.width)×\(mode.height)") }

// The new mode takes a moment to show in the display's bounds.
for _ in 0..<80 where !hasRoom() { Thread.sleep(forTimeInterval: 0.1) }
guard hasRoom() else { fail("Display stayed at \(CGDisplayBounds(display)) after selecting \(mode.width)×\(mode.height)") }
print("Display after: \(CGDisplayBounds(display))")
