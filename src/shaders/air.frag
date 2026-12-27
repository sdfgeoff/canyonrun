#version 330 core
in vec2 uv;
out vec4 light;
uniform sampler2DShadow depthMap;
uniform mat4 rayFromClip, shadowVP;
uniform vec3 eye;
uniform float shadowScale;

// Stack three views vertically. Each RGBA texel covers four of twelve
// equal intervals along one ray. Use the current sun map only.
void main() {
  float row = uv.y * 3.;
  vec2 st = vec2(uv.x, fract(row));
  vec3 ray = normalize((rayFromClip * vec4(st * 2. - 1., 1., 1.)).xyz);
  vec3 q = (shadowVP * vec4(eye, 1.)).xyz * .5 + .5;
  vec3 stepUV = (shadowVP * vec4(ray * (208. / 96.), 0.)).xyz * .5;
  q += stepUV * (32. * floor(row) + .5);
  for (int c = 0; c < 4; ++c) {
    float sum = 0.;
    for (int i = 0; i < 8; ++i) {
      sum += texture(depthMap, vec3(clamp(q.xy, .002, .998) * shadowScale, q.z));
      q += stepUV;
    }
    light[c] = sum / 8.;
  }
}
