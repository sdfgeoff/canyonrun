#version 330 core
in vec3 P, N, C, Q;
in vec2 M;
out vec4 color;
uniform vec3 eye, fog;
uniform vec4 rect;
uniform uvec4 bins[120];
uniform vec4 lights[32];
uniform vec3 power[32];
uniform float time;
uniform sampler2D randomField, leaves, rock, river, skin, missilePaint;
uniform sampler2D aircraftBase, aircraftOrm, aircraftNormal;
uniform sampler2DShadow depthMap;
uniform mat4 shadowVP;
uniform float shadowScale;
uniform bool reflection, arrowDetail;
uniform sampler2D detailAtlas;
uniform vec3 sun;
uniform int biome;
const vec3 sunlight[4] = vec3[4](vec3(6.8, 5.16, 3.58), vec3(4.1, 4.6, 5.35),
                                 vec3(6.1, 5.82, 4.52), vec3(2.48, 2.07, 2.32));
const vec3 air[4] = vec3[4](vec3(.54, .355, .26), vec3(.52, .69, .94),
                            vec3(.53, .72, .78), vec3(.125, .088, .181));
const vec3 dome[4] = vec3[4](vec3(.18, .29, .49), vec3(.23, .42, .66),
                             vec3(.22, .37, .46), vec3(.145, .142, .23));
float lightVisibility(vec3 p) {
  vec3 uv = (shadowVP * vec4(p, 1.)).xyz * .5 + .5;
  float fade = smoothstep(.42, .493, max(abs(uv.x - .5), abs(uv.y - .5)));
  if (fade >= 1.)
    return 1.;
  uv.xy *= shadowScale;
  float lit = 0.;
  for (int x = -1; x <= 1; x++)
    for (int y = -1; y <= 1; y++)
      lit += texture(depthMap, uv + vec3(vec2(x, y) / 1536., -.00012));
  return mix(lit / 9., 1., fade);
}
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
float hash(vec2 p) {
  return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.545);
}
float noise(vec2 p) {
  vec2 i = floor(p), u = fract(p);
  u = u * u * (3. - 2. * u);
  return textureLod(randomField, (i + u + .5) / 256., 0.).r;
}
vec3 shade(vec3 n, vec3 v, vec3 l, vec3 base, float metal, float rough) {
  vec3 h = normalize(l + v);
  float nv = max(dot(n, v), 0.001), nl = max(dot(n, l), 0.),
        nh = max(dot(n, h), 0.);
  float a = rough * rough;
  float a2 = a * a;
  float d = nh * nh * (a2 - 1.) + 1.;
  float k = (rough + 1.) * (rough + 1.) / 8.;
  vec3 f0 = mix(vec3(.04), base, metal);
  vec3 f = f0 + (1. - f0) * pow(1. - max(dot(h, v), 0.), 5.);
  return nl *
         ((1. - f) * (1. - metal) * base +
          f * a2 / (4. * d * d * mix(nv, 1., k) * mix(nl, 1., k) + .00001)) /
         3.14159;
}
// Estimate the lit column of air along the viewing ray in the same
// shadow map as the cliffs. Interleave samples in screen space.
float airLight(vec3 ray, float dist) {
  vec3 a = (shadowVP * vec4(eye, 1.)).xyz * .5 + .5;
  vec3 delta = (shadowVP * vec4(ray * min(208., dist), 0.)).xyz * (.5 / 12.);
  float jitter =
      fract(52.982 * fract(dot(gl_FragCoord.xy, vec2(.06711, .00584))));
  float sum = 0.;
  for (int i = 0; i < 12; i++) {
    vec3 q = a + delta * (float(i) + jitter);
    sum += texture(depthMap, vec3(clamp(q.xy, .002, .998) * shadowScale, q.z));
  }
  return sum / 12.;
}
vec3 tonemap(vec3 c) {
  return pow(
      clamp((c * (2.51 * c + .03)) / (c * (2.43 * c + .59) + .14), 0., 1.),
      vec3(.4545));
}
vec3 eruption(vec3 ray, vec3 sky) {
  if (ray.z > -.55)
    return sky;
  vec2 p = ray.xy / (-ray.z) - vec2(.061, .262);
  vec2 q = p * 14. - time * vec2(.037, .092);
  float ash = noise(q) + .54 * noise(q * 2.7) + .29 * noise(q * 6.7) +
              .13 * noise(q * 17.);
  float cloud = abs(p.x - .58 * p.y) - (.026 + 0.74 * max(0., p.y));
  float plume = 1. - smoothstep(-.025, .012, cloud + .115 * (ash - .9));
  vec3 smoke = vec3(.047, .039, .069) * (.33 + ash);
  smoke += vec3(.26, .051, .018) * exp(-max(0., p.y) * 18.) * ash;
  sky = mix(sky, smoke, plume * smoothstep(-.013, .029, p.y));
  float slope = .48 * abs(p.x) * (.92 + noise(vec2(p.x * 9., 17.)) * .25);
  float ridge =
      max(0., slope - .011) + p.y + .008 * noise(vec2(p.x * 150., 0.));
  float valley = p.x / max(.03, .03 - p.y);
  float fissure = abs(noise(vec2(valley * 8., p.y * 12.)) - .5);
  vec3 peak =
      vec3(.052, .042, .097) * (.72 + .41 * noise(vec2(valley * 34., 3.)));
  peak += vec3(2., .22, .015) * exp(-fissure * 50. - abs(p.y) * 27.);
  peak = mix(peak, air[3], smoothstep(.032, .25, -p.y));
  sky = mix(sky, peak, 1. - smoothstep(-.002, .002, ridge));
  float flare = exp(-length(p) * 41.);
  sky += vec3(2.3, .31, .029) * flare * (.53 + .81 * ash);
  for (int i = 0; i < 7; i++) {
    float k = float(i);
    float x = p.x * (mod(k, 2.) * 2. - 1.);
    float arc = x * (.57 + hash(vec2(k, 3.)) * 1.3) -
                x * x * (9. + hash(vec2(k, 5.)) * 47.);
    float spray = noise(vec2(117. * x - time * 1.2, k * 3.));
    float spark = exp(-abs(arc - p.y + .004 * (spray - .5)) * 920.) *
                  (1. - smoothstep(.016, .085, x)) *
                  smoothstep(.23, .89, spray);
    if (x > 0. && p.y > -.006)
      sky += spark * vec3(3.2, .53, .058);
  }
  return sky;
}
vec3 atmosphere(vec3 ray) {
  vec2 plane = ray.xz * 1.75 / max(.08, ray.y);
  float clouds = noise(plane) + .5 * noise(plane * 2.5) +
                 .29 * noise(plane * 6.) + .13 * noise(plane * 15.) +
                 .06 * noise(plane * 41.);
  vec3 zenith = vec3(.025, .32, .59);
  if (biome == 1)
    zenith = vec3(.12, .32, .66);
  if (biome == 2)
    zenith = vec3(.083, .36, .86);
  if (biome == 3)
    zenith = vec3(.042, .026, .11);
  vec3 sky = mix(air[biome] * 2.2, zenith, smoothstep(.02, .39, ray.y));
  float corona = pow(max(dot(ray, sun), 0.), 9.);
  vec3 cloud =
      mix(air[biome], vec3(2.4, 2.1, 1.86), smoothstep(.88, 1.18, clouds));
  if (biome == 3)
    cloud = mix(vec3(.054, .037, .13), vec3(.42, .21, .37),
                smoothstep(.58, 1.32, clouds));
  sky = mix(sky, cloud, smoothstep(biome == 3 ? .42 : .86, 1.24, clouds));
  sky += sunlight[biome] * corona * .23;
  if (biome == 3)
    sky = eruption(ray, sky);
  vec2 d = normalize(ray.xz);
  for (int l = 0; l < 3; l++) {
    vec2 q = d * 7. + float(l) * 39.;
    float ridge = .052 + .128 * noise(q) + .059 * noise(q * 3.) +
                  .019 * noise(q * 13.) + .006 * noise(q * 48.);
    ridge -= float(l) * .043;
    if (biome == 3)
      ridge *= .72;
    float relief = noise(q * 19. + ray.y * 1.5) * .12;
    vec3 layer = mix(air[biome], dome[biome], float(l) * .29) *
                 (.97 + relief - float(l) * .14);
    sky = mix(sky, layer, 1. - smoothstep(ridge - .002, ridge + .002, ray.y));
  }
  return mix(air[biome], sky, smoothstep(-.012, .091, ray.y));
}
// Distance to the boundary of drifting plates, using the two nearest
// Voronoi sites. Distort at several scales to avoid a regular cell grid.
float joint(vec2 uv) {
  vec2 p = floor(uv), f = fract(uv);
  vec2 dist = vec2(9.);
  for (int j = -1; j <= 1; j++) {
    for (int i = -1; i <= 1; i++) {
      vec2 b = vec2(i, j);
      vec2 off = b + .15 +
                 .7 * textureLod(randomField, (p + b + .5) / 256., 0.).rg - f;
      float d = dot(off, off);
      dist = vec2(min(dist.x, d), min(dist.y, max(dist.x, d)));
    }
  }
  return sqrt(dist.y) - sqrt(dist.x);
}
vec3 lava(vec2 coord, float shore) {
  vec2 p = coord * vec2(.096, .07) + vec2(0., time * .27);
  p += .54 * vec2(noise(p * 1.8 + time * .05), noise(p * 1.45 + 38.));
  p += .11 * vec2(noise(p * 6.), noise(p * 7.3 + 15.));
  float fine = noise(p * 34.);
  float dist = joint(p) + .085 * (fine - .5) + .076 * (noise(p * 8.) - .5);
  float heat = .22 + .93 * pow(noise(p * .57 - time * .09), 1.3);
  float crack = 1. - smoothstep(.018, .12 * heat + .04, dist);
  float veins =
      (1. - smoothstep(.0, .063, joint(p * 2.8))) * smoothstep(.25, .85, heat);
  float glow = exp(-dist * 8.) + .35 * exp(-shore * .42);
  vec3 crust = vec3(.009, .005, .014) * (.52 + noise(p * 7.) + fine);
  return crust + vec3(.64, .061, .004) * (glow + veins) +
         vec3(5.8, .65, .04) * crack * heat +
         vec3(2., 1.13, .24) * (1. - smoothstep(.0, .043, dist)) * heat;
}
void main() {
  vec3 v = normalize(eye - P), n = normalize(N), base = C;
  if (dot(n, v) < 0.)
    n = -n;
  float metal = max(M.x, 0.), rough = mix(.78, .22, sqrt(metal));
  if (M.x < -9.5) {
    float alpha = (1. - smoothstep(.04, 1., dot(Q.xy, Q.xy))) *
                  smoothstep(.0, .12, Q.z) * (1. - smoothstep(.43, 1., Q.z));
    if (M.x < -10.5) {
      color = vec4(2.5, 1.1, .15, alpha);
    } else {
      vec2 p = Q.xy * 2.8 - P.y * .08;
      float n = noise(p) + .56 * noise(p * 2.37) + .23 * noise(p * 6.);
      color = vec4(mix(vec3(.84, .36, .22), vec3(.26, .22, .35), Q.z * 1.2),
                   alpha * .29 * smoothstep(.42, 1.16, n) *
                       exp(-length(P - eye) * .005));
    }
    return;
  }
  if (M.x < -8.5) {
    color =
        vec4(1., .26, .033,
             .24 * exp(-dot(Q.xy, Q.xy) * 3.6) * exp(-length(P - eye) * .005));
    return;
  }
  if (M.x < -7.5) {
    float y = Q.y * 27. - time * 5.;
    vec2 uv = vec2(Q.x * 5. + 17. * Q.z, y);
    float heat = noise(uv * vec2(1.4, .17)) + .52 * noise(uv * vec2(3.7, .71)) +
                 .23 * noise(uv * 5.3);
    float stream = 1. - smoothstep(.24, .92, abs(Q.x) + .34 * noise(uv * .57));
    float opacity = smoothstep(.08, .46, stream * heat);
    vec3 melt =
        vec3(3.7, .31, .007) * heat * heat + vec3(1., .63, .03) * pow(heat, 5.);
    float haze = 1. - exp(-length(P - eye) * .003);
    color = vec4(reflection ? melt : tonemap(mix(melt, air[3], haze)),
                 opacity * (1. - haze * .78));
    return;
  }
  if (M.x < -5.5) {
    if (reflection && P.y < .02)
      discard;
    float alpha;
    float mist;
    if (M.x < -6.5) {
      vec2 uv = Q.xy * 3. + Q.z * 61. - time * vec2(.37, 1.2);
      mist = noise(uv) + .51 * noise(uv * 2.51) + .26 * noise(uv * 5.3);
      alpha = max(0., 1. - dot(Q.xy, Q.xy)) * .46 * mist;
    } else {
      float fall = sqrt(.2 + Q.y) * 5. - time * 13.;
      vec2 uv = vec2(Q.x * 17. + Q.z * .17, fall);
      float striation =
          noise(vec2(uv.x * .42, 2.)) + .59 * noise(vec2(uv.x * 1.6, 7.));
      float water = noise(uv * vec2(1., .21)) +
                    .48 * noise(uv * vec2(3.7, .69)) + .19 * noise(uv * 7.);
      mist = water * .45 + striation * .7;
      alpha = smoothstep(.23, .89, mist) *
              (1. - smoothstep(.72, 1., abs(Q.x))) * .92;
    }
    vec3 flow = mix(vec3(.12, .28, .31), vec3(1.52, 1.83, 1.95),
                    smoothstep(.26, 1.34, mist));
    flow *= .56 + lightVisibility(P) * .95;
    float fade = 1. - exp(-length(P - eye) * .003);
    color = vec4(reflection ? flow : tonemap(mix(flow, air[biome], fade)),
                 alpha * (1. - fade * .68));
    return;
  }
  if (M.x < -4.5) {
    // Soft light scattered around the nozzle and the first exhaust lobe.
    float r2 = dot(Q.xy, Q.xy);
    color =
        vec4(C + vec3(.95, .84, .72) * exp(-24. * r2), Q.z * exp(-5.5 * r2));
    return;
  }
  if (M.x < -3.5) {
    // Fade only across the projected width of the plume. Unlike the
    // surface normal, this axis ignores changes in the taper of the shell.
    vec3 across = cross(Q, v);
    float side = dot(across, across);
    across *= inversesqrt(max(side, .025));
    float edge = abs(dot(N, across));
    float heat = 1. - clamp(M.y, 0., 1.);
    float root = 1. - smoothstep(0., .14, M.y);
    float opacity = 1. - smoothstep(.12 + .44 * root, 1., edge);
    opacity = mix(.86, opacity, smoothstep(-.025, .06, M.y));
    float core = opacity * smoothstep(.32, .94, heat);
    // Reduce overlap when looking straight into the exhaust.
    float strength = mix(.055, .67, smoothstep(.01, .24, side));
    color = vec4(C + vec3(1., .94, .83) * core, heat * opacity * strength);
    return;
  }
  if (M.x < -2.5) {
    float core = exp(-Q.x * Q.x * 31.);
    float aura = exp(-Q.x * Q.x * 4.);
    color = vec4(C + core * .33, (core + .54 * aura) * Q.y);
    return;
  }
  if (M.x < -1.5) {
    vec3 sky = atmosphere(-v);
    color = vec4(reflection ? sky : tonemap(sky), 1.);
    return;
  }
  if (reflection && (P.y < .05 || M.x < -.5))
    discard;
  float surfaceAO = 1.;
  bool aircraft = M.x > 3.5;
  bool glass = M.x > 4.5;
  if (aircraft) {
    vec2 uv = C.xy;
    base = texture(aircraftBase, uv).rgb;
    vec3 orm = texture(aircraftOrm, uv).rgb;
    surfaceAO = orm.r;
    rough = clamp(orm.g, .105, 1.);
    metal = orm.b;
    // Build the tangent frame after rigid rotation, including mirrored UVs.
    vec3 dx = dFdx(P), dy = dFdy(P);
    vec2 a = dFdx(uv), b = dFdy(uv);
    float det = a.x*b.y-a.y*b.x;
    vec3 bump = texture(aircraftNormal, uv).xyz * 2. - 1.;
    if (arrowDetail) {
      // Reuse the native wing projection. The opposite skin has reversed lettering.
      vec2 px = uv*vec2(4096.,2048.);
      bool mirrored = px.x >= 3072.;
      if (mirrored) px.x -= 3072.;
      vec2 decal = (px-vec2(368.,1616.))/256.;
      vec2 ink = textureGrad(detailAtlas,decal,a*vec2(16,8),b*vec2(16,8)).rg;
      if (all(lessThan(abs(decal-.5),vec2(.5))))
        base = mix(base,vec3(.037,.05,.063),mirrored ? ink.g : ink.r);

      // Tile the same fastener strip along both legs of the spar on both skins.
      if (px.x >= 960.) px.x -= 960.;
      vec2 d = px-vec2(354.,1522.);
      bool vertical = abs(d.x)<abs(d.y);
      vec2 line = vertical ? d.yx : d;
      vec2 tex = vec2(line.x/304.,.5+line.y/304.);
      vec2 du = a*vec2(4096.,2048.)/304., dv = b*vec2(4096.,2048.)/304.;
      vec2 slope = (textureGrad(detailAtlas,tex,vertical ? du.yx : du,vertical ? dv.yx : dv).ba*255.-128.)/127.;
      if (abs(line.y)<8. && (vertical ? line.x >= -323. && line.x<=0. : line.x>=0. && line.x<=298.))
        bump.xy += vertical ? slope.yx : slope;
    }
    if (abs(det) > 1.e-12) {
      vec3 t = (dx*b.y - dy*a.y)*sign(det);
      vec3 bitan = (dy*a.x - dx*b.x)*sign(det);
      t = normalize(t - n*dot(n,t));
      vec3 bit = cross(n,t);
      n = normalize(n*bump.z + t*bump.x - bit*sign(dot(bit,bitan))*bump.y);
    }
  } else if (M.x > 1.5) {
    metal = M.x - 2.;
    vec3 paint = texture(missilePaint, Q.xy).rgb;
    // Isolate the red livery without tinting the white ceramic or dark nozzle.
    float mask = smoothstep(.03, .55, paint.r - max(paint.g, paint.b));
    base = mix(paint, C * paint.r, mask);
    rough = mix(.38, .21, metal);
  } else if (metal > .01 && metal < .7) {
    vec2 uv = vec2(abs(Q.x) + .75 * Q.y, Q.z + Q.y * .37) / 2.85;
    float panels = texture(skin, uv, -0.65).r;
    float seam = abs(fract(uv.y * 2. + .08) - .5);
    base *= clamp(2.1 * panels - .82, .09, .92) *
            mix(.29, 1., smoothstep(.0, .014, seam));
    rough = .29 + .23 * panels;
  }
  float vis = lightVisibility(P);
  float riverLight = 0.;
  vec3 reflected = vec3(0.);
  float foam = 0.;
  float fresnel = 0.;
  if (M.x < -.5 && M.y > 0.) {
    float d = length(P - eye);
    float shore = min(Q.x, Q.y);
    vec3 hot = lava(P.xz, shore);
    float bank = smoothstep(.0, 3.6, shore + noise(P.xz * .61) * 2. - .6);
    hot = mix(vec3(.093, .017, .011), hot, bank);
    hot += vec3(.058, .013, .012) * (1. - exp(-d * .007));
    color =
        vec4(tonemap(mix(hot, air[3], 1. - exp(-pow(d * .0021, 1.42)))), 1.);
    return;
  }
  if (M.x < -.5) {
    vec2 uv = (gl_FragCoord.xy - rect.xy) / rect.zw;
    float shore = min(Q.x, Q.y);
    vec2 flow = P.xz * vec2(.75, 2.6) - time * vec2(.12, 1.25);
    float r =
        noise(flow) + .45 * noise(flow * 2.4 + time) + .23 * noise(flow * 4.6);
    vec2 waves = vec2(noise(flow * .57 + 41.) - .5, r - .85);
    n = normalize(vec3(.18 * waves.x, 1., .17 * waves.y));
    reflected =
        texture(river, clamp(uv + waves * vec2(.019, .038) *
                                      clamp(70. / length(eye - P), .07, 1.),
                             .001, .999))
            .rgb;
    fresnel = .06 + .49 * pow(1. - abs(v.y), 3.);
    float depthFactor = 1. - smoothstep(1., 15., shore + noise(P.xz * .3) * 5.);
    base = C * (.29 + r * .35) * (1. + .73 * depthFactor);
    base *= mix(vec3(.59, .63, .82), vec3(1.3, 1., .92), depthFactor);
    riverLight = (.27 + .73 * depthFactor) * (.54 + .46 * vis);
    float riffle = noise(P.xz * vec2(1.7, .46) + time * vec2(.1, 1.2));
    vec2 flowbank = P.xz * vec2(.34, .27);
    float shoal = noise(flowbank) + .63 * noise(flowbank * 2.7 + time * .3) +
                  .39 * riffle;
    float edge = 1. - smoothstep(.0, 3.86, shore - shoal * 3.6 + 2.1);
    foam = edge * smoothstep(.72, 1.45, r + riffle * .62);
    foam += .67 * smoothstep(1.36, 1.79, r + .31 * riffle);
    foam += smoothstep(1.38, 1.61, shoal) * smoothstep(.51, 1.3, r) * .58;
    base *= .81 + .49 * shoal;
    fresnel *= 1. - .59 * edge;
    rough = .16;
  } else if (M.x < -.4) {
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
      base *= vec3(1.07, .81, .72);
      rough = .82;
    } else
      rough = biome == 1 ? .31 : .84;
  }
  vec3 skyLight =
      mix(vec3(.075, .048, .03), dome[biome], clamp(.48 + .52 * n.y, 0., 1.));
  // A narrow band of diffuse sky reaches the bottom of the ravine.
  // Lit faces supply warm bounced light, the water a cooler upward fill.
  float occlusion = mix(.43, 1., smoothstep(1., 57., P.y));
  if (biome == 0 || biome == 2) {
    vec3 bounce = biome == 0 ? vec3(.161, .064, .028) : vec3(.037, .089, .046);
    float facing = (1. - smoothstep(-.81, .32, dot(n, sun)));
    skyLight *= vec3(.54, .76, 1.05);
    skyLight += bounce * facing * (.54 + .46 * vis);
  }
  if (M.x >= 0.)
    occlusion = 1.;
  if (aircraft) occlusion *= surfaceAO * (1. - metal);
  vec3 rgb = base * skyLight * occlusion +
             shade(n, v, sun, base, metal, rough) * sunlight[biome] * vis;
  if (biome != 3 && M.x >= -.5) {
    float reflectedSun =
        exp(-max(P.y, 0.) * .075) * clamp(.42 - .55 * n.y, .0, 1.);
    float wave = noise(P.xz * .51 + vec2(P.y * .42, time * .58));
    float caustic = pow(max(0., 1. - abs(wave - .5) * 3.4), 6.);
    rgb += (base + .027) * vec3(.068, .36, .41) * reflectedSun * (.6 + caustic);
  }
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
  if (M.x >= 0.) {
    vec3 refl = reflect(-v, n);
    if (aircraft) {
      float h = smoothstep(-.08 - rough*.52, .12 + rough*.52, refl.y);
      vec3 env = mix(vec3(.12,.085,.069), fog*1.5, h);
      if (glass) {
        env = mix(vec3(.14,.11,.09),vec3(.52,.81,1.1),smoothstep(-.15,.15,refl.y));
        env += vec3(1.5,1.65,1.85)*exp(-abs(refl.y-.21)*12.);
      }
      float fres = pow(1.-clamp(dot(n,v),0.,1.),5.);
      vec3 f0 = mix(vec3(.04), base, metal);
      vec3 fr = mix(f0, max(f0, vec3(1.-rough)), fres);
      rgb += surfaceAO * env * fr * (1. - .75*rough);
    } else rgb += metal *
           mix(vec3(.085, .044, .03), fog * .7, smoothstep(-.15, .35, refl.y)) *
           (.05 + pow(1. - abs(dot(n, v)), 3.));
  }
  if (!reflection) {
    ivec2 tile =
        clamp(ivec2((gl_FragCoord.xy - rect.xy) / rect.zw * vec2(8, 5)),
              ivec2(0), ivec2(7, 4));
    int z = clamp(int(log2(1. / gl_FragCoord.w) + 2.), 0, 11);
    int b = tile.x + 8 * tile.y + 40 * z;
    uint mask = bins[b / 4][b % 4];
    for (int j = 0; j < 32 && mask != 0u; ++j, mask >>= 1u) {
      if ((mask & 1u) == 0u)
        continue;
      vec3 delta = lights[j].xyz - P;
      float att = max(0., 1. - length(delta) / lights[j].w);
      rgb += shade(n, v, normalize(delta), base, metal, rough) * power[j] *
             att * att;
    }
  }
  if (aircraft) {
    rgb *= surfaceAO;
    rgb += C.z < 0. ? -C.z * vec3(5.,1.28,.11) : C.z * vec3(.08,1.9,5.5);
    if (M.y < 0.) rgb = rgb * .36 + vec3(2.,.28,.012)*max(0.,-M.y-1.);
  }
  rgb += base * max(0., M.y);
  rgb = mix(rgb, vec3(.61, .87, .91) * (.46 + .7 * vis), clamp(foam, 0., 1.));
  if (reflection) {
    color = vec4(rgb, 1.);
    return;
  }
  rgb = mix(rgb, reflected, fresnel);
  if (M.x < -.5) {
    vec2 riffles = P.xz * vec2(2.3, 8.2) - time * vec2(.6, 3.8);
    vec2 slope = vec2(noise(riffles), noise(riffles * 1.63 + 37.)) - .5;
    vec3 micro = normalize(n + vec3(slope.x * .72, 0., slope.y * .62));
    vec3 reflectionRay = reflect(-v, micro);
    float glitter = pow(max(0., dot(reflectionRay, sun)), 91.);
    float ripple = smoothstep(.26, .61, reflectionRay.y);
    rgb += vis * (sunlight[biome] * glitter * 1.56 + air[biome] * ripple * .19);
    rgb *= .77 + .14 * noise(P.xz * .28);
    rgb +=
        riverLight * vec3(.012, .101, .092) * (.58 + .87 * noise(P.xz * .27));
  }
  float dist = length(eye - P);
  float valley = exp(-max(0., .5 * (eye.y + P.y)) * .026);
  float density = biome == 2 ? .00171 : (biome == 3 ? .002 : .00142);
  float haze = 1. - exp(-pow(dist * density, 1.48) * (.77 + .94 * valley));
  float sunlit = airLight(-v, dist);
  float lightPath = 1. - exp(-min(dist, 208.) * .004);
  float scatter = lightPath * (.012 + .113 * valley) * sunlit * sunlit;
  vec3 mist = mix(dome[biome] * .48, air[biome], smoothstep(.0, .94, haze));
  // High crags emerge through a lower, brighter layer of suspended dust.
  if (M.x < 0. && dist > 250.) {
    float rise = smoothstep(22., 115., P.y) * smoothstep(250., 740., dist);
    float relief = noise(P.xz * .13) + .46 * noise(P.xz * .47);
    mist *= 1. - rise * (.21 + .19 * relief);
    mist += vec3(.114, .089, .065) * rise * max(0., dot(n, sun));
  }
  if (biome == 0) {
    mist = mix(mist, vec3(.118, .16, .255), .39 * (1. - haze));
    mist += vec3(.105, .051, .014) * smoothstep(.25, .91, haze);
  }
  rgb = mix(rgb, mist, haze) + sunlight[biome] * scatter * .14;
  if (biome == 3 && M.x < 0.) {
    float dust = exp(-abs(P.y - 10.) * .078) * (1. - exp(-dist * .007));
    rgb += vec3(.078, .026, .026) * dust *
           (.6 + .68 * noise(P.xz * .059 + time * .034));
  }
  color = vec4(tonemap(rgb), glass ? .42+.54*pow(1.-abs(dot(n,v)),3.) : 1.);
}
