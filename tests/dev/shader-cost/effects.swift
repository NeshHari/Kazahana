import Metal
import MetalKit
import Foundation
// effects DIR SPEC OUT : how many milliseconds the graphics card needs for each effect,
// by its own timer, and a picture of each in OUT. SPEC is a list of
//   { "name", "shader", "size": [w, h], "set": { uniform: number or [..] }, "with": { sampler: picture }, "rings": { .. } }
// Uniforms are found by their names, so a shader may change without this. "rings"
// draws rings.frag first, as the engine does, and includes its time. "parts" is a list of such
// entries, each with its place "at" on the item, drawn in one go. Started by ./effects.
struct Item: Decodable { let name, shader: String; let size: [Int]; let set: [String: Value]; let with: [String: String]?; let rings: [String: Value]?; let at: [Double]?; let parts: [Item]? }
enum Value: Decodable { case all([Float])
  init(from d: Decoder) throws { let c = try d.singleValueContainer(); if let x = try? c.decode(Float.self) { self = .all([x]) } else { self = .all(try c.decode([Float].self)) } }
  var floats: [Float] { if case .all(let f) = self { return f }; return [] } }
let a = CommandLine.arguments, dir = a[1], out = a[3]
let spec = try! JSONDecoder().decode([Item].self, from: Data(contentsOf: URL(fileURLWithPath: a[2])))
let dev = MTLCreateSystemDefaultDevice()!, queue = dev.makeCommandQueue()!, loader = MTKTextureLoader(device: dev)
let vs = "#include <metal_stdlib>\nusing namespace metal; struct O { float4 p [[position]]; float2 t [[user(locn0)]]; }; vertex O v(uint i [[vertex_id]]) { float2 t = float2((i<<1)&2, i&2); O o; o.t = t; o.p = float4(t.x*2-1, 1-t.y*2, 0, 1); return o; }"
let vf = try! dev.makeLibrary(source: vs, options: nil).makeFunction(name: "v")!
let sd = MTLSamplerDescriptor(); sd.minFilter = .linear; sd.magFilter = .linear; let sampler = dev.makeSamplerState(descriptor: sd)!
func texture(_ w: Int, _ h: Int, _ f: MTLPixelFormat) -> MTLTexture { let t = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: f, width: w, height: h, mipmapped: false); t.usage = [.renderTarget, .shaderRead]; t.storageMode = .shared; return dev.makeTexture(descriptor: t)! }
struct Pass { let state: MTLRenderPipelineState; var bytes: [UInt8]; let at: Int; var tex: [(Int, MTLTexture)]; let target: MTLTexture; var place: MTLViewport? = nil }
func pass(_ shader: String, _ set: [String: Value], _ with: [String: MTLTexture], _ target: MTLTexture, blend: Bool) -> Pass {
  let lib = try! dev.makeLibrary(source: String(contentsOfFile: "\(dir)/\(shader).metal", encoding: .utf8), options: nil)
  let p = MTLRenderPipelineDescriptor(); p.vertexFunction = vf; p.fragmentFunction = lib.makeFunction(name: "main0")!
  let c = p.colorAttachments[0]!; c.pixelFormat = target.pixelFormat; c.isBlendingEnabled = blend
  c.sourceRGBBlendFactor = .one; c.sourceAlphaBlendFactor = .one; c.destinationRGBBlendFactor = .oneMinusSourceAlpha; c.destinationAlphaBlendFactor = .oneMinusSourceAlpha
  var r: MTLRenderPipelineReflection?
  let s = try! dev.makeRenderPipelineState(descriptor: p, options: [.bindingInfo, .bufferTypeInfo], reflection: &r)
  var bytes = [UInt8](), at = 0, tex: [(Int, MTLTexture)] = []
  for b in r!.fragmentBindings {
    if let b = b as? MTLBufferBinding { bytes = [UInt8](repeating: 0, count: b.bufferDataSize); at = b.index
      // A name that is reserved in Metal (thread) comes back with a 0 at its end.
      for m in b.bufferStructType!.members { let v = m.name == "qt_Opacity" ? [1] : (set[m.name] ?? set[String(m.name.dropLast())])?.floats ?? []
        if v.isEmpty && !m.name.hasPrefix("qt_") { print("  \(shader): \(m.name) is not set") }
        v.withUnsafeBytes { raw in for (i, x) in raw.enumerated() { bytes[m.offset + i] = x } } } }
    if b.type == .texture { if let t = with[b.name] { tex.append((b.index, t)) } else { print("  \(shader): no picture for \(b.name)") } } }
  return Pass(state: s, bytes: bytes, at: at, tex: tex, target: target) }
func draw(_ all: [Pass], _ b: MTLCommandBuffer, load: Bool) {
  let r = MTLRenderPassDescriptor(); r.colorAttachments[0].texture = all[0].target; r.colorAttachments[0].loadAction = load ? .load : .clear; r.colorAttachments[0].storeAction = .store
  let e = b.makeRenderCommandEncoder(descriptor: r)!
  for p in all { e.setRenderPipelineState(p.state); if let v = p.place { e.setViewport(v) }
  if !p.bytes.isEmpty { e.setFragmentBytes(p.bytes, length: p.bytes.count, index: p.at) }
  for (i, t) in p.tex { e.setFragmentTexture(t, index: i); e.setFragmentSamplerState(sampler, index: i) }
  e.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3) }; e.endEncoding() }
for it in spec {
  let W = it.size[0], H = it.size[1], target = texture(W, H, .rgba8Unorm)
  func pictures(_ it: Item) -> [String: MTLTexture] { (it.with ?? [:]).mapValues { try! loader.newTexture(URL: URL(fileURLWithPath: $0), options: [.SRGB: false]) } }
  // Each of them is a separate render pass.
  var with = pictures(it), passes: [[Pass]] = []
  if let r = it.rings { let row = texture(Int(r["width"]!.floats[0]), 1, .rgba16Float); passes.append([pass("rings", r, [:], row, blend: false)]); with["rings"] = row }
  if let parts = it.parts { passes.append(parts.map { var p = pass($0.shader, $0.set, pictures($0), target, blend: true)
    p.place = MTLViewport(originX: $0.at![0], originY: $0.at![1], width: Double($0.size[0]), height: Double($0.size[1]), znear: 0, zfar: 1); return p }) }
  else { passes.append([pass(it.shader, it.set, with, target, blend: true)]) }
  var best = 1e9
  for _ in 0..<40 { let b = queue.makeCommandBuffer()!; for _ in 0..<6 { for p in passes { draw(p, b, load: true) } }; b.commit(); b.waitUntilCompleted(); best = min(best, (b.gpuEndTime - b.gpuStartTime) * 1000 / 6) }
  let b = queue.makeCommandBuffer()!; for p in passes { draw(p, b, load: false) }; b.commit(); b.waitUntilCompleted()
  print(it.name.padding(toLength: 16, withPad: " ", startingAt: 0) + String(format: "%5d x %-5d %.3f ms", W, H, best))
  var d = [UInt8](repeating: 0, count: W * H * 4); target.getBytes(&d, bytesPerRow: W * 4, from: MTLRegionMake2D(0, 0, W, H), mipmapLevel: 0)
  let cg = CGContext(data: &d, width: W, height: H, bitsPerComponent: 8, bytesPerRow: W * 4, space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!.makeImage()!
  let to = CGImageDestinationCreateWithURL(URL(fileURLWithPath: "\(out)/\(it.name).png") as CFURL, "public.png" as CFString, 1, nil)!; CGImageDestinationAddImage(to, cg, nil); CGImageDestinationFinalize(to)
}
