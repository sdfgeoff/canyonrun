uniform bool hasBackdrop;
uniform float waterY;
uniform sampler2D backdrop;
// Material routing for the shared, batched world draw.
void main() {
  if(kind==K_Ceiling){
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
  if (kind==K_Contrail || kind==K_Glow || kind==K_Strip || kind==K_Motor) {
    effectMaterial();
    return;
  }
  if (kind==K_Sky) {
    if(hasBackdrop){
      vec2 uv=vec2(.5+atan(-v.x,v.z)/6.2831853,.5+asin(clamp(v.y,-1.,1.))/3.1415926);
      vec4 layer=texture(backdrop,uv);
      // Backdrops are authored in display space. Invert the shoulder
      // after the sRGB texture decode, before compositing in linear light.
      vec3 y=layer.rgb;
      vec3 a=2.51-2.43*y, b=.59*y-.03;
      vec3 sky=(b+sqrt(b*b+.56*a*y))/(2.*a);
      if(layer.a<1.) {
        vec3 air=atmosphere(-v);
        sky=mix(air,sky,layer.a);
      }
      color=vec4(sky,1.);
      return;
    }
    vec3 sky = atmosphere(-v);
    color = vec4(sky, 1.);
    return;
  }
  if (reflection && (P.y < waterY + .05 || kind==K_Liquid))
    discard;
  bool water = kind==K_Liquid;
  glass = kind==K_Glass;
  aircraft = kind==K_Airframe || glass;
  metal = max(M.x, 0.);
  rough = mix(.78, .22, sqrt(metal));
  surfaceAO = 1.;
  fieldEmission = vec3(0.);
  vis = lightVisibility(P);
  if (water) {
    vec2 ripple;
    waterMaterial(100.,P.xz,P.xz,0.,base,ripple,rough);
    n=normalize(vec3(ripple.x,1.,-ripple.y));
  } else if (kind==K_Foliage) foliageMaterial();
  else if (kind==K_Prop) propMaterial();
  else vehicleMaterial();

  vec3 rgb = illuminate();
  if (reflection) {
    color = vec4(rgb, 1.);
    return;
  }
  rgb = applyFog(rgb);
  color = vec4(rgb, glass ? .42+.54*pow(1.-abs(dot(n,v)),3.) : 1.);
}
