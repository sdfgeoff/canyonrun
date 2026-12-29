vec3 tonemap(vec3 c) {
  return pow(
      clamp((c * (2.51 * c + .03)) / (c * (2.43 * c + .59) + .14), 0., 1.),
      vec3(.4545));
}
