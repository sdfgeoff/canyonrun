layout(location=1) out float bankHeight;
uniform float waterY, bankGlow;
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
  if (flowRect.z>0. && bankGlow>0. && abs(P.y-waterY)<18.) {
    // Look outward from the bank for liquid. Height attenuates the response.
    float near=currentAt(P.xz+n.xz*3.).b;
    float far=currentAt(P.xz+n.xz*9.).b;
    float heat=(.62*near+.38*far)*exp(-abs(P.y-waterY)*.22);
    rgb+=base*vec3(8.,1.15,.19)*heat*bankGlow*(1.-.83*n.y)*surfaceAO;
  }
  color = vec4(reflection ? rgb : tonemap(applyFog(rgb)), 1.);
}
