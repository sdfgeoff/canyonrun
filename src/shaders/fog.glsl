// Estimate the lit column of air along the viewing ray in the same
// shadow map as the cliffs. Interleave samples in screen space.
float airLight(vec3 ray, float dist) {
  vec3 a = (shadowVP * vec4(eye, 1.)).xyz * .5 + .5;
  vec3 delta = (shadowVP * vec4(ray * min(208., dist), 0.)).xyz * (.5 / 12.);
  float jitter =
      fract(52.982 * fract(dot(gl_FragCoord.xy, vec2(.06711, .00584))));
  float sum = 0.;
  for (int i = 0; i < 12; i++) {
    vec3 q = a + delta * (float(i) + jitter);
    sum += texture(depthMap, vec3(clamp(q.xy, .002, .998) * shadowScale, q.z));
  }
  return sum / 12.;
}

vec3 applyFog(vec3 rgb) {
  float dist = length(eye - P);
  float valley = exp(-max(0., .5 * (eye.y + P.y)) * .026);
  if (fogDensity <= 0.) return rgb;
  float opticalDistance = .26 * dist + 115. * (1. - exp(-dist / 235.));
  float haze = 1. - exp(-pow(opticalDistance * fogDensity, 1.48) * (.77 + .94 * valley));
  float sunlit = airLight(-v, dist);
  float lightPath = 1. - exp(-min(dist, 208.) * .004);
  float scatter = lightPath * (.012 + .113 * valley) * sunlit * sunlit;
  rgb = mix(rgb, fog, haze) + sunlight * scatter * .14 * min(1.,fogDensity*1000.);
  return rgb;
}
