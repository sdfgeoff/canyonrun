#version 330 core
in vec2 uv;
uniform sampler2D frame, depth;
uniform float viewDistance;
out vec4 color;
float rangeAt(vec2 p) {
  return .2 / (1. - texture(depth, p).r * (1. - .2 / viewDistance));
}
// Trace the tangent of a high-contrast edge. Skip flat interiors and
// keep the reconstruction within its local range of luminance.
float luma(vec3 c) { return dot(c, vec3(.27, .65, .08)); }
vec3 smoothEdge(vec3 center, vec2 px) {
  vec2 halfStep = px * .59;
  float a = luma(texture(frame, uv - halfStep).rgb);
  float b = luma(texture(frame, uv + vec2(halfStep.x, -halfStep.y)).rgb);
  float c = luma(texture(frame, uv + vec2(-halfStep.x, halfStep.y)).rgb);
  float d = luma(texture(frame, uv + halfStep).rgb);
  float low = min(min(a, b), min(c, d));
  float high = max(max(a, b), max(c, d));
  float contrast = high - low;
  if (contrast < max(.068, high * .134))
    return center;
  vec2 dir = vec2(c + d - a - b, a + c - b - d);
  dir = px *
        clamp(dir / (.073 + min(abs(dir.x), abs(dir.y))), vec2(-4.), vec2(4.));
  vec3 mid = .5 * (texture(frame, uv + dir * .18).rgb +
                   texture(frame, uv - dir * .18).rgb);
  vec3 wide = mid * .5 + .25 * (texture(frame, uv + dir * .47).rgb +
                                texture(frame, uv - dir * .47).rgb);
  float y = luma(wide);
  return mix(center, (y < low || y > high) ? mid : wide, .84);
}
void main() {
  vec2 pixels = vec2(textureSize(frame, 0));
  vec3 c = smoothEdge(texture(frame, uv).rgb, 1. / pixels);
  float z = rangeAt(uv);
  // Pair opposite samples to reject slopes and distant silhouettes.
  if (z < 210.) {
    float sum = 0.;
    float reach = clamp(pixels.y * .011 * 48. / z, 2., 17.);
    for (int i = 0; i < 7; i++) {
      float a = float(i) * 2.4;
      vec2 d = vec2(cos(a), sin(a)) * reach * (.28 + .14 * float(i)) / pixels;
      vec2 delta = z - vec2(rangeAt(uv + d), rangeAt(uv - d));
      float span = length(d) * z;
      vec2 valid = 1. - smoothstep(vec2(1.15), vec2(4.85), abs(delta) / span);
      sum +=
          clamp((delta.x + delta.y) * valid.x * valid.y / span - .15, 0., 1.);
    }
    c *= 1. - sum * .035 * (1. - smoothstep(93., 210., z));
  }
  color = vec4(c, 1.);
}
