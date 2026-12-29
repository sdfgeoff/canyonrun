uniform vec2 flowDirection;
uniform vec4 waterParams; // speed, ripples, foam, roughness
vec2 waveNoise(vec2 flow) {
    return vec2(noise(flow*.57+41.),noise(flow)+.45*noise(flow*2.4)+.23*noise(flow*4.6));
}
// Supply linear material channels only. The sun, local lights and environment
// are evaluated once after all shoreline samples have been combined.
void waterMaterial(float shore,vec2 first,vec2 second,float blend,
                   out vec3 pigment,out vec2 bump,out float finish) {
    vec2 sideways=vec2(flowDirection.y,-flowDirection.x);
    mat2 axes=mat2(sideways,flowDirection);
    vec2 a=first*axes, b=second*axes;
    vec2 scale=vec2(.75,2.6);
    vec2 wave=mix(waveNoise(a*scale),waveNoise(b*scale),blend);
    float r=wave.y;
    vec2 slope=waterParams.y*(wave-vec2(.5,.85))*vec2(.18,.17);
    bump=(axes*slope)*vec2(1.,-1.);
    float depthFactor=1.-smoothstep(1.,15.,shore+noise(P.xz*.3)*5.);
    pigment=C*(.29+r*.35)*(1.+.73*depthFactor);
    pigment*=mix(vec3(.59,.63,.82),vec3(1.3,1.,.92),depthFactor);
    float riffle=mix(noise(a*vec2(1.7,.46)),noise(b*vec2(1.7,.46)),blend);
    vec2 flowbank=P.xz*vec2(.34,.27);
    float shoal=noise(flowbank)+.63*noise(flowbank*2.7)+.39*riffle;
    float edge=1.-smoothstep(0.,3.86,shore-shoal*3.6+2.1);
    float foam=edge*smoothstep(.72,1.45,r+riffle*.62);
    foam+=.67*smoothstep(1.36,1.79,r+.31*riffle);
    foam+=smoothstep(1.38,1.61,shoal)*smoothstep(.51,1.3,r)*.58;
    float coverage=clamp(foam*waterParams.z,0.,1.);
    pigment=mix(pigment*(.81+.49*shoal),vec3(.61,.87,.91),coverage);
    finish=mix(waterParams.w,.85,coverage);
}
