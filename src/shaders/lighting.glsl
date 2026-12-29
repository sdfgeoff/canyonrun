uniform sampler2DShadow farMap;
uniform mat4 farVP;
uniform bool hasFar;
float farVisibility(vec3 p) {
  if (!hasFar) return 1.;
  vec3 uv = (farVP * vec4(p, 1.)).xyz * .5 + .5;
  if (any(greaterThan(abs(uv - .5), vec3(.5)))) return 1.;
  return texture(farMap, vec3(uv.xy, uv.z - .00006));
}
float lightVisibility(vec3 p) {
  vec3 uv = (shadowVP * vec4(p, 1.)).xyz * .5 + .5;
  float fade = smoothstep(.42, .493, max(abs(uv.x - .5), abs(uv.y - .5)));
  if (fade >= 1.) return farVisibility(p);
  uv.xy *= shadowScale;
  float lit = 0.;
  for (int x = -1; x <= 1; x++)
    for (int y = -1; y <= 1; y++)
      lit += texture(depthMap, uv + vec3(vec2(x, y) / 1536., -.00012));
  return mix(lit / 9., fade > 0. ? farVisibility(p) : 1., fade);
}
#ifdef LIQUID_PASS
uniform vec2 waterSize;
uniform mat4 vp;
#endif
vec3 environmentLight() {
  vec3 ray = reflect(-v,n);
  float sky = smoothstep(-.08-rough*.52,.12+rough*.52,ray.y);
  vec3 radiance = mix(dome*.38,mix(fog,zenith,clamp(ray.y,0.,1.)),sky);
#ifdef LIQUID_PASS
  if (reflectWater) {
    vec2 uv = (gl_FragCoord.xy-rect.xy)/rect.zw;
    // Project the perturbation in camera axes, including banked views.
    vec2 offset = (vp*vec4(n.x,0.,n.z,0.)).xy*.035;
    vec2 px = clamp((uv+offset)*waterSize,vec2(.5),waterSize-.5);
    radiance = texture(river,px/vec2(textureSize(river,0))).rgb;
  }
#endif
  vec3 f0 = mix(vec3(.04),base,metal);
  vec3 F = mix(f0,vec3(1.),pow(1.-clamp(dot(n,v),0.,1.),5.));
  return radiance*F*(1.-rough)*surfaceAO;
}
vec3 illuminate() {
  vec3 rgb = base * dome * surfaceAO * (1. - metal) + fieldEmission +
             shade(n, v, sun, base, metal, rough) * sunlight * vis;
  rgb += environmentLight();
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
#ifndef FIELD_PASS
  if (aircraft) aircraftEmission(rgb);
#endif
  return rgb + base * max(0., M.y);
}
