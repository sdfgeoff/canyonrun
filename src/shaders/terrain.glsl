vec3 strata(vec3 p) {
  p.y += .45 * sin(.087 * p.z + .06 * p.x) + .03 * p.z;
  return p / 24.;
}
vec3 stone(vec3 p, vec3 n) {
  vec3 w = pow(abs(n), vec3(5.));
  w /= max(dot(w, vec3(1.)), .001);
  p = strata(p);
  return w.x * texture(rock, vec2(p.z, -p.y)).rgb +
         w.z * texture(rock, vec2(p.x, -p.y)).rgb +
         w.y * texture(rock, p.xz).rgb;
}
// Parallax occlusion on the most exposed rock projection. March a short
// tangent-space ray and interpolate the first crossing to avoid stair steps.
// The warm channel tracks the recessed seams in the sandstone scan.
vec3 relief(vec3 p, vec3 n, vec3 v, out float cavity) {
  vec3 coords = strata(p);
  vec3 a = abs(n);
  vec3 projected = a.x > a.z ? vec3(coords.z, -coords.y, a.x)
                             : vec3(coords.x, -coords.y, a.z);
  vec2 uv = projected.xy;
  vec2 dx = dFdx(uv), dy = dFdy(uv);
  float influence = (1. - smoothstep(36., 119., length(p - eye))) *
                    smoothstep(.62, .91, projected.z);
  cavity = 1.;
  if (reflection || influence < .001 || M.x < -.19)
    return p;
  float nv = max(.18, dot(n, v));
  vec3 view = v - n * dot(v, n);
  vec3 ray = view * (.61 * influence / nv);
  vec2 offset = vec2(a.x > a.z ? ray.z : ray.x, -ray.y) / 24.;
  float depth = 0., previous = 0.;
  float stride = 1. / 12.;
  for (int i = 0; i <= 12; i++) {
    float height = textureGrad(rock, uv - offset * depth, dx, dy).r;
    float diff = 1. - smoothstep(.26, .91, height) - depth;
    if (diff <= 0.) {
      depth -= stride * (-diff) / max(.0001, previous - diff);
      break;
    }
    previous = diff;
    depth += stride;
  }
  cavity = 1. - influence * .56 * smoothstep(.34, .85, depth);
  return p - ray * depth;
}

// The pilot bend stores one ID per texel. Interpolate its decoded weights,
// never the IDs. One shared pair of world-space projections for all surfaces.
void bendMaterial() {
  vec3 p = C;
  // Near an undercut, interpolated normals can point along the actual
  // triangle. Bias the projection toward the derivative normal there.
  vec3 face = normalize(cross(dFdx(p),dFdy(p)));
  float align = dot(n,face);
  vec3 axis = normalize(mix(face*sign(align),n,smoothstep(.36,.84,abs(align))));
  vec3 rockColor = stone(p,axis);
  vec3 grain = stone(p*2.41+15.,axis);
  float h = dot(rockColor,vec3(.4,.5,.1)) + .25*grain.r;
  vec3 dx=dFdx(p), dy=dFdy(p);
  vec3 a=cross(dy,n), b=cross(n,dx);
  float det=dot(dx,a);
  vec4 w=vec4(max(0.,1.-dot(Q,vec3(1.))),Q);
  w*=w;
  w/=max(dot(w,vec4(1.)),.001);
  float amount=dot(w,vec4(.16,.045,.09,.21));
  n=normalize(n-sign(det)*amount*(dFdx(h)*a+dFdy(h)*b)/max(abs(det),.00001));
  float layers = noise(vec2(strata(p).y*7.6,0.));
  vec3 iron=rockColor*(.64+grain.r)*mix(vec3(.42,.29,.24),vec3(.97,.84,.72),layers);
  float grit = noise(p.xz*9.);
  vec3 sand=vec3(.50,.30,.145)*(.38+.58*grain.r+.19*h+.38*grit);
  vec3 worn=mix(iron,vec3(.56,.32,.18)*(.34+h),.46);
  vec3 rubble=rockColor*vec3(.58,.46,.39)*(.21+grain.r*1.5);
  base=(w.x*iron+w.y*sand+w.z*worn+w.w*rubble)*(.49+.51*smoothstep(0.,2.,p.y));
  rough=dot(w,vec4(.81,.94,.64,.87));
}

void terrainMaterial() {
  if(M.x < -.255 && M.x > -.275) { bendMaterial(); return; }
  if (M.x < -.4) {
    vec4 foliage = texture(leaves, Q.xy, -.5);
    if (foliage.a < .39 + .62 * smoothstep(202., 282., length(eye - P)))
      discard;
    base = C * foliage.rgb / max(.55, foliage.a);
    n = normalize(n + vec3(0., .64, 0.));
    rough = .95;
  } else if (M.x < 0.) {
    float cavity = 1.;
    vec3 surface = P;
    if (biome == 0 || biome == 2)
      surface = relief(P, n, v, cavity);
    vec3 albedo = stone(surface, n);
    vec3 grain = stone(surface * 2.41 + 15., n);
    float h = dot(albedo, vec3(.4, .5, .1)) + .25 * grain.r;
    vec3 dx = dFdx(P), dy = dFdy(P);
    vec3 a = cross(dy, n), b = cross(n, dx);
    float det = dot(dx, a);
    n = normalize(n - sign(det) * .14 * (dFdx(h) * a + dFdy(h) * b) /
                          max(abs(det), .00001));
    if (biome == 1) {
      vec2 sheet = vec2(P.z + P.x * .57, P.y * .29 + P.z * .03);
      vec2 uv = sheet * .22 + noise(sheet * .2) * .27;
      float splits = joint(uv);
      float bubble = noise(uv * 5.) * .27 + .58 * grain.r;
      float frost =
          smoothstep(.34, .89,
                     n.y * .59 + .5 * bubble + noise(P.xz * .17) * .41 +
                         .41 * max(0., C.r - .35));
      base = C * vec3(.25, .87, 1.) * (.27 + bubble) *
             (.5 + .5 * smoothstep(.01, .115, splits));
      base += vec3(.24, .43, .48) * exp(-splits * 55.);
      base = mix(base, vec3(.82, .93, .99) * (.62 + grain.r * .42), frost);
    } else if (biome == 3) {
      vec2 cut = vec2(P.x + P.z, P.y * .38);
      float grain = noise(cut * .97) + .48 * noise(cut * 3.4);
      base = C * (.17 + .39 * grain + .24 * h);
      float seam = abs(fract(.23 * P.y + noise(cut * .21) * .14) - .5);
      base *= .54 + .46 * smoothstep(.0, .04, seam);
    } else if (M.x < -.3) {
      vec2 block = vec2(abs(n.x) > abs(n.z) ? P.z : P.x, P.y) * vec2(.41, .81);
      block.x += floor(block.y) * .5;
      vec2 mortar = abs(fract(block) - .5);
      float joint = smoothstep(.442, .49, max(mortar.x, mortar.y));
      float stain = noise(P.xz * .68 + P.y * .035);
      base = C * (.31 + 1.12 * h) * (.63 + .48 * hash(floor(block))) *
             (1. - .64 * joint);
      base = mix(base, vec3(.043, .088, .015) * (.28 + h),
                 smoothstep(.59, .86, stain + .19 * grain.r));
    } else if (M.x < -.2) {
      float pebbles = noise(P.xz * 14.) * .5 + noise(P.xz * 3.) * .43;
      float patches =
          noise(P.xz * .22) + .45 * noise(P.xz * 1.1) + .21 * pebbles;
      float sand = 1. - smoothstep(.18, 1.26, P.y + patches * .73 - .58);
      vec3 rubble = albedo * (.19 + grain.r) * C;
      if (biome == 0 || biome == 2) {
        float pock = noise(P.xz * 4.) + .63 * noise(P.xz * 9.);
        float rockbed = smoothstep(.64, 1.48, patches * .75 + pock * .49);
        rubble *= .26 + 1.91 * pock;
        sand *= 1. - rockbed * .88;
      }
      base = mix(rubble, C * (.56 + pebbles * .84 + h * .27), sand) *
             (.45 + .55 * smoothstep(0., .24, P.y));
    } else if (C.r > C.g * 1.8)
      base = albedo * (.64 + grain.r) * C.r;
    else
      base *= .22 + 2.15 * h;
    if (biome == 0 && M.x > -.2) {
      float strataY =
          surface.y * .49 + .34 * noise(surface.xz * .067) + surface.z * .012;
      float layers =
          noise(vec2(strataY * .64, 0.)) + .38 * noise(vec2(strataY * 4., 1.));
      float patina = noise(surface.xz * .142 + surface.y * .006);
      float stain = smoothstep(.57, .93, patina + .12 * grain.r);
      base *= mix(vec3(.45, .29, .31), vec3(1.07, .97, .94),
                  smoothstep(.31, 1.08, layers));
      base *= mix(vec3(1.), vec3(.44, .37, .39), stain);
      base += vec3(.14, .093, .052) * smoothstep(.95, 1.1, layers);
    }
    base *= cavity * (.55 + .45 * smoothstep(0., 8., P.y));
    if (biome == 2) {
      float moisture = noise(P.xz * .21 + P.y * .029) +
                       .58 * noise(P.xy * .47) + .13 * grain.r;
      float moss = smoothstep(.82, 1.14, moisture + .54 * n.y);
      base =
          mix(base, vec3(.044, .127, .017) * (.16 + h + grain.r) * .64, moss);
    }
    if (biome == 2) {
      float wet = 1. - smoothstep(1., 19., P.y + grain.r * 4.);
      base *= vec3(.57, .64, .69) * (.66 + .63 * grain.r) * (1. - .4 * wet);
      rough = mix(.68, .27, wet);
    } else if (biome == 0) {
      // Iron-rich broken faces, buff sand on flatter shelves and pale caps.
      float shelf = smoothstep(.49,.91,n.y);
      float bleach = smoothstep(42.,88.,P.y + grain.r * 9.);
      vec3 iron = base * vec3(.94,.87,.83);
      vec3 dust = vec3(.49,.295,.149) * (.26 + grain.r*.67 + h*.34);
      base = mix(iron, dust, .42*shelf + .12*bleach);
      base *= mix(vec3(1.),vec3(1.17,1.26,1.32),bleach);
      rough = .82;
    } else
      rough = biome == 1 ? .31 : .84;
  }
}

void terrainLight(inout vec3 rgb) {
  if (M.x < -.4 && M.x > -.5)
    rgb += base * (.064 + .21 * vis) * vec3(.81, 1., .49);
  if (biome == 1 && M.x < 0. && M.x > -.5) {
    rgb += vec3(.003, .065, .12) * smoothstep(.0, .7, base.b - base.r);
    rgb += vec3(.22, .56, .69) * pow(1. - max(0., dot(n, v)), 4.) * .27;
  }
  if (biome == 3 && M.x >= -.5)
    rgb += base * vec3(1., .12, .018) * exp(-max(0., P.y) * .084) *
           (.7 - .5 * n.y);
  if (biome == 3 && M.x < 0.) {
    vec2 q = vec2((P.z + P.x) * .58, P.y * .17);
    float fault = abs(noise(q * vec2(.67, .11) + .078 * noise(q * 3.)) - .5);
    float heat =
        pow(noise(q * .24) + .034, 5.) * exp(-max(P.y - 29., 0.) * .053);
    rgb += vec3(2.1, .21, .002) * heat * exp(-fault * 49.) *
           smoothstep(.4, 3., P.y);
    if (M.x < -.2) {
      vec2 plate = P.xz * .24;
      float c = joint(plate + .38 * noise(plate * 3.));
      rgb *= .27 + noise(plate * 11.) * .39;
      rgb += vec3(.68, .058, .002) * exp(-c * 27.) * noise(plate * .72);
    }
    float baseGlow = exp(-max(P.y, 0.) * .138);
    rgb += vec3(.083, .011, .006) * baseGlow *
           (.42 + heat + .32 * noise(P.xz * .052 + time * .06));
    rgb += vec3(.06, .006, .003) * exp(-max(0., P.y) * .31) * noise(P.xz * .31);
  }
}
