#version 330 core
in vec3 P, N, C, Q;
in vec2 M;
out vec4 color;
uniform vec3 eye, fog;
uniform vec4 rect;
uniform uvec4 bins[120];
uniform vec4 lights[32];
uniform vec3 power[32];
uniform float time;
uniform sampler2D randomField, leaves, rock, river, skin, missilePaint;
uniform sampler2D aircraftBase, aircraftOrm, aircraftNormal;
uniform sampler2DShadow depthMap;
uniform mat4 shadowVP;
uniform float shadowScale;
uniform bool reflection, arrowDetail;
uniform sampler2D detailAtlas;
uniform vec3 sun;
uniform int biome;
const vec3 sunlight[4] = vec3[4](vec3(6.8, 5.16, 3.58), vec3(4.1, 4.6, 5.35),
                                 vec3(6.1, 5.82, 4.52), vec3(2.48, 2.07, 2.32));
const vec3 air[4] = vec3[4](vec3(.54, .355, .26), vec3(.52, .69, .94),
                            vec3(.53, .72, .78), vec3(.125, .088, .181));
const vec3 dome[4] = vec3[4](vec3(.18, .29, .49), vec3(.23, .42, .66),
                             vec3(.22, .37, .46), vec3(.145, .142, .23));
float hash(vec2 p) {
  return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.545);
}
float noise(vec2 p) {
  vec2 i = floor(p), u = fract(p);
  u = u * u * (3. - 2. * u);
  return textureLod(randomField, (i + u + .5) / 256., 0.).r;
}
vec3 tonemap(vec3 c) {
  return pow(
      clamp((c * (2.51 * c + .03)) / (c * (2.43 * c + .59) + .14), 0., 1.),
      vec3(.4545));
}
// Distance to the boundary of drifting plates, using the two nearest
// Voronoi sites. Distort at several scales to avoid a regular cell grid.
float joint(vec2 uv) {
  vec2 p = floor(uv), f = fract(uv);
  vec2 dist = vec2(9.);
  for (int j = -1; j <= 1; j++) {
    for (int i = -1; i <= 1; i++) {
      vec2 b = vec2(i, j);
      vec2 off = b + .15 +
                 .7 * textureLod(randomField, (p + b + .5) / 256., 0.).rg - f;
      float d = dot(off, off);
      dist = vec2(min(dist.x, d), min(dist.y, max(dist.x, d)));
    }
  }
  return sqrt(dist.y) - sqrt(dist.x);
}

// Per-fragment state shared by material evaluation and illumination.
vec3 v, n, base, reflected;
float metal, rough, surfaceAO, vis, riverLight, foam, fresnel;
bool aircraft, glass;
