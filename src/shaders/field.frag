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
  fieldMaterial();
  // Only the liquid pass consumes this second target. Keep early Z for terrain.
  bankHeight+=v.y*(hitHeight/facing);
  if (P.y > editCeiling) base = mix(base, vec3(1., .17, .03), .56);
  vis = lightVisibility(P);
  vec3 rgb = illuminate();
  // A broad sky highlight lets the normal map read in shade.
  vec3 r=reflect(-v,n);
  float fresnel=.04+.96*pow(1.-clamp(dot(n,v),0.,1.),5.);
  rgb+=mix(dome,zenith,.55)*smoothstep(-.22,.62,r.y)*fresnel*
       (1.-rough*rough)*surfaceAO;
  color = vec4(reflection ? rgb : tonemap(applyFog(rgb)), 1.);
}
