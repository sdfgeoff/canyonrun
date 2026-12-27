uniform sampler2D airMap;
uniform float airScale;

// Integrate to the actual fragment depth, including the fractional last
// interval. Clamp inside each row to avoid leaking across views or slices.
float airLight(float dist) {
  vec2 size = airScale * vec2(1., 1. / 3.);
  vec2 edge = .5 / vec2(textureSize(airMap, 0));
  vec2 uv = clamp(gl_FragCoord.xy / rect.zw * size, edge, size - edge);
  float t = clamp(dist * (12. / 208.), .001, 12.);
  float lit = 0.;
  for (int row = 0; row < 3; ++row) {
    vec4 weight = clamp(t - 4. * float(row) - vec4(0, 1, 2, 3), 0., 1.);
    lit += dot(texture(airMap, uv), weight);
    uv.y += size.y;
  }
  return lit / t;
}

vec3 applyFog(vec3 rgb) {
  float dist = length(eye - P);
  float valley = exp(-max(0., .5 * (eye.y + P.y)) * .026);
  if (fogDensity <= 0.) return rgb;
  float opticalDistance = .26 * dist + 115. * (1. - exp(-dist / 235.));
  float haze = 1. - exp(-pow(opticalDistance * fogDensity, 1.48) * (.77 + .94 * valley));
  float sunlit = airLight(dist);
  float lightPath = 1. - exp(-min(dist, 208.) * .004);
  float scatter = lightPath * (.012 + .113 * valley) * sunlit * sunlit;
  rgb = mix(rgb, fog, haze) + sunlight * scatter * .14 * min(1.,fogDensity*1000.);
  return rgb;
}
