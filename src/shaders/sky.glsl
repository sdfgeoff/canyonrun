vec3 eruption(vec3 ray, vec3 sky) {
  if (ray.z > -.55)
    return sky;
  vec2 p = ray.xy / (-ray.z) - vec2(.061, .262);
  vec2 q = p * 14. - time * vec2(.037, .092);
  float ash = noise(q) + .54 * noise(q * 2.7) + .29 * noise(q * 6.7) +
              .13 * noise(q * 17.);
  float cloud = abs(p.x - .58 * p.y) - (.026 + 0.74 * max(0., p.y));
  float plume = 1. - smoothstep(-.025, .012, cloud + .115 * (ash - .9));
  vec3 smoke = vec3(.047, .039, .069) * (.33 + ash);
  smoke += vec3(.26, .051, .018) * exp(-max(0., p.y) * 18.) * ash;
  sky = mix(sky, smoke, plume * smoothstep(-.013, .029, p.y));
  float slope = .48 * abs(p.x) * (.92 + noise(vec2(p.x * 9., 17.)) * .25);
  float ridge =
      max(0., slope - .011) + p.y + .008 * noise(vec2(p.x * 150., 0.));
  float valley = p.x / max(.03, .03 - p.y);
  float fissure = abs(noise(vec2(valley * 8., p.y * 12.)) - .5);
  vec3 peak =
      vec3(.052, .042, .097) * (.72 + .41 * noise(vec2(valley * 34., 3.)));
  peak += vec3(2., .22, .015) * exp(-fissure * 50. - abs(p.y) * 27.);
  peak = mix(peak, air[3], smoothstep(.032, .25, -p.y));
  sky = mix(sky, peak, 1. - smoothstep(-.002, .002, ridge));
  float flare = exp(-length(p) * 41.);
  sky += vec3(2.3, .31, .029) * flare * (.53 + .81 * ash);
  for (int i = 0; i < 7; i++) {
    float k = float(i);
    float x = p.x * (mod(k, 2.) * 2. - 1.);
    float arc = x * (.57 + hash(vec2(k, 3.)) * 1.3) -
                x * x * (9. + hash(vec2(k, 5.)) * 47.);
    float spray = noise(vec2(117. * x - time * 1.2, k * 3.));
    float spark = exp(-abs(arc - p.y + .004 * (spray - .5)) * 920.) *
                  (1. - smoothstep(.016, .085, x)) *
                  smoothstep(.23, .89, spray);
    if (x > 0. && p.y > -.006)
      sky += spark * vec3(3.2, .53, .058);
  }
  return sky;
}
vec3 atmosphere(vec3 ray) {
  vec2 plane = ray.xz * 1.75 / max(.08, ray.y);
  float clouds = noise(plane) + .5 * noise(plane * 2.5) +
                 .29 * noise(plane * 6.) + .13 * noise(plane * 15.) +
                 .06 * noise(plane * 41.);
  vec3 zenith = vec3(.025, .32, .59);
  if (biome == 1)
    zenith = vec3(.12, .32, .66);
  if (biome == 2)
    zenith = vec3(.083, .36, .86);
  if (biome == 3)
    zenith = vec3(.042, .026, .11);
  vec3 sky = mix(air[biome] * 2.2, zenith, smoothstep(.02, .39, ray.y));
  float corona = pow(max(dot(ray, sun), 0.), 9.);
  vec3 cloud =
      mix(air[biome], vec3(2.4, 2.1, 1.86), smoothstep(.88, 1.18, clouds));
  if (biome == 3)
    cloud = mix(vec3(.054, .037, .13), vec3(.42, .21, .37),
                smoothstep(.58, 1.32, clouds));
  sky = mix(sky, cloud, smoothstep(biome == 3 ? .42 : .86, 1.24, clouds));
  sky += sunlight[biome] * corona * .23;
  if (biome == 3)
    sky = eruption(ray, sky);
  vec2 d = normalize(ray.xz);
  for (int l = 0; l < 3; l++) {
    vec2 q = d * 7. + float(l) * 39.;
    float ridge = .052 + .128 * noise(q) + .059 * noise(q * 3.) +
                  .019 * noise(q * 13.) + .006 * noise(q * 48.);
    ridge -= float(l) * .043;
    if (biome == 3)
      ridge *= .72;
    float relief = noise(q * 19. + ray.y * 1.5) * .12;
    vec3 layer = mix(air[biome], dome[biome], float(l) * .29) *
                 (.97 + relief - float(l) * .14);
    sky = mix(sky, layer, 1. - smoothstep(ridge - .002, ridge + .002, ray.y));
  }
  return mix(air[biome], sky, smoothstep(-.012, .091, ray.y));
}
