uniform bool hasBackdrop;
uniform float waterY;
uniform sampler2D backdrop;
// Material routing for the shared, batched world draw.
void main() {
  if(abs(M.x+.34)<.001){
    vec2 uv=P.xz/20.;
    vec2 edge=abs(fract(uv-.5)-.5)/max(fwidth(uv),vec2(.00001));
    float grid=1.-smoothstep(.35,1.2,min(edge.x,edge.y));
    color=vec4(1.,.62,.08,(.07+.5*grid)*(1.-smoothstep(260.,720.,distance(eye,P))));
    return;
  }
  v = normalize(eye - P);
  n = normalize(N);
  base = C;
  if (dot(n, v) < 0.) n = -n;
  if (M.x < -2.5) {
    effectMaterial();
    return;
  }
  if (M.x < -1.5) {
    if(hasBackdrop){
      vec2 uv=vec2(.5+atan(-v.x,v.z)/6.2831853,.5+asin(clamp(v.y,-1.,1.))/3.1415926);
      vec3 sky=texture(backdrop,uv).rgb;
      color=vec4(reflection?sky:pow(sky,vec3(1./2.2)),1.);return;
    }
    vec3 sky = atmosphere(-v);
    color = vec4(reflection ? sky : tonemap(sky), 1.);
    return;
  }
  if (reflection && (P.y < waterY + .05 || M.x < -.5))
    discard;
  bool water = M.x < -.5;
  if (water && (liquidKind == 2 || (liquidKind == 0 && M.y > 0.))) {
    moltenSurface();
    return;
  }
  aircraft = M.x > 3.5;
  glass = M.x > 4.5;
  metal = max(M.x, 0.);
  rough = mix(.78, .22, sqrt(metal));
  surfaceAO = 1.;
  fieldEmission = vec3(0.);
  vis = lightVisibility(P);
  riverLight = foam = fresnel = 0.;
  reflected = vec3(0.);
  if (water) waterMaterial(100.);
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
