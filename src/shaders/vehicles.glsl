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
    tangentNormal(dx,dy,a,b,bump);
  } else if (M.x > 1.5) {
    metal = M.x - 2.;
    vec4 paint = texture(missilePaint, Q.xy);
    base = mix(paint.rgb, C * paint.r, paint.a);
    rough = mix(.38, .21, metal);
  }
}

void aircraftEmission(inout vec3 rgb) {
    rgb += C.z < 0. ? -C.z * vec3(5.,1.28,.11) : C.z * vec3(.08,1.9,5.5);
    if (M.y < 0.) rgb = rgb * .36 + vec3(2.,.28,.012)*max(0.,-M.y-1.);
}
