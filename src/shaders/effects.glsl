void effectMaterial() {
  if (kind==K_Contrail) {
    float profile = 1. - smoothstep(0., 1., dot(Q.xy, Q.xy));
    color = vec4(C, profile * M.y * .82);
    return;
  }
  if (kind==K_Glow) {
    // Soft light scattered around the nozzle and the first exhaust lobe.
    float r2 = dot(Q.xy, Q.xy);
    color =
        vec4(C + vec3(.95, .84, .72) * exp(-24. * r2), Q.z * exp(-5.5 * r2));
    return;
  }
  if (kind==K_Motor) {
    // Fade only across the projected width of the plume. Unlike the
    // surface normal, this axis ignores changes in the taper of the shell.
    vec3 across = cross(Q, v);
    float side = dot(across, across);
    across *= inversesqrt(max(side, .025));
    float edge = abs(dot(N, across));
    float heat = 1. - clamp(M.y, 0., 1.);
    float root = 1. - smoothstep(0., .14, M.y);
    float opacity = 1. - smoothstep(.12 + .44 * root, 1., edge);
    opacity = mix(.86, opacity, smoothstep(-.025, .06, M.y));
    float core = opacity * smoothstep(.32, .94, heat);
    // Reduce overlap when looking straight into the exhaust.
    float strength = mix(.055, .67, smoothstep(.01, .24, side));
    color = vec4(C + vec3(1., .94, .83) * core, heat * opacity * strength);
    return;
  }
  if (kind==K_Strip) {
    float core = exp(-Q.x * Q.x * 31.);
    float aura = exp(-Q.x * Q.x * 4.);
    color = vec4(C + core * .33, (core + .54 * aura) * Q.y);
    return;
  }
}
