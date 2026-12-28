void tangentNormal(vec3 dx, vec3 dy, vec2 a, vec2 b, vec3 bump) {
    float det = a.x*b.y-a.y*b.x;
    if (abs(det) > 1.e-12) {
      vec3 t = (dx*b.y - dy*a.y)*sign(det);
      vec3 bitan = (dy*a.x - dx*b.x)*sign(det);
      t = normalize(t - n*dot(n,t));
      vec3 bit = cross(n,t);
      n = normalize(n*bump.z + t*bump.x - bit*sign(dot(bit,bitan))*bump.y);
    }
}
uniform int propTexture;
void propMaterial() {
    vec2 uv=Q.xy;
    metal=-M.y;
    rough=Q.z;
    if ((propTexture&1)!=0) base*=texture(aircraftBase,uv).rgb;
    if ((propTexture&2)!=0) {
        vec3 orm=texture(aircraftOrm,uv).rgb;
        surfaceAO=orm.r;
        rough*=orm.g;
        metal*=orm.b;
    }
    rough=max(.08,rough);
    if ((propTexture&4)!=0)
        tangentNormal(dFdx(P),dFdy(P),dFdx(uv),dFdy(uv),texture(aircraftNormal,uv).rgb*2.-1.);
}
void vehicleMaterial() {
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
    tangentNormal(dx,dy,a,b,bump);
  } else if (M.x > 1.5) {
    metal = M.x - 2.;
    vec3 paint = texture(missilePaint, Q.xy).rgb;
    // Isolate the red livery without tinting the white ceramic or dark nozzle.
    float mask = smoothstep(.03, .55, paint.r - max(paint.g, paint.b));
    base = mix(paint, C * paint.r, mask);
    rough = mix(.38, .21, metal);
  }
}

void environmentLight(inout vec3 rgb) {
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

void aircraftEmission(inout vec3 rgb) {
    rgb *= surfaceAO;
    rgb += C.z < 0. ? -C.z * vec3(5.,1.28,.11) : C.z * vec3(.08,1.9,5.5);
    if (M.y < 0.) rgb = rgb * .36 + vec3(2.,.28,.012)*max(0.,-M.y-1.);
}
