// Reads a .masc file into the plain numbers that face.js plays: read() of src/mascaron/masc.py, for the browser.
// The page uses it for a face that a visitor makes. The format: spec/masc-format.md

export async function faceOf(bytes) {
  const packed = new Blob([bytes.subarray(12)]).stream().pipeThrough(new DecompressionStream('deflate-raw'));
  const content = new Uint8Array(await new Response(packed).arrayBuffer()), view = new DataView(content.buffer), text = new TextDecoder(), part = {};
  for (let at = 0; at < content.length;) {
    const size = view.getUint32(at + 4, true);
    part[text.decode(content.subarray(at, at + 4))] = content.subarray(at + 8, at + 8 + size);
    at += 8 + size;
  }
  const numbers = name => {   // column by column, low bytes before high bytes, some as steps from the one before
    const p = part[name], rows = p[0] | p[1] << 8 | p[2] << 16 | p[3] << 24, columns = p[4], out = new Array(rows * columns);
    for (let c = 0, at = 5; c < columns; c++, at += 2 * rows) {
      const steps = p[at++];
      for (let i = 0, last = 0; i < rows; i++) {
        const v = p[at + i] | p[at + rows + i] << 8;
        last = steps ? last + v & 65535 : v;
        out[i * columns + c] = last > 32767 ? last - 65536 : last;
      }
    }
    return out;
  };
  const meta = JSON.parse(text.decode(part.META)), sizes = numbers('SHPN'), moves = numbers('SHPS'), shapes = {}, eyes = {};
  let at = 0;
  meta.shapes.forEach((name, i) => { shapes[name] = moves.slice(at, at += 4 * sizes[i]); });
  for (const side in meta.eyes) eyes[side] = { ...meta.eyes[side], shadow: Array.from({ length: meta.eyes[side].shadow }, (_, i) => i) };
  const rig = { points: numbers('MESH'), triangles: numbers('TRIS'), bind: numbers('BIND'), shapes, groups: meta.groups, contours: meta.contours, eyes };
  if (meta.tongue) rig.tongue = meta.tongue;
  return { name: meta.name, count: meta.count, positions: numbers('DOTP'), colors: numbers('DOTC'), normals: numbers('DOTN'), sizes: numbers('DOTS'), rig };
}
