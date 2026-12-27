uniform bool wireOverlay;
uniform float editCeiling;
void main() {
  if (wireOverlay) {
    color = vec4(.025, .10, .13, 1.);
    return;
  }
  v = normalize(eye - P);
  n = normalize(N);
  if (dot(n, v) < 0.) n = -n;
  fieldMaterial();
  if (P.y > editCeiling) base = mix(base, vec3(1., .17, .03), .56);
  vis = lightVisibility(P);
  vec3 rgb = illuminate();
  color = vec4(reflection ? rgb : tonemap(applyFog(rgb)), 1.);
}
