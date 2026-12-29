uniform vec2 flowDirection;
uniform vec4 waterParams; // speed, ripples, foam, roughness
// Cross two trains of ripples in the moving flow frame. Long swells
// persist in the distance while capillary waves fade below a pixel.
vec2 waveNoise(vec2 p, float detail) {
    vec2 bend=p+vec2(.78,.56)*noise(p*.32);
    vec2 swell=vec2(noise(bend*vec2(.22,.47)),noise(bend*vec2(.15,.91)+13.))-.5;
    vec2 small=vec2(noise(bend*vec2(.61,2.3)+51.),noise(bend*vec2(.84,4.1)))-.5;
    return swell*vec2(.10,.14)+detail*small*vec2(.08,.13);
}
// Supply material channels. Lighting is evaluated after the shore mix.
void waterMaterial(float shore,vec2 first,vec2 second,float blend,
                   out vec3 pigment,out vec2 bump,out float finish) {
    vec2 sideways=vec2(flowDirection.y,-flowDirection.x);
    mat2 axes=mat2(sideways,flowDirection);
    vec2 a=first*axes, b=second*axes;
    float detail=1.-smoothstep(42.,220.,distance(P,eye));
    vec2 wave=mix(waveNoise(a,detail),waveNoise(b,detail),blend);
    bump=(axes*wave)*waterParams.y*vec2(1.,-1.);
    float riffle=mix(noise(a*vec2(1.7,.46)),noise(b*vec2(1.7,.46)),blend);
    vec2 bank=P.xz*vec2(.29,.32);
    float grain=noise(bank)+.57*noise(bank*2.7)+.44*riffle;
    float shallow=exp(-.23*max(0.,shore));
    pigment=C*mix(.20,.74,shallow)*(.83+.31*riffle);
    float fines=noise(P.xz*3.8+1.5*wave)+.51*noise(P.xz*11.+wave);
    float wash=shore-2.3*grain+1.77-(fines-.75)*detail;
    float lace=1.-smoothstep(.06,2.1,wash);
    float bubbles=grain*.58+mix(.76,fines,detail)*.63+.4*riffle;
    float foam=lace*(.23+.77*smoothstep(1.12,1.49,bubbles));
    foam+=smoothstep(1.54,1.84,bubbles)*smoothstep(.65,.98,riffle)*.66;
    float coverage=clamp(foam*waterParams.z,0.,1.);
    pigment=mix(pigment,vec3(.76,.85,.87),coverage);
    finish=mix(waterParams.w,.82,coverage);
}
