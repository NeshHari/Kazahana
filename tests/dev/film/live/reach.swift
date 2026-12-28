// reach SECONDS (swiftc -O reach.swift): how many new pictures of VMware Fusion's screen reach the Mac, and when. It looks at no picture
// and keeps none. late.py asks the machine itself, and that doesn't know what was lost on the way out.
import ScreenCaptureKit
import Foundation
final class O: NSObject, SCStreamOutput { var t: [Double] = []; var idle = 0; var tb = mach_timebase_info()
  func stream(_ s: SCStream, didOutputSampleBuffer b: CMSampleBuffer, of k: SCStreamOutputType) {
    guard let a = (CMSampleBufferGetSampleAttachmentsArray(b, createIfNecessary: false) as? [[SCStreamFrameInfo: Any]])?.first, let r = a[.status] as? Int else { return }
    if r == SCFrameStatus.complete.rawValue, let d = a[.displayTime] as? UInt64 { t.append(Double(d) * Double(tb.numer) / Double(tb.denom) / 1e9) } else { idle += 1 } } }
let long = Double(CommandLine.arguments[1])!, o = O(); mach_timebase_info(&o.tb); let done = DispatchSemaphore(value: 0)
Task { do {
  let c = try await SCShareableContent.excludingDesktopWindows(true, onScreenWindowsOnly: true)
  let w = c.windows.filter { $0.owningApplication?.bundleIdentifier == "com.vmware.fusion" }.max { $0.frame.width * $0.frame.height < $1.frame.width * $1.frame.height }!
  let d = c.displays.first { $0.frame.contains(w.frame) }!; let f = SCContentFilter(display: d, including: [w.owningApplication!], exceptingWindows: [])
  let s = SCStreamConfiguration(); s.width = 2560; s.height = 1440; s.queueDepth = 8; s.minimumFrameInterval = CMTime(value: 1, timescale: 120); s.showsCursor = false
  let st = SCStream(filter: f, configuration: s, delegate: nil); try st.addStreamOutput(o, type: .screen, sampleHandlerQueue: DispatchQueue(label: "q")); try await st.startCapture()
  let z = Date().timeIntervalSince1970, m = Double(mach_absolute_time()) * Double(o.tb.numer) / Double(o.tb.denom) / 1e9; try await Task.sleep(nanoseconds: UInt64(long * 1e9)); try await st.stopCapture()
  print("begin", z, "pictures", o.t.count); var line = ""; for i in 0..<Int(long * 4) { line += "\(o.t.filter { Int(($0 - m) * 4) == i && $0 >= m }.count) " }; print("new pictures in each quarter of a second (15 is all):", line) } catch { print("error", error) }; done.signal() }
done.wait()
