#version 330 core
in vec3 P, N, C, Q;
in vec2 M;
layout(location=0) out vec4 color;
uniform vec3 eye, fog;
uniform vec4 rect;
uniform uvec4 bins[120];
uniform vec4 lights[32];
uniform vec3 power[32];
uniform float time;
uniform sampler2D randomField, leaves, river, missilePaint;
uniform sampler2D aircraftBase, aircraftOrm, aircraftNormal;
uniform sampler2DShadow depthMap;
uniform mat4 shadowVP;
uniform float shadowScale;
uniform bool reflection, arrowDetail;
uniform sampler2D detailAtlas;
uniform vec3 sun;
uniform vec3 sunlight, dome, zenith, cloudColor;
uniform float fogDensity, cloudCover;
uniform bool eruptionEnabled, reflectWater;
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
vec3 fieldEmission;
float metal, rough, surfaceAO, vis, riverLight, foam, fresnel;
bool aircraft, glass;
