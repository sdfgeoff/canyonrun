#version 330 core
in vec2 uv;
uniform sampler2D frame, depth;
out vec4 color;
float rangeAt(vec2 p){
  return .2/(1.-texture(depth,p).r*(1.-.2/1500.));
}
void main(){
  vec2 pixels=vec2(textureSize(frame,0));
  vec3 c=texture(frame,uv).rgb;
  float z=rangeAt(uv);
  // Pair opposite samples to reject slopes and distant silhouettes.
  if(z<210.){
    float sum=0.;
    float reach=clamp(pixels.y*.011*48./z,2.,17.);
    for(int i=0;i<7;i++){
        float a=float(i)*2.4;
        vec2 d=vec2(cos(a),sin(a))*reach*(.28+.14*float(i))/pixels;
        vec2 delta=z-vec2(rangeAt(uv+d),rangeAt(uv-d));
        float span=length(d)*z;
        vec2 valid=1.-smoothstep(vec2(1.15),vec2(4.85),abs(delta)/span);
        sum+=clamp((delta.x+delta.y)*valid.x*valid.y/span-.15,0.,1.);
    }
    c*=1.-sum*.035*(1.-smoothstep(93.,210.,z));
  }
  color=vec4(c,1.);
}
