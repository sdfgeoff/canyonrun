float lightVisibility(vec3 p) {
  vec3 uv = (shadowVP * vec4(p, 1.)).xyz * .5 + .5;
  float fade = smoothstep(.42, .493, max(abs(uv.x - .5), abs(uv.y - .5)));
  if (fade >= 1.)
    return 1.;
  uv.xy *= shadowScale;
  float lit = 0.;
  for (int x = -1; x <= 1; x++)
    for (int y = -1; y <= 1; y++)
      lit += texture(depthMap, uv + vec3(vec2(x, y) / 1536., -.00012));
  return mix(lit / 9., 1., fade);
}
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

vec3 illuminate() {
  vec3 skyLight =
      mix(vec3(.075, .048, .03), dome[biome], clamp(.48 + .52 * n.y, 0., 1.));
  // A narrow band of diffuse sky reaches the bottom of the ravine.
  // Lit faces supply warm bounced light, the water a cooler upward fill.
  float occlusion = mix(.43, 1., smoothstep(1., 57., P.y));
  if (biome == 0 || biome == 2) {
    vec3 bounce = biome == 0 ? vec3(.161, .064, .028) : vec3(.037, .089, .046);
    float facing = (1. - smoothstep(-.81, .32, dot(n, sun)));
    skyLight *= vec3(.54, .76, 1.05);
    skyLight += bounce * facing * (.54 + .46 * vis);
  }
  if (biome == 0 && M.x < 0. && M.x > -.3) {
    // Fill shadowed recesses from the facing cliff and the open river.
    skyLight += vec3(.115,.105,.104) * (1. - .72*vis);
    occlusion = mix(.68,1.,smoothstep(1.,55.,P.y));
  }
  if (M.x >= 0.)
    occlusion = 1.;
  if (aircraft) occlusion *= surfaceAO * (1. - metal);
  vec3 rgb = base * skyLight * occlusion +
             shade(n, v, sun, base, metal, rough) * sunlight[biome] * vis;
  if (biome != 3 && M.x >= -.5) {
    float reflectedSun =
        exp(-max(P.y, 0.) * .075) * clamp(.42 - .55 * n.y, .0, 1.);
    float wave = noise(P.xz * .51 + vec2(P.y * .42, time * .58));
    float caustic = pow(max(0., 1. - abs(wave - .5) * 3.4), 6.);
    rgb += (base + .027) * vec3(.068, .36, .41) * reflectedSun * (.6 + caustic);
  }
  terrainLight(rgb);
  if (M.x >= 0.) environmentLight(rgb);
  if (!reflection) {
    ivec2 tile =
        clamp(ivec2((gl_FragCoord.xy - rect.xy) / rect.zw * vec2(8, 5)),
              ivec2(0), ivec2(7, 4));
    int z = clamp(int(log2(1. / gl_FragCoord.w) + 2.), 0, 11);
    int b = tile.x + 8 * tile.y + 40 * z;
    uint mask = bins[b / 4][b % 4];
    for (int j = 0; j < 32 && mask != 0u; ++j, mask >>= 1u) {
      if ((mask & 1u) == 0u)
        continue;
      vec3 delta = lights[j].xyz - P;
      float att = max(0., 1. - length(delta) / lights[j].w);
      rgb += shade(n, v, normalize(delta), base, metal, rough) * power[j] *
             att * att;
    }
  }
  if (aircraft) aircraftEmission(rgb);
  return rgb + base * max(0., M.y);
}
