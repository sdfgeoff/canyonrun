uniform bool propTexture;
// Material routing for the shared, batched world draw.
void main() {
  v = normalize(eye - P);
  n = normalize(N);
  base = C;
  if (dot(n, v) < 0.) n = -n;
  if (M.x < -2.5) {
    effectMaterial();
    return;
  }
  if (M.x < -1.5) {
    vec3 sky = atmosphere(-v);
    color = vec4(reflection ? sky : tonemap(sky), 1.);
    return;
  }
  if (reflection && (P.y < .05 || M.x < -.5))
    discard;
  bool water = M.x < -.5;
  if (water && M.y > 0.) {
    moltenSurface();
    return;
  }
  aircraft = M.x > 3.5;
  glass = M.x > 4.5;
  metal = max(M.x, 0.);
  rough = mix(.78, .22, sqrt(metal));
  surfaceAO = 1.;
  vis = lightVisibility(P);
  riverLight = foam = fresnel = 0.;
  reflected = vec3(0.);
  if (water) waterMaterial();
  else if (abs(M.x+.28)<.001) fieldMaterial();
  else if (M.x < 0.) terrainMaterial();
  else if (M.x==2.375) {metal=-M.y; rough=max(.08,Q.z); if(propTexture)base*=texture(aircraftBase,Q.xy).rgb;}
  else vehicleMaterial();

  vec3 rgb = illuminate();
  rgb = mix(rgb, vec3(.61, .87, .91) * (.46 + .7 * vis), clamp(foam, 0., 1.));
  if (reflection) {
    color = vec4(rgb, 1.);
    return;
  }
  rgb = mix(rgb, reflected, fresnel);
  if (water) waterLight(rgb);
  rgb = applyFog(rgb);
  color = vec4(tonemap(rgb), glass ? .42+.54*pow(1.-abs(dot(n,v)),3.) : 1.);
}
