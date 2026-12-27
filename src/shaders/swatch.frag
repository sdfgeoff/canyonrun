flat in vec3 tile;
void main(){
  vec2 p=gl_FragCoord.xy-tile.xy;
  if(min(p.x,p.y)<0. || max(p.x,p.y)>=tile.z) discard;
  v=normalize(eye-P);
  n=normalize(N);
  if(dot(n,v)<0.)n=-n;
  metal=0.;
  fieldMaterial();
  vec3 key=normalize(vec3(-.55,.85,.65));
  vec3 fill=normalize(vec3(.9,.1,.5));
  vec3 lit=fieldEmission+base*.34*surfaceAO+4.*shade(n,v,key,base,metal,rough)
                   +1.4*shade(n,v,fill,base,metal,rough);
  color=vec4(tonemap(lit),1.);
}
