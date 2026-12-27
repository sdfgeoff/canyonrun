vec3 shade(vec3 n, vec3 v, vec3 l, vec3 base, float metal, float rough) {
  vec3 h = normalize(l + v);
  float nv = max(dot(n, v), 0.001), nl = max(dot(n, l), 0.),
        nh = max(dot(n, h), 0.);
  float a = rough * rough;
  float a2 = a * a;
  float d = nh * nh * (a2 - 1.) + 1.;
  float k = (rough + 1.) * (rough + 1.) / 8.;
  vec3 f0 = mix(vec3(.04), base, metal);
  vec3 f = f0 + (1. - f0) * pow(1. - max(dot(h, v), 0.), 5.);
  return nl *
         ((1. - f) * (1. - metal) * base +
          f * a2 / (4. * d * d * mix(nv, 1., k) * mix(nl, 1., k) + .00001)) /
         3.14159;
}
