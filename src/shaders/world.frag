uniform bool propTexture, hasBackdrop, wireOverlay;
uniform sampler2D backdrop;
uniform float editCeiling;
// Material routing for the shared, batched world draw.
void main() {
  if(wireOverlay){color=vec4(.025,.10,.13,1.);return;}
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
  else if (abs(M.x+.28)<.001 || abs(M.x+.29)<.001) fieldMaterial();
  else if (M.x < 0.) terrainMaterial();
  else if (M.x==2.375) {metal=-M.y; rough=max(.08,Q.z); if(propTexture)base*=texture(aircraftBase,Q.xy).rgb;}
  else vehicleMaterial();

  // Neutral preview lighting keeps the canyon fog and river reflections
  // out of the material picker.
  if(abs(M.x+.29)<.001) {
    vec3 key=normalize(vec3(-.55,.85,.65));
    vec3 fill=normalize(vec3(.9,.1,.5));
    vec3 lit=base*.34 + 4.*shade(n,v,key,base,metal,rough)
                          + 1.4*shade(n,v,fill,base,metal,rough);
    color=vec4(tonemap(lit),1.);
    return;
  }
  if(abs(M.x+.28)<.001 && P.y>editCeiling)base=mix(base,vec3(1.,.17,.03),.56);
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
