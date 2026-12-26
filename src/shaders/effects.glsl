void effectMaterial() {
  if (M.x < -11.5) {
    float profile = 1. - smoothstep(0., 1., dot(Q.xy, Q.xy));
    color = vec4(C, profile * M.y * .82);
    return;
  }
  if (M.x < -9.5) {
    float alpha = (1. - smoothstep(.04, 1., dot(Q.xy, Q.xy))) *
                  smoothstep(.0, .12, Q.z) * (1. - smoothstep(.43, 1., Q.z));
    if (M.x < -10.5) {
      color = vec4(2.5, 1.1, .15, alpha);
    } else {
      vec2 p = Q.xy * 2.8 - P.y * .08;
      float n = noise(p) + .56 * noise(p * 2.37) + .23 * noise(p * 6.);
      color = vec4(mix(vec3(.84, .36, .22), vec3(.26, .22, .35), Q.z * 1.2),
                   alpha * .29 * smoothstep(.42, 1.16, n) *
                       exp(-length(P - eye) * .005));
    }
    return;
  }
  if (M.x < -8.5) {
    color =
        vec4(1., .26, .033,
             .24 * exp(-dot(Q.xy, Q.xy) * 3.6) * exp(-length(P - eye) * .005));
    return;
  }
  if (M.x < -7.5) {
    float y = Q.y * 27. - time * 5.;
    vec2 uv = vec2(Q.x * 5. + 17. * Q.z, y);
    float heat = noise(uv * vec2(1.4, .17)) + .52 * noise(uv * vec2(3.7, .71)) +
                 .23 * noise(uv * 5.3);
    float stream = 1. - smoothstep(.24, .92, abs(Q.x) + .34 * noise(uv * .57));
    float opacity = smoothstep(.08, .46, stream * heat);
    vec3 melt =
        vec3(3.7, .31, .007) * heat * heat + vec3(1., .63, .03) * pow(heat, 5.);
    float haze = 1. - exp(-length(P - eye) * .003);
    color = vec4(reflection ? melt : tonemap(mix(melt, air[3], haze)),
                 opacity * (1. - haze * .78));
    return;
  }
  if (M.x < -5.5) {
    if (reflection && P.y < .02)
      discard;
    float alpha;
    float mist;
    if (M.x < -6.5) {
      vec2 uv = Q.xy * 3. + Q.z * 61. - time * vec2(.37, 1.2);
      mist = noise(uv) + .51 * noise(uv * 2.51) + .26 * noise(uv * 5.3);
      alpha = max(0., 1. - dot(Q.xy, Q.xy)) * .46 * mist;
    } else {
      float fall = sqrt(.2 + Q.y) * 5. - time * 13.;
      vec2 uv = vec2(Q.x * 17. + Q.z * .17, fall);
      float striation =
          noise(vec2(uv.x * .42, 2.)) + .59 * noise(vec2(uv.x * 1.6, 7.));
      float water = noise(uv * vec2(1., .21)) +
                    .48 * noise(uv * vec2(3.7, .69)) + .19 * noise(uv * 7.);
      mist = water * .45 + striation * .7;
      alpha = smoothstep(.23, .89, mist) *
              (1. - smoothstep(.72, 1., abs(Q.x))) * .92;
    }
    vec3 flow = mix(vec3(.12, .28, .31), vec3(1.52, 1.83, 1.95),
                    smoothstep(.26, 1.34, mist));
    flow *= .56 + lightVisibility(P) * .95;
    float fade = 1. - exp(-length(P - eye) * .003);
    color = vec4(reflection ? flow : tonemap(mix(flow, air[biome], fade)),
                 alpha * (1. - fade * .68));
    return;
  }
  // PLUME_MATERIALS
}
