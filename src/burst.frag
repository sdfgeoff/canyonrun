#version 330 core
in vec3 q;
flat in vec4 state;
flat in vec2 optical;
uniform sampler3D field;
out vec4 color;
void main() {
    float age=state.y, fire=state.z, flash=state.w;
    vec3 p=q*3.1+state.x-vec3(.3,2.2,.1)*age;
    float n=texture(field,p/64.).r*.57+
            texture(field,(p*2.45+age)/64.).r*.29+
            texture(field,(p*6.2-age*2.)/64.).r*.14;
    float r=length(q);
    float shape=r+(n-.5)*1.9;
    float mass=(1.-smoothstep(.45,.92,shape))*(1.-smoothstep(.81,1.,r));
    float heat=clamp(1.-shape+.32*fire,0.,1.);
    float burning=smoothstep(.02,.75,heat+fire*.5-.21);
    float a=1.-exp(-mass*optical.x*optical.y*8.);
    vec3 soot=mix(vec3(.065,.049,.045),vec3(.42,.41,.40),
                  clamp(.4+.48*q.y+.48*(n-.5),0.,1.));
    vec3 flame=vec3(1.,.084,.008)+pow(heat,4.)*vec3(1.8,1.2,.34);
    vec3 light=flame*fire*burning*6.2+vec3(7.,6.,4.)*flash;
    color=vec4(soot*a+light*mass*optical.y,a);
}
