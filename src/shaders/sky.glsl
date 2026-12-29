vec3 atmosphere(vec3 ray) {
  vec2 plane = ray.xz * 1.75 / max(.08, ray.y);
  float clouds = noise(plane) + .5 * noise(plane * 2.5) +
                 .29 * noise(plane * 6.) + .13 * noise(plane * 15.) +
                 .06 * noise(plane * 41.);
  vec3 sky = mix(fog * 2.2, zenith, smoothstep(.02, .39, ray.y));
  float corona = pow(max(dot(ray, sun), 0.), 9.);
  sky = mix(sky, cloudColor, smoothstep(1.24-cloudCover, 1.25, clouds) * min(1.,cloudCover*10.));
  sky += sunlight * corona * .23;
  vec2 d = normalize(ray.xz);
  for (int l = 0; l < 3; l++) {
    vec2 q = d * 7. + float(l) * 39.;
    float ridge = .052 + .128 * noise(q) + .059 * noise(q * 3.) +
                  .019 * noise(q * 13.) + .006 * noise(q * 48.);
    ridge -= float(l) * .043;
    float relief = noise(q * 19. + ray.y * 1.5) * .12;
    vec3 layer = mix(fog, dome, float(l) * .29) *
                 (.97 + relief - float(l) * .14);
    sky = mix(sky, layer, 1. - smoothstep(ridge - .002, ridge + .002, ray.y));
  }
  return mix(fog, sky, smoothstep(-.012, .091, ray.y));
}
