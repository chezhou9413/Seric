//使用 WebGL 2 GL_LINES 与共享边去重缓存，在 GPU 上高速绘制高密三角网格线框。
const VERT_SRC = `#version 300 es
layout(location = 0) in vec2 position;
uniform vec2 uSize;
uniform vec3 uCamera;
void main() {
  vec2 p = uCamera.xy + position * vec2(uCamera.z, -uCamera.z);
  gl_Position = vec4(p / uSize * vec2(2.0, -2.0) + vec2(-1.0, 1.0), 0.0, 1.0);
}`;

const FRAG_SRC = `#version 300 es
precision mediump float;
uniform vec4 uColor;
out vec4 outColor;
void main() {
  outColor = uColor;
}`;

//将三角网索引去重为无向边对数组，避免所有内部共享边重复绘制两次。
function buildUniqueEdgeIndices(triIndices) {
  const seen = new Set();
  const out = [];
  for (let i = 0; i + 2 < triIndices.length; i += 3) {
    const a = triIndices[i];
    const b = triIndices[i + 1];
    const c = triIndices[i + 2];
    const pairs = [[a, b], [b, c], [c, a]];
    for (const [u, v] of pairs) {
      const lo = u < v ? u : v;
      const hi = u < v ? v : u;
      const key = lo * 65536 + hi;
      if (!seen.has(key)) {
        seen.add(key);
        out.push(lo, hi);
      }
    }
  }
  return new Uint32Array(out);
}

export class WireframeGlRenderer {
  constructor() {
    this.canvas = document.createElement('canvas');
    const gl = this.canvas.getContext('webgl2', {
      alpha: true,
      antialias: true,
      premultipliedAlpha: true,
      depth: false,
    });
    if (!gl) {
      this.gl = null;
      return;
    }
    this.gl = gl;
    this.edgeCache = new WeakMap();

    const program = gl.createProgram();
    for (const [type, src] of [[gl.VERTEX_SHADER, VERT_SRC], [gl.FRAGMENT_SHADER, FRAG_SRC]]) {
      const sh = gl.createShader(type);
      gl.shaderSource(sh, src);
      gl.compileShader(sh);
      gl.attachShader(program, sh);
      gl.deleteShader(sh);
    }
    gl.linkProgram(program);
    this.program = program;
    this.uSize = gl.getUniformLocation(program, 'uSize');
    this.uCamera = gl.getUniformLocation(program, 'uCamera');
    this.uColor = gl.getUniformLocation(program, 'uColor');

    this.vao = gl.createVertexArray();
    this.vbo = gl.createBuffer();
    this.ebo = gl.createBuffer();
    gl.bindVertexArray(this.vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.vbo);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.ebo);
    gl.enableVertexAttribArray(0);
    //直接复用 WASM 输出的 32 字节步长顶点缓冲（位置位于前 8 字节），零 JS 顶点拷贝。
    gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 32, 0);
    gl.bindVertexArray(null);
  }

  _getEdges(player, indices) {
    const len = indices.length;
    const sig = len > 3 ? (len ^ (indices[0] << 4) ^ (indices[len - 1] << 8)) : len;
    let cached = this.edgeCache.get(player);
    if (!cached || cached.sig !== sig || cached.len !== len) {
      cached = { sig, len, edges: buildUniqueEdgeIndices(indices) };
      this.edgeCache.set(player, cached);
    }
    return cached.edges;
  }

  //一次性绘制全部在场角色的去重三角线框，供外层叠加画布合成。
  render(renderItems, width, height, scale, rgba = [0.22, 0.78, 0.96, 0.48]) {
    const gl = this.gl;
    if (!gl) return false;
    if (this.canvas.width !== width || this.canvas.height !== height) {
      this.canvas.width = width;
      this.canvas.height = height;
    }
    gl.viewport(0, 0, width, height);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.enable(gl.BLEND);
    gl.blendFuncSeparate(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA, gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    gl.useProgram(this.program);
    gl.bindVertexArray(this.vao);
    gl.uniform2f(this.uSize, width, height);
    gl.uniform4fv(this.uColor, rgba);

    for (const { entry, frame, ox, oy } of renderItems) {
      if (!frame.vertices.length || !frame.indices.length) continue;
      const edges = this._getEdges(entry.player, frame.indices);
      gl.uniform3f(this.uCamera, ox, oy, scale);
      gl.bindBuffer(gl.ARRAY_BUFFER, this.vbo);
      gl.bufferData(gl.ARRAY_BUFFER, frame.vertices, gl.DYNAMIC_DRAW);
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.ebo);
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, edges, gl.DYNAMIC_DRAW);
      gl.drawElements(gl.LINES, edges.length, gl.UNSIGNED_INT, 0);
    }
    gl.bindVertexArray(null);
    return true;
  }

  dispose() {
    const gl = this.gl;
    if (!gl) return;
    gl.deleteBuffer(this.vbo);
    gl.deleteBuffer(this.ebo);
    gl.deleteVertexArray(this.vao);
    gl.deleteProgram(this.program);
    this.gl = null;
  }
}
