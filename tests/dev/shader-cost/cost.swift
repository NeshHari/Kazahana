import Metal
import Foundation
import simd
// cost DIR[,DIR...] WIDTH HEIGHT : how many milliseconds the graphics card needs for a
// frame of each scene, by its own timer. Several folders take turns, so that a changing
// clock speed or other work affects all of them alike, and the lowest of many tries
// counts. Started by ./run.
//   D/L night or day, h/l full or on battery, r at rest, c a window closing
struct U { var m = matrix_identity_float4x4; var op: Float = 1, light: Float = 0, quality: Float = 1, mist: Float = 0, par: Float = 0, part: Float = 0, wake: Float = 0, sun: Float = 0, wind: Float = 0; var pad: Float = 0; var area = SIMD2<Float>(0,0), origin = SIMD2<Float>(0.5,0.5), pad2 = SIMD2<Float>(0,0) }
let a = CommandLine.arguments, dir = a[1], W = Int(a[2])!, H = Int(a[3])!, raw = a.count > 5 ? a[5] : nil
let only = ProcessInfo.processInfo.environment["ONLY"]?.split(separator: " ").map(String.init)
let dev = MTLCreateSystemDefaultDevice()!, q = dev.makeCommandQueue()!
precondition(MemoryLayout<U>.offset(of: \U.area)! == 104)
let vs = "#include <metal_stdlib>\nusing namespace metal; struct O { float4 p [[position]]; float2 t [[user(locn0)]]; }; vertex O v(uint i [[vertex_id]]) { float2 t = float2((i<<1)&2, i&2); O o; o.t = float2(t.x, t.y); o.p = float4(t.x*2-1, 1-t.y*2, 0, 1); return o; }"
let vf = try! dev.makeLibrary(source: vs, options: nil).makeFunction(name: "v")!
let td = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm, width: W, height: H, mipmapped: false)
td.usage = [.renderTarget]; td.storageMode = .shared
let tex = dev.makeTexture(descriptor: td)!
let GX = 64, GY = 40
var verts: [SIMD8<Float>] = [], idx: [UInt16] = []
for j in 0...GY { for i in 0...GX { let a = Float(i)/Float(GX), b = Float(j)/Float(GY); verts.append([a*2-1, 1-b*2, 0, 1, a, b, 0, 0])
  if i < GX && j < GY { let o = UInt16(j*(GX+1)+i), n = UInt16(GX+1); idx += [o, o+1, o+n, o+1, o+n+1, o+n] } } }
let vb = dev.makeBuffer(bytes: verts, length: verts.count*32)!, ib = dev.makeBuffer(bytes: idx, length: idx.count*2)!
let states: [(String, (inout U) -> Void)] = [("rest", { _ in }), ("hop", { $0.par = 0.45; $0.mist = 0.7; $0.sun = -0.4; $0.wind = 0.5 }), ("close", { $0.part = 0.8; $0.wake = 0.6; $0.mist = 1.2; $0.sun = 0.6; $0.wind = 0.8; $0.par = -0.3; $0.origin = [0.3, 0.7] })]
for s in ["yoake","susuki","garyu","nagisa"] where only?.contains(s) ?? true {
  let psos: [(MTLRenderPipelineState, Bool)] = dir.split(separator: ",").map { dir in
    let src = try! String(contentsOfFile: "\(dir)/\(s).metal", encoding: .utf8)
    let lib = try! dev.makeLibrary(source: src, options: nil)
    let p = MTLRenderPipelineDescriptor(); p.vertexFunction = vf; p.fragmentFunction = lib.makeFunction(name: "main0")!; p.colorAttachments[0].pixelFormat = .rgba8Unorm
    let vsrc = try? String(contentsOfFile: "\(dir)/\(s).vmetal", encoding: .utf8)
    if let vsrc {
      let v = try! dev.makeLibrary(source: vsrc, options: nil); p.vertexFunction = v.makeFunction(name: "main0")!
      let vd = MTLVertexDescriptor(); vd.attributes[0].format = .float4; vd.attributes[0].bufferIndex = 10; vd.attributes[1].format = .float2; vd.attributes[1].offset = 16; vd.attributes[1].bufferIndex = 10; vd.layouts[10].stride = 32; p.vertexDescriptor = vd }
    return (try! dev.makeRenderPipelineState(descriptor: p), vsrc != nil) }
  var line = s.padding(toLength: 8, withPad: " ", startingAt: 0)
  for light in [Float(0), 1] { for qual in [Float(1), 0] { for (name, set) in states {
    if (name == "hop" || (qual == 0 && name == "close")) && raw == nil { continue }
    var u = U(); u.light = light; u.quality = qual; u.area = [Float(W), Float(H)]; set(&u)
    var t = [[Double]](repeating: [], count: psos.count)
    for _ in 0..<(raw == nil ? 40 : 1) { for (k, (pso, mesh)) in psos.enumerated() {
      let b = q.makeCommandBuffer()!
      for _ in 0..<(raw == nil ? 6 : 1) {
        let r = MTLRenderPassDescriptor(); r.colorAttachments[0].texture = tex; r.colorAttachments[0].loadAction = .dontCare; r.colorAttachments[0].storeAction = .store
        let e = b.makeRenderCommandEncoder(descriptor: r)!; e.setRenderPipelineState(pso); e.setFragmentBytes(&u, length: MemoryLayout<U>.stride, index: 0); if mesh { e.setVertexBytes(&u, length: MemoryLayout<U>.stride, index: 0); e.setVertexBuffer(vb, offset: 0, index: 10); e.drawIndexedPrimitives(type: .triangle, indexCount: idx.count, indexType: .uint16, indexBuffer: ib, indexBufferOffset: 0) } else { e.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3) }; e.endEncoding()
      }
      b.commit(); b.waitUntilCompleted(); t[k].append((b.gpuEndTime - b.gpuStartTime) * 1000 / 6)
    } }
    line += String(format: " %@%@%@=", light == 1 ? "L" : "D", qual == 1 ? "h" : "l", String(name.prefix(1))) + t.map { String(format: "%.3f", $0.min()!) }.joined(separator: ">")
    if let raw { var d = [UInt8](repeating: 0, count: W*H*4); tex.getBytes(&d, bytesPerRow: W*4, from: MTLRegionMake2D(0,0,W,H), mipmapLevel: 0); try! Data(d).write(to: URL(fileURLWithPath: "\(raw)/\(s)-\(light == 1 ? "L" : "D")\(qual == 1 ? "h" : "l")-\(name).rgba")) }
  } } }
  if raw == nil { print(line) }
}
