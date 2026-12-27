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
  float density = biome == 2 ? .00171 : (biome == 3 ? .002 : .00142);
  float opticalDistance = .26 * dist + 115. * (1. - exp(-dist / 235.));
  float haze = 1. - exp(-pow(opticalDistance * density, 1.48) * (.77 + .94 * valley));
  float sunlit = airLight(-v, dist);
  float lightPath = 1. - exp(-min(dist, 208.) * .004);
  float scatter = lightPath * (.012 + .113 * valley) * sunlit * sunlit;
  vec3 mist = mix(dome[biome] * .48, air[biome], smoothstep(.0, .94, haze));
  // High crags emerge through a lower, brighter layer of suspended dust.
  if (M.x < 0. && dist > 250.) {
    float rise = smoothstep(22., 115., P.y) * smoothstep(250., 740., dist);
    float relief = noise(P.xz * .13) + .46 * noise(P.xz * .47);
    mist *= 1. - rise * (.21 + .19 * relief);
    mist += vec3(.114, .089, .065) * rise * max(0., dot(n, sun));
  }
  if (biome == 0) {
    mist = mix(mist, vec3(.118, .16, .255), .39 * (1. - haze));
    mist += vec3(.105, .051, .014) * smoothstep(.25, .91, haze);
  }
  rgb = mix(rgb, mist, haze) + sunlight[biome] * scatter * .14;
  if (biome == 3 && M.x < 0.) {
    float dust = exp(-abs(P.y - 10.) * .078) * (1. - exp(-dist * .007));
    rgb += vec3(.078, .026, .026) * dust *
           (.6 + .68 * noise(P.xz * .059 + time * .034));
  }
  return rgb;
}
