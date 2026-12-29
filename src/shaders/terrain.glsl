// Placed legacy meshes carry vertex colours. Painted terrain uses fieldMaterial.
void terrainMaterial() {
  if (M.x == -.42) {
    vec4 foliage = texture(leaves, Q.xy, -.5);
    if (foliage.a < .39 + .62 * smoothstep(202., 282., length(eye - P)))
      discard;
    base = C * foliage.rgb / max(.55, foliage.a);
    n = normalize(n + vec3(0., .64, 0.));
    rough = .95;
  }
}
