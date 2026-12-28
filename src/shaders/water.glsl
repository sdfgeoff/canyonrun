uniform vec2 waterSize;
uniform float waterPeriod;
uniform vec4 waterParams; // speed, ripples, foam, roughness
uniform int liquidKind;
uniform float liquidGlow;
vec3 lava(vec2 coord, float shore, float flowTime) {
  vec2 p = coord * vec2(.096, .07) + vec2(0., flowTime * .27);
  p += .54 * vec2(noise(p * 1.8 + flowTime * .05), noise(p * 1.45 + 38.));
  p += .11 * vec2(noise(p * 6.), noise(p * 7.3 + 15.));
  float fine = noise(p * 34.);
  float dist = joint(p) + .085 * (fine - .5) + .076 * (noise(p * 8.) - .5);
  float heat = .22 + .93 * pow(noise(p * .57 - flowTime * .09), 1.3);
  float crack = 1. - smoothstep(.018, .12 * heat + .04, dist);
  float veins =
      (1. - smoothstep(.0, .063, joint(p * 2.8))) * smoothstep(.25, .85, heat);
  float glow = exp(-dist * 8.) + .35 * exp(-shore * .42);
  vec3 crust = vec3(.009, .005, .014) * (.52 + noise(p * 7.) + fine);
  return crust + vec3(.64, .061, .004) * (glow + veins) +
         vec3(5.8, .65, .04) * crack * heat +
         vec3(2., 1.13, .24) * (1. - smoothstep(.0, .043, dist)) * heat;
}
void moltenSurface() {
    float d = length(P - eye);
    float shore = 100.; // Standalone object preview has no terrain.
    vec3 hot = lava(P.xz * (12. / waterPeriod), shore,time*waterParams.x);
    float bank = smoothstep(.0, 3.6, shore + noise(P.xz * .61) * 2. - .6);
    hot = liquidGlow * mix(vec3(.093, .017, .011), hot, bank);
    hot += vec3(.058, .013, .012) * (1. - exp(-d * .007));
    color =
        vec4(tonemap(mix(hot, fog, 1. - exp(-pow(d * fogDensity, 1.42)))), 1.);
}

vec2 waveNoise(vec2 flow,float t) {
    return vec2(noise(flow*.57+41.),noise(flow)+.45*noise(flow*2.4+t)+.23*noise(flow*4.6));
}
void waterMaterial(float shore,bool mapped,vec2 first,vec2 second,float blend) {
    float flowTime = time * waterParams.x;
    vec2 uv = (gl_FragCoord.xy - rect.xy) / rect.zw;
    vec2 flow = P.xz * vec2(.75, 2.6) - flowTime * vec2(.12, 1.25);
    vec2 wave=mapped ? mix(waveNoise(first*vec2(.75,2.6),0.),waveNoise(second*vec2(.75,2.6),0.),blend)
                     : waveNoise(flow,flowTime);
    float r=wave.y;
    vec2 waves=waterParams.y*(wave-vec2(.5,.85));
    n = normalize(vec3(.18 * waves.x, 1., .17 * waves.y));
    vec2 offset = waves * vec2(.019, .038) * clamp(70. / length(eye - P), .07, 1.);
    vec2 texel = clamp((uv + offset) * waterSize, vec2(.5), waterSize - .5);
    reflected = reflectWater ? texture(river, texel / vec2(textureSize(river, 0))).rgb : dome;
    fresnel = .06 + .49 * pow(1. - abs(v.y), 3.);
    float depthFactor = 1. - smoothstep(1., 15., shore + noise(P.xz * .3) * 5.);
    vec3 pigment = C;
    base = pigment * (.29 + r * .35) * (1. + .73 * depthFactor);
    base *= mix(vec3(.59, .63, .82), vec3(1.3, 1., .92), depthFactor);
    riverLight = (.27 + .73 * depthFactor) * (.54 + .46 * vis);
    float riffle = noise(P.xz * vec2(1.7, .46) + flowTime * vec2(.1, 1.2));
    vec2 flowbank = P.xz * vec2(.34, .27);
    float shoal = noise(flowbank) + .63 * noise(flowbank * 2.7 + flowTime * .3) +
                  .39 * riffle;
    float edge = 1. - smoothstep(.0, 3.86, shore - shoal * 3.6 + 2.1);
    foam = edge * smoothstep(.72, 1.45, r + riffle * .62);
    foam += .67 * smoothstep(1.36, 1.79, r + .31 * riffle);
    foam += smoothstep(1.38, 1.61, shoal) * smoothstep(.51, 1.3, r) * .58;
    base *= .81 + .49 * shoal;
    fresnel *= 1. - .59 * edge;
    foam *= waterParams.z;
    rough = waterParams.w;
}

void waterLight(inout vec3 rgb) {
    float flowTime = time * waterParams.x;
    vec2 riffles = P.xz * vec2(2.3, 8.2) - flowTime * vec2(.6, 3.8);
    vec2 slope = waterParams.y * (vec2(noise(riffles), noise(riffles * 1.63 + 37.)) - .5);
    vec3 micro = normalize(n + vec3(slope.x * .72, 0., slope.y * .62));
    vec3 reflectionRay = reflect(-v, micro);
    float glitter = pow(max(0., dot(reflectionRay, sun)), 91.);
    float ripple = smoothstep(.26, .61, reflectionRay.y);
    rgb += vis * (sunlight * glitter * 1.56 + fog * ripple * .19);
    rgb *= .77 + .14 * noise(P.xz * .28);
    rgb +=
        riverLight * vec3(.012, .101, .092) * (.58 + .87 * noise(P.xz * .27));
}
