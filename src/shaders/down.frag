#version 330 core
in vec2 uv;
out vec4 color;
uniform sampler2D source;
uniform bool extract;

vec3 tap(vec2 offset){
  vec3 c=texture(source,uv+offset).rgb;
  if(!extract) return c;
  // Soft highlight knee. Limit the influence of subpixel specular peaks
  // without clipping the hue of a nozzle or an explosion.
  float peak=max(c.r,max(c.g,c.b));
  return c*(smoothstep(.24,1.25,peak)*min(1.,10./max(peak,.001)));
}
void main(){
  vec2 d=1./vec2(textureSize(source,0));
  vec2 e=vec2(d.x,-d.y);
  color=vec4(.25*(tap(d)+tap(-d)+tap(e)+tap(-e)),1.);
}
