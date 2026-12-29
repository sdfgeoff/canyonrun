layout(location=1) out float bankHeight;
uniform float waterY;
uniform bool wireOverlay;
uniform float editCeiling;
void main() {
  bankHeight=P.y-waterY;
  if (wireOverlay) {
    color = vec4(.025, .10, .13, 1.);
    return;
  }
  v = normalize(eye - P);
  n = normalize(N);
  if (dot(n, v) < 0.) n = -n;
  float facing=max(.25,dot(n,v));
  vis = lightVisibility(P);
  fieldMaterial();
  // Only the liquid pass consumes this second target. Keep early Z for terrain.
  bankHeight+=v.y*(hitHeight/facing);
  if (P.y > editCeiling) base = mix(base, vec3(1., .17, .03), .56);
  vis *= 1.-obstruction/max(weightSum,1.e-7);
  vec3 rgb = illuminate();
  color = vec4(reflection ? rgb : applyFog(rgb), 1.);
}
